//! v30.241：搜尋語法（吸收 TagStudio／LightCraft 的布爾＋欄位限定＋通配／smartcase）
//!
//! 搜尋框（工具列最右、Ctrl+F 展開的那一條）現在吃得下這些寫法：
//!
//! ```text
//! sunset                 所有欄位（檔名、標題、說明、關鍵字、相機）
//! sunset | dusk          兩者任一（| 就是 OR；全形｜也可以）
//! -blur                  排除（前面加 -）
//! name:p4?               只看檔名；* 任意多字、? 剛好一個字
//! path:sub               只看路徑（資料夾）
//! ext:jpg|png            副檔名（等於 ext:jpg | ext:png）
//! kw:臺北                只看關鍵字
//! title:夜市             只看標題；desc: 說明；camera: 相機
//! "two words"            引號裡含空白的一整段
//! ```
//!
//! 大小寫（smartcase）：查詢裡只要出現一個大寫，就當成大小寫敏感；
//! 全小寫時不分大小寫，跟 TagStudio／VS Code 的習慣一致。
//!
//! 沒有欄位前綴、沒有通配、又是全小寫的字，仍然走 `pykey::matches`，
//! 也就是「中文／注音／拼音」那套舊行為完全保留。

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field { Any, Name, Path, Ext, Kw, Title, Desc, Camera }

#[derive(Clone, Debug)]
pub struct Term {
    pub neg: bool,
    pub field: Field,
    pub pats: Vec<String>,
    pub ci: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Query { pub terms: Vec<Term> }

fn field_of(s: &str) -> Option<Field> {
    let k = s.trim().to_ascii_lowercase();
    Some(match k.as_str() {
        "name" | "file" | "檔名" => Field::Name,
        "path" | "folder" | "dir" | "路徑" | "資料夾" => Field::Path,
        "ext" | "type" | "格式" | "副檔名" => Field::Ext,
        "kw" | "tag" | "keywords" | "關鍵字" | "標籤" => Field::Kw,
        "title" | "標題" => Field::Title,
        "desc" | "description" | "說明" => Field::Desc,
        "camera" | "相機" => Field::Camera,
        _ => return None,
    })
}

fn has_upper(s: &str) -> bool { s.chars().any(|c| c.is_uppercase()) }

/// 有沒有中日韓字或注音符號（決定要不要走拼音／注音模糊比對）
fn is_cjk(s: &str) -> bool {
    s.chars().any(|c| {
        let u = c as u32;
        (0x2E80..=0x9FFF).contains(&u)      // 部首、注音、CJK
            || (0x3100..=0x312F).contains(&u)  // 注音
            || (0xF900..=0xFAFF).contains(&u)
            || (0x3040..=0x30FF).contains(&u)  // 日文假名
    })
}

/// 切 token：引號（" 或 “”）裡面的空白不算分隔；引號本身不進 pattern。
fn tokenize(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => { quote = None; }
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '“') | (None, '”') => { quote = Some('"'); }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

impl Query {

    pub fn parse(text: &str) -> Query {
        let mut terms: Vec<Term> = Vec::new();
        let mut or_next = false;   // 上一個是單獨的「|」：下一個詞併進前一條當「任一」
        for tok in tokenize(text) {
            if tok == "|" || tok == "｜" { or_next = true; continue; }
            let mut t = tok.as_str();
            let mut neg = false;
            // 「-」只在詞首才算排除；「-blur」可以，「a-b」不會被切
            while let Some(rest) = t.strip_prefix('-') {
                neg = !neg;
                t = rest;
            }
            if t.is_empty() { continue; }
            // 欄位前綴：冒號前的字必須是認得的欄位名，否則整串當普通字（例如「10:30」）
            let (field, body) = match t.split_once(':') {
                Some((f, b)) if field_of(f).is_some() => (field_of(f).unwrap(), b),
                _ => (Field::Any, t),
            };
            // `kw:` 的 `|` 是層級路徑，不是 OR；OR 要用獨立 token（`kw:自然 | kw:季節`）。
            // 其它欄位照舊把 `|` 當 OR 分隔符。
            let pats: Vec<String> = if field == Field::Kw {
                let b = body.replace('｜', "|").trim().to_string();
                if b.is_empty() { Vec::new() } else { vec![b] }
            } else {
                body.split(|c| c == '|' || c == '｜')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            };
            if pats.is_empty() { continue; }
            let ci = !has_upper(body);
            if or_next {
                if let Some(last) = terms.last_mut() {
                    // 「a | b」：b 併進 a 的同義清單（同一個欄位才算數）
                    if last.field == field { last.pats.extend(pats); last.ci &= ci; or_next = false; continue; }
                }
            }
            or_next = false;
            terms.push(Term { neg, field, pats, ci });
        }
        Query { terms }
    }

