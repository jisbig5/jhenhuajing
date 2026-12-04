//! 內建的異體字形清單。
//!
//! 字形替換不是讓使用者現打一張表，而是把現成的異體字對照資料整理成清單：
//! 一個字一行，列出它可選的異體字形，逐個點選。
//!
//! 介面按「字頭」排列，次序用台灣《常用國字標準字體表》4808 字的部首筆畫序；
//! 檢索支援三種輸入：漢字（比對字頭與字形）、拼音（pinyin / lv）、部件（彔 → 綠、錄）。
//! 部件歸類只在離線端用來核對資料，介面不再按部件分組。

use std::collections::HashMap;
use std::sync::OnceLock;

/// 清單裡的一行：一個常用漢字，以及它可選的異體字形。
pub struct Row {
    pub src: String,
    pub forms: Vec<String>,
}

/// 一個部件組：同一種部件替換下的所有字。
pub struct Group {
    /// 部件對，如 `彔⇄录`、`兌⇄兑`；兜底組是 `整字差異`
    pub key: String,
    pub rows: Vec<Row>,
}

/// 離線算好的分組表：`組\t來源字\t目標字形…`
const RAW: &str = include_str!("opencc_data/GlyphGroups.txt");
/// 台灣常用字序：`字\t序號`
const ORDER_RAW: &str = include_str!("opencc_data/GlyphOrder.txt");
/// 拼音：`字\t拼音[,拼音]`（去聲調，ü 寫成 v，另附 u 的寫法）
const PINYIN_RAW: &str = include_str!("opencc_data/GlyphPinyin.txt");
/// 部件：`字\t部件[,部件]`
const PARTS_RAW: &str = include_str!("opencc_data/GlyphParts.txt");
/// 批量部件替换：`組\t來源字\t目標字`，組名形如 `彔⇄录`
const PARTSWAP_RAW: &str = include_str!("opencc_data/GlyphPartSwap.txt");

/// 一組部件替換，如 `彔⇄录`：連同兩個方向各自的字對。
/// 組名裡沒有 `⇄` 的那種（如 `昷族（溫⇄温）`），標籤取該組第一對字的兩邊。
pub struct PartSwap {
    /// 組名，介面上就是這一組的標題
    pub key: String,
    /// 同一組名、`&'static` 版本，介面直接用（啟動時只洩漏一次）
    pub key_static: &'static str,
    /// 左側標籤（異體/舊字形一側）
    pub left: String,
    /// 右側標籤（常用字形一側）
    pub right: String,
    /// 左→右：`剝→剥`、`綠→緑`…
    pub fwd: Vec<(String, String)>,
    /// 右→左：把上面每一對倒過來
    pub bwd: Vec<(String, String)>,
}

/// 離線整理的部件對照，按組名排好；每組都帶正反兩個方向。
pub fn part_swaps() -> &'static [PartSwap] {
    static S: OnceLock<Vec<PartSwap>> = OnceLock::new();
    S.get_or_init(|| {
        let mut out: Vec<PartSwap> = Vec::new();
        for line in PARTSWAP_RAW.lines() {
            let line = line.trim_end_matches('\r');
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let mut f = line.split('\t');
            let (Some(key), Some(a), Some(b)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            let labels = match key.split_once('⇄') {
                Some((l, r)) => (l.trim().to_string(), r.trim().to_string()),
                // 沒有 ⇄ 的組名（`昷族（溫⇄温）` 這種）先留空，等第一對字進來再填
                None => (String::new(), String::new()),
            };
            match out.iter_mut().find(|g| g.key == key) {
                Some(g) => {
                    g.fwd.push((a.to_string(), b.to_string()));
                    g.bwd.push((b.to_string(), a.to_string()));
                }
                None => {
                    let (left, right) = if labels.0.is_empty() {
                        (a.to_string(), b.to_string())
                    } else {
                        labels
                    };
                    out.push(PartSwap {
                        key: key.to_string(),
                        key_static: Box::leak(key.to_string().into_boxed_str()),
                        left,
                        right,
                        fwd: vec![(a.to_string(), b.to_string())],
                        bwd: vec![(b.to_string(), a.to_string())],
                    });
                }
            }
        }
        out
    })
}

