//! 替换引擎：把一张表作用到一段文本上。
//!
//! 两种模式的分野（依据 changes.txt 修过的 bug 反推，不是猜的）：
//!
//! - **非正则表 = 单次扫描 + 最长匹配优先**。
//!   2010-05-09 那条「用户替换表，查找算法有问题，会吃掉字符（佛無有是事,有字会没有）」
//!   正是逐条 str::replace 造成短串先命中、把长串吃掉。改成单次扫描后，
//!   表里同时有「有」和「有為」时，「有為」优先，且替换结果不会再次被后续规则命中。
//!
//! - **正则表 = 逐条链式应用**。
//!   帮助文档 5.2 的 txt2table 三表，第二张表依赖第一张表已经插入的 `│`，
//!   第三张表又依赖第二张的 `┌┬┐`，链式关系是功能本身的一部分。

use std::collections::HashMap;

use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};

use crate::error::EngineError;
use crate::table::ReplaceTable;
use crate::template::{self, RenderCtx};

/// 表嵌套调用的最大深度，防止两张表互相引用把栈跑穿。
const MAX_DEPTH: usize = 8;

/// 把一张表作用到文本上。
pub fn apply_table(
    text: &str,
    table: &ReplaceTable,
    tables: &[ReplaceTable],
    depth: usize,
) -> Result<String, EngineError> {
    if depth > MAX_DEPTH {
        return Err(EngineError::TooDeep);
    }
    let entries = table.entries();
    if entries.is_empty() {
        return Ok(text.to_string());
    }
    if table.regex_mode {
        apply_regex_chain(text, table, tables, depth)
    } else {
        apply_literal(text, table, tables, depth)
    }
}

/// 字面模式：单次扫描、最长优先。
fn apply_literal(
    text: &str,
    table: &ReplaceTable,
    tables: &[ReplaceTable],
    depth: usize,
) -> Result<String, EngineError> {
    let entries = table.entries();

    // 源串可能带 \n \t 这类转义（由「解释转义符」选项控制）
    let prepared: Vec<String> = entries
        .iter()
        .map(|e| {
            if table.interpret_escape {
                unescape_text(&e.from)
            } else {
                e.from.clone()
            }
        })
        .collect();

    // 同一个源串出现多次时保留最先出现的那条，避免等长冲突
    let mut first_of: HashMap<&str, usize> = HashMap::new();
    for (idx, pat) in prepared.iter().enumerate() {
        first_of.entry(pat.as_str()).or_insert(idx);
    }
    let mut patterns: Vec<&str> = Vec::new();
    let mut entry_of: Vec<usize> = Vec::new();
    for (idx, pat) in prepared.iter().enumerate() {
        if pat.is_empty() {
            continue;
        }
        if first_of.get(pat.as_str()) == Some(&idx) {
            patterns.push(pat.as_str());
            entry_of.push(idx);
        }
    }
    if patterns.is_empty() {
        return Ok(text.to_string());
    }

    let ac = AhoCorasickBuilder::new()
        .match_kind(MatchKind::LeftmostLongest)
        .ascii_case_insensitive(table.ignore_case)
        .build(&patterns)
        .map_err(|e| EngineError::Template(format!("構建匹配器失敗：{e}")))?;

    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    let mut pending_skip = false;

    loop {
        // aho-corasick 1.x 没有 find_at，用「切片 + 偏移」等价实现；
        // pos 始终落在字符边界上，切片不会切断 UTF-8。
        let Some(m) = ac.find(&text[pos..]) else { break };
        let start = pos + m.start();
        let end = pos + m.end();

        if table.whole_word && !word_boundary_ok(text, start, end) {
            // 关键：整词不合格时，被跳过的这一段必须照样输出，
            // 否则 `a有b` 会变成 `b` —— 早期的版本就是在这里丢字。
            let next = skip_char_at(text, start);
            out.push_str(&text[pos..next]);
            pos = next;
            continue;
        }

        let from = if pending_skip {
            pending_skip = false;
            skip_char_at(text, pos)
        } else {
            pos
        };
        if start < from {
            pos = skip_char_at(text, start);
            continue;
        }
        out.push_str(&text[from..start]);

        let entry_idx = entry_of[m.pattern().as_usize()];
        let matched = &text[start..end];
        let groups = [Some(matched.to_string())];
        let rendered = render_entry(&entries[entry_idx].to, &groups, table, tables, depth)?;
        if rendered.del_head {
            out.pop();
        }
        out.push_str(&rendered.text);
        if rendered.del_forward {
            pending_skip = true;
        }
        pos = end;
    }

    if pending_skip {
        pos = skip_char_at(text, pos);
    }
    if pos < text.len() {
        out.push_str(&text[pos..]);
    }
    Ok(out)
}