    pub fn matches(&self, it: &crate::model::Item) -> bool {
        self.terms.iter().all(|t| t.matches(it) != t.neg)
    }
}

fn hay_for(it: &crate::model::Item, f: Field, lower: bool) -> String {
    let m = it.meta.as_ref();
    let mut s = match f {
        Field::Any => {
            let mut v = it.name.clone();
            if let Some(m) = m {
                v.push(' ');
                v.push_str(&m.title);
                v.push(' ');
                v.push_str(&m.description);
                for k in &m.keywords { v.push(' '); v.push_str(k); }
                v.push(' ');
                v.push_str(&m.camera);
            }
            v
        }
        Field::Name => it.name.clone(),
        Field::Path => it.path.to_string_lossy().to_string(),
        Field::Ext => it.ext.clone(),
        Field::Kw => m.map(|m| m.keywords.join(" ")).unwrap_or_default(),
        Field::Title => m.map(|m| m.title.clone()).unwrap_or_default(),
        Field::Desc => m.map(|m| m.description.clone()).unwrap_or_default(),
        Field::Camera => m.map(|m| m.camera.clone()).unwrap_or_default(),
    };
    if lower { s = s.to_lowercase(); }
    s
}

/// 通配比對：`*` 任意多字（含 0）、`?` 剛好一個字。兩邊都已經是「要比的大小寫」。
pub fn glob(pat: &str, s: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = s.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) { pi += 1; ti += 1; }
        else if pi < p.len() && p[pi] == '*' { star = pi; mark = ti; pi += 1; }
        else if star != usize::MAX { pi = star + 1; mark += 1; ti = mark; }
        else { return false; }
    }
    while pi < p.len() && p[pi] == '*' { pi += 1; }
    pi == p.len()
}

fn has_glob(p: &str) -> bool { p.contains('*') || p.contains('?') }

/// `kw:` 的層級語意（LightCraft）：查父級時，寫了完整葉路徑的照片也要命中。
/// `pat` 是查的關鍵字（可含 `|` 層級）；`keyword` 是照片上已寫的完整路徑。
/// 命中三種：完整路徑相等、keyword 是 pat 的子孫（按 `|` 節段前綴）、
/// 或 pat 等於 keyword 的最後一段（保留舊的「查葉名就命中」直覺）。
/// `ci` false 時按位元組精確比對；true 時大小寫無關（和 `tag_is_under` 一致）。
fn kw_hier_match(keyword: &str, pat: &str, ci: bool) -> bool {
    let (k, p): (String, String) = if ci {
        (keyword.to_lowercase(), pat.to_lowercase())
    } else {
        (keyword.to_string(), pat.to_string())
    };
    let leaf = k.rsplit('|').next().unwrap_or(&k);
    k == p || leaf == p || k.strip_prefix(&p).is_some_and(|r| r.starts_with('|'))
}

/// kw 欄位整體比對：任一已寫關鍵字命中任一 pat 即可。
/// glob 也對完整路徑與最後一段葉名各比一次（`kw:冬天*` 能命中 `自然|季節|冬天`）。
fn kw_matches(keywords: &[String], pats: &[String], ci: bool) -> bool {
    keywords.iter().any(|kw| {
        let kw_norm = if ci { kw.to_lowercase() } else { kw.clone() };
        let leaf = kw_norm.rsplit('|').next().unwrap_or(&kw_norm);
        pats.iter().any(|pat| {
            if has_glob(pat) {
                let p = if ci { pat.to_lowercase() } else { pat.clone() };
                glob(&p, &kw_norm) || glob(&p, leaf)
            } else {
                kw_hier_match(kw, pat, ci)
            }
        })
    })
}