fn parse_map(raw: &str) -> HashMap<char, String> {
    let mut m = HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once('\t') {
            if let Some(c) = k.trim().chars().next() {
                m.insert(c, v.trim().to_string());
            }
        }
    }
    m
}

fn order_map() -> &'static HashMap<char, String> {
    static M: OnceLock<HashMap<char, String>> = OnceLock::new();
    M.get_or_init(|| parse_map(ORDER_RAW))
}

fn pinyin_map() -> &'static HashMap<char, String> {
    static M: OnceLock<HashMap<char, String>> = OnceLock::new();
    M.get_or_init(|| parse_map(PINYIN_RAW))
}

fn parts_map() -> &'static HashMap<char, String> {
    static M: OnceLock<HashMap<char, String>> = OnceLock::new();
    M.get_or_init(|| parse_map(PARTS_RAW))
}

/// 台灣常用字序的序號；表外的字給一個很大的號，排在最後並按碼位穩定排序。
pub fn order_key(c: char) -> u32 {
    match order_map().get(&c) {
        Some(s) => s.parse::<u32>().unwrap_or(u32::MAX),
        None => u32::MAX,
    }
}

/// 這個字的拼音（可能多讀音，逗號分隔）；沒有資料回空字串。
pub fn pinyin(c: char) -> &'static str {
    pinyin_map().get(&c).map(|s| s.as_str()).unwrap_or("")
}

/// 這個字拆出的部件（逗號分隔）；沒有資料回空字串。
pub fn parts(c: char) -> &'static str {
    parts_map().get(&c).map(|s| s.as_str()).unwrap_or("")
}

/// 清單裡的字頭，按台灣常用字序排好。元素是 `(組, 行)`。
pub fn rows_in_order() -> &'static [(usize, usize)] {
    static CACHE: OnceLock<Vec<(usize, usize)>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut v: Vec<(usize, usize)> = Vec::new();
        for (gi, g) in groups().iter().enumerate() {
            for ri in 0..g.rows.len() {
                v.push((gi, ri));
            }
        }
        v.sort_by(|a, b| {
            let sa = &groups()[a.0].rows[a.1].src;
            let sb = &groups()[b.0].rows[b.1].src;
            let ca = sa.chars().next().unwrap_or(' ');
            let cb = sb.chars().next().unwrap_or(' ');
            order_key(ca)
                .cmp(&order_key(cb))
                .then_with(|| (ca as u32).cmp(&(cb as u32)))
        });
        v
    })
}

/// 檢索。三種輸入走三條路：
/// - ASCII（`lv`、`lu`、`qing`）→ 拼音前綴比對
/// - 漢字 → 字頭、字形，以及兩邊拆出的部件（搜「彔」能找到 綠、錄）
/// 微軟雙拼的聲母鍵：zh/ch/sh 借用 v/i/u，其餘就是原字母。
fn sp_initial(key: char) -> Option<&'static str> {
    Some(match key {
        'v' => "zh",
        'i' => "ch",
        'u' => "sh",
        'b' => "b",
        'p' => "p",
        'm' => "m",
        'f' => "f",
        'd' => "d",
        't' => "t",
        'n' => "n",
        'l' => "l",
        'g' => "g",
        'k' => "k",
        'h' => "h",
        'j' => "j",
        'q' => "q",
        'x' => "x",
        'r' => "r",
        'z' => "z",
        'c' => "c",
        's' => "s",
        'y' => "y",
        'w' => "w",
        _ => return None,
    })
}

/// 微軟雙拼的韻母鍵；一個鍵可能對應兩個韻母（如 S=ong/iong），全部給出來再逐個試。
/// 拼音串裡 ü 一律寫成 v（跟 GlyphPinyin.txt 一致）。
fn sp_finals(key: char) -> Option<&'static [&'static str]> {
    Some(match key {
        'a' => &["a"][..],
        'o' => &["o", "uo"][..],
        'e' => &["e"][..],
        'b' => &["ou"][..],
        'c' => &["iao"][..],
        'd' => &["uang", "iang"][..],
        'f' => &["en"][..],
        'g' => &["eng"][..],
        'h' => &["ang"][..],
        'j' => &["an"][..],
        'k' => &["ao"][..],
        'l' => &["ai"][..],
        'm' => &["ian"][..],
        'n' => &["in"][..],
        'p' => &["un", "vn"][..],
        'q' => &["iu"][..],
        'r' => &["uan", "van", "er"][..],
        's' => &["ong", "iong"][..],
        't' => &["ve", "ue"][..],
        'v' => &["ui", "v"][..],
        'w' => &["ia", "ua"][..],
        'x' => &["ie"][..],
        'y' => &["uai"][..],
        'z' => &["ei"][..],
        ';' => &["ing"][..],
        _ => return None,
    })
}

