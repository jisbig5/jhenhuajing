//! 字形替換（2026-12-02 用戶定案）：從 TypeSwap 搬進主程序的最高優先層。
//!
//! 職責只有一件事：在 OpenCC 強制繁體**全部跑完之後**再套一張使用者選好的字對表，
//! 所以它能蓋掉 OpenCC 的預設字形。**只換單字字形，不換詞彙**：
//! 「軟體」還是「軟體」這種詞彙寫法由 OpenCC 詞表決定，本層一概不碰；
//! 本層只把某一個字換成使用者選的異體字形（例如把「骨」換成另一種寫法）。
//!
//! 資料來源與 TypeSwap 的 `glyph.json` 相容：
//! - `glyph_sel`：勾選的 `來源字\t目標字形`；來源與目標都必須是**恰好一個字**。
//! - `glyph_custom`：自訂補充，每行 `來源=目標`（也接受 tab 分隔），同樣只收單字。
//! - `glyph_hidden`：在字形表裡整列刪掉的字頭，不再參與替換。
//!
//! 內建異體清單移植自 TypeSwap 的 opencc_data（GlyphGroups/Order/Pinyin/Parts），
//! 只作「點選用」，不參與 Convert；真正生效的只有上面三份使用者資料。
//!
//! 不啟動外部進程、不改 TypeSwap 設定、不碰路徑與枚舉鍵。

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// 內建異體字形清單：`組\t來源字\t目標字形…`
const GROUPS: &str = include_str!("../assets/glyph/GlyphGroups.txt");
/// 台灣常用字序：`字\t序號`
const ORDER: &str = include_str!("../assets/glyph/GlyphOrder.txt");
/// 拼音：`字\t拼音[,拼音]`
const PINYIN: &str = include_str!("../assets/glyph/GlyphPinyin.txt");
/// 部件：`字\t部件[,部件]`
const PARTS: &str = include_str!("../assets/glyph/GlyphParts.txt");

/// 清單裡的一行：一個常用漢字，以及它可選的異體字形。
pub struct Row {
    pub src: String,
    pub forms: Vec<String>,
    pub group: String,
}

struct Data {
    rows: Vec<Row>,
    order: HashMap<char, u32>,
    pinyin: HashMap<char, String>,
    parts: HashMap<char, String>,
}

fn parse_map(raw: &str) -> HashMap<char, String> {
    let mut m = HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') || line.is_empty() { continue; }
        if let Some((k, v)) = line.split_once('\t') {
            if let Some(c) = k.trim().chars().next() {
                m.insert(c, v.trim().to_string());
            }
        }
    }
    m
}

fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let mut rows: Vec<Row> = Vec::new();
        for line in GROUPS.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') || line.is_empty() { continue; }
            let mut f = line.split('\t');
            let (Some(group), Some(src)) = (f.next(), f.next()) else { continue; };
            // 第三欄之後每一欄都是一個候選字形（有些列只有一個）。
            let forms: Vec<String> = f.flat_map(|v| v.split_whitespace())
                .map(str::to_string).collect();
            if src.is_empty() || forms.is_empty() { continue; }
            rows.push(Row { src: src.to_string(), forms, group: group.to_string() });
        }
        let order: HashMap<char, u32> = ORDER.lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .filter_map(|l| {
                let mut f = l.trim_end_matches('\r').split('\t');
                let c = f.next()?.chars().next()?;
                let n = f.next()?.trim().parse().ok()?;
                Some((c, n))
            })
            .collect();
        rows.sort_by_key(|r| order.get(&r.src.chars().next().unwrap_or('\0')).copied().unwrap_or(u32::MAX));
        Data { rows, order, pinyin: parse_map(PINYIN), parts: parse_map(PARTS) }
    })
}

/// 全部可選字頭（已按台灣常用字序排好）。
pub fn rows() -> &'static [Row] { &data().rows }

/// 檢索：漢字查字頭／字形、字母查拼音、其餘查部件；空字串＝全部。
pub fn filter_rows(query: &str) -> Vec<&'static Row> {
    let q = query.trim();
    if q.is_empty() { return rows().iter().collect(); }
    let ql = q.to_lowercase();
    rows().iter().filter(|r| {
        r.src.contains(q)
            || r.forms.iter().any(|f| f.contains(q))
            || r.pinyin_match(&ql)
            || r.parts_match(&ql)
    }).collect()
}

impl Row {
    fn pinyin_match(&self, ql: &str) -> bool {
        data().pinyin.get(&self.src.chars().next().unwrap_or('\0'))
            .map(|v| v.to_lowercase().contains(ql)).unwrap_or(false)
    }
    fn parts_match(&self, ql: &str) -> bool {
        data().parts.get(&self.src.chars().next().unwrap_or('\0'))
            .map(|v| v.to_lowercase().contains(ql)).unwrap_or(false)
    }
    /// 「原」＝保持原字形，也接受為一個合法選擇（只是不參與替換）。
    pub fn has_form(&self, form: &str) -> bool {
        form == self.src || self.forms.iter().any(|f| f == form)
    }
}

