//! TextPro 正则方言 → fancy-regex 语法的翻译层。
//!
//! 为什么要这一层：TextPro 用的是 Henry Spencer 引擎经大量改造的方言，
//! 与 PCRE 有一批**同名不同义**的记号，直接喂给现代引擎会静默跑错：
//!
//!   `\b` 是「BIG5 字集」，不是词边界；
//!   `\A` 是「任意全角 ASCII」，不是串首；
//!   `\Z` 是「制表字符」，不是串尾；
//!   `\n` 是「中文数字」，不是换行；
//!   `\D` `\P` `\S` `\W` 全部是中文/符号字符类，不是反向类；
//!   `<` `>` 是词首词尾位置断言（且汉字恒为词首/词尾）；
//!   `{-n,m}` 是有错位上下限的懒惰量词。
//!
//! 所以凡是 `\` 后跟字母的，必须逐个查表改写，不能透传。

use std::sync::OnceLock;

use crate::error::EngineError;

/// 编译一个 TextPro 方言正则。
pub fn compile(pattern: &str, ignore_case: bool, line_mode: bool) -> Result<fancy_regex::Regex, EngineError> {
    let src = translate(pattern, ignore_case, line_mode);
    fancy_regex::Regex::new(&src).map_err(|e| EngineError::Regex {
        pattern: pattern.to_string(),
        detail: format!("{e} / 翻譯後為 {src}"),
    })
}

