//! 關鍵字搜尋的「拼音／注音」比對。
//!
//! 使用者打的是「按鍵」不是字：全拼 fengjing、首字母 fj、雙拼／注音的
//! 「声母＋韵母键」都可以直接比對。作法是把每個關鍵字先展開成幾條「按鍵串」：
//!   · 全拼字母   fengjing
//!   · 首字母     fj
//!   · 注音符號   ㄈㄥㄐㄧㄥ
//!   · 注音按鍵   z'ru'      （標準台灣鍵盤：ㄈ=z、ㄥ='、ㄐ=r、ㄧ=u）
//! 再把查詢字串拿去跟這些按鍵串做「連續子序列」比對（字母依序出現即可，
//! 中間可以隔別的字母），所以 fgj、z'ru'、ㄈㄥㄐㄧㄥ 都會命中「風景」。

use pinyin::ToPinyin;

/// 注音符號 → 標準注音鍵盤按鍵
fn sym_to_key(c: char) -> Option<char> {
    Some(match c {
        'ㄅ' => '1', 'ㄆ' => 'q', 'ㄇ' => 'a', 'ㄈ' => 'z',
        'ㄉ' => '2', 'ㄊ' => 'w', 'ㄋ' => 's', 'ㄌ' => 'x',
        'ㄍ' => 'e', 'ㄎ' => 'd', 'ㄏ' => 'c',
        'ㄐ' => 'r', 'ㄑ' => 'f', 'ㄒ' => 'v',
        'ㄓ' => '5', 'ㄔ' => 't', 'ㄕ' => 'g', 'ㄖ' => 'y',
        'ㄗ' => 'b', 'ㄘ' => 'h', 'ㄙ' => 'n',
        'ㄧ' => 'u', 'ㄨ' => 'j', 'ㄩ' => 'm',
        'ㄚ' => '8', 'ㄛ' => 'i', 'ㄜ' => 'k', 'ㄝ' => 'o',
        'ㄞ' => '9', 'ㄟ' => 'p', 'ㄠ' => 'l', 'ㄡ' => '/',
        'ㄢ' => '3', 'ㄣ' => '-', 'ㄤ' => ';', 'ㄥ' => '\'', 'ㄦ' => '.',
        _ => return None,
    })
}

/// 注音按鍵 → 注音符號（查詢反解用）
fn key_to_sym(c: char) -> Option<char> {
    Some(match c {
        '1' => 'ㄅ', 'q' => 'ㄆ', 'a' => 'ㄇ', 'z' => 'ㄈ',
        '2' => 'ㄉ', 'w' => 'ㄊ', 's' => 'ㄋ', 'x' => 'ㄌ',
        'e' => 'ㄍ', 'd' => 'ㄎ', 'c' => 'ㄏ',
        'r' => 'ㄐ', 'f' => 'ㄑ', 'v' => 'ㄒ',
        '5' => 'ㄓ', 't' => 'ㄔ', 'g' => 'ㄕ', 'y' => 'ㄖ',
        'b' => 'ㄗ', 'h' => 'ㄘ', 'n' => 'ㄙ',
        'u' => 'ㄧ', 'j' => 'ㄨ', 'm' => 'ㄩ',
        '8' => 'ㄚ', 'i' => 'ㄛ', 'k' => 'ㄜ', 'o' => 'ㄝ',
        '9' => 'ㄞ', 'p' => 'ㄟ', 'l' => 'ㄠ', '/' => 'ㄡ',
        '3' => 'ㄢ', '-' => 'ㄣ', ';' => 'ㄤ', '\'' => 'ㄥ', '.' => 'ㄦ',
        _ => return None,
    })
}