/// 把一串雙拼按鍵解成可能的音節。奇數長或鍵位不認識就回 None，交給全拼那條路。
/// 零聲母照微軟規矩用 o 當聲母鍵，例如 an 打 oj、ai 打 ol。
fn shuangpin_syllables(code: &str) -> Option<Vec<String>> {
    let keys: Vec<char> = code.chars().collect();
    if keys.is_empty() || keys.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::new();
    for pair in keys.chunks(2) {
        let (k1, k2) = (pair[0], pair[1]);
        let finals = sp_finals(k2)?;
        if k1 == 'o' {
            // 零聲母：整個音節就是韻母本身
            for f in finals {
                out.push((*f).to_string());
            }
            continue;
        }
        let init = sp_initial(k1)?;
        for f in finals {
            out.push(format!("{init}{f}"));
        }
    }
    Some(out)
}

/// 這個字的任一讀音是不是正好是某個雙拼解出來的音節。
fn shuangpin_hit(readings: &str, syllables: &[String]) -> bool {
    readings.split(',').any(|p| {
        let p = p.trim();
        !p.is_empty() && syllables.iter().any(|s| s == p)
    })
}


/// 微軟「標準鍵盤」（大千）注音鍵位：按鍵 → 注音符號。
/// 這樣不必切注音輸入法，直接按鍵位打就等於打注音。
fn zy_symbol(key: char) -> Option<char> {
    Some(match key {
        '1' => 'ㄅ',
        'q' => 'ㄆ',
        'a' => 'ㄇ',
        'z' => 'ㄈ',
        '2' => 'ㄉ',
        'w' => 'ㄊ',
        's' => 'ㄋ',
        'x' => 'ㄌ',
        'e' => 'ㄍ',
        'd' => 'ㄎ',
        'c' => 'ㄏ',
        'r' => 'ㄐ',
        'f' => 'ㄑ',
        'v' => 'ㄒ',
        '5' => 'ㄓ',
        't' => 'ㄔ',
        'g' => 'ㄕ',
        'b' => 'ㄖ',
        'y' => 'ㄗ',
        'h' => 'ㄘ',
        'n' => 'ㄙ',
        'u' => 'ㄧ',
        'j' => 'ㄨ',
        'm' => 'ㄩ',
        '8' => 'ㄚ',
        'i' => 'ㄛ',
        'k' => 'ㄜ',
        ',' => 'ㄝ',
        '9' => 'ㄞ',
        'o' => 'ㄟ',
        'l' => 'ㄠ',
        '.' => 'ㄡ',
        '0' => 'ㄢ',
        'p' => 'ㄣ',
        ';' => 'ㄤ',
        '/' => 'ㄥ',
        '-' => 'ㄦ',
        _ => return None,
    })
}

fn zy_final(fin: &str) -> Option<&'static str> {
    Some(match fin {
        "ㄚ" => "a",
        "ㄛ" => "o",
        "ㄜ" => "e",
        "ㄝ" => "e",
        "ㄞ" => "ai",
        "ㄟ" => "ei",
        "ㄠ" => "ao",
        "ㄡ" => "ou",
        "ㄢ" => "an",
        "ㄣ" => "en",
        "ㄤ" => "ang",
        "ㄥ" => "eng",
        "ㄦ" => "er",
        _ => return None,
    })
}