/// 方言串 → fancy-regex 串。
pub fn translate(input: &str, ignore_case: bool, line_mode: bool) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() + 16);
    let mut flags = String::new();
    if line_mode {
        flags.push('m');
    }
    if ignore_case {
        flags.push('i');
    }
    if !flags.is_empty() {
        out.push_str(&format!("(?{flags})"));
    }

    let mut i = 0usize;
    let mut in_class = false;
    while i < chars.len() {
        let c = chars[i];

        if in_class {
            match c {
                '\\' => match chars.get(i + 1).copied() {
                    Some('t') => {
                        out.push_str("\\t");
                        i += 2;
                    }
                    Some('e') => {
                        out.push_str("\\x{1B}");
                        i += 2;
                    }
                    // 字符集内必须转义才有意义的几个
                    Some(k @ (']' | '[' | '^' | '-' | '\\')) => {
                        out.push('\\');
                        out.push(k);
                        i += 2;
                    }
                    // 其余通配符在字符集内降级为普通字符（文档 2.3 明确如此）
                    Some(other) => {
                        out.push(other);
                        i += 2;
                    }
                    None => {
                        out.push('\\');
                        i += 1;
                    }
                },
                ']' => {
                    in_class = false;
                    out.push(']');
                    i += 1;
                }
                _ => {
                    out.push(c);
                    i += 1;
                }
            }
            continue;
        }

        match c {
            '\\' => i = emit_escape(&chars, i, &mut out),
            '[' => {
                in_class = true;
                out.push('[');
                i += 1;
                // 紧跟的 ^ 是取反，原样保留
                if chars.get(i) == Some(&'^') {
                    out.push('^');
                    i += 1;
                }
            }
            '<' => {
                // 词首：前一个字符不是 ASCII 词字符。汉字前恒成立（汉字不在该类中）
                out.push_str("(?<![A-Za-z0-9_])");
                i += 1;
            }
            '>' => {
                out.push_str("(?![A-Za-z0-9_])");
                i += 1;
            }
            '{' => i = emit_repeat(&chars, i, &mut out),
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// 处理 `\x` 与 `\~x`，返回新的扫描位置。
fn emit_escape(chars: &[char], i: usize, out: &mut String) -> usize {
    let Some(&next) = chars.get(i + 1) else {
        out.push('\\');
        return i + 1;
    };

    if next == '~' {
        let Some(&kind) = chars.get(i + 2) else {
            out.push_str("\\\\~");
            return i + 2;
        };
        out.push_str(&negated_class(kind));
        return i + 3;
    }

    match next {
        // 半角类通配符
        'a' | 'd' | 'h' | 'l' | 'o' | 'p' | 's' | 'u' | 'w' | 'x' => {
            out.push_str(&half_class(next));
        }
        // 全角 / 中文类通配符（含与 PCRE 同名不同义的 b A Z n N D P S）
        'f' | 'A' | 'b' | 'c' | 'D' | 'g' | 'G' | 'j' | 'J' | 'k' | 'm' | 'n' | 'N' | 'P'
        | 'r' | 'R' | 'S' | 'T' | 'V' | 'y' | 'Y' | 'Z' => {
            out.push_str(&full_class(next));
        }
        't' => out.push_str("\\t"),
        'e' => out.push_str("\\x{1B}"),
        // 反向引用 \1..\9 原样交给 fancy-regex
        '1'..='9' => {
            out.push('\\');
            out.push(next);
        }
        // `\(` `\{` `\<` 等：字面化
        _ => {
            out.push('\\');
            out.push(next);
        }
    }
    i + 2
}

/// 半角向的字符类。
fn half_class(k: char) -> String {
    match k {
        'a' => "[A-Za-z]".into(),
        'd' => "[0-9]".into(),
        'h' => "[A-Za-z_]".into(),
        'l' => "[a-z]".into(),
        'o' => "[0-7]".into(),
        'p' => "[!-/:-@\\[-`{-~]".into(),
        's' => "[ \\t]".into(),
        'u' => "[A-Z]".into(),
        'w' => "[A-Za-z0-9_]".into(),
        'x' => "[0-9A-Fa-f]".into(),
        _ => unreachable!(),
    }
}

/// 全角 / 中文向的字符类。
fn full_class(k: char) -> String {
    match k {
        // 除 ASCII 外的任意全角字符
        'f' => "[^\\x00-\\x7F]".into(),
        // 任意全角 ASCII（全角字母、数字、标点、全角空格）
        'A' => "[\\x{FF01}-\\x{FF5E}\\x{3000}]".into(),
        // BIG5 字集
        'b' => legacy_class(true).to_string(),
        // 汉字
        'c' => "\\p{Han}".into(),
        // 地支
        'D' => "[子醜寅卯辰巳午未申酉戌亥]".into(),
        // GBK 字集
        'g' => legacy_class(false).to_string(),
        // 大写希腊
        'G' => "[\\x{0391}-\\x{03A9}]".into(),
        // 片假名 / 平假名
        'j' => "[\\x{30A1}-\\x{30FA}\\x{30FD}-\\x{30FF}]".into(),
        'J' => "[\\x{3041}-\\x{3096}]".into(),
        // 小写希腊
        'k' => "[\\x{03B1}-\\x{03C9}]".into(),
        // 数学符号
        'm' => "[\\x{2200}-\\x{22FF}]".into(),
        // 中文小写数字
        'n' => "[一二三四五六七八九十百千萬億零壹貳叄肆伍陸柒捌玖拾佰仟兩兩]".into(),
        // 中文大写数字（changes.txt 已补齐 廿卅○万億）
        'N' => "[零壹貳叄肆伍陸柒捌玖拾佰仟萬萬億兆吉京廿卅○]".into(),
        // 全角标点
        'P' => "[\\x{3000}-\\x{303F}\\x{FF01}-\\x{FF5E}]".into(),
        'r' => "[\\x{0430}-\\x{044F}]".into(),
        'R' => "[\\x{0410}-\\x{042F}]".into(),
        // 罗马数字 + 带点/括号/圆圈序号
        'S' => "[\\x{2160}-\\x{217F}\\x{2460}-\\x{24FF}\\x{2488}-\\x{249B}\\x{3220}-\\x{3229}]".into(),
        // 天干
        'T' => "[甲乙丙丁戊己庚辛壬癸]".into(),
        // 竖排标点
        'V' => "[\\x{FE10}-\\x{FE19}\\x{FE30}-\\x{FE4F}]".into(),
        // 拼音 / 注音
        'y' => "[a-zA-Zāáǎàēéěèīíǐìōóǒòūúǔùǖǘǚǜüêɑü]".into(),
        'Y' => "[\\x{3105}-\\x{3129}]".into(),
        // 制表字符
        'Z' => "[\\x{2500}-\\x{257F}]".into(),
        _ => unreachable!(),
    }
}

/// `\~x` 的补集。
fn negated_class(k: char) -> String {
    match k {
        'a' => "[^A-Za-z]".into(),
        'd' => "[^0-9]".into(),
        // 除字母外的任意半角或全角字符
        'f' => "[\\x00-\\x7F]".into(),
        'h' => "[^A-Za-z_]".into(),
        'l' => "[^a-z]".into(),
        'o' => "[^0-7]".into(),
        'p' => "[^!-/:-@\\[-`{-~]".into(),
        's' => "[^ \\t]".into(),
        'u' => "[^A-Z]".into(),
        'w' => "[^A-Za-z0-9_]".into(),
        'x' => "[^0-9A-Fa-f]".into(),
        'b' => format!("[^{}]", strip_outer(&legacy_class(true))),
        'g' => format!("[^{}]", strip_outer(&legacy_class(false))),
        // 除汉字外的任意全角字符 = 全角 ∩ 非汉字
        'c' => "[[^\\x00-\\x7F]&&[^\\p{Han}]]".into(),
        _ => format!("[^{}]", strip_outer(&full_class(k))),
    }
}

fn strip_outer(class: &str) -> &str {
    let s = class.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    match s {
        Some(inner) if !inner.starts_with('^') => inner,
        _ => class,
    }
}

/// BIG5 / GBK 可编码字符集，惰性生成后缓存。
/// 用 encoding_rs 逐码点试编码，比手抄码表可靠。
fn legacy_class(big5: bool) -> &'static str {
    static BIG5_CLASS: OnceLock<String> = OnceLock::new();
    static GBK_CLASS: OnceLock<String> = OnceLock::new();
    if big5 {
        BIG5_CLASS.get_or_init(|| build_legacy_class(encoding_rs::BIG5))
    } else {
        GBK_CLASS.get_or_init(|| build_legacy_class(encoding_rs::GBK))
    }
}

fn build_legacy_class(enc: &'static encoding_rs::Encoding) -> String {
    // 只扫 CJK 与全角区，够覆盖，且避免遍历整个 Unicode 造成启动卡顿
    let spans: [(u32, u32); 5] = [
        (0x2E80, 0x2FDF),
        (0x3000, 0x33FF),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xF900, 0xFAFF),
    ];
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut cur: Option<(u32, u32)> = None;
    for (lo, hi) in spans {
        for cp in lo..=hi {
            let Some(ch) = char::from_u32(cp) else {
                continue;
            };
            let s = ch.to_string();
            let (_, _, unmappable) = enc.encode(&s);
            if unmappable {
                if let Some((a, b)) = cur.take() {
                    ranges.push((a, b));
                }
                continue;
            }
            match cur {
                Some((a, b)) if b + 1 == cp => cur = Some((a, cp)),
                Some((a, b)) => {
                    ranges.push((a, b));
                    cur = Some((cp, cp));
                }
                None => cur = Some((cp, cp)),
            }
        }
        if let Some((a, b)) = cur.take() {
            ranges.push((a, b));
        }
    }
    let mut out = String::from("[");
    for (a, b) in ranges {
        if a == b {
            out.push_str(&format!("\\x{{{a:X}}}"));
        } else {
            out.push_str(&format!("\\x{{{a:X}}}-\\x{{{b:X}}}"));
        }
    }
    out.push(']');
    out
}

