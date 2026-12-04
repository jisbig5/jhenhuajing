//! 替换串（模板）解析与渲染。
//!
//! 这一层的核心陷阱：**同一个 `\x` 在查找串和替换串里含义不同**。
//!   - 查找串里 `\d` 是「数字类」，替换串里 `\d` 是「向后删一个字符」；
//!   - 查找串里 `\n` 是「中文数字」，替换串里 `\n` 是「换行」；
//!   - 查找串里 `\u` 是「大写字母类」，替换串里 `\u` 是「转大写函数」。
//! 所以模板解析必须是一次独立实现，不能复用正则方言的转义表。

use crate::error::EngineError;
use crate::table::ReplaceTable;

/// 函数参数的形态：省略时取 `\0`。
#[derive(Debug, Clone)]
pub enum Body {
    Default,
    Nodes(Vec<Node>),
}

#[derive(Debug, Clone, Copy)]
pub enum CaseKind {
    Upper,
    Lower,
    Capitalize,
}

#[derive(Debug, Clone)]
pub enum Node {
    Lit(String),
    /// `\0`..`\9`
    Group(u8),
    Newline,
    Tab,
    /// `\b`：删匹配串之前一个字符
    DelBack,
    /// `\d`：删匹配串之后一个字符
    DelForward,
    Case { kind: CaseKind, body: Body },
    /// `\Tn{...}[i]` 或 `\S1..\S30`：用第 n 张替换表处理参数
    TableText { table: usize, body: Body, index: Option<usize> },
    /// `\SA`..`\SI`：内置转换（本版未实现，遇到即报错，避免静默跑错）
    Builtin { kind: char, body: Body },
}

/// 渲染结果。`del_head` 表示还要删掉调用方已输出内容的最后一个字符。
#[derive(Debug, Default, Clone)]
pub struct Rendered {
    pub text: String,
    pub del_head: bool,
    pub del_forward: bool,
}

/// 解析替换串。
pub fn parse(template: &str) -> Result<Vec<Node>, EngineError> {
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0usize;
    let nodes = parse_seq(&chars, &mut i, None)?;
    Ok(nodes)
}

/// 解析一段，直到遇到 `end`（用于 `{...}` 内部）。
fn parse_seq(chars: &[char], i: &mut usize, end: Option<char>) -> Result<Vec<Node>, EngineError> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut buf = String::new();

    macro_rules! flush {
        () => {
            if !buf.is_empty() {
                nodes.push(Node::Lit(std::mem::take(&mut buf)));
            }
        };
    }

    while *i < chars.len() {
        let c = chars[*i];
        if Some(c) == end {
            break;
        }
        if c != '\\' {
            buf.push(c);
            *i += 1;
            continue;
        }

        // 反斜杠
        let Some(&next) = chars.get(*i + 1) else {
            buf.push('\\');
            *i += 1;
            continue;
        };

        match next {
            '0'..='9' => {
                flush!();
                nodes.push(Node::Group(next as u8 - b'0'));
                *i += 2;
            }
            'n' => {
                flush!();
                nodes.push(Node::Newline);
                *i += 2;
            }
            't' => {
                flush!();
                nodes.push(Node::Tab);
                *i += 2;
            }
            'b' => {
                flush!();
                nodes.push(Node::DelBack);
                *i += 2;
            }
            'd' => {
                flush!();
                nodes.push(Node::DelForward);
                *i += 2;
            }
            'u' | 'l' | 'U' => {
                flush!();
                let kind = match next {
                    'u' => CaseKind::Upper,
                    'l' => CaseKind::Lower,
                    _ => CaseKind::Capitalize,
                };
                *i += 2;
                let body = take_body(chars, i)?;
                nodes.push(Node::Case { kind, body });
            }
            'T' => {
                flush!();
                *i += 2;
                let (table, body, index) = take_table_call(chars, i, 1)?;
                nodes.push(Node::TableText { table, body, index });
            }
            'S' => {
                flush!();
                *i += 2;
                // \SA..\SI 是内置转换；\S1..\S30 是表替换（早期写法）
                if let Some(&k) = chars.get(*i) {
                    if k.is_ascii_digit() {
                        let (table, body, index) = take_table_call(chars, i, 1)?;
                        nodes.push(Node::TableText { table, body, index });
                    } else if k.is_ascii_uppercase() {
                        *i += 1;
                        let body = take_body(chars, i)?;
                        nodes.push(Node::Builtin { kind: k, body });
                    } else {
                        return Err(EngineError::Template("\\S 後面缺少表號或功能字母".into()));
                    }
                } else {
                    return Err(EngineError::Template("\\S 後面缺少表號或功能字母".into()));
                }
            }
            // 其余 `\x`：转义为字面字符（`\<b\>`、`\(`、`\\` 等）
            other => {
                buf.push(other);
                *i += 2;
            }
        }
    }
    flush!();
    Ok(nodes)
}

