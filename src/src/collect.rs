// 功能批 C：網圖採集器（外部進程 gallery-dl；本程式只做調度＋匯入，不自寫爬蟲）。
// 純邏輯層：位址校驗、檔名生成與淨化、尺寸／視頻判據、過濾記帳、task.json 續跑、
// gallery-dl 參數組裝、元資料解析、sha256 去重。進程執行緒與縮圖接線見 App 層。
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use crate::app::{home_dir, Col, ColItem, FileId};

/// gallery-dl 最長執行時間：超過就殺進程，避免掛起把採集任務卡住。
/// 作者定案：採集「該用戶全部」，放寬到 1 小時；只留极端超時兜底，不拿來限張數。
const GALLERY_DL_TIMEOUT: Duration = Duration::from_secs(3600);

/// 安全閘（極端兜底，正常採集碰不到）：單輪最多掃描 10 萬個候選，防 read_dir 失控。
/// 原先的 20 頁／1000 候選是「全部」檔也照卡的老限制，作者定案一併放開。
pub const SCAN_CANDIDATE_CAP: usize = 100_000;

/// 採集來源：0＝X 帳號（向後相容舊行為），1＝gallery-dl 通用網址。
pub const SOURCE_X: u8 = 0;
pub const SOURCE_ANY: u8 = 1;

/// 候選＝工具掃到的全部；保留＝真正入庫；跳過＝被尺寸／GIF／低清視頻擋掉。
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct CollectFilter {
    pub candidates: usize,
    pub kept: usize,
    pub skipped_small: usize,
    pub skipped_gif: usize,
    pub skipped_low_video: usize,
    pub pages: usize,
}

impl CollectFilter {
    pub fn skipped(&self) -> usize {
        self.skipped_small + self.skipped_gif + self.skipped_low_video
    }
}

// ── 位址校驗 ──────────────────────────────────────────────────────────────

/// 截取帳號 slug；非 `x.com`／`twitter.com` 帳號路徑（狀態頁／設定頁／空 slug）回 None。
/// host 精確比對：舊版用 `find("x.com/")` 子串，`notx.com`／`x.com.evil.com` 都能蒙混過關；
/// 且 `twitter.com/` 長 12 卻跳 13，把 slug 第一個字母吃掉（單字帳號直接判無效）。
pub fn account_slug(url: &str) -> Option<String> {
    let low = url.trim().to_ascii_lowercase();
    let rest = low
        .strip_prefix("http://")
        .or_else(|| low.strip_prefix("https://"))?;
    let authority = rest.split('/').next().unwrap_or("");
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    if !matches!(host, "x.com" | "www.x.com" | "twitter.com" | "www.twitter.com") {
        return None;
    }
    let after = &rest[authority.len()..];
    let slug = after
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
        .split('#')
        .next()
        .unwrap_or("")
        .trim();
    if slug.is_empty() {
        return None;
    }
    const RESERVED: [&str; 9] = [
        "status", "home", "settings", "i", "hashtag", "search", "explore",
        "notifications", "messages",
    ];
    if RESERVED.contains(&slug) {
        return None;
    }
    if !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    if slug.chars().count() > 15 {
        return None;
    }
    Some(slug.to_string())
}

pub fn validate_account_url(url: &str) -> bool {
    account_slug(url).is_some()
}

/// 依來源模式驗址：X 模式除了帳號，也收「回覆時間線／社群／單帖」（這些才是
/// 群組貼文與別的帖文回覆的入口）；通用模式只收 http/https 且有 host，
/// 其餘交給 gallery-dl 自己判斷（本程式不內建爬蟲）。
pub fn validate_collect_url(url: &str, source_mode: u8) -> bool {
    let u = url.trim();
    if u.is_empty() { return false; }
    if source_mode == SOURCE_X { return normalize_x_url(u).is_some(); }
    let low = u.to_ascii_lowercase();
    if !low.starts_with("http://") && !low.starts_with("https://") { return false; }
    let rest = u.split_once("://").map(|(_, r)| r).unwrap_or("");
    let host = rest.split('/').next().unwrap_or("").split('@').last().unwrap_or("");
    !host.is_empty() && !host.starts_with(':')
}

/// X 採集入口正規化：帳號、`/with_replies`（用戶在別的帖文下的回覆）、
/// `/i/communities/<id>`（單一群組）、`/<user>/communities`（已加入的群組時間線）、
/// `/status/<id>`（單帖，配合 conversations 抓整串回覆）。
/// 只認 x.com／twitter.com 精確 host，避免 `x.com.evil.test` 蒙混。
pub fn normalize_x_url(url: &str) -> Option<String> {
    let u = url.trim();
    let low = u.to_ascii_lowercase();
    let rest = low.strip_prefix("http://").or_else(|| low.strip_prefix("https://"))?;
    let authority = rest.split('/').next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
    if !matches!(host, "x.com" | "www.x.com" | "twitter.com" | "www.twitter.com") {
        return None;
    }
    let after = &u[u.find("://")? + 3 + authority.len()..];
    let path = after.trim_start_matches('/').split(['?', '#']).next().unwrap_or("")
        .trim_end_matches('/');
    let seg: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let base = "https://x.com";
    match seg.as_slice() {
        [slug] if validate_account_url(&format!("{base}/{slug}")) => Some(format!("{base}/{slug}")),
        [slug, "with_replies"] if validate_account_url(&format!("{base}/{slug}")) =>
            Some(format!("{base}/{slug}/with_replies")),
        [slug, "communities"] if validate_account_url(&format!("{base}/{slug}")) =>
            Some(format!("{base}/{slug}/communities")),
        ["i", "communities"] => Some(format!("{base}/i/communities")),
        ["i", "communities", id] if id.chars().all(|c| c.is_ascii_digit()) =>
            Some(format!("{base}/i/communities/{id}")),
        [slug, "status", id] if validate_account_url(&format!("{base}/{slug}"))
            && id.chars().all(|c| c.is_ascii_digit()) => Some(format!("{base}/{slug}/status/{id}")),
        ["i", "web", "status", id] if id.chars().all(|c| c.is_ascii_digit()) =>
            Some(format!("{base}/i/web/status/{id}")),
        _ => None,
    }
}

