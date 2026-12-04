//! 簡→繁轉換（OpenCC 詞表內嵌，純 Rust，不依賴 C++ 或外部字典檔）。
//!
//! 詞表來源：OpenCC 專案的 STPhrases.txt（簡→繁詞組，49309 條）與
//! STCharacters.txt（簡→繁單字，4029 條），以 include_str! 編進執行檔，
//! 因此交付的單一 exe 不需要任何外部檔案。
//!
//! 轉換採「最長片語優先」：先試 12 字詞組，逐字縮短，命中即以詞組輸出，
//! 否則退回單字表；單字表取第一個候選（OpenCC 的常用首選）。

use std::collections::HashMap;
use std::sync::OnceLock;

static ST_PHRASES: &str = include_str!("../assets/opencc/STPhrases.txt");
static ST_CHARS: &str = include_str!("../assets/opencc/STCharacters.txt");

struct Tables {
    phrases: HashMap<&'static str, &'static str>,
    chars: HashMap<char, char>,
    max_phrase_chars: usize,
}

fn parse_table(text: &'static str) -> (HashMap<&'static str, &'static str>, usize) {
    let mut map = HashMap::with_capacity(50_000);
    let mut max_len = 1usize;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        // 格式：key<TAB 或空白>value1 value2 ...
        let mut it = line.split('\t');
        let key = it.next().unwrap_or("").trim();
        let rest = it.next().unwrap_or("");
        let mut vals = rest.split_whitespace();
        // 少數行可能只用空白分隔 key/value
        let (key, val) = if vals.clone().count() == 0 {
            let mut sp = line.split_whitespace();
            match (sp.next(), sp.next()) {
                (Some(k), Some(v)) => (k, v),
                _ => continue,
            }
        } else {
            let v = match vals.next() {
                Some(v) => v,
                None => continue,
            };
            (key, v)
        };
        if key.is_empty() || val.is_empty() {
            continue;
        }
        if key.chars().count() > max_len {
            max_len = key.chars().count();
        }
        map.entry(key).or_insert(val);
    }
    (map, max_len)
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let (phrases, max_phrase_chars) = parse_table(ST_PHRASES);
        let (charmap, _) = parse_table(ST_CHARS);
        let mut chars = HashMap::with_capacity(charmap.len());
        for (k, v) in charmap {
            if let Some(c) = k.chars().next() {
                if let Some(t) = v.chars().next() {
                    chars.insert(c, t);
                }
            }
        }
        Tables { phrases, chars, max_phrase_chars }
    })
}

/// 簡體轉繁體（OpenCC 標準繁體，不做台灣/香港地區變體替換）。
///
/// 2026-12-02 定案：字形替換擁有最高權限，最後才套。
/// 這裡先把 OpenCC 跑完（詞彙寫法如「軟體」由 OpenCC 詞表決定），再把使用者在
/// 「設定 → 介面 → 字形替換表」選好的字形蓋上去；**後者只換單字字形，不換詞彙**，
/// 因此能改掉 OpenCC 的預設字形，但不會把一個詞改成另一個詞。
/// Display／存檔／舊檔遷移三層都走這個函式，口徑一致。
pub fn to_traditional(input: &str) -> String {
    if input.is_ascii() {
        return input.to_string();
    }
    let t = tables();
    // 字元邊界（byte offset），供 &str 切片查詞組，避免逐次配置字串。
    let mut bounds: Vec<usize> = input.char_indices().map(|(i, _)| i).collect();
    bounds.push(input.len());
    let n = bounds.len() - 1;
    let mut out = String::with_capacity(input.len() + 8);
    let mut i = 0usize;
    while i < n {
        let start = bounds[i];
        let maxk = t.max_phrase_chars.min(n - i);
        let mut hit: Option<&'static str> = None;
        let mut k = maxk;
        while k >= 2 {
            let end = bounds[i + k];
            if let Some(v) = t.phrases.get(&input[start..end]) {
                hit = Some(v);
                break;
            }
            k -= 1;
        }
        if let Some(v) = hit {
            out.push_str(v);
            i += k;
            continue;
        }
        let ch = input[start..bounds[i + 1]].chars().next().unwrap_or('\0');
        match t.chars.get(&ch) {
            Some(&c) => out.push(c),
            None => out.push(ch),
        }
        i += 1;
    }
    // 最高優先層：OpenCC 的結果還要再被使用者的字形表蓋一次。
    crate::glyphsub::apply(&out)
}