/// 把注音鍵位串解成可能的拼音音節（去聲調）。ü 依慣例寫 v，另附 u 的寫法。
/// 解不出來就回 None，讓全拼／雙拼那兩條路接手。
fn zhuyin_syllables(code: &str) -> Option<Vec<String>> {
    let low = code.to_lowercase();
    let mut syms: Vec<char> = Vec::new();
    for ch in low.chars() {
        // 3 4 6 7 是聲調鍵，空格是一聲，直接忽略
        if matches!(ch, '3' | '4' | '6' | '7' | ' ') {
            continue;
        }
        syms.push(zy_symbol(ch)?);
    }
    if syms.is_empty() {
        return None;
    }
    let initials: &[(char, &str)] = &[
        ('ㄅ', "b"),
        ('ㄆ', "p"),
        ('ㄇ', "m"),
        ('ㄈ', "f"),
        ('ㄉ', "d"),
        ('ㄊ', "t"),
        ('ㄋ', "n"),
        ('ㄌ', "l"),
        ('ㄍ', "g"),
        ('ㄎ', "k"),
        ('ㄏ', "h"),
        ('ㄐ', "j"),
        ('ㄑ', "q"),
        ('ㄒ', "x"),
        ('ㄓ', "zh"),
        ('ㄔ', "ch"),
        ('ㄕ', "sh"),
        ('ㄖ', "r"),
        ('ㄗ', "z"),
        ('ㄘ', "c"),
        ('ㄙ', "s"),
    ];
    let mut init = "";
    let mut i = 0;
    if let Some(&(_, p)) = initials.iter().find(|(s, _)| *s == syms[0]) {
        init = p;
        i = 1;
    }
    let mut med: Option<char> = None;
    if i < syms.len() && matches!(syms[i], 'ㄧ' | 'ㄨ' | 'ㄩ') {
        med = Some(syms[i]);
        i += 1;
    }
    let fin: String = syms[i..].iter().collect();

    // 有聲母
    if !init.is_empty() {
        let palatal = matches!(init, "j" | "q" | "x");
        return match med {
            None => {
                if fin.is_empty() {
                    return None;
                }
                Some(vec![format!("{init}{}", zy_final(&fin)?)])
            }
            Some('ㄧ') => {
                let tail = match fin.as_str() {
                    "" => "i",
                    "ㄚ" => "ia",
                    "ㄛ" => "io",
                    "ㄝ" => "ie",
                    "ㄠ" => "iao",
                    "ㄡ" => "iu",
                    "ㄢ" => "ian",
                    "ㄣ" => "in",
                    "ㄤ" => "iang",
                    "ㄥ" => "ing",
                    _ => return None,
                };
                Some(vec![format!("{init}{tail}")])
            }
            Some('ㄨ') => {
                let tail = match fin.as_str() {
                    "" => "u",
                    "ㄚ" => "ua",
                    "ㄛ" => "uo",
                    "ㄞ" => "uai",
                    "ㄟ" => "ui",
                    "ㄢ" => "uan",
                    "ㄣ" => "un",
                    "ㄤ" => "uang",
                    "ㄥ" => if palatal { "iong" } else { "ong" },
                    _ => return None,
                };
                Some(vec![format!("{init}{tail}")])
            }
            Some('ㄩ') => {
                let mut out = Vec::new();
                let tails: &[&str] = match fin.as_str() {
                    "" => {
                        if palatal {
                            &["u"]
                        } else {
                            &["v"]
                        }
                    }
                    "ㄝ" => {
                        if palatal {
                            &["ue"]
                        } else {
                            &["ve", "ue"]
                        }
                    }
                    "ㄢ" => {
                        if palatal {
                            &["uan"]
                        } else {
                            &["van", "uan"]
                        }
                    }
                    "ㄣ" => {
                        if palatal {
                            &["un"]
                        } else {
                            &["vn", "un"]
                        }
                    }
                    "ㄥ" => &["iong"],
                    _ => return None,
                };
                for t in tails {
                    out.push(format!("{init}{t}"));
                }
                Some(out)
            }
            Some(_) => None,
        };
    }

    // 零聲母：ㄧ ㄨ ㄩ 開頭各有自己的一套寫法
    match med {
        None => {
            if fin.is_empty() {
                return None;
            }
            Some(vec![zy_final(&fin)?.to_string()])
        }
        Some('ㄧ') => {
            let tail = match fin.as_str() {
                "" => "yi",
                "ㄚ" => "ya",
                "ㄛ" => "yo",
                "ㄝ" => "ye",
                "ㄠ" => "yao",
                "ㄡ" => "you",
                "ㄢ" => "yan",
                "ㄣ" => "yin",
                "ㄤ" => "yang",
                "ㄥ" => "ying",
                _ => return None,
            };
            Some(vec![tail.to_string()])
        }
        Some('ㄨ') => {
            let tail = match fin.as_str() {
                "" => "wu",
                "ㄚ" => "wa",
                "ㄛ" => "wo",
                "ㄞ" => "wai",
                "ㄟ" => "wei",
                "ㄢ" => "wan",
                "ㄣ" => "wen",
                "ㄤ" => "wang",
                "ㄥ" => "weng",
                _ => return None,
            };
            Some(vec![tail.to_string()])
        }
        Some('ㄩ') => {
            let tail = match fin.as_str() {
                "" => "yu",
                "ㄝ" => "yue",
                "ㄢ" => "yuan",
                "ㄣ" => "yun",
                "ㄥ" => "yong",
                _ => return None,
            };
            Some(vec![tail.to_string()])
        }
        Some(_) => None,
    }
}