/// 正则模式：逐条链式替换。
fn apply_regex_chain(
    text: &str,
    table: &ReplaceTable,
    tables: &[ReplaceTable],
    depth: usize,
) -> Result<String, EngineError> {
    let mut current = text.to_string();
    for entry in table.entries() {
        let pattern = if table.interpret_escape {
            unescape_text(&entry.from)
        } else {
            entry.from.clone()
        };
        let re = crate::dialect::compile(&pattern, table.ignore_case, true)?;

        let mut out = String::with_capacity(current.len());
        let mut last = 0usize;
        let mut pending_skip = false;
        for caps in re.captures_iter(&current) {
            let caps = caps?;
            let Some(m0) = caps.get(0) else { continue };
            let start = m0.start();
            let end = m0.end();

            let from = if pending_skip {
                pending_skip = false;
                skip_char_at(&current, last)
            } else {
                last
            };
            if start < from {
                continue;
            }
            out.push_str(&current[from..start]);

            let mut groups: Vec<Option<String>> = Vec::with_capacity(10);
            for i in 0..10 {
                groups.push(caps.get(i).map(|m| m.as_str().to_string()));
            }
            let rendered = render_entry(&entry.to, &groups, table, tables, depth)?;
            if rendered.del_head {
                out.pop();
            }
            out.push_str(&rendered.text);
            if rendered.del_forward {
                pending_skip = true;
            }
            last = end;
        }
        if pending_skip {
            last = skip_char_at(&current, last);
        }
        if last < current.len() {
            out.push_str(&current[last..]);
        }
        current = out;
    }
    Ok(current)
}

fn render_entry(
    template_text: &str,
    groups: &[Option<String>],
    _table: &ReplaceTable,
    tables: &[ReplaceTable],
    depth: usize,
) -> Result<template::Rendered, EngineError> {
    let nodes = template::parse(template_text)?;
    let ctx = RenderCtx {
        groups,
        tables,
        depth,
    };
    template::render(&nodes, &ctx)
}

/// TextPro 的「整词」：两侧都不邻接 ASCII 词字符（字母/数字/下划线）。
/// 汉字不在该类里，因此汉字永远构成边界 —— 与文档 2.1「汉字永远是词首」一致。
fn word_boundary_ok(text: &str, start: usize, end: usize) -> bool {
    let prev = text[..start].chars().next_back();
    let next = text[end..].chars().next();
    let is_word = |c: Option<char>| {
        c.map(|c| c.is_ascii_alphanumeric() || c == '_')
            .unwrap_or(false)
    };
    !is_word(prev) && !is_word(next)
}

fn skip_char_at(s: &str, pos: usize) -> usize {
    if pos >= s.len() {
        return s.len();
    }
    let mut idx = pos + 1;
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx.min(s.len())
}