/// 標籤正規化：去頭尾空白、壓縮連續空白、簡轉繁。
/// 這是標籤唯一的入庫口徑——不論來自外部檔案、使用者輸入或別名展開，
/// 都先過這一關，簡繁並存的同一標籤才會歸一成繁體那一筆。
pub fn normalize_tag(tag: &str) -> String {
    let cleaned = tag.split_whitespace().collect::<Vec<_>>().join(" ");
    to_traditional(&cleaned)
}

/// 整批標籤正規化並去重（保留首次出現順序）。
pub fn normalize_tags<I: IntoIterator<Item = String>>(tags: I) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for t in tags {
        let n = normalize_tag(&t);
        if n.is_empty() {
            continue;
        }
        if seen.insert(n.clone()) {
            out.push(n);
        }
    }
    out
}

#[cfg(test)]
pub fn has_simplified(input: &str) -> bool {
    if input.is_ascii() {
        return false;
    }
    to_traditional(input) != input
}

/// ── 已存資料強制繁體遷移（2026-12-02 定案）─────────────────────────
/// 使用者決定：本軟體所有功能強制繁體、不提供簡繁開關，連已存資料一併轉繁體。
///
/// 安全邊界（改錯會讓軟體找不到檔案／認不出枚舉，故用白名單而非全量轉）：
/// - 只轉「使用者命名的文字」欄位：name / tags / keywords / author / copyright /
///   title / label / group（純視覺分組名）/ aliases 的 value 等。
/// - 一律跳過路徑與識別鍵欄位：path / *_path / roots / history / *_roots /
///   cover_path / gallery_dl_path / typeswap_path / id / key /
///   cmd / exe / url / theme / view / ribbon 等枚舉與内部鍵。
///
/// 採白名單「欄位名」比對：在 serde_json::Value 樹上遞迴，命中白名單欄位且其
/// 值為字串（或字串陣列）才轉。HashSet/HashMap 的 key 可能被序列化成任意欄位，
/// 但我們只動 value、從不改寫 key，也不重排，故不會破壞索引關係。
/// 回傳是否有欄位實際被改動，供呼叫端決定是否寫回。

/// 需要轉繁體的欄位名（使用者可見、可命名的文字）。
const TEXT_KEYS: &[&str] = &[
    "name",
    "tags",
    "keywords",
    "author",
    "copyright",
    "title",
    "label",
    "group",       // Col.group 純視覺分組名（最多 6 組），非枚舉
    "alias",       // 別名 value
    "aliases",     // HashMap 的 value 也是別名文字
    "custom_tabs", // 使用者自訂的分頁名（純文字，不含路徑）
    "doc_main_tabs",
    "home_boxes",
    "home_box_collapsed",
    "caption",
    "note",
    "comment",
    "desc",
    "description",
];

/// 永不轉換的欄位名：路徑／識別鍵／枚舉／開關。即使與白名單同名也強制跳過。
/// （目前白名單與黑名單無交集；保留黑名單是為了日後新增白名單時擋錯。）
const SKIP_KEYS: &[&str] = &[
    "path",
    "roots",
    "history",
    "cover_path",
    "gallery_dl_path",
    "typeswap_path",
    "lut_roots",
    "id",
    "key",
    "cmd",
    "exe",
    "url",
    "theme",
    "view",
    "ribbon",
    "tag_path_contains",
];

fn is_text_key(k: &str) -> bool {
    if SKIP_KEYS.contains(&k) {
        return false;
    }
    TEXT_KEYS.contains(&k)
}

/// 遞迴把 Value 樹裡白名單欄位的字串轉成繁體。回傳是否改动过任何字串。
fn traditionalize_value(v: &mut serde_json::Value) -> bool {
    use serde_json::Value;
    match v {
        Value::Object(map) => {
            let mut changed = false;
            for (k, child) in map.iter_mut() {
                if is_text_key(k) {
                    match child {
                        Value::String(s) => {
                            let t = to_traditional(s);
                            if t != *s { *s = t; changed = true; }
                        }
                        Value::Array(arr) => {
                            for e in arr.iter_mut() {
                                if let Value::String(s) = e {
                                    let t = to_traditional(s);
                                    if t != *s { *s = t; changed = true; }
                                }
                            }
                        }
                        _ => {
                            // 巢狀物件（如 aliases 的 value 是字串、已於上面處理）；
                            // 其餘物件仍要往下遞迴，但不因欄位名轉它的 key。
                            if traditionalize_value(child) { changed = true; }
                        }
                    }
                } else if traditionalize_value(child) {
                    changed = true;
                }
            }
            changed
        }
        Value::Array(arr) => {
            let mut changed = false;
            for e in arr.iter_mut() {
                if traditionalize_value(e) { changed = true; }
            }
            changed
        }
        _ => false,
    }
}