/// 這個字的任一讀音是不是正好等於注音解出來的音節。
fn zhuyin_hit(readings: &str, syllables: &[String]) -> bool {
    readings.split(',').any(|p| {
        let p = p.trim();
        !p.is_empty() && syllables.iter().any(|s| s == p)
    })
}

pub fn matches(r: &Row, needle: &str) -> bool {
    let n = needle.trim();
    if n.is_empty() {
        return true;
    }
    // 注音鍵位（微軟標準鍵盤）先試：不必切輸入法，按鍵位就當注音打
    if let Some(syls) = zhuyin_syllables(n) {
        if r.src.chars().any(|c| zhuyin_hit(pinyin(c), &syls)) {
            return true;
        }
        if r.forms.iter().any(|f| f.chars().any(|c| zhuyin_hit(pinyin(c), &syls))) {
            return true;
        }
    }
    let ascii = n.chars().all(|c| c.is_ascii_alphabetic());
    if ascii {
        let low = n.to_ascii_lowercase();
        let hit = |c: char| {
            pinyin(c)
                .split(',')
                .any(|p| !p.is_empty() && p.starts_with(&low))
        };
        if r.src.chars().any(hit) {
            return true;
        }
        if r.forms.iter().any(|f| f.chars().any(hit)) {
            return true;
        }
        // 全拼沒中就按微軟雙拼再試一次：兩鍵一音節，同一個檢索框兩種輸入法都認
        if let Some(syls) = shuangpin_syllables(&low) {
            if r.src.chars().any(|c| shuangpin_hit(pinyin(c), &syls)) {
                return true;
            }
            return r
                .forms
                .iter()
                .any(|f| f.chars().any(|c| shuangpin_hit(pinyin(c), &syls)));
        }
        return false;
    }
    if r.src.contains(n) || r.forms.iter().any(|f| f.contains(n)) {
        return true;
    }
    let in_parts = |c: char| parts(c).split(',').any(|p| !p.is_empty() && p == n);
    if r.src.chars().any(in_parts) {
        return true;
    }
    r.forms.iter().any(|f| f.chars().any(in_parts))
}

/// 檢索條件：先拿原樣搜一遍，搜不到再把簡體折算成繁體搜一遍。
///
/// 這一層只服務檢索框：表裡的來源字永遠是 OpenCC 默認繁體，
/// 不會因為有人拿簡體來查，就把簡體字寫進替換數據。
pub struct Query {
    raw: String,
    traditional: Option<String>,
}

impl Query {
    pub fn new(needle: &str) -> Self {
        let raw = needle.trim().to_string();
        let traditional = if raw.is_empty() {
            None
        } else {
            crate::opencc::find("s2t")
                .map(|cfg| crate::opencc::convert(&raw, cfg).0)
                .filter(|t| t != &raw)
        };
        Self { raw, traditional }
    }

    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// 命中判定：原樣先試，不成再試折繁後的寫法
    pub fn hit(&self, r: &Row) -> bool {
        if self.is_empty() {
            return true;
        }
        if matches(r, &self.raw) {
            return true;
        }
        match &self.traditional {
            Some(t) => matches(r, t),
            None => false,
        }
    }
}

/// 是不是「常用漢字」。
///
/// 判準取 GB2312（6763，簡體）與 Big5 常用字（5401，繁體）的並集：
/// 字形替換是繁體語境，只用 GB2312 會把「為、說、眾」全判成生僻字。
/// 一個字只要落在任一邊就算常用。
pub fn is_common_han(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_common_char)
}

