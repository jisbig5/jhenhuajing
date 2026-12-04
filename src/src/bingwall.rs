//! Bing 每日壁紙：全軟體統一的「預設壁紙來源」。
//!
//! 只做三件事：解析 Bing 官方 HPImageArchive、隨機抽 5 張、背景下載到本機快取。
//! 不碰任何模式專用資料（`cfg.doc_*`／`cfg.cols`／收藏／會話），也不改壁紙繪製。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

/// 一次更新抽幾張：主葉壁紙 5 槽、拼貼背景也用這 5 張。
pub const BING_SLOTS: usize = 5;
const API: &str = "https://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=16&mkt=zh-CN";
const BASE: &str = "https://www.bing.com";

#[derive(Clone, Debug)]
pub struct BingFetchCmd {
    pub epoch: u64,
}

#[derive(Clone, Debug)]
pub struct BingFetchMsg {
    pub epoch: u64,
    /// 已下載的本機快取路徑（最多 5 筆）；空＝網路不可用。
    pub paths: Vec<String>,
}

/// 背景下載執行緒：一幀都不卡 UI；失敗只回空，不覆蓋既有的 5 張。
pub fn spawn_fetcher(rx: Receiver<BingFetchCmd>, tx: Sender<BingFetchMsg>) {
    std::thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            let paths = fetch(BING_SLOTS).unwrap_or_default();
            let _ = tx.send(BingFetchMsg { epoch: cmd.epoch, paths });
        }
    });
}

/// 壁紙快取目錄：跟著三個入口各自隔離，不寫進使用者相簿。
pub fn cache_dir() -> PathBuf {
    crate::app::config_dir().join("bing_wallpapers")
}

/// 解析 HPImageArchive 回應，取 `images[].url` 補成完整網址。
pub fn parse_image_urls(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(arr) = v.get("images").and_then(|x| x.as_array()) else { return Vec::new() };
    arr.iter()
        .filter_map(|it| it.get("url").and_then(|u| u.as_str()))
        .filter(|u| !u.is_empty())
        .map(|u| {
            if u.starts_with("http://") || u.starts_with("https://") {
                u.to_string()
            } else {
                format!("{BASE}{u}")
            }
        })
        .collect()
}

/// 輕量 xorshift64：抽 5 張用，不引額外依賴。
fn next_rng(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

/// Fisher-Yates 洗牌後取前 `count` 張；同一 seed 穩定、不同 seed 換一批。
pub fn pick_random(urls: &[String], seed: u64, count: usize) -> Vec<String> {
    let mut out = urls.to_vec();
    let mut rng = if seed == 0 { 0x9E3779B97F4A7C15 } else { seed };
    for i in (1..out.len()).rev() {
        let j = (next_rng(&mut rng) % (i as u64 + 1)) as usize;
        out.swap(i, j);
    }
    out.truncate(count.min(out.len()));
    out
}

/// 本機檔名：取 Bing 的 id，只留安全字元；同名代表同一張，重開直接複用不重下。
pub fn cache_file_name(url: &str) -> String {
    let id = url.split("id=").nth(1).unwrap_or(url).split('&').next().unwrap_or("");
    let mut name = String::with_capacity(id.len() + 4);
    for c in id.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
            name.push(c);
        }
    }
    if name.is_empty() || name.len() > 96 {
        let mut h = 1469598103934665603u64;
        for b in url.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        name = format!("{:016x}", h);
    }
    if name.to_ascii_lowercase().ends_with(".jpg") { name } else { format!("{name}.jpg") }
}

fn valid_jpeg(bytes: &[u8]) -> bool {
    bytes.len() > 1024 && bytes.starts_with(&[0xFF, 0xD8])
}