/// 把一份 config JSON 字串的「使用者文字欄位」轉成繁體，回傳 (新字串, 是否改动)。
/// 解析失敗時原樣回傳、不改动，讓上層照常走原有錯誤處理。
pub fn traditionalize_config_json(raw: &str) -> (String, bool) {
    let mut v: serde_json::Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return (raw.to_string(), false),
    };
    let changed = traditionalize_value(&mut v);
    if !changed {
        return (raw.to_string(), false);
    }
    match serde_json::to_string_pretty(&v) {
        Ok(s) => (s, true),
        Err(_) => (raw.to_string(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chars_and_phrases() {
        assert_eq!(to_traditional("简体字"), "簡體字");
        assert_eq!(to_traditional("计算机"), "計算機");
        // OpenCC 的 s2t 是標準繁體（軟件）；走 s2tw 詞表才會是「軟體」。
        assert_eq!(to_traditional("软件"), "軟件");
        assert_eq!(to_traditional("网络"), "網絡");
        assert_eq!(to_traditional("台湾"), "臺灣");
        // 已繁體者不應被改動
        assert_eq!(to_traditional("繁體中文"), "繁體中文");
        assert_eq!(to_traditional("IMG_202506_01.jpg"), "IMG_202506_01.jpg");
    }

    #[test]
    fn glyph_override_beats_opencc_default() {
        // 只換單字字形：OpenCC 不改「霸」，用字形表換成異體「覇」，證明最後套用生效。
        // 詞彙寫法（如「軟體」）仍由 OpenCC 詞表決定，字形表不介入。
        crate::glyphsub::set_pairs(vec![("霸".into(), "覇".into())]);
        assert_eq!(to_traditional("霸"), "覇");
        crate::glyphsub::set_pairs(Vec::new());
    }

    #[test]
    fn hierarchical_path() {
        assert_eq!(normalize_tag("旅行|日本|京都"), "旅行|日本|京都");
        assert_eq!(normalize_tag("旅游|东京"), "旅遊|東京");
    }

    #[test]
    fn merges_simplified_into_traditional() {
        let merged = normalize_tags(vec![
            "摄影".to_string(),
            "攝影".to_string(),
            "  风景 ".to_string(),
        ]);
        assert_eq!(merged, vec!["攝影".to_string(), "風景".to_string()]);
    }

    #[test]
    fn filename_detection() {
        assert!(has_simplified("旅游照片.jpg"));
        assert!(has_simplified("IMG_2025_春节.jpg"));
        assert!(!has_simplified("假期照片.jpg"));
        assert!(!has_simplified("IMG_0001.jpg"));
    }

    #[test]
    fn config_migration_converts_text_fields_only() {
        let raw = r#"{
            "name": "我的收藏",
            "path": "C:/用户/文件夹",
            "tags": ["风景", "旅游"],
            "roots": ["C:/图片库"],
            "author": "张三",
            "theme": "dark",
            "cover_path": "C:/封面图.jpg",
            "doc_groups": [
                {"name": "常用书签", "items": [{"name": "简体文件夹", "path": "D:/简体文件夹"}]}
            ]
        }"#;
        let (out, changed) = traditionalize_config_json(raw);
        assert!(changed, "应检测到改动");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["name"], "我的收藏"); // 已繁体不变
        assert_eq!(v["path"], "C:/用户/文件夹"); // 路径不动（含简体「用户」也不转）
        assert_eq!(v["tags"][0], "風景");
        assert_eq!(v["tags"][1], "旅遊");
        assert_eq!(v["roots"][0], "C:/图片库"); // 路径不动
        assert_eq!(v["author"], "張三");
        assert_eq!(v["theme"], "dark"); // 枚举键不动
        assert_eq!(v["cover_path"], "C:/封面图.jpg"); // 路径不动
        assert_eq!(v["doc_groups"][0]["name"], "常用書籤");
        assert_eq!(v["doc_groups"][0]["items"][0]["name"], "簡體文件夾");
        assert_eq!(v["doc_groups"][0]["items"][0]["path"], "D:/简体文件夹"); // 路径不动
    }

    #[test]
    fn config_migration_is_idempotent() {
        let raw = r#"{"name":"简体收藏","tags":["风景"]}"#;
        let (once, c1) = traditionalize_config_json(raw);
        assert!(c1);
        let (twice, c2) = traditionalize_config_json(&once);
        assert!(!c2, "第二次不应再改动");
        assert_eq!(once, twice);
    }

    #[test]
    fn config_migration_bad_json_untouched() {
        let raw = "{ broken json";
        let (out, changed) = traditionalize_config_json(raw);
        assert!(!changed);
        assert_eq!(out, raw);
    }
}