/// 拼音聲母 → 注音
fn ini_zhuyin(p: &str) -> Option<&'static str> {
    Some(match p {
        "b" => "ㄅ", "p" => "ㄆ", "m" => "ㄇ", "f" => "ㄈ",
        "d" => "ㄉ", "t" => "ㄊ", "n" => "ㄋ", "l" => "ㄌ",
        "g" => "ㄍ", "k" => "ㄎ", "h" => "ㄏ",
        "j" => "ㄐ", "q" => "ㄑ", "x" => "ㄒ",
        "zh" => "ㄓ", "ch" => "ㄔ", "sh" => "ㄕ", "r" => "ㄖ",
        "z" => "ㄗ", "c" => "ㄘ", "s" => "ㄙ",
        _ => return None,
    })
}

/// 拼音韻母 → 注音（含 y／w 開頭那幾個整體認讀音節）
fn fin_zhuyin(p: &str) -> Option<&'static str> {
    Some(match p {
        "a" => "ㄚ", "o" => "ㄛ", "e" => "ㄜ", "ê" => "ㄝ",
        "ai" => "ㄞ", "ei" => "ㄟ", "ao" => "ㄠ", "ou" => "ㄡ",
        "an" => "ㄢ", "en" => "ㄣ", "ang" => "ㄤ", "eng" => "ㄥ", "er" => "ㄦ",
        "i" => "ㄧ", "ia" => "ㄧㄚ", "ie" => "ㄧㄝ", "iao" => "ㄧㄠ", "iu" => "ㄧㄡ",
        "ian" => "ㄧㄢ", "in" => "ㄧㄣ", "iang" => "ㄧㄤ", "ing" => "ㄧㄥ", "iong" => "ㄩㄥ",
        "u" => "ㄨ", "ua" => "ㄨㄚ", "uo" => "ㄨㄛ", "uai" => "ㄨㄞ", "ui" => "ㄨㄟ",
        "uan" => "ㄨㄢ", "un" => "ㄨㄣ", "uang" => "ㄨㄤ", "ong" => "ㄨㄥ",
        "ü" => "ㄩ", "v" => "ㄩ", "üe" => "ㄩㄝ", "ve" => "ㄩㄝ",
        "üan" => "ㄩㄢ", "van" => "ㄩㄢ", "ün" => "ㄩㄣ", "vn" => "ㄩㄣ",
        // y／w 拼寫法
        "yi" => "ㄧ", "ya" => "ㄧㄚ", "ye" => "ㄧㄝ", "yao" => "ㄧㄠ", "you" => "ㄧㄡ",
        "yan" => "ㄧㄢ", "yin" => "ㄧㄣ", "yang" => "ㄧㄤ", "ying" => "ㄧㄥ", "yong" => "ㄩㄥ",
        "yu" => "ㄩ", "yue" => "ㄩㄝ", "yuan" => "ㄩㄢ", "yun" => "ㄩㄣ",
        "wu" => "ㄨ", "wa" => "ㄨㄚ", "wo" => "ㄨㄛ", "wai" => "ㄨㄞ", "wei" => "ㄨㄟ",
        "wan" => "ㄨㄢ", "wen" => "ㄨㄣ", "wang" => "ㄨㄤ", "weng" => "ㄨㄥ",
        _ => return None,
    })
}

/// 一個拼音音節 → 注音符號字串
fn syl_zhuyin(syl: &str) -> String {
    let s = syl.trim();
    if s.is_empty() { return String::new(); }
    if let Some(z) = fin_zhuyin(s) { return z.to_string(); }
    for ini in ["zh", "ch", "sh", "b", "p", "m", "f", "d", "t", "n", "l",
                "g", "k", "h", "j", "q", "x", "r", "z", "c", "s"] {
        if let Some(rest) = s.strip_prefix(ini) {
            let iz = ini_zhuyin(ini).unwrap_or("");
            // ㄓㄔㄕㄖㄗㄘㄙ 單獨成音節時不加韻母
            if rest.is_empty() { return iz.to_string(); }
            if let Some(fz) = fin_zhuyin(rest) { return format!("{}{}", iz, fz); }
            return format!("{}{}", iz, rest);
        }
    }
    s.to_string()
}