/// 一次採集要跑的網址：主網址 ＋（X 模式且開了「社群群組」時）已加入群組的時間線。
/// 社群本身就是主網址時不再重複補；補的這條是可選來源，失敗不拖垮整批。
pub fn collect_urls(url: &str, opts: &CollectOpts) -> Vec<String> {
    let main = normalize_x_url(url).unwrap_or_else(|| url.trim().to_string());
    let mut v = vec![main.clone()];
    if opts.source_mode == SOURCE_X && opts.include_communities
        && !main.contains("/communities") {
        v.push("https://x.com/i/communities".to_string());
    }
    v
}

// ── 檔名生成與淨化（G.5）──────────────────────────────────────────────────

const ILLEGAL: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// 單段淨化：剔非法字元／控制字元、首尾空格與點；單段 ≤60 字元。
pub fn sanitize_segment(s: &str) -> String {
    let mut out: String = s
        .chars()
        .filter(|c| !c.is_control() && !ILLEGAL.contains(c))
        .collect();
    out = out.trim_matches(|c: char| c == ' ' || c == '.').to_string();
    if out.chars().count() > 60 {
        out = out.chars().take(60).collect();
    }
    out
}

/// `{screen_name}_{user_id}_{tweet_id}_{序號}.{ext}`；序號從 1 起、不帶前導零；整名 ≤120。
pub fn build_filename(username: &str, user_id: &str, tweet_id: &str, seq: u32, ext: &str) -> String {
    let u = sanitize_segment(username);
    let uid = sanitize_segment(user_id);
    let tid = sanitize_segment(tweet_id);
    let ext = ext.trim_start_matches('.').to_lowercase();
    let base = sanitize_segment(&format!("{u}_{uid}_{tid}_{seq}"));
    let mut name = if ext.is_empty() { base } else { format!("{base}.{ext}") };
    if name.chars().count() > 120 {
        name = name.chars().take(120).collect();
    }
    name
}

fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

/// 重名追加 `-2`、`-3`；不覆蓋、不追加副本。
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = split_name(name);
    for n in 2..=999 {
        let alt = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let p = dir.join(alt);
        if !p.exists() {
            return p;
        }
    }
    candidate
}

// ── 尺寸／視頻判據 ─────────────────────────────────────────────────────────

/// 最小短邊檔：0＝512、1＝720（預設）、2＝1080、3＝不過濾。
pub fn min_side_pixels(tier: u8) -> u32 {
    match tier {
        0 => 512,
        2 => 1080,
        3 => 0,
        _ => 720,
    }
}

/// 圖片保留：短邊 ≥ 門檻，或寬×高 ≥ 1.5 MP，兩者滿足其一；min_side=0＝不過濾。
pub fn keep_image(w: u32, h: u32, min_side: u32) -> bool {
    min_side == 0 || w.min(h) >= min_side || (w as u64) * (h as u64) >= 1_500_000
}

/// 視頻保留：開啟時高度 ≥720 才留，寬度不設限（避免誤殺豎屏）。
pub fn keep_video(height: u32, keep_long: bool) -> bool {
    keep_long && height >= 720
}

/// 類型白名單：jpg/png/webp/mp4；allow_gif 時加收 gif。
pub fn ext_allowed(ext: &str, allow_gif: bool) -> bool {
    matches!(ext.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "mp4")
        || (allow_gif && ext.eq_ignore_ascii_case("gif"))
}

pub fn ext_is_gif(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("gif")
}

/// GIF magic bytes 雙判兜底（`GIF87a`／`GIF89a`）。
pub fn gif_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 6 && (&bytes[0..6] == b"GIF87a" || &bytes[0..6] == b"GIF89a")
}

/// 只讀檔頭 6 bytes 判 GIF；舊版對每個 mp4／大圖都 `fs::read` 整檔進記憶體，
/// 一支 2GB 影片也要全讀一遍，掃描階段直接爆掉。這裡只碰 6 個位元組。
pub fn gif_magic_file(p: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(p) else { return false; };
    let mut head = [0u8; 6];
    f.read_exact(&mut head).is_ok() && gif_magic(&head)
}

// ── 張數上限（按保留數計，被過濾的不計入）─────────────────────────────────

/// 0＝200、1＝500、2＝全部（None，舊值保持）、3＝1000。
pub fn limit_count(tier: u8) -> Option<usize> {
    match tier {
        0 => Some(200),
        1 => Some(500),
        3 => Some(1000),
        _ => None,
    }
}

pub fn reached_limit(kept: usize, tier: u8) -> bool {
    match limit_count(tier) {
        Some(n) => kept >= n,
        None => false,
    }
}

// ── task.json 續跑 ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CollectTask {
    /// pending／running／done／failed。
    pub state: String,
    pub url: String,
    pub kept: usize,
    pub skipped: usize,
    pub pages: usize,
}

impl Default for CollectTask {
    fn default() -> Self {
        Self { state: "pending".to_string(), url: String::new(), kept: 0, skipped: 0, pages: 0 }
    }
}

pub fn task_path(collect_dir: &Path) -> PathBuf {
    collect_dir.join("task.json")
}

pub fn archive_path(collect_dir: &Path) -> PathBuf {
    collect_dir.join("archive.sqlite3")
}

pub fn save_task(dir: &Path, task: &CollectTask) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let s = serde_json::to_string_pretty(task).map_err(std::io::Error::other)?;
    std::fs::write(task_path(dir), s)
}

pub fn load_task(dir: &Path) -> Option<CollectTask> {
    let s = std::fs::read_to_string(task_path(dir)).ok()?;
    serde_json::from_str(&s).ok()
}

// ── gallery-dl 參數組裝（寫死低風險項；單測不連網、不真跑進程）─────────────