/// 处理 `{...}` 重复指示符，返回新的扫描位置。
fn emit_repeat(chars: &[char], i: usize, out: &mut String) -> usize {
    let mut j = i + 1;
    while j < chars.len() && chars[j] != '}' {
        j += 1;
    }
    if j >= chars.len() {
        out.push('{');
        return i + 1;
    }
    let body: String = chars[i + 1..j].iter().collect();
    match convert_repeat(&body) {
        Some(converted) => {
            out.push_str(&converted);
            j + 1
        }
        None => {
            // 不是合法的量词，按字面保留
            out.push('{');
            out.push_str(&body);
            out.push('}');
            j + 1
        }
    }
}

fn convert_repeat(body: &str) -> Option<String> {
    let b = body.trim();
    let is_num = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if b.is_empty() {
        return Some("*".into()); // {} 等价 *
    }
    if let Some(rest) = b.strip_prefix('-') {
        // 懒惰 + 上下限互换
        if rest.is_empty() {
            return Some("*?".into());
        }
        if let Some((n, m)) = rest.split_once(',') {
            return match (is_num(n), is_num(m), n.is_empty(), m.is_empty()) {
                (true, true, _, _) => {
                    let (a, b2) = (n.parse::<u64>().ok()?, m.parse::<u64>().ok()?);
                    let (lo, hi) = if a <= b2 { (a, b2) } else { (b2, a) };
                    Some(format!("{{{lo},{hi}}}?"))
                }
                (true, false, _, true) => Some(format!("{{{}}}?", n.parse::<u64>().ok()?)),
                (false, true, true, _) => Some(format!("{{0,{}}}?", m.parse::<u64>().ok()?)),
                _ => None,
            };
        }
        if is_num(rest) {
            return Some(format!("{{{}}}?", rest.parse::<u64>().ok()?));
        }
        return None;
    }
    if let Some((n, m)) = b.split_once(',') {
        return match (is_num(n), is_num(m), n.is_empty(), m.is_empty()) {
            (true, true, _, _) => {
                let (a, b2) = (n.parse::<u64>().ok()?, m.parse::<u64>().ok()?);
                let (lo, hi) = if a <= b2 { (a, b2) } else { (b2, a) };
                Some(format!("{{{lo},{hi}}}"))
            }
            (true, false, _, true) => Some(format!("{{{},}}", n.parse::<u64>().ok()?)),
            (false, true, true, _) => Some(format!("{{0,{}}}", m.parse::<u64>().ok()?)),
            _ => None,
        };
    }
    if is_num(b) {
        return Some(format!("{{{}}}", b.parse::<u64>().ok()?));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 词首词尾翻译成位置断言() {
        let s = translate("<\\a+>", false, true);
        assert!(s.contains("(?<![A-Za-z0-9_])"));
        assert!(s.contains("(?![A-Za-z0-9_])"));
        assert!(fancy_regex::Regex::new(&s).is_ok());
    }

    #[test]
    fn 中文通配符不撞车() {
        // \b 必须是 BIG5 字集，绝不能落成词边界
        let s = translate("\\b", false, true);
        assert!(s.contains("\\x{"), "\\b 未翻譯成字符類: {s}");
        assert!(!s.contains("\\b"), "\\b 被透傳成詞邊界: {s}");
    }

    #[test]
    fn 懒惰量词与错位上下限() {
        // convert_repeat 收的是花括号「内部」的内容
        assert_eq!(convert_repeat("-"), Some("*?".into()));
        assert_eq!(convert_repeat("-2,5"), Some("{2,5}?".into()));
        assert_eq!(convert_repeat("5,2"), Some("{2,5}".into()));
        assert_eq!(convert_repeat(",3"), Some("{0,3}".into()));
        assert_eq!(convert_repeat(""), Some("*".into()));
        assert_eq!(convert_repeat("abc"), None);
        // 整串形态也验一遍，确保 emit_repeat 的切片口径一致
        assert_eq!(translate("a{-2,5}b", false, true), "(?m)a{2,5}?b");
        assert_eq!(translate("a{}b", false, true), "(?m)a*b");
    }

    #[test]
    fn 字符集内通配符降级为普通字符() {
        let s = translate("[\\d]", false, true);
        assert_eq!(s, "(?m)[d]");
    }

    #[test]
    fn 汉字类可编译() {
        let re = compile("\\c+", false, true).unwrap();
        assert!(re.is_match("漢字abc").unwrap());
    }

    #[test]
    fn 反向引用保留() {
        let re = compile("(\\c)\\1", false, true).unwrap();
        assert!(re.is_match("哈哈").unwrap());
        assert!(!re.is_match("哈嘻").unwrap());
    }
}