/// 抓一次：API → 隨機 5 張 → 逐張下載。已存在的快取不重下；單張失敗不影響其餘。
fn fetch(count: usize) -> Option<Vec<String>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("jhenhuajing-wallpaper/3.7")
        .build()
        .ok()?;
    let resp = client.get(API).send().ok()?;
    if !resp.status().is_success() { return None; }
    let urls = parse_image_urls(&resp.text().ok()?);
    if urls.is_empty() { return None; }

    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E3779B97F4A7C15);
    let picked = pick_random(&urls, seed, count);
    let dir = cache_dir();
    if std::fs::create_dir_all(&dir).is_err() { return None; }

    let mut out = Vec::new();
    for url in picked {
        let local = dir.join(cache_file_name(&url));
        if !std::fs::metadata(&local).map(|m| m.len() > 1024).unwrap_or(false) {
            if let Ok(r) = client.get(&url).send() {
                if r.status().is_success() {
                    if let Ok(bytes) = r.bytes() {
                        if valid_jpeg(&bytes) && std::fs::write(&local, &bytes).is_ok() {
                            out.push(local.to_string_lossy().to_string());
                            continue;
                        }
                    }
                }
            }
            // 本張失敗：若舊快取還在就沿用，不讓一次斷網清掉整批。
            if std::fs::metadata(&local).map(|m| m.len() > 1024).unwrap_or(false) {
                out.push(local.to_string_lossy().to_string());
            }
            continue;
        }
        out.push(local.to_string_lossy().to_string());
    }
    if out.is_empty() { None } else { Some(out) }
}

/// 檢查本機是否還有上一批 5 張（離線啟動時直接沿用，不阻塞）。
pub fn cached_slots() -> Vec<String> {
    let dir = cache_dir();
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd.flatten()
        .map(|e| (e.path(), e.metadata().ok().and_then(|m| m.modified().ok())))
        .filter(|(_, t)| t.is_some())
        .filter(|(p, _)| std::fs::metadata(p).map(|m| m.len() > 1024).unwrap_or(false))
        .map(|(p, t)| (t.unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<String> = files.into_iter()
        .take(BING_SLOTS)
        .map(|(_, p)| p.to_string_lossy().to_string())
        .collect();
    // 最近的下載排前面；輪播第一張每天都不一樣。
    out.reverse();
    out
}

/// 只保留存在的槽位（資料夾被清掉時不讓壁紙指向死路徑）。
pub fn existing_only(paths: &[String]) -> Vec<String> {
    paths.iter()
        .filter(|p| Path::new(p).exists())
        .take(BING_SLOTS)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bing_parse_urls() {
        let js = r#"{"images":[{"url":"/th?id=OHR.A_1920x1080.jpg&rf=x"},{"url":"https://x/b.jpg"}]}"#;
        assert_eq!(parse_image_urls(js), vec![
            "https://www.bing.com/th?id=OHR.A_1920x1080.jpg&rf=x".to_string(),
            "https://x/b.jpg".to_string(),
        ]);
        assert!(parse_image_urls("not json").is_empty());
        assert!(parse_image_urls(r#"{"other":[]}"#).is_empty());
    }

    #[test]
    fn bing_pick_five_unique() {
        let urls: Vec<String> = (0..16).map(|i| format!("u{i}")).collect();
        let a = pick_random(&urls, 12, BING_SLOTS);
        let b = pick_random(&urls, 12, BING_SLOTS);
        assert_eq!(a, b);
        assert_eq!(a.len(), 5);
        let mut s = a.iter().collect::<std::collections::HashSet<_>>();
        assert_eq!(s.len(), 5);
        let c = pick_random(&urls, 99, BING_SLOTS);
        assert_ne!(a, c);
        s.clear();
        assert!(c.iter().all(|u| urls.contains(u)));
    }

    #[test]
    fn bing_cache_name() {
        let n = cache_file_name("https://www.bing.com/th?id=OHR.ValettaSunrise_ZH-CN2806828520_1920x1080.jpg&rf=x");
        assert_eq!(n, "OHR.ValettaSunrise_ZH-CN2806828520_1920x1080.jpg");
        assert_eq!(cache_file_name("https://x/"), "httpsx.jpg");
    }
}