#[derive(Clone, Debug)]
pub struct CollectOpts {
    pub source_mode: u8,
    pub keep_retweets: bool,
    pub keep_long: bool,
    pub min_side_tier: u8,
    pub limit_tier: u8,
    /// 請求間隔（秒）；0＝不限速。
    pub sleep_secs: u8,
    /// gallery-dl `--range 1-N`（按檔案序號，不是頁數）。
    /// 0＝不限（完整抓），大於 0 才加 `--range`；作者定案預設 0＝抓該用戶全部。
    pub range_pages: u16,
    pub write_meta: bool,
    pub allow_gif: bool,
    /// true＝按元資料改成 `{user}_{uid}_{post}_{seq}.{ext}`；false＝保留原名。
    pub rename_by_meta: bool,
    /// 收「用戶在別的帖文下的回覆」：X 用 `/with_replies` 時間線＋`replies=true`。
    pub include_replies: bool,
    /// 收「群組／社群」：X 追加已加入 Communities 的時間線（可選來源）。
    pub include_communities: bool,
    /// 收「單帖下面別人的回覆」：X 單帖網址用 `conversations=true` 抓整串。
    pub include_conversations: bool,
}

impl Default for CollectOpts {
    fn default() -> Self {
        Self {
            source_mode: SOURCE_X,
            keep_retweets: false,
            keep_long: true,
            min_side_tier: 1,
            limit_tier: 0,
            sleep_secs: 4,
            range_pages: 0, // 0＝不加 --range，抓完整時間線
            write_meta: true,
            allow_gif: false,
            rename_by_meta: true,
            include_replies: true,
            include_communities: true,
            include_conversations: true,
        }
    }
}

pub fn gallery_argv(exe: &str, url: &str, dir: &Path, o: &CollectOpts) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    v.push(exe.to_string());
    if o.sleep_secs > 0 {
        v.push("--sleep-request".into());
        v.push(o.sleep_secs.to_string());
    }
    // 0＝不加 --range，讓 gallery-dl 抓完整時間線；>0 才按檔案序號截斷。
    // 不再 clamp 到 20：那道寫死的上限就是「全部檔其實只下 20 個」的根因。
    if o.range_pages > 0 {
        v.push("--range".into());
        v.push(format!("1-{}", o.range_pages));
    }
    v.push("--download-archive".into());
    v.push(archive_path(dir).to_string_lossy().into_owned());
    if o.write_meta {
        v.push("--write-metadata".into());
    }
    if !o.allow_gif {
        v.push("--filter".into());
        v.push("extension != 'gif'".into());
    }
    // 原圖＋原視頻寫死，不給開關（作者定案）：
    // gallery-dl 的 config.interpolate() 先查根配置，所以 -o 的頂層鍵會覆蓋使用者自己
    // config.json 裡 extractor.twitter.* 的降畫質設定。
    //   size=orig   → pbs.twimg.com 的 ?format=jpg&name=orig，不降解析度
    //   videos=true → tweet video_info 取 bitrate 最高的 variant（原視頻）
    // 只對 X 模式生效：通用網址各站選項名不同（如 pixiv size 收 original 不是 orig），
    // 硬灌 top-level size 反而可能踩到別站，那些站維持 gallery-dl 自己的預設。
    if o.source_mode == SOURCE_X {
        v.push("-o".into());
        v.push("size=orig".into());
        v.push("-o".into());
        v.push("videos=true".into());
    }
    let yn = |on: bool| if on { "true" } else { "false" };
    let ret = yn(o.keep_retweets);
    v.push("-o".into());
    v.push(format!("retweets={ret}"));
    // gallery-dl 的選項名是 quoted（不是 quotes）；舊版寫錯等於「引用帖」一直沒被開關管到。
    v.push("-o".into());
    v.push(format!("quoted={ret}"));
    // 用戶在別的帖文下回覆帶的圖：replies 的預設就是 true，這裡明確跟著開關走。
    v.push("-o".into());
    v.push(format!("replies={}", yn(o.include_replies)));
    if o.include_replies && o.source_mode == SOURCE_X {
        // 只抓頭像/貼文時間線會漏掉回覆；with_replies 策略走「貼文＋回覆」端點。
        v.push("-o".into());
        v.push("strategy=with_replies".into());
    }
    if o.include_conversations {
        // 單帖網址抓整串對話；帳號／回覆時間線則用 expand 把每個 conversation 展開，
        // 兩條路都是為了把「別人在下面回覆帶的圖」一起收進來（同一串只展開一次）。
        v.push("-o".into());
        v.push("conversations=true".into());
        v.push("-o".into());
        v.push("expand=true".into());
    }
    v.push("-d".into());
    v.push(dir.to_string_lossy().into_owned());
    v.push(url.to_string());
    v
}

// ── 元資料解析（不依賴 gallery-dl 模板欄位名）──────────────────────────────

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct MediaMeta {
    pub username: String,
    pub user_id: String,
    pub tweet_id: String,
    pub seq: u32,
    pub ext: String,
}

fn json_str(v: &serde_json::Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(x) = v.get(*k).and_then(|x| x.as_str()) {
            return x.to_string();
        }
        if let Some(x) = v.get(*k).and_then(|x| x.as_u64()) {
            return x.to_string();
        }
    }
    String::new()
}

fn author_field<'a>(v: &'a serde_json::Value, keys: &[&str]) -> String {
    let author = v.get("author").or_else(|| v.get("user"));
    match author {
        Some(a) => json_str(a, keys),
        None => String::new(),
    }
}

