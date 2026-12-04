//! 自定义替换表：数据模型、行式语法解析、原样保存。
//!
//! 语法（源自 RegExp.chm 第 4 章）：
//!   - 每行 `源串=目标串`，分隔符是半角 `=`；
//!   - 源串或目标串里要出现 `=`，写成 `\=`；要出现 `\`，写成 `\\`；
//!   - 行首为 `#` 或 `%` 的行是注释，不参与替换；
//!   - 空行忽略；
//!   - 每张表最多 50 张（由表集管理），正则表达式中可引用 0~50 号。

use std::cell::OnceCell;
use std::path::PathBuf;

/// 单条替换关系。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableEntry {
    /// 源串（已解 `\=`、`\\` 两种结构性转义）
    pub from: String,
    /// 目标串/模板（已解 `\=`、`\\`，其余 `\x` 原样留给模板引擎）
    pub to: String,
    /// 在表文件中的行号（从 1 起），用于报错定位
    pub line_no: usize,
}

/// 一张自定义替换表。
#[derive(Clone, Debug, Default)]
pub struct ReplaceTable {
    /// 显示名；为空时界面用「自定义替换n」
    pub name: Option<String>,
    /// 表内容原文（唯一真相，便于原样保存与编辑）
    raw: String,
    /// 懒解析缓存：只在真的用到这张表时才做一次
    parsed: OnceCell<Vec<TableEntry>>,
    /// 过滤正则：作用于目标串，`\T{...}[n]` 用它取第 n 个子表达式
    pub filter: Option<String>,
    /// 整表按正则表达式解释（逐条链式应用）
    pub regex_mode: bool,
    /// 整词匹配：仅当匹配位置两侧都不邻接 ASCII 词字符时生效
    pub whole_word: bool,
    /// 解释目标串里的 \n \t \\ 等转义符
    pub interpret_escape: bool,
    /// 忽略大小写（仅对 ASCII 有效）
    pub ignore_case: bool,
    /// 来源文件
    pub source_path: Option<PathBuf>,
    /// 是否被改过而尚未落盘
    pub dirty: bool,
}

impl ReplaceTable {
    pub fn new(raw: impl Into<String>) -> Self {
        let mut t = Self::default();
        t.raw = raw.into();
        t
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// 替换原文（同时让解析缓存失效）。
    pub fn set_raw(&mut self, raw: String) {
        self.raw = raw;
        self.parsed = OnceCell::new();
        self.dirty = true;
    }

    /// 已解析的替换条目（懒加载 + 缓存）。
    pub fn entries(&self) -> &[TableEntry] {
        self.parsed.get_or_init(|| parse_entries(&self.raw))
    }

    /// 有效条目数（不含注释与空行）
    pub fn entry_count(&self) -> usize {
        self.entries().len()
    }

    /// 界面显示名：未命名时退回「自定义替换n」。
    pub fn display_name(&self, index_1based: usize) -> String {
        match self.name.as_deref() {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => format!("自定義替換{}", index_1based),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.raw.trim().is_empty()
    }

    /// 从文件装载（按需探测编码：先严格 UTF-8，失败退回 GB18030）。
    pub fn load_from_path(path: &std::path::Path, index_1based: usize) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        // TextPro 的 tables\*.tab 是它自己的二進位對照表，檔頭是 "TEXTPRO" 簽名，
        // 一種是 ASCII，一種是 UTF-16LE（54 00 45 00 58 00 ...）。
        // 硬當「源串=目標串」文字解析只會抽出幾條亂碼，所以直接擋掉並說清楚。
        if is_textpro_binary(&bytes) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "這是 TextPro 內部的二進位對照表（tables\\*.tab），不是自定義替換表；請改載入純文字表",
            ));
        }
        let text = decode_text(&bytes);
        let mut t = Self::new(text);
        t.source_path = Some(path.to_path_buf());
        if t.name.is_none() {
            t.name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .filter(|s| !s.is_empty());
        }
        let _ = index_1based;
        Ok(t)
    }
}

/// TextPro 二進位表的簽名偵測：ASCII 檔頭，或 UTF-16LE 檔頭（54 00 45 00 ...）。
fn is_textpro_binary(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"TEXTPRO") {
        return true;
    }
    const SIG16: [u8; 14] = [
        0x54, 0x00, 0x45, 0x00, 0x58, 0x00, 0x54, 0x00, 0x50, 0x00, 0x52, 0x00, 0x4F, 0x00,
    ];
    bytes.len() >= SIG16.len() && bytes[..SIG16.len()] == SIG16
}

/// 严格 UTF-8 优先，不行再按 GB18030 解（TextPro 时代的表多是 GBK/BIG5 存盘）。
pub fn decode_text(bytes: &[u8]) -> String {
    let body = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };
    if let Ok(s) = std::str::from_utf8(body) {
        return s.to_string();
    }
    let (cow, _, _) = encoding_rs::GB18030.decode(body);
    cow.into_owned()
}