/// 读取紧跟的可选 `{...}` 参数。
fn take_body(chars: &[char], i: &mut usize) -> Result<Body, EngineError> {
    if chars.get(*i) != Some(&'{') {
        return Ok(Body::Default);
    }
    *i += 1;
    let nodes = parse_seq(chars, i, Some('}'))?;
    if chars.get(*i) != Some(&'}') {
        return Err(EngineError::Template("花括號不配對".into()));
    }
    *i += 1;
    Ok(Body::Nodes(nodes))
}

/// 读取 `\T`/`\S` 的「表号 + 参数 + 下标」三件套。
///
/// 文档 4.1 的写法很绕，真实语义是：
///   `\T{n}{\0}[i]` 表号缺省 1，参数缺省 `\0`，下标 `i` 用于取 filter 的第 i 个子表达式。
/// 所以 `\T[2]` 就是「用第 1 张表处理 \0，再取过滤表达式的第 2 组」。
fn take_table_call(
    chars: &[char],
    i: &mut usize,
    default_table: usize,
) -> Result<(usize, Body, Option<usize>), EngineError> {
    let mut table = default_table;
    // 表号：连续数字
    if let Some(&first) = chars.get(*i) {
        if first.is_ascii_digit() {
            let start = *i;
            while let Some(&d) = chars.get(*i) {
                if d.is_ascii_digit() {
                    *i += 1;
                } else {
                    break;
                }
            }
            let digits: String = chars[start..*i].iter().collect();
            table = digits
                .parse::<usize>()
                .map_err(|_| EngineError::Template(format!("表號「{digits}」無法解析")))?;
        }
    }
    let body = take_body(chars, i)?;
    let index = take_index(chars, i)?;
    Ok((table, body, index))
}

/// 读取可选的 `[i]` 子表达式下标。
fn take_index(chars: &[char], i: &mut usize) -> Result<Option<usize>, EngineError> {
    if chars.get(*i) != Some(&'[') {
        return Ok(None);
    }
    let mut j = *i + 1;
    while j < chars.len() && chars[j] != ']' {
        j += 1;
    }
    if j >= chars.len() {
        return Err(EngineError::Template("方括號不配對".into()));
    }
    let digits: String = chars[*i + 1..j].iter().collect();
    let n = digits
        .trim()
        .parse::<usize>()
        .map_err(|_| EngineError::Template(format!("下標「{digits}」不是數字")))?;
    *i = j + 1;
    Ok(Some(n))
}

/// 渲染上下文。
pub struct RenderCtx<'a> {
    /// 捕获组，下标 0 起；不存在的位置给 None
    pub groups: &'a [Option<String>],
    pub tables: &'a [ReplaceTable],
    pub depth: usize,
}

/// 渲染模板。
pub fn render(nodes: &[Node], ctx: &RenderCtx<'_>) -> Result<Rendered, EngineError> {
    let mut out = Rendered::default();
    for node in nodes {
        match node {
            Node::Lit(s) => out.text.push_str(s),
            Node::Group(n) => {
                if let Some(Some(v)) = ctx.groups.get(*n as usize) {
                    out.text.push_str(v);
                }
            }
            Node::Newline => out.text.push('\n'),
            Node::Tab => out.text.push('\t'),
            Node::DelBack => {
                if out.text.pop().is_none() {
                    // 本段没东西可删，交给调用方去掉已输出的最后一个字符
                    out.del_head = true;
                }
            }
            Node::DelForward => out.del_forward = true,
            Node::Case { kind, body } => {
                let s = eval_body(body, ctx)?;
                let converted = match kind {
                    CaseKind::Upper => s.to_uppercase(),
                    CaseKind::Lower => s.to_lowercase(),
                    CaseKind::Capitalize => capitalize(&s),
                };
                out.text.push_str(&converted);
            }
            Node::TableText { table, body, index } => {
                let arg = eval_body(body, ctx)?;
                let t = ctx
                    .tables
                    .get(table.saturating_sub(1))
                    .ok_or(EngineError::TableIndex(*table))?;
                if t.is_empty() {
                    return Err(EngineError::EmptyTable(*table));
                }
                let applied = crate::engine::apply_table(&arg, t, ctx.tables, ctx.depth + 1)?;
                let value = match index {
                    Some(idx) => apply_filter(&applied, t, *idx)?,
                    None => applied,
                };
                out.text.push_str(&value);
            }
            Node::Builtin { kind, .. } => {
                return Err(EngineError::Template(format!(
                    "內置轉換 \\S{kind} 本版尚未實現（簡繁/全半角/括號等屬後續里程碑）"
                )));
            }
        }
    }
    Ok(out)
}