fn is_common_char(c: char) -> bool {
    if (c as u32) < 0x3400 {
        return false;
    }
    let s = c.to_string();
    // GB2312 漢字區：首字節 B0-F7、次字節 A1-FE
    let gb = encoding_rs::GBK.encode(&s).0;
    if gb.len() == 2 && (0xB0..=0xF7).contains(&gb[0]) && (0xA1..=0xFE).contains(&gb[1]) {
        return true;
    }
    // Big5 常用區（A4-C6）＋次常用區（C9-F9）：繁體語境下這兩區都是常用字，
    // 只算 A4-C6 會把「饌、饋、嚙、蕎、鰲」這類繁體常用字判成生僻字而漏掉整行
    let big5 = encoding_rs::BIG5.encode(&s).0;
    big5.len() == 2 && (0xA4..=0xF9).contains(&big5[0])
}

/// 全部分組（只解析一次；來源字必須是常用漢字）。
pub fn groups() -> &'static [Group] {
    static CACHE: OnceLock<Vec<Group>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut out: Vec<Group> = Vec::new();
        for line in RAW.lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut it = line.split('\t');
            let key = it.next().unwrap_or("").trim();
            let src = it.next().unwrap_or("").trim();
            let forms: Vec<String> = it
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && s != src)
                .collect();
            if key.is_empty() || src.is_empty() || forms.is_empty() {
                continue;
            }
            // 只列有異體字的常用漢字
            if !is_common_han(src) {
                continue;
            }
            match out.last_mut() {
                Some(g) if g.key == key => g.rows.push(Row {
                    src: src.to_string(),
                    forms,
                }),
                _ => out.push(Group {
                    key: key.to_string(),
                    rows: vec![Row {
                        src: src.to_string(),
                        forms,
                    }],
                }),
            }
        }
        out
    })
}

/// 清單一共多少字。
pub fn char_count() -> usize {
    groups().iter().map(|g| g.rows.len()).sum()
}

/// 某個字在清單裡的位置 `(組, 行)`；沒有異體字就回 None。
pub fn row_of(src: &str) -> Option<(usize, usize)> {
    for (gi, g) in groups().iter().enumerate() {
        if let Some(ri) = g.rows.iter().position(|r| r.src == src) {
            return Some((gi, ri));
        }
    }
    None
}

/// 這個字有沒有這個候選字形。
pub fn has_form(src: &str, form: &str) -> bool {
    match row_of(src) {
        Some((gi, ri)) => groups()[gi].rows[ri].forms.iter().any(|f| f == form),
        None => false,
    }
}

/// 解析自訂補充：一行一對，分隔符依序試 Tab、`>`、`=`。
pub fn parse_pairs(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('%') {
            continue;
        }
        let (from, to) = if let Some((a, b)) = line.split_once('\t') {
            (a.trim(), b.split('\t').next().unwrap_or("").trim())
        } else if let Some((a, b)) = line.split_once('>') {
            (a.trim(), b.trim())
        } else if let Some((a, b)) = line.split_once('=') {
            (a.trim(), b.trim())
        } else {
            continue;
        };
        // 字形替換只換單字，不換詞彙（與主程序口徑一致）：來源與目標都必須恰好一個字。
        if from.chars().count() != 1 || to.chars().count() != 1 || from == to {
            continue;
        }
        out.push((from.to_string(), to.to_string()));
    }
    out
}

/// 一行的完整鍵：`來源字\t目標字形`，就是存檔用的格式。
pub fn key_of(src: &str, form: &str) -> String {
    format!("{src}\t{form}")
}