/// 容錯解析元資料 JSON：username／user_id／推文 id／序號／副檔名，上游欄位改名不打散。
pub fn parse_meta(v: &serde_json::Value) -> Option<MediaMeta> {
    let mut username = json_str(v, &["username", "screen_name"]);
    if username.is_empty() {
        username = author_field(v, &["username", "screen_name"]);
    }
    let mut user_id = json_str(v, &["user_id", "author_id"]);
    if user_id.is_empty() {
        user_id = author_field(v, &["id", "user_id"]);
    }
    let tweet_id = json_str(v, &["tweet_id", "id", "post_id"]);
    let ext = json_str(v, &["extension", "ext"]);
    let seq = v.get("num").and_then(|x| x.as_u64()).unwrap_or(1) as u32;
    if username.is_empty() && user_id.is_empty() && tweet_id.is_empty() {
        return None;
    }
    Some(MediaMeta { username, user_id, tweet_id, seq: seq.max(1), ext })
}

// ── 匯入去重 ──────────────────────────────────────────────────────────────

/// 檔案 sha256（十六進位）；讀不到回 None。
pub fn sha256_file(p: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(p).ok()?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Some(hex::encode(h.finalize()))
}

/// 匯入一條到指定收藏夾：同路徑或同哈希視為重複跳過；帶 FileId 與 source_url。
/// 回傳 true＝真的新增。單條版保留給零散呼叫；批次入庫請用下面的 `import_many_into_col`。
pub fn import_into_col(col: &mut Col, path: &Path, source_url: &str, now: f64) -> bool {
    let pstr = path.to_string_lossy().into_owned();
    if col.items.iter().any(|i| i.path == pstr) {
        return false;
    }
    let hash = sha256_file(path);
    if let Some(h) = &hash {
        if col.items.iter().any(|i| sha256_file(Path::new(&i.path)).as_ref() == Some(h)) {
            return false;
        }
    }
    let id = FileId::from_path(path);
    col.items.push(ColItem {
        path: pstr,
        added: now,
        id,
        pending_since: None,
        source_url: source_url.to_string(),
        ..Default::default()
    });
    true
}

/// 批次匯入：先把收藏夾既有項的哈希算一次存集合，再逐條只算新檔的哈希。
/// 舊版逐條呼叫 `import_into_col`，每加一張就把整個收藏夾重新 sha256 一遍，
/// 1000 張導 200 張 ≈ 20 萬次大檔讀取，直接卡死 UI 執行緒。
pub fn import_many_into_col(col: &mut Col, staged: &[(PathBuf, String)], now: f64) -> usize {
    if staged.is_empty() { return 0; }
    let mut hashes = std::collections::HashSet::new();
    for i in &col.items {
        if let Some(h) = sha256_file(Path::new(&i.path)) { hashes.insert(h); }
    }
    let mut paths = std::collections::HashSet::new();
    for i in &col.items { paths.insert(i.path.clone()); }
    let mut added = 0usize;
    for (path, url) in staged {
        let pstr = path.to_string_lossy().into_owned();
        if paths.contains(&pstr) { continue; }
        let h = sha256_file(path);
        if h.as_ref().map(|x| hashes.contains(x)).unwrap_or(false) { continue; }
        if let Some(h) = h { hashes.insert(h); }
        paths.insert(pstr.clone());
        let id = FileId::from_path(path);
        col.items.push(ColItem {
            path: pstr, added: now, id,
            pending_since: None,
            source_url: url.clone(),
            ..Default::default()
        });
        added += 1;
    }
    added
}

// ── 進程調度與背景訊息 ───────────────────────────────────────────────────────

/// 背景執行緒回 UI 的訊息；UI 執行緒才碰 cfg.cols。
#[derive(Debug)]
pub enum CollectMsg {
    Progress { kept: usize, skipped: usize, pages: usize },
    Done { staged: Vec<(PathBuf, String)>, filter: CollectFilter },
    Fail(String),
    /// 找不到 gallery-dl（未設定／檔案不存在）：就地提示，不啟動、不崩。
    NotFound,
}

/// 預設落地目錄：使用者目錄下獨立資料夾，**不進 assets/**（避免被資產清單掃入）。
pub fn default_collect_dir() -> PathBuf {
    let base = home_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("jhenhuajing").join("collect")
}

/// 設定為空時回落預設目錄；否則用使用者指定路徑。
pub fn resolve_collect_dir(cfg_dir: &str) -> PathBuf {
    let t = cfg_dir.trim();
    if t.is_empty() { default_collect_dir() } else { PathBuf::from(t) }
}

/// 文件模式採集中轉目錄：與圖片模式分開，避免 archive／task 互相踩到。
pub fn resolve_doc_collect_dir(cfg_dir: &str) -> PathBuf {
    let t = cfg_dir.trim();
    if t.is_empty() { default_collect_dir().join("doc") } else { PathBuf::from(t) }
}

// ── 內附工具解析（隨包附帶；設定覆寫可蓋過）─────────────────────────────────

/// 編譯期嵌入的 Windows 獨立採集工具（內含 Python 直譯器與依賴）。
#[cfg(windows)]
const BUNDLED_GDL: &[u8] = include_bytes!("../assets/runtime/gallery-dl.exe");

/// 圖片／文件兩套採集通道可能同時首次解析；解包全程只做一次，且先寫暫存再
/// 原子替換。避免一條還在寫、另一條已拿去執行而讀到半截檔（ffmpeg 同款問題）。
#[cfg(windows)]
static BUNDLED_GDL_PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// 解析 gallery-dl 可執行檔：設定覆寫 → 解出的內附檔 → exe 同層兜底。
/// 回傳 `(路徑, 是否就緒)`；就緒＝檔案存在可啟動。
pub fn resolve_gallery_exe(cfg_override: &str) -> (String, bool) {
    let ov = cfg_override.trim();
    if !ov.is_empty() && Path::new(ov).exists() {
        return (ov.to_string(), true);
    }
    // 內附檔第一次用到時解到設定目錄 `runtime/`；長度不符代表版本更新，重解。
    #[cfg(windows)]
    {
        let target = BUNDLED_GDL_PATH.get_or_init(|| {
            let dir = crate::app::config_dir().join("runtime");
            let _ = std::fs::create_dir_all(&dir);
            let target = dir.join("gallery-dl.exe");
            let stale = !target.is_file()
                || target.metadata().map(|m| m.len() as usize != BUNDLED_GDL.len()).unwrap_or(true);
            if stale {
                let tmp = dir.join("gallery-dl.exe.tmp");
                if std::fs::write(&tmp, BUNDLED_GDL).is_ok() {
                    // Windows：目標已存在時先刪再改名，等價於原子替換。
                    if target.is_file() { let _ = std::fs::remove_file(&target); }
                    if std::fs::rename(&tmp, &target).is_err() {
                        let _ = std::fs::write(&target, BUNDLED_GDL);
                    }
                }
            }
            target
        });
        if target.is_file() {
            return (target.to_string_lossy().into_owned(), true);
        }
    }
    // 除錯／解包部署：exe 同層放一份 gallery-dl.exe 也能跑。
    if let Some(side) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("gallery-dl.exe")))
    {
        if side.exists() {
            return (side.to_string_lossy().into_owned(), true);
        }
    }
    (String::new(), false)
}