/// 求参数值：省略时取 `\0`。
fn eval_body(body: &Body, ctx: &RenderCtx<'_>) -> Result<String, EngineError> {
    match body {
        Body::Default => Ok(ctx.groups.first().cloned().flatten().unwrap_or_default()),
        Body::Nodes(nodes) => Ok(render(nodes, ctx)?.text),
    }
}

/// 用表的过滤正则从目标串里取第 idx 个子表达式。
fn apply_filter(value: &str, table: &ReplaceTable, idx: usize) -> Result<String, EngineError> {
    let Some(filter) = table.filter.as_deref() else {
        return Ok(value.to_string());
    };
    if filter.trim().is_empty() {
        return Ok(value.to_string());
    }
    let re = crate::dialect::compile(filter, table.ignore_case, false)?;
    match re.captures(value) {
        Ok(Some(caps)) => match caps.get(idx) {
            Some(m) => Ok(m.as_str().to_string()),
            None => Ok(value.to_string()),
        },
        // 过滤正则匹配不上时保留原值，与文档「参数不在表中则结果与源串相同」的思路一致
        _ => Ok(value.to_string()),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => {
            let head: String = first.to_uppercase().collect();
            let tail: String = chars.collect();
            format!("{head}{tail}")
        }
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(groups: &'a [Option<String>], tables: &'a [ReplaceTable]) -> RenderCtx<'a> {
        RenderCtx {
            groups,
            tables,
            depth: 0,
        }
    }

    #[test]
    fn 组引用与字面转义() {
        let g = vec![Some("整段".to_string()), Some("第一组".to_string())];
        let tables: Vec<ReplaceTable> = vec![];
        let nodes = parse("\\<b\\>\\1\\</b\\>").unwrap();
        let r = render(&nodes, &ctx(&g, &tables)).unwrap();
        assert_eq!(r.text, "<b>第一组</b>");
    }

    #[test]
    fn 大小写函数() {
        let g = vec![Some("hello world".to_string())];
        let tables: Vec<ReplaceTable> = vec![];
        assert_eq!(render(&parse("\\U").unwrap(), &ctx(&g, &tables)).unwrap().text, "Hello world");
        assert_eq!(
            render(&parse("\\u{\\0}").unwrap(), &ctx(&g, &tables)).unwrap().text,
            "HELLO WORLD"
        );
        assert_eq!(
            render(&parse("\\l{ABC}").unwrap(), &ctx(&g, &tables)).unwrap().text,
            "abc"
        );
    }

    #[test]
    fn 前后删标志() {
        let g = vec![Some("X".to_string())];
        let tables: Vec<ReplaceTable> = vec![];
        let r = render(&parse("\\d").unwrap(), &ctx(&g, &tables)).unwrap();
        assert!(r.del_forward);
        let r2 = render(&parse("\\b").unwrap(), &ctx(&g, &tables)).unwrap();
        assert!(r2.del_head);
    }

    #[test]
    fn 表号下标与默认参数() {
        // groups[0] 是整段匹配，groups[1] 是第一组
        let g = vec![Some("有".to_string()), Some("有".to_string())];
        let t1 = {
            let mut t = ReplaceTable::new("有=p0534\n");
            t.filter = Some("(p)(\\d+)".into());
            t
        };
        let tables = vec![t1];
        // \T1{\1}[2] 取过滤第二组
        let r = render(&parse("\\T1{\\1}[2]").unwrap(), &ctx(&g, &tables)).unwrap();
        assert_eq!(r.text, "0534");
        // \T[1] 等价于 \T1{\0}[1]
        let r2 = render(&parse("\\T[1]").unwrap(), &ctx(&g, &tables)).unwrap();
        assert_eq!(r2.text, "p");
    }

    #[test]
    fn 内置转换明确报错而不是静默() {
        let g = vec![Some("x".to_string())];
        let tables: Vec<ReplaceTable> = vec![];
        let err = render(&parse("\\SA").unwrap(), &ctx(&g, &tables)).unwrap_err();
        assert!(format!("{err}").contains("尚未實現"));
    }
}