/// 解析表原文为条目列表。
pub fn parse_entries(raw: &str) -> Vec<TableEntry> {
    let mut out = Vec::new();
    for (i, line) in raw.lines().enumerate() {
        let line_no = i + 1;
        let trimmed = line.trim_start_matches('\u{feff}');
        let head = trimmed.trim_start();
        if head.is_empty() || head.starts_with('#') || head.starts_with('%') {
            continue;
        }
        let Some((from, to)) = split_entry(trimmed) else {
            continue;
        };
        out.push(TableEntry {
            from,
            to,
            line_no,
        });
    }
    out
}

/// 在第一个未被转义的 `=` 处切成两栏，并解掉 `\=` / `\\` 这两种结构性转义。
///
/// 注意这里只解结构性转义：`\<b\>`、`\n`、`\T` 这类语义转义要留给模板/正则层，
/// 提前吃掉会让 `\<b\>` 变成 `b`，也会让 `\T2{\1}` 失效。
fn split_entry(line: &str) -> Option<(String, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut idx = None;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2, // 跳过被转义的那个字符
            '=' => {
                idx = Some(i);
                break;
            }
            _ => i += 1,
        }
    }
    let eq = idx?;
    let left: String = chars[..eq].iter().collect();
    let right: String = chars[eq + 1..].iter().collect();
    Some((unescape_structural(&left), unescape_structural(&right)))
}

/// 只处理 `\=` 与 `\\`。
fn unescape_structural(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.peek() {
                Some('=') => {
                    chars.next();
                    out.push('=');
                }
                Some('\\') => {
                    chars.next();
                    out.push('\\');
                }
                _ => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// 保存时把单条内容重新按 `= ` 语法转义（保证 round-trip）。
pub fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '=' => out.push_str("\\="),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 拒收_textpro_二进位对照表() {
        // tables\*.tab 的两种真实档头：ASCII 与 UTF-16LE
        let ascii = b"TEXTPRO\x00rubbish".to_vec();
        let utf16: Vec<u8> = vec![
            0x54, 0x00, 0x45, 0x00, 0x58, 0x00, 0x54, 0x00, 0x50, 0x00, 0x52, 0x00, 0x4F, 0x00,
            0x99, 0x01,
        ];
        assert!(is_textpro_binary(&ascii));
        assert!(is_textpro_binary(&utf16));

        let dir = std::env::temp_dir();
        let p = dir.join("textpro_bin_probe.tab");
        std::fs::write(&p, &utf16).unwrap();
        let r = ReplaceTable::load_from_path(&p, 1);
        assert!(r.is_err(), "二进制表应当报错而不是被当成文字表");
        let _ = std::fs::remove_file(&p);

        // 正常文字表不能被误判
        assert!(!is_textpro_binary(b"\xEF\xBB\xBF\xE5\x94\x87=\xE8\x84\xA3"));
    }

    #[test]
    fn 解析基本行与注释() {
        let raw = "# 注释行\n中=zhong1\n国=guo2\n% 也是注释\n\n人=ren2\n";
        let e = parse_entries(raw);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].from, "中");
        assert_eq!(e[0].to, "zhong1");
        assert_eq!(e[0].line_no, 2);
        assert_eq!(e[2].line_no, 6);
    }

    #[test]
    fn 转义等号与反斜杠() {
        let raw = "a\\=b=x\\=y\nC:\\\\tmp=Z";
        let e = parse_entries(raw);
        assert_eq!(e[0].from, "a=b");
        assert_eq!(e[0].to, "x=y");
        assert_eq!(e[1].from, "C:\\tmp");
        assert_eq!(e[1].to, "Z");
    }

    #[test]
    fn 正则表行保留语义转义() {
        // 目标串里的 \<b\> 必须原样留下，交给模板层转成字面 <b>
        let raw = "^(　　\\T\\n、\\f+.*)=\\<b\\>\\1\\</b\\>";
        let e = parse_entries(raw);
        assert_eq!(e[0].from, "^(　　\\T\\n、\\f+.*)");
        assert_eq!(e[0].to, "\\<b\\>\\1\\</b\\>");
    }

    #[test]
    fn 保存转义可回环() {
        assert_eq!(escape_field("a=b"), "a\\=b");
        assert_eq!(escape_field("C:\\tmp"), "C:\\\\tmp");
    }

    #[test]
    fn 缺分隔符的行被忽略() {
        let e = parse_entries("没有等号的一行\n中=zhong\n");
        assert_eq!(e.len(), 1);
    }

    #[test]
    fn 懒解析只做一次且失效正确() {
        let mut t = ReplaceTable::new("中=zhong\n");
        assert_eq!(t.entries().len(), 1);
        t.set_raw("中=zhong\n国=guo\n".into());
        assert_eq!(t.entries().len(), 2);
        assert!(t.dirty);
    }
}