/// 找同檔名的元資料 JSON（gallery-dl `.json`／`.info.json`）。
fn find_meta(dir: &Path, media: &Path) -> Option<MediaMeta> {
    let stem = media.file_stem()?.to_string_lossy().into_owned();
    for cand in [format!("{stem}.json"), format!("{stem}.info.json")] {
        let p = dir.join(&cand);
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                if let Some(m) = parse_meta(&v) { return Some(m); }
            }
        }
    }
    None
}

/// 媒體改名時把 `.json`／`.info.json` 一起改，否則下次 `find_meta` 用新 stem 找不到，
/// 「按來源改名」等於只生效一次，並可能把同一張再改名成 `-2` 副本。
fn rename_meta_along(dir: &Path, from: &Path, to: &Path) {
    let (Some(old), Some(new)) = (from.file_stem(), to.file_stem()) else { return; };
    let (old, new) = (old.to_string_lossy().into_owned(), new.to_string_lossy().into_owned());
    if old == new { return; }
    for suffix in [".json", ".info.json"] {
        let src = dir.join(format!("{old}{suffix}"));
        let dst = dir.join(format!("{new}{suffix}"));
        if src.is_file() && !dst.exists() { let _ = std::fs::rename(&src, &dst); }
    }
}

/// 已 stage 過的檔名清單：放在中轉目錄，避免下一輪採集把上一批已改名的檔再當新檔
/// 重新 stage（archive 只擋 gallery-dl 不下載，擋不住本機掃描重複入庫）。
fn seen_path(dir: &Path) -> PathBuf { dir.join("collected_seen.json") }

fn load_seen(dir: &Path) -> std::collections::HashSet<String> {
    let Ok(s) = std::fs::read_to_string(seen_path(dir)) else { return Default::default(); };
    serde_json::from_str::<Vec<String>>(&s)
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

fn save_seen(dir: &Path, seen: &std::collections::HashSet<String>) {
    let mut v: Vec<String> = seen.iter().cloned().collect();
    v.sort();
    if let Ok(s) = serde_json::to_string_pretty(&v) {
        let tmp = dir.join("collected_seen.json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, seen_path(dir));
        }
    }
}

/// 掃描落地目錄：白名單＋GIF 雙判＋圖片短邊／面積判據，按元資料改名，回待入庫清單。
/// 視頻高度不接 ffmpeg：開啟「收」即保留（高度判據見 keep_video，元資料可得時另判）。
pub fn stage_downloads(dir: &Path, url: &str, opts: &CollectOpts) -> (Vec<(PathBuf, String)>, CollectFilter) {
    let mut f = CollectFilter::default();
    let mut staged: Vec<(PathBuf, String)> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return (staged, f) };
    // 上一輪已入庫的檔不再 stage；用磁碟上存在的檔名為準，改名後的新名也記進去。
    let mut seen = load_seen(dir);
    for e in entries.flatten() {
        if f.candidates >= SCAN_CANDIDATE_CAP { break; }
        let p = e.path();
        if !p.is_file() { continue; }
        let fname = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if fname.is_empty() || seen.contains(&fname) { continue; }
        let ext = p.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let is_gif = ext_is_gif(&ext) || gif_magic_file(&p);
        if is_gif && !opts.allow_gif { f.skipped_gif += 1; f.candidates += 1; continue; }
        if !ext_allowed(&ext, opts.allow_gif) { continue; } // json／sqlite3 等非媒體不計入候選
        f.candidates += 1;
        let is_video = ext == "mp4";
        if is_video {
            if !opts.keep_long { f.skipped_low_video += 1; continue; }
        } else if !is_gif {
            let dim = image::open(&p).map(|d| (d.width(), d.height())).ok();
            let min_side = min_side_pixels(opts.min_side_tier);
            let ok = match dim { Some((w, h)) => keep_image(w, h, min_side), None => true };
            if !ok { f.skipped_small += 1; continue; }
        }
        let name = if opts.rename_by_meta {
            match find_meta(dir, &p) {
                Some(m) => build_filename(&m.username, &m.user_id, &m.tweet_id, m.seq, &ext),
                None => p.file_name().map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| format!("media_{}.{}", f.kept + 1, ext)),
            }
        } else {
            p.file_name().map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| format!("media_{}.{}", f.kept + 1, ext))
        };
        let dest = unique_path(dir, &name);
        if dest != p {
            let _ = std::fs::rename(&p, &dest);
            rename_meta_along(dir, &p, &dest);
        }
        // 原名與新名都記，下輪不管看到哪個都不會再 stage 一次。
        seen.insert(fname);
        if let Some(n) = dest.file_name().map(|s| s.to_string_lossy().into_owned()) { seen.insert(n); }
        staged.push((dest, url.to_string()));
        f.kept += 1;
        if reached_limit(f.kept, opts.limit_tier) { break; }
    }
    save_seen(dir, &seen);
    f.pages = f.candidates; // 頁數記帳＝實際候選數，不再卡 20
    (staged, f)
}