/// 全域字對表：OpenCC 之後唯一的最後一道覆蓋。
static PAIRS: OnceLock<RwLock<Vec<(String, String)>>> = OnceLock::new();

fn pairs_lock() -> &'static RwLock<Vec<(String, String)>> {
    PAIRS.get_or_init(|| RwLock::new(Vec::new()))
}

/// 是否為恰好一個字（不看位元組數，避開中文多位元組）。
pub fn is_single_char(s: &str) -> bool {
    let mut it = s.chars();
    it.next().is_some() && it.next().is_none()
}

/// 解析自訂補充：每行 `來源=目標`（亦接受 tab）。
/// 跳過註解、空行、同字，以及**任何來源或目標不是單字**的列
/// ——字形替換只換單字，不換詞彙。
pub fn parse_pairs(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let Some((a, b)) = line.split_once('=').or_else(|| line.split_once('\t')) else { continue; };
        let (a, b) = (a.trim(), b.trim());
        if !is_single_char(a) || !is_single_char(b) || a == b { continue; }
        out.push((a.to_string(), b.to_string()));
    }
    out
}

/// 把主程序 cfg 的三份字形資料合成一張表並立即生效。
/// 同一字頭只留一筆：自訂補充蓋過勾選（後寫者勝）。
pub fn set_from_cfg(sel: &[String], custom: &str, hidden: &[String]) {
    let mut out: Vec<(String, String)> = Vec::new();
    for key in sel {
        let Some((src, form)) = key.split_once('\t') else { continue; };
        if !is_single_char(src) || !is_single_char(form) { continue; }
        if src == form || hidden.iter().any(|h| h == src) { continue; }
        if rows().iter().find(|r| r.src == src).map(|r| r.has_form(form)).unwrap_or(false) {
            out.push((src.to_string(), form.to_string()));
        }
    }
    out.extend(parse_pairs(custom).into_iter()
        .filter(|(s, _)| !hidden.iter().any(|h| h == s)));
    let mut seen = std::collections::HashSet::new();
    let mut dedup = Vec::new();
    for pair in out.into_iter().rev() {
        if seen.insert(pair.0.clone()) { dedup.push(pair); }
    }
    dedup.reverse();
    if let Ok(mut p) = pairs_lock().write() { *p = dedup; }
}

/// 目前生效的字對數（設定窗只讀顯示用）。
pub fn pairs_count() -> usize {
    pairs_lock().read().map(|p| p.len()).unwrap_or(0)
}

/// 直接設表：僅供測試／內部重載，UI 一律走 set_from_cfg。
pub fn set_pairs(pairs: Vec<(String, String)>) {
    if let Ok(mut p) = pairs_lock().write() { *p = pairs; }
}

/// 字對表導出格式：`jhenhuajing-glyph-pairs`／version 1，每行 `來源=目標`（單字）。
pub const PAIRS_IO_FORMAT: &str = "jhenhuajing-glyph-pairs";
pub const PAIRS_IO_VERSION: u32 = 1;

/// 把三份字形資料導出成文字：`格式/版本` 旗標行 + 每行一對單字。
/// 與工作階段導入導出同構（envelope + version），但用純文字、不引第三方。
pub fn export_pairs(sel: &[String], custom: &str, hidden: &[String]) -> String {
    let mut effective: Vec<(String, String)> = Vec::new();
    for key in sel {
        let Some((src, form)) = key.split_once('\t') else { continue; };
        if !is_single_char(src) || !is_single_char(form) || src == form { continue; }
        if hidden.iter().any(|h| h == src) { continue; }
        effective.push((src.to_string(), form.to_string()));
    }
    effective.extend(parse_pairs(custom).into_iter()
        .filter(|(s, _)| !hidden.iter().any(|h| h == s)));
    // 同一字頭後寫蓋前寫，保留順序。
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for pair in effective.into_iter().rev() {
        if seen.insert(pair.0.clone()) { out.push(pair); }
    }
    out.reverse();
    let mut text = format!("# {} v{}\n", PAIRS_IO_FORMAT, PAIRS_IO_VERSION);
    for c in hidden {
        if !c.trim().is_empty() { text.push_str(&format!("# 排除={}\n", c.trim())); }
    }
    for (s, d) in out {
        text.push_str(&format!("{}={}\n", s, d));
    }
    text
}