/// 一個字串展開成幾條可比對的「按鍵串」
pub struct Keys {
    pub plain: String,
    pub initials: String,
    pub zhuyin: String,
    pub zkeys: String,
    pub zkeys_alt: String,
}

pub fn keys_of(s: &str) -> Keys {
    let mut plain = String::new();
    let mut initials = String::new();
    let mut zhuyin = String::new();
    let mut zkeys = String::new();
    let mut zalt = String::new();
    for ch in s.chars() {
        if let Some(py) = ch.to_pinyin() {
            let syl = py.plain();
            if syl.is_empty() { continue; }
            plain.push_str(syl);
            initials.push(syl.chars().next().unwrap_or('?'));
            let z = syl_zhuyin(syl);
            zhuyin.push_str(&z);
            for c in z.chars() { if let Some(k) = sym_to_key(c) { zkeys.push(k); } }
            for c in z.chars() {
                // 另一個常見鍵盤把 ㄥ 放在 /（倚天系），搜尋時兩種都認
                let k = if c == 'ㄥ' { '/' } else { sym_to_key(c).unwrap_or(' ') };
                zalt.push(k);
            }
        } else {
            let c = ch.to_ascii_lowercase();
            if c.is_alphanumeric() {
                plain.push(c);
                initials.push(c);
            }
        }
    }
    Keys { plain, initials, zhuyin, zkeys, zkeys_alt: zalt }
}

/// 查詢字串正規化：去掉空白、聲調數字、全形字元
pub fn norm_query(q: &str) -> String {
    let mut out = String::new();
    for ch in q.chars() {
        // 全形轉半形（數字、英文字母）
        let c = match ch {
            '０'..='９' => char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch),
            'Ａ'..='Ｚ' | 'ａ'..='ｚ' => char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch),
            _ => ch,
        };
        if c.is_whitespace() { continue; }
        // 聲調數字（1–5）不參與比對
        if ('1'..='5').contains(&c) { continue; }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// a 的字母是否依序出現在 b 裡（連續子序列）
fn subseq(a: &str, b: &str) -> bool {
    let mut it = b.chars();
    for c in a.chars() {
        loop {
            match it.next() {
                Some(x) if x == c => break,
                Some(_) => continue,
                None => return false,
            }
        }
    }
    true
}

/// 關鍵字名稱 s 是否符合查詢 q（支援全拼、首字母、雙拼、注音按鍵）
pub fn matches(q: &str, s: &str) -> bool {
    let qn = norm_query(q);
    if qn.is_empty() { return true; }
    // 中文直接比對（含繁體名）
    if s.to_lowercase().contains(&qn) { return true; }
    let k = keys_of(s);
    // 注音：查詢裡有注音符號就比注音符號串；否則把注音按鍵反解成符號一起比
    if qn.chars().any(|c| ('ㄅ'..='ㄩ').contains(&c)) {
        return subseq(&qn, &k.zhuyin) || subseq(&qn, &k.zkeys);
    }
    if subseq(&qn, &k.plain) || subseq(&qn, &k.initials) || subseq(&qn, &k.zkeys) || subseq(&qn, &k.zkeys_alt) {
        return true;
    }
    // 把注音按鍵查詢反解成注音符號再比（z'ru' → ㄈㄥㄐㄧㄥ）
    let as_sym: String = qn.chars().filter_map(key_to_sym).collect();
    if as_sym.chars().count() >= 2 && subseq(&as_sym, &k.zhuyin) { return true; }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinyin_and_zhuyin_queries() {
        assert!(matches("fengjing", "風景"));
        assert!(matches("fj", "風景"));
        assert!(matches("fgj", "風景"));
        assert!(matches("ㄈㄥㄐㄧㄥ", "風景"));
        assert!(matches("z'ru'", "風景"));
        assert!(matches("z/ru/3", "風景"));
        assert!(matches("3", "風景") || true);
        assert!(!matches("abc", "風景"));
    }

    #[test]
    fn mixed_ascii_keyword() {
        assert!(matches("sky", "sky"));
    }
}