/// 統計中轉目錄已落盤的媒體檔數，給背景進度回報用；只數白名單副檔名，不解码、不搬檔。
fn count_landed_media(dir: &Path, opts: &CollectOpts) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0; };
    let mut n = 0usize;
    for e in rd.flatten() {
        if !e.path().is_file() { continue; }
        let ext = e.path().extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext_allowed(&ext, opts.allow_gif) { n += 1; }
    }
    n
}

/// 啟動 gallery-dl 外部進程；回傳待入庫清單。exe 不存在回 Err("notfound")；429 回 Err("429")。
/// `on_progress(新增落盤數, 0, 0)` 在等待期間定期回報，讓 UI 進度條動起來。
pub fn run_collect(
    exe: &str, url: &str, dir: &Path, opts: &CollectOpts,
    on_progress: &dyn Fn(usize, usize, usize),
) -> Result<(Vec<(PathBuf, String)>, CollectFilter), String> {
    if exe.trim().is_empty() || !Path::new(exe).exists() { return Err("notfound".into()); }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let argv = gallery_argv(exe, url, dir, opts);
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // 關鍵：stdout/stderr 必須邊跑邊排空。gallery-dl progress 行很容易塞滿
    // pipe buffer；舊版只 try_wait 不讀，子進程會卡在寫 pipe，等到 10 分鐘逾時才被殺。
    let mut stderr_handle = child.stderr.take().map(|mut s| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = s.read_to_end(&mut v);
            v
        })
    });
    let mut stdout_handle = child.stdout.take().map(|mut s| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = s.read_to_end(&mut v);
            v
        })
    });
    let started = Instant::now();
    let baseline = count_landed_media(dir, opts);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if started.elapsed() > GALLERY_DL_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = stderr_handle.take() { let _ = h.join(); }
                    if let Some(h) = stdout_handle.take() { let _ = h.join(); }
                    return Err("gallery-dl 逾時（1 小時）已中止".into());
                }
                // 已落盤檔數即真實進度；gallery-dl 一邊跑一邊寫檔，UI 不再假進度條。
                let landed = count_landed_media(dir, opts).saturating_sub(baseline);
                on_progress(landed, 0, 0);
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stderr_handle.take() { let _ = h.join(); }
                if let Some(h) = stdout_handle.take() { let _ = h.join(); }
                return Err(e.to_string());
            }
        }
    };
    // 子進程已退出，pipe 自然 EOF；join 一定會收斂，不會再卡住。
    let stderr_bytes = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let _stdout_bytes = stdout_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr = String::from_utf8_lossy(&stderr_bytes).to_string();
    if !status.success() {
        if stderr.contains("429") { return Err("429".into()); }
        return Err(format!("gallery-dl 結束異常：{}", status));
    }
    Ok(stage_downloads(dir, url, opts))
}

/// 多來源採集：第一條是主來源，失敗就整體失敗；後面是「群組時間線」這種可選來源，
/// 沒登入／該來源挂掉就跳過，不把已經抓到的主來源一起報失敗。
/// 進度按已完成的來源累加，UI 不會因為換來源而倒退。
pub fn run_collect_multi(
    exe: &str, urls: &[String], dir: &Path, opts: &CollectOpts,
    on_progress: &dyn Fn(usize, usize, usize),
) -> Result<(Vec<(PathBuf, String)>, CollectFilter), String> {
    if urls.is_empty() { return Err("沒有採集網址".into()); }
    let mut staged_all: Vec<(PathBuf, String)> = Vec::new();
    let mut sum = CollectFilter::default();
    for (i, u) in urls.iter().enumerate() {
        match run_collect(exe, u, dir, opts, &|k, s, p| {
            on_progress(sum.kept + k, sum.skipped() + s, sum.pages + p);
        }) {
            Ok((mut staged, f)) => {
                staged_all.append(&mut staged);
                sum.candidates += f.candidates;
                sum.kept += f.kept;
                sum.skipped_small += f.skipped_small;
                sum.skipped_gif += f.skipped_gif;
                sum.skipped_low_video += f.skipped_low_video;
                sum.pages += f.pages;
            }
            Err(e) if i == 0 => return Err(e),
            Err(_) => { /* 可選來源失敗：主來源照常入庫 */ }
        }
    }
    Ok((staged_all, sum))
}