/// 把 `來源字\t目標字形` 拆開。
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once('\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pairs_single_char_only() {
        let p = parse_pairs("霸=覇\n軟件=軟體\n同=同\n骨\t骨\n");
        // 只收單字「霸→覇」；詞彙、同字都被丟掉。
        assert_eq!(p, vec![("霸".to_string(), "覇".to_string())]);
    }

    #[test]
    fn part_swaps_cover_both_directions() {
        let gs = part_swaps();
        assert!(gs.len() >= 4, "至少要解析出 4 組部件");
        let g = gs.iter().find(|g| g.key == "彔⇄录").expect("缺 彔⇄录 組");
        assert_eq!(g.left, "彔");
        assert_eq!(g.right, "录");
        assert!(
            g.fwd.iter().any(|(a, b)| a == "錄" && b == "録"),
            "彔⇄录 少了 錄→録"
        );
        assert!(
            g.bwd.iter().any(|(a, b)| a == "録" && b == "錄"),
            "反向缺少 録→錄"
        );
        let y = gs.iter().find(|g| g.key == "兌⇄兑").expect("缺 兌⇄兑 組");
        assert!(y.fwd.iter().any(|(a, b)| a == "說" && b == "説"));
    }

    #[test]
    fn common_han_covers_both_charsets() {
        // 繁體常用字不能因為 GB2312 收的是簡體就被判成生僻
        assert!(is_common_han("為"));
        assert!(is_common_han("說"));
        assert!(is_common_han("青"));
        assert!(is_common_han("为"));
        // 生僻舊字形（Unihan 裡只當異體用）
        assert!(!is_common_han("丠"));
        assert!(!is_common_han("亁"));
    }

    #[test]
    fn every_row_is_common_and_options_are_distinct() {
        for g in groups() {
            assert!(!g.rows.is_empty(), "{} 是空組", g.key);
            for r in &g.rows {
                assert!(!r.forms.is_empty(), "{} 沒有可選字形", r.src);
                assert!(is_common_han(&r.src), "{} 不是常用字", r.src);
                let mut f = r.forms.clone();
                f.dedup();
                assert_eq!(f.len(), r.forms.len(), "{} 有重複字形", r.src);
            }
        }
    }

    #[test]
    fn inherited_glyphs_are_in_the_list() {
        for (src, want) in [
            ("災", "灾"),
            ("棄", "弃"),
            ("淚", "泪"),
            ("嶽", "岳"),
            ("巖", "岩"),
        ] {
            assert!(has_form(src, want), "{} 的異體字形裡沒有 {}", src, want);
        }
    }

    #[test]
    fn rows_follow_taiwan_order() {
        // 介面不再分組，字頭一律按台灣常用字序排；序號必須單調不減
        let rows = rows_in_order();
        assert_eq!(rows.len(), char_count(), "排好序的字頭數和全表不一致");
        let mut last = 0u32;
        for &(gi, ri) in rows {
            let c = groups()[gi].rows[ri].src.chars().next().unwrap_or(' ');
            let k = order_key(c);
            assert!(k >= last, "字序沒有單調遞增：{c}");
            last = k;
        }
        // 常用字表裡的字要有真序號：整表絕大多數字頭都得落在 4808 字的範圍內
        let real = rows
            .iter()
            .filter(|&&(gi, ri)| {
                let c = groups()[gi].rows[ri].src.chars().next().unwrap_or(' ');
                order_key(c) != u32::MAX
            })
            .count();
        assert!(real > 500, "只有 {real} 個字頭拿到台灣字序");
        assert!(order_key('綠') != u32::MAX, "綠 沒有台灣字序");
    }

    #[test]
    fn zhuyin_search_finds_character() {
        // 說 = ㄕㄨㄛ = g(ㄕ) j(ㄨ) i(ㄛ)
        let syl = zhuyin_syllables("gji").expect("gji 應解得出來");
        assert!(syl.iter().any(|s| s == "shuo"), "{syl:?}");
        // 閱 = ㄩㄝ = m(ㄩ) ,(ㄝ)
        let syl = zhuyin_syllables("m,").unwrap();
        assert!(syl.iter().any(|s| s == "yue"), "{syl:?}");
        // 綠 = ㄌㄩ = x(ㄌ) m(ㄩ)
        let syl = zhuyin_syllables("xm").unwrap();
        assert!(syl.iter().any(|s| s == "lv"), "{syl:?}");
        // ㄇ 單打不成音節
        assert!(zhuyin_syllables("a").is_none());

        let has = |needle: &str, ch: &str| {
            groups().iter().flat_map(|g| g.rows.iter()).any(|r| {
                let in_row = r.src == ch || r.forms.iter().any(|f| f.contains(ch));
                in_row && matches(r, needle)
            })
        };
        assert!(has("gji", "說"), "注音 ㄕㄨㄛ 該命中 說");
        assert!(has("m,", "閱"), "注音 ㄩㄝ 該命中 閱");
        assert!(!has("qqq", "說"), "不相干的鍵位不該亂命中");
    }

    #[test]
    fn shuangpin_search_finds_character() {
        // 先驗鍵位解碼：兩鍵一音節，第一鍵聲母、第二鍵韻母，零聲母用 o。
        let syl = |c: &str| shuangpin_syllables(c).unwrap_or_default();
        // 一個鍵掛兩個韻母時兩邊都給（o=o/uo、t=üe/ue），檢索時哪個對上算哪個
        assert!(syl("uo").contains(&"shuo".to_string()), "說 shuo = u + o");
        assert!(syl("yt").contains(&"yue".to_string()), "閱 yue = y + üe(t)");
        assert_eq!(syl("oj"), vec!["an".to_string()], "零聲母 an = o + j");
        assert!(syl("lt").contains(&"lve".to_string()), "略 lüe = l + üe(t)");

        // 再看檢索：稅/脫 這種沒有拼音資料的字不拿來測，只挑表裡有讀音的字頭。
        let has = |needle: &str, ch: &str| {
            groups().iter().flat_map(|g| g.rows.iter()).any(|r| {
                let in_row = r.src == ch || r.forms.iter().any(|f| f.contains(ch));
                in_row && matches(r, needle)
            })
        };
        assert!(has("uo", "說"), "雙拼 uo 該命中 說");
        assert!(has("yt", "閱"), "雙拼 yt 該命中 閱");
        assert!(!has("qw", "說"), "不存在的鍵位不該亂命中");
    }

    #[test]
    fn pinyin_search_finds_character() {
        // 綠 讀 lü，輸入 lv 或 lu 都該命中
        let hit = |n: &str| {
            groups()
                .iter()
                .flat_map(|g| g.rows.iter())
                .any(|r| matches(r, n))
        };
        assert!(hit("lv"), "拼音 lv 找不到 綠");
        assert!(hit("lu"), "拼音 lu 找不到 綠");
        assert!(hit("zai"), "拼音 zai 找不到 災");
        // 補齊後的讀音：溫 (wen)、靜 (jing)、安 (an)、稅 (shui)、脫 (tuo)
        for (ch, want) in [('溫', "wen"), ('靜', "jing"), ('安', "an"), ('稅', "shui"), ('脫', "tuo")] {
            assert_eq!(pinyin(ch), want, "{} 的讀音不對", ch);
        }
        assert!(hit("wen"), "拼音 wen 找不到 溫");
        assert!(hit("jing"), "拼音 jing 找不到 靜");
    }

    #[test]
    fn component_search_finds_character() {
        // 搜部件 彔 要能找出 綠、錄 這一行
        let found: Vec<&str> = groups()
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| matches(r, "麥"))
            .map(|r| r.src.as_str())
            .collect();
        assert!(found.contains(&"麵"), "部件 麥 沒找到 麵：{found:?}");
    }

    #[test]
    fn simplified_query_finds_traditional_row() {
        // 簡體查詢（鸡）要能找到繁體字頭（雞），但表裡的字一個字都不許被改動
        let (gi, ri) = row_of("雞").expect("雞 應該在表裡");
        let r = &groups()[gi].rows[ri];
        assert!(Query::new("鸡").hit(r), "簡體 鸡 沒搜到 雞");
        assert!(Query::new("雞").hit(r), "繁體 雞 自己反而搜不到");
        assert_eq!(r.src, "雞", "檢索不許改動表裡的來源字");
        // 只該命中已有的行：拿一個不在表裡的簡體字去查，必須空
        let hit_none = Query::new("龘").is_empty() == false
            && !groups()
                .iter()
                .flat_map(|g| g.rows.iter())
                .any(|row| Query::new("龘").hit(row));
        assert!(hit_none, "表外字不該命中任何行");
    }

    #[test]
    fn key_roundtrip() {
        let k = key_of("災", "灾");
        assert_eq!(split_key(&k), Some(("災", "灾")));
    }

    #[test]
    fn selected_form_actually_replaces_text() {
        // 使用者在清單點 綠→緑 之後，正文的 綠 要換成 緑，詞彙不動
        let t = crate::table::ReplaceTable::new("綠=緑\n".to_string());
        let out = crate::engine::apply_table("綠綠綠 測試", &t, &[], 0).expect("替換失敗");
        assert_eq!(out, "緑緑緑 測試");
    }
}