impl Term {
    fn matches(&self, it: &crate::model::Item) -> bool {
        // kw: 走層級語意，不用 join 後的字串包含（那樣查父級命中不了子級完整路徑）。
        if self.field == Field::Kw {
            let kws: Vec<String> = it.meta.as_ref()
                .map(|m| m.keywords.clone()).unwrap_or_default();
            return kw_matches(&kws, &self.pats, self.ci);
        }
        self.pats.iter().any(|pat| {
            let hay = hay_for(it, self.field, self.ci);
            if has_glob(pat) {
                let p = if self.ci { pat.to_lowercase() } else { pat.clone() };
                glob(&p, &hay)
            } else if self.field == Field::Any && self.ci && is_cjk(pat) {
                // 只有「中文／注音」查詢才走拼音模糊比對；
                // 純 ASCII（例如 -p44）用子字串，不然模糊比對會把它誤命中 p40
                crate::pykey::matches(pat, &hay)
            } else if self.ci {
                hay.contains(&pat.to_lowercase())
            } else {
                hay.contains(pat.as_str())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_basics() {
        assert!(glob("p4?.jpg", "p45.jpg"));
        assert!(!glob("p4?.jpg", "p450.jpg"));
        assert!(glob("*.jpg", "p45.jpg"));
        assert!(glob("p*", "p45.jpg"));
        assert!(!glob("p*", "q45.jpg"));
        assert!(glob("*sub*", "/home/u/Pictures/PWALL/sub/p45.jpg"));
    }

    #[test]
    fn parse_fields_and_negation() {
        let q = Query::parse("name:p4? -blur ext:jpg|png");
        assert_eq!(q.terms.len(), 3);
        assert_eq!(q.terms[0].field, Field::Name);
        assert!(!q.terms[0].neg);
        assert_eq!(q.terms[1].field, Field::Any);
        assert!(q.terms[1].neg);
        assert_eq!(q.terms[2].field, Field::Ext);
        assert_eq!(q.terms[2].pats, vec!["jpg".to_string(), "png".to_string()]);
    }

    #[test]
    fn quote_keeps_spaces() {
        let q = Query::parse("\"two words\" sunset");
        assert_eq!(q.terms.len(), 2);
        assert_eq!(q.terms[0].pats[0], "two words");
    }

    #[test]
    fn smartcase_flag() {
        assert!(Query::parse("sunset").terms[0].ci);
        assert!(!Query::parse("Sunset").terms[0].ci);
        // 欄位名大小寫不影響 smartcase，看的是值本身
        assert!(Query::parse("NAME:sunset").terms[0].ci);
    }

    fn item(name: &str, ext: &str, album: &str, kw: &[&str]) -> crate::model::Item {
        let mut meta = crate::model::Meta::default();
        meta.keywords = kw.iter().map(|s| s.to_string()).collect();
        meta.title = album.to_string();
        crate::model::Item {
            path: std::path::PathBuf::from(format!("/home/u/Pictures/{}/{}", album, name)),
            name: name.to_string(),
            ext: ext.to_string(),
            size: 1,
            mtime: chrono::Local::now().naive_local(),
            meta: Some(meta),
        }
    }

    #[test]
    fn kw_field_matches_hierarchical_children() {
        // 照片只寫葉級完整路徑；查父級關鍵字時子孫也要命中（LightCraft 層級語意）。
        let a = item("a.jpg", "jpg", "P", &["自然|季節|冬天"]);
        let b = item("b.jpg", "jpg", "P", &["城市|東京"]);
        // 只有「季節」沒有「自然」祖先：用來抓解析器把 `|` 誤當 OR 的回歸。
        let c = item("c.jpg", "jpg", "P", &["季節"]);
        assert!(Query::parse("kw:自然").matches(&a), "查父級要命中葉級完整路徑");
        assert!(Query::parse("kw:自然|季節").matches(&a), "查中間層也要命中");
        assert!(!Query::parse("kw:自然|季節").matches(&c), "`|` 是層級路徑，不是 OR：沒有自然祖先不該命中");
        assert!(Query::parse("kw:自然 | kw:季節").matches(&c), "獨立 `|` 才是 OR");
        assert!(Query::parse("kw:冬天").matches(&a), "查葉名照舊命中");
        assert!(!Query::parse("kw:自然").matches(&b), "不同分支不該命中");
        // 大小寫無關（ci）與精確（cS）兩種
        assert!(Query::parse("kw:自然|季節|冬天").matches(&a));
        assert!(kw_hier_match("Nature|Winter", "nature", true));
        assert!(!kw_hier_match("Nature|Winter", "nature", false));
        // glob 仍可用
        assert!(Query::parse("kw:冬天*").matches(&a));
    }

    #[test]
    fn engine_filters_real_items() {
        let a = item("p40.jpg", "jpg", "PWALL", &["city", "測試"]);
        let b = item("p44.jpg", "jpg", "PWALL", &["sunset"]);
        let c = item("p45.png", "png", "sub", &["sunset"]);
        let q = Query::parse("name:p4* -p44");
        assert!(q.matches(&a));
        assert!(!q.matches(&b));
        assert!(q.matches(&c));
        // 欄位限定 + OR
        let q = Query::parse("ext:png|tif");
        assert!(!q.matches(&a));
        assert!(q.matches(&c));
        // 路徑
        let q = Query::parse("path:sub");
        assert!(!q.matches(&a));
        assert!(q.matches(&c));
        // 關鍵字
        let q = Query::parse("kw:city");
        assert!(q.matches(&a));
        assert!(!q.matches(&b));
        // 任一
        let q = Query::parse("sunset | city");
        assert!(q.matches(&a));
        assert!(q.matches(&b));
        assert!(!q.matches(&item("p50.jpg", "jpg", "PWALL", &[])));
    }

    #[test]
    fn colon_that_is_not_a_field() {
        let q = Query::parse("10:30");
        assert_eq!(q.terms.len(), 1);
        assert_eq!(q.terms[0].field, Field::Any);
        assert_eq!(q.terms[0].pats[0], "10:30");
    }
}