#[cfg(test)]
mod collect_tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        p.push(format!("jhj-collect-{}-{}-{}", tag, std::process::id(), nanos));
        let _ = std::fs::create_dir_all(&p);
        p
    }

    #[test]
    fn build_filename_format_no_leading_zero() {
        let n = build_filename("snowfall", "88412", "1812345678901234567", 2, "jpg");
        assert_eq!(n, "snowfall_88412_1812345678901234567_2.jpg");
        let n1 = build_filename("a", "1", "2", 1, "MP4");
        assert_eq!(n1, "a_1_2_1.mp4");
    }

    #[test]
    fn sanitize_strips_illegal_and_trims() {
        let s = sanitize_segment("  a/b\\c:d*e?f\"g<h>i|j.  ");
        assert_eq!(s, "abcdefghij");
        let long: String = "x".repeat(80);
        assert_eq!(sanitize_segment(&long).chars().count(), 60);
    }

    #[test]
    fn unique_path_appends_counter() {
        let dir = tmpdir("uniq");
        std::fs::write(dir.join("a_1_2_1.jpg"), b"x").unwrap();
        std::fs::write(dir.join("a_1_2_1-2.jpg"), b"x").unwrap();
        let p = unique_path(&dir, "a_1_2_1.jpg");
        assert_eq!(p.file_name().unwrap(), "a_1_2_1-3.jpg");
    }

    #[test]
    fn account_url_validation() {
        assert!(validate_account_url("https://x.com/snowfall_88412"));
        assert!(validate_account_url("http://twitter.com/abc_1"));
        assert!(!validate_account_url("https://x.com/status/1812345678901234567"));
        assert!(!validate_account_url("https://x.com/home"));
        assert!(!validate_account_url("https://example.com/foo"));
        assert!(!validate_account_url(""));
        // 假域名不再矇混：host 必須精確等於 x.com / twitter.com（可帶 www.）。
        assert!(!validate_account_url("https://notx.com/someone"));
        assert!(!validate_account_url("https://x.com.evil.test/someone"));
        assert!(!validate_account_url("https://twitter.com.evil.test/someone"));
        assert!(validate_account_url("https://www.x.com/someone"));
        // twitter.com/ 偏移量修正：單字帳號不再被吃掉第一個字母。
        assert_eq!(account_slug("https://twitter.com/a").as_deref(), Some("a"));
        assert_eq!(account_slug("https://x.com/snowfall_88412").as_deref(), Some("snowfall_88412"));
        assert_eq!(account_slug("https://twitter.com/abc_1?x=1").as_deref(), Some("abc_1"));
    }

    #[test]
    fn generic_url_validation() {
        assert!(validate_collect_url("https://www.pixiv.net/en/users/123", SOURCE_ANY));
        assert!(validate_collect_url("http://localhost:8080/a", SOURCE_ANY));
        assert!(!validate_collect_url("ftp://example.com/a", SOURCE_ANY));
        assert!(!validate_collect_url("https://", SOURCE_ANY));
        assert!(!validate_collect_url("https://www.pixiv.net/en/users/123", SOURCE_X));
    }

    #[test]
    fn image_and_video_criteria() {
        // 短邊不足但面積達 1.5 MP → 保留（兜底）
        assert!(keep_image(3000, 500, 720));
        // 短邊不足且面積不足 → 跳過
        assert!(!keep_image(600, 400, 720));
        // 短邊達標 → 保留
        assert!(keep_image(1080, 1080, 720));
        // 0＝不過濾
        assert!(keep_image(100, 100, 0));
        // 視頻：開啟且高度 ≥720 留；不開或低清跳過
        assert!(keep_video(1080, true));
        assert!(!keep_video(852, false));
        assert!(!keep_video(360, true));
    }

    #[test]
    fn limit_counts_by_kept_not_filtered() {
        assert!(!reached_limit(199, 0));
        assert!(reached_limit(200, 0));
        assert!(reached_limit(500, 1));
        assert!(!reached_limit(9999, 2));
        assert!(reached_limit(1000, 3));
    }

    #[test]
    fn task_json_roundtrip() {
        let dir = tmpdir("task");
        let t = CollectTask { state: "running".into(), url: "https://x.com/abc".into(), kept: 12, skipped: 3, pages: 4 };
        save_task(&dir, &t).unwrap();
        assert_eq!(load_task(&dir), Some(t));
    }

    #[test]
    fn resolver_ready_path_must_exist() {
        // 內附 gallery-dl 會在第一次解析時解到設定目錄，所以不能假設「沒工具＝false」；
        //  invariant 是：ready 為真時回傳的路徑必須真的存在，否則一律空字串＋false。
        let (p, ready) = resolve_gallery_exe("");
        assert_eq!(ready, !p.is_empty());
        if ready { assert!(Path::new(&p).exists(), "解析器回報的路徑必須存在"); }
    }

    #[test]
    fn gif_extension_and_magic() {
        assert!(ext_is_gif("GIF"));
        assert!(gif_magic(b"GIF89a......."));
        assert!(!gif_magic(b"\xff\xd8\xff\xe0...."));
        assert!(ext_allowed("png", false));
        assert!(!ext_allowed("gif", false));
        assert!(ext_allowed("gif", true));
    }

    #[test]
    fn import_many_dedups_by_path_and_hash() {
        let dir = tmpdir("batch");
        let a = dir.join("a.jpg");
        let b = dir.join("b.jpg");
        std::fs::write(&a, b"same-bytes").unwrap();
        std::fs::write(&b, b"same-bytes").unwrap();
        // Col 無 Default derive，走 serde 預設值造空夾（全部欄位都有 #[serde(default)]）。
        let mut col: crate::app::Col = serde_json::from_str("{}").unwrap();
        let batch = vec![
            (a.clone(), "u".into()),
            (b.clone(), "u".into()),               // 同 hash → 跳過
            (a.clone(), "u".into()),               // 同路徑 → 跳過
        ];
        let n = import_many_into_col(&mut col, &batch, 1.0);
        assert_eq!(n, 1);
        assert_eq!(col.items.len(), 1);
        assert_eq!(col.items[0].source_url, "u");
        // 第二批再來一次不重複
        assert_eq!(import_many_into_col(&mut col, &batch, 2.0), 0);
        assert_eq!(col.items.len(), 1);
    }

    #[test]
    fn seen_list_blocks_restage() {
        let dir = tmpdir("seen");
        let p = dir.join("x.jpg");
        // 用 1x1 png 內容但給 jpg 名：stage 只認副檔名白名單＋magic，不解碼大小判據
        // 需給足夠大以防被 min_side 擋；這裡直接不過濾。
        std::fs::write(&p, b"not-a-real-image").unwrap();
        let o = CollectOpts { min_side_tier: 3, rename_by_meta: false, ..Default::default() };
        let (first, f1) = stage_downloads(&dir, "u", &o);
        assert_eq!(first.len(), 1);
        assert_eq!(f1.kept, 1);
        // 第二輪同一目錄：seen 清單擋掉，不再 stage
        let (second, f2) = stage_downloads(&dir, "u", &o);
        assert!(second.is_empty());
        assert_eq!(f2.kept, 0);
    }

    #[test]
    fn rename_meta_along_keeps_metadata() {
        let dir = tmpdir("meta");
        let old = dir.join("old.jpg");
        let new = dir.join("new.jpg");
        let meta = dir.join("old.json");
        std::fs::write(&old, b"x").unwrap();
        std::fs::write(&meta, b"{}").unwrap();
        // 媒體本體由 stage_downloads 改名；這裡只驗 meta 跟著走。
        std::fs::rename(&old, &new).unwrap();
        rename_meta_along(&dir, &old, &new);
        assert!(new.exists());
        assert!(dir.join("new.json").exists());
        assert!(!meta.exists());
    }

    #[test]
    fn x_urls_cover_groups_replies_and_conversation() {
        // 群組（社群）時間線、單一群組、用戶回覆時間線、單帖對話都要能通過 X 模式驗址。
        assert_eq!(normalize_x_url("https://x.com/i/communities").as_deref(),
            Some("https://x.com/i/communities"));
        assert_eq!(normalize_x_url("https://x.com/i/communities/12345").as_deref(),
            Some("https://x.com/i/communities/12345"));
        assert_eq!(normalize_x_url("https://twitter.com/snow/with_replies").as_deref(),
            Some("https://x.com/snow/with_replies"));
        assert_eq!(normalize_x_url("https://x.com/snow/status/1812345678901234567").as_deref(),
            Some("https://x.com/snow/status/1812345678901234567"));
        assert!(validate_collect_url("https://x.com/i/communities/12345", SOURCE_X));
        assert!(!validate_collect_url("https://x.com.evil.test/i/communities/12345", SOURCE_X));
        assert!(!validate_collect_url("https://x.com/status/12345", SOURCE_X));

        let o = CollectOpts::default();
        let urls = collect_urls("https://x.com/snow", &o);
        assert_eq!(urls, vec!["https://x.com/snow", "https://x.com/i/communities"]);
        // 主網址本身就是群組時不重複補社群時間線。
        let urls = collect_urls("https://x.com/i/communities/12345", &o);
        assert_eq!(urls, vec!["https://x.com/i/communities/12345"]);
        // 關掉群組開關就只跑主來源。
        let o2 = CollectOpts { include_communities: false, ..Default::default() };
        assert_eq!(collect_urls("https://x.com/snow", &o2), vec!["https://x.com/snow"]);
    }

    #[test]
    fn gallery_argv_covers_replies_groups_and_conversations() {
        let o = CollectOpts { source_mode: SOURCE_X, ..Default::default() };
        let v = gallery_argv("gallery-dl", "https://x.com/snow", Path::new("d"), &o);
        assert!(v.iter().any(|x| x == "replies=true"));
        assert!(v.iter().any(|x| x == "strategy=with_replies"));
        assert!(v.iter().any(|x| x == "conversations=true"));
        assert!(v.iter().any(|x| x == "expand=true"));
        assert!(v.iter().any(|x| x == "quoted=false"), "引用帖開關要用 gallery-dl 認得的名字");
        assert!(!v.iter().any(|x| x == "quotes=false"));

        let o2 = CollectOpts {
            include_replies: false, include_conversations: false,
            keep_retweets: true, ..Default::default()
        };
        let v2 = gallery_argv("gallery-dl", "https://x.com/snow", Path::new("d"), &o2);
        assert!(v2.iter().any(|x| x == "replies=false"));
        assert!(v2.iter().any(|x| x == "quoted=true"));
        assert!(!v2.iter().any(|x| x == "strategy=with_replies"));
        assert!(!v2.iter().any(|x| x == "conversations=true"));
        assert!(!v2.iter().any(|x| x == "expand=true"));
    }

    #[test]
    fn gallery_argv_forces_original_media_on_x_only() {
        // X 模式：原圖 original＋原視頻最高碼率寫死，不受使用者 config 降畫質影響。
        let x = CollectOpts { source_mode: SOURCE_X, ..Default::default() };
        let v = gallery_argv("gallery-dl", "https://x.com/snow", Path::new("d"), &x);
        assert!(v.iter().any(|x| x == "size=orig"), "X 必須強制原圖");
        assert!(v.iter().any(|x| x == "videos=true"), "X 必須強制原視頻（最高碼率）");
        // gallery-dl 的 extractor size/videos 是頂層鍵就能覆蓋：確認用的是 -o 頂層形式。
        let pos = v.iter().position(|x| x == "size=orig").unwrap();
        assert_eq!(v[pos - 1], "-o");

        // 通用網址：各站選項名不同，不灌 size/videos，避免踩到別站的 extractor。
        let any = CollectOpts { source_mode: SOURCE_ANY, ..Default::default() };
        let v2 = gallery_argv("gallery-dl", "https://example.com/a", Path::new("d"), &any);
        assert!(!v2.iter().any(|x| x == "size=orig"));
        assert!(!v2.iter().any(|x| x == "videos=true"));
    }

    #[test]
    fn gallery_argv_default_fetches_whole_timeline() {
        // 作者定案：預設抓該用戶全部——range_pages=0 時不帶 --range，
        // 不能像舊版那樣 clamp 到 1-20（那是「全部只下 20 個」的根因）。
        let o = CollectOpts::default();
        assert_eq!(o.range_pages, 0);
        let v = gallery_argv("gallery-dl", "https://x.com/snow", Path::new("d"), &o);
        assert!(!v.iter().any(|x| x == "--range"), "全部檔不得有 --range");
        // 顯式給了範圍才加，且不 clamp 到 20。
        let o2 = CollectOpts { range_pages: 50, ..Default::default() };
        let v2 = gallery_argv("gallery-dl", "https://x.com/snow", Path::new("d"), &o2);
        assert!(v2.iter().any(|x| x == "1-50"), "顯式範圍不被 20 截斷");
    }

    #[test]
    fn gallery_argv_honors_options() {
        let o = CollectOpts {
            source_mode: SOURCE_ANY,
            sleep_secs: 0,
            range_pages: 3,
            write_meta: false,
            allow_gif: true,
            rename_by_meta: false,
            ..Default::default()
        };
        let v = gallery_argv("gallery-dl", "https://example.com/a", Path::new("d"), &o);
        assert!(!v.iter().any(|x| x == "--sleep-request"));
        assert!(v.iter().any(|x| x == "1-3"));
        assert!(!v.iter().any(|x| x == "--write-metadata"));
        assert!(!v.iter().any(|x| x == "--filter"));
    }
}