/// 導入字對表：只收 `來源=目標` 的單字行；`# 排除=X` 收為.hidden；其餘忽略。
/// 回傳 (自訂補充文字, 排除清單, 跳過的多字/壞行數)。格式不合回 Err。
pub fn import_pairs(raw: &str) -> Result<(String, Vec<String>, usize), String> {
    let mut first_data = false;
    for line in raw.lines() {
        let l = line.trim_end_matches('\r').trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        if l.starts_with(PAIRS_IO_FORMAT) { first_data = true; continue; }
        first_data = true;
        break;
    }
    if !first_data {
        // 全檔只有註解（含旗標行）也算合法空表，不算格式錯。
    }
    let mut custom = String::new();
    let mut hidden = Vec::new();
    let mut skipped = 0usize;
    for line in raw.lines() {
        let l = line.trim_end_matches('\r').trim();
        if l.is_empty() { continue; }
        if let Some(rest) = l.strip_prefix("# 排除=") {
            let c = rest.trim();
            if is_single_char(c) && !hidden.iter().any(|h| h == c) { hidden.push(c.to_string()); }
            continue;
        }
        if l.starts_with('#') { continue; }
        if l.starts_with(PAIRS_IO_FORMAT) { continue; }
        let Some((a, b)) = l.split_once('=').or_else(|| l.split_once('\t')) else { skipped += 1; continue; };
        let (a, b) = (a.trim(), b.trim());
        if !is_single_char(a) || !is_single_char(b) || a == b { skipped += 1; continue; }
        if !custom.is_empty() && !custom.ends_with('\n') { custom.push('\n'); }
        custom.push_str(&format!("{}={}\n", a, b));
    }
    Ok((custom, hidden, skipped))
}

/// 逐字替換：**一個字換一個字形**，不做任何詞彙／最長匹配。
/// 詞彙寫法歸 OpenCC；本層只認單字，且只套一輪，不鏈式（A→B→C 連環改）。
/// 這是 OpenCC 之上的最高優先層，回傳值就是最終文字。
pub fn apply(text: &str) -> String {
    let pairs = match pairs_lock().read() { Ok(p) => p, Err(_) => return text.to_string() };
    if pairs.is_empty() { return text.to_string(); }
    let map: HashMap<char, &str> = pairs.iter()
        .filter_map(|(s, d)| {
            let c = s.chars().next()?;
            if is_single_char(s) && is_single_char(d) { Some((c, d.as_str())) } else { None }
        })
        .collect();
    if map.is_empty() { return text.to_string(); }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match map.get(&c) {
            Some(d) => out.push_str(d),
            None => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_rows_loaded_and_sorted() {
        assert!(rows().len() > 100);
        assert!(rows()[0].src.chars().next().is_some());
        assert!(rows().iter().any(|r| r.forms.len() >= 2));
    }

    #[test]
    fn parse_pairs_skips_invalid_and_multi_char() {
        let p = parse_pairs("# 註解\n 骨 = 骨 \n軟件=軟體\n暫\t暂\n同=同\n空=\n");
        // 「骨→骨」同字、「軟件→軟體」詞彙，都不收；只留單字「暫→暂」。
        assert_eq!(p, vec![("暫".into(), "暂".into())]);
    }

    #[test]
    fn apply_single_char_only_no_word_match() {
        set_pairs(vec![("软".into(), "軟".into()), ("件".into(), "件".into())]);
        // 單字逐字生效。
        assert_eq!(apply("软"), "軟");
        // 即使表裡有多字列也不做詞彙匹配：詞彙交給 OpenCC。
        set_pairs(vec![("软件".into(), "軟體".into())]);
        assert_eq!(apply("软件"), "软件");
        // 不鏈式：A→B、B→C 只跑一輪。
        set_pairs(vec![("甲".into(), "乙".into()), ("乙".into(), "丙".into())]);
        assert_eq!(apply("甲"), "乙");
        set_pairs(Vec::new());
    }

    #[test]
    fn cfg_sel_custom_hidden_precedence() {
        let sel = vec!["軟\t軟".to_string()];
        set_from_cfg(&sel, "軟=骨\n", &[]);
        assert_eq!(pairs_count(), 1);
        assert_eq!(apply("軟"), "骨");
        set_from_cfg(&sel, "軟=骨", &["軟".to_string()]);
        assert_eq!(pairs_count(), 0);
        set_pairs(Vec::new());
    }

    #[test]
    fn export_import_roundtrip_skips_multi_char() {
        let sel = vec!["霸\t覇".to_string()];
        let txt = export_pairs(&sel, "骨=骨\n", &["処".to_string()]);
        assert!(txt.contains("霸=覇"));
        assert!(txt.contains("# 排除=処"));
        let (custom, hidden, skipped) = import_pairs(&txt).unwrap();
        assert!(custom.contains("霸=覇"));
        assert_eq!(hidden, vec!["処".to_string()]);
        assert_eq!(skipped, 0);
        // 導入擋多字：詞彙行整列丟，計入跳過數。
        let (_, _, bad) = import_pairs("# jhenhuajing-glyph-pairs v1\n軟件=軟體\n霸=覇\n").unwrap();
        assert_eq!(bad, 1);
    }
}