/// 解释 \n \t \r \\ 这几种可打印转义（对应表的「解释转义符」选项）。
pub fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// 统计会命中多少处（供界面预览「将替换 N 处」）。
pub fn count_hits(text: &str, table: &ReplaceTable) -> usize {
    let entries = table.entries();
    if entries.is_empty() {
        return 0;
    }
    if table.regex_mode {
        let mut total = 0usize;
        let mut current = text.to_string();
        for entry in entries {
            let Ok(re) = crate::dialect::compile(&entry.from, table.ignore_case, true) else {
                continue;
            };
            total += re.find_iter(&current).filter_map(|m| m.ok()).count();
            current = re.replace_all(&current, "").to_string();
        }
        total
    } else {
        let patterns: Vec<String> = entries
            .iter()
            .map(|e| {
                if table.interpret_escape {
                    unescape_text(&e.from)
                } else {
                    e.from.clone()
                }
            })
            .filter(|p| !p.is_empty())
            .collect();
        if patterns.is_empty() {
            return 0;
        }
        let Ok(ac) = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .ascii_case_insensitive(table.ignore_case)
            .build(&patterns)
        else {
            return 0;
        };
        let mut n = 0usize;
        let mut pos = 0usize;
        while pos < text.len() {
            let Some(m) = ac.find(&text[pos..]) else { break };
            let s = pos + m.start();
            let e = pos + m.end();
            if table.whole_word && !word_boundary_ok(text, s, e) {
                pos = skip_char_at(text, s);
                continue;
            }
            n += 1;
            pos = if e > s { e } else { skip_char_at(text, s) };
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(raw: &str) -> ReplaceTable {
        ReplaceTable::new(raw)
    }

    #[test]
    fn 最长匹配不吃字() {
        // changes.txt 2010-05-09 的 bug 现场：佛無有是事
        let table = t("有=match\n有為=have\n");
        let tables = vec![table.clone()];
        let out = apply_table("佛無有是事", &table, &tables, 0).unwrap();
        // 「有」后面是「是」，不是「為」，所以应替换「有」
        assert_eq!(out, "佛無match是事");

        let table2 = t("有=match\n有為=have\n");
        let out2 = apply_table("有為法", &table2, &tables, 0).unwrap();
        assert_eq!(out2, "have法");
    }

    #[test]
    fn 替换结果不会被后续规则再命中() {
        let table = t("a=b\nb=c\n");
        let tables = vec![table.clone()];
        assert_eq!(apply_table("ab", &table, &tables, 0).unwrap(), "bc");
    }

    #[test]
    fn 整词匹配按汉字边界() {
        let mut table = t("有=Y\n");
        table.whole_word = true;
        let tables = vec![table.clone()];
        assert_eq!(apply_table("有為法", &table, &tables, 0).unwrap(), "Y為法");
        // 紧邻 ASCII 字母时不替换
        assert_eq!(apply_table("a有b", &table, &tables, 0).unwrap(), "a有b");
    }

    #[test]
    fn 正则表链式应用() {
        // 文档 5.2 的三表链式：分栏 → 补首列 → 换表格线
        let mut t1 = t("(\\f{6})=\\1│\n^=│\n^│$=├──────┼──────┼──────┤\n");
        t1.regex_mode = true;
        let tables = vec![t1.clone()];
        let src = "白虎　　　　六合　　　　太阴\n";
        let step1 = apply_table(src, &t1, &tables, 0).unwrap();
        assert!(step1.contains('│'), "第一步没插入分栏符：{step1}");

        let mut t2 = t("├=┌\n┼=┬\n┤=┐\n");
        t2.regex_mode = true;
        let tables2 = vec![t1.clone(), t2];
        let step2 = apply_table(&step1, &tables2[1], &tables2, 0).unwrap();
        assert!(step2.contains('┌') && step2.contains('┬') && step2.contains('┐'), "{step2}");
    }

    #[test]
    fn 表内引用其他表_辞典页码() {
        // 文档 5.1 例五：查找 (【\c+】) 替换为 \0\T6{\1}
        let mut t6 = t("【有】=p0534\n【有為】=p0535\n");
        t6.regex_mode = false;
        let mut tables = vec![ReplaceTable::default(); 6];
        tables[5] = t6;

        let main = "【有】";
        let lib: Vec<ReplaceTable> = tables.clone();
        let groups = [Some(main.to_string()), Some(main.to_string())];
        let nodes = crate::template::parse("\\0\\T6{\\1}").unwrap();
        let ctx = crate::template::RenderCtx {
            groups: &groups,
            tables: &lib,
            depth: 0,
        };
        let r = crate::template::render(&nodes, &ctx).unwrap();
        assert_eq!(r.text, "【有】p0534");
    }

    #[test]
    fn 嵌套函数_注音() {
        // 文档 5.1 例六：\0(\T[1]\T2{\T[2]})
        let mut t1 = t("中=zhong1\n国=guo2\n");
        t1.filter = Some("(\\a+)(\\d)".into());
        let t2 = t("1=阴平\n2=阳平\n3=上声\n4=去声\n5=轻声\n");
        let tables = vec![t1, t2];

        let groups = [Some("中".to_string())];
        let nodes = crate::template::parse("\\0(\\T[1]\\T2{\\T[2]})").unwrap();
        let ctx = crate::template::RenderCtx {
            groups: &groups,
            tables: &tables,
            depth: 0,
        };
        let r = crate::template::render(&nodes, &ctx).unwrap();
        assert_eq!(r.text, "中(zhong阴平)");
    }

    #[test]
    fn 前后删字符() {
        let table = t("X=\\bY\\d\n");
        let tables = vec![table.clone()];
        assert_eq!(apply_table("aXb", &table, &tables, 0).unwrap(), "Y");
    }

    #[test]
    fn 空表原样返回() {
        let table = ReplaceTable::default();
        let tables = vec![table.clone()];
        assert_eq!(apply_table("abc", &table, &tables, 0).unwrap(), "abc");
    }

    #[test]
    fn 命中计数() {
        let table = t("有=Y\n");
        assert_eq!(count_hits("有有有", &table), 3);
        let mut whole = t("有=Y\n");
        whole.whole_word = true;
        // "有a有 有"：前两个「有」都紧邻 ASCII 字母，只有最后一个是独立词
        assert_eq!(count_hits("有a有 有", &whole), 1);
    }
}
