//! 批次重新命名：照 傳統介面「重新命名」對話框的六個操作（範本／搜尋和取代／大小寫轉換／
//! 插入文字／移除文字／修改時間）。每一項有自己的勾選框，勾了才套用，順序固定就是清單順序。
//!
//! 與 Szyszka 的「規則堆疊」差別在用法，不在能力：傳統介面 用 `*` 代表原檔名、`#` 代表序號
//! （`###` 表示三位補零），一次只改「主檔名」，副檔名要不要動由各葉的「包括副檔名」決定。

/// 六個操作，索引就是勾選框與套用順序
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Template = 0,
    Replace = 1,
    Case = 2,
    Insert = 3,
    Remove = 4,
    Time = 5,
}

pub const OP_NAMES: [&str; 6] = ["範本", "搜尋和取代", "大小寫轉換", "插入文字", "移除文字", "修改時間"];

#[derive(Clone, Debug)]
pub struct Acd {
    /// 每個操作是否勾選（勾了才套用）
    pub on: [bool; 6],
    /// 目前顯示哪一葉
    pub sel: usize,

    // 範本
    pub template: String,
    pub digit_seq: bool,
    pub start_fixed: bool,
    pub start_val: u32,

    // 搜尋和取代
    pub find: String,
    pub repl: String,
    pub find_case: bool,
    pub find_ext: bool,

    // 大小寫轉換（0 小寫 / 1 大寫 / 2 字首大寫 / 3 不變更）
    pub case_name: u8,
    pub case_ext: u8,

    // 插入文字（0 前綴 / 1 後綴 / 2 位置 / 3 在文字之後 / 4 在文字之前）
    pub insert: String,
    pub ins_pos: u8,
    pub ins_idx: u32,
    pub ins_after: String,
    pub ins_before: String,
    pub ins_rtl: bool,
    pub ins_ext: bool,
    pub ins_overwrite: bool,
    pub ins_case: bool,

    // 移除文字
    pub rm_pos: u32,
    pub rm_count: u32,
    pub rm_to_end: bool,
    /// 空白移除類型：0 全部移除 / 1 移除後置 / 2 移除連續 / 3 取代為
    pub rm_space: u8,
    pub rm_space_with: String,
    pub rm_rtl: bool,
    pub rm_ext: bool,

    // 修改時間
    pub time_secs: i64,
    pub time_back: bool,

    // 進階
    pub adv_open: bool,
    pub dup_mode: u8, // 0 詢問 / 1 跳過 / 2 重新命名
}

impl Default for Acd {
    fn default() -> Self {
        Self {
            on: [true, false, false, false, false, false],
            sel: 0,
            template: "*".into(),
            digit_seq: true,
            start_fixed: true,
            start_val: 1,
            find: String::new(),
            repl: String::new(),
            find_case: false,
            find_ext: false,
            case_name: 3,
            case_ext: 3,
            insert: String::new(),
            ins_pos: 0,
            ins_idx: 1,
            ins_after: String::new(),
            ins_before: String::new(),
            ins_rtl: false,
            ins_ext: false,
            ins_overwrite: false,
            ins_case: false,
            rm_pos: 1,
            rm_count: 0,
            rm_to_end: false,
            rm_space: 0,
            rm_space_with: String::new(),
            rm_rtl: false,
            rm_ext: false,
            time_secs: 0,
            time_back: false,
            adv_open: false,
            dup_mode: 2,
        }
    }
}

fn split_name(orig: &str) -> (String, String) {
    match orig.rfind('.') {
        Some(i) if i > 0 => (orig[..i].to_string(), orig[i + 1..].to_string()),
        _ => (orig.to_string(), String::new()),
    }
}

/// 換字串：區分大小寫就用標準 replace，不區分就逐字元掃描（保原字、只換內容）
fn replace_ci(s: &str, find: &str, repl: &str, case_sensitive: bool) -> String {
    if case_sensitive || find.is_empty() { return s.replace(find, repl); }
    let hay: Vec<char> = s.chars().collect();
    let lhay: Vec<char> = s.to_lowercase().chars().collect();
    let needle: Vec<char> = find.to_lowercase().chars().collect();
    if needle.len() > lhay.len() { return s.to_string(); }
    let mut out = String::new();
    let mut i = 0usize;
    while i < hay.len() {
        if i + needle.len() <= lhay.len() && lhay[i..i + needle.len()] == needle[..] {
            out.push_str(repl);
            i += needle.len();
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    out
}

fn alpha_seq(mut n: u32) -> String {
    // 1 → A, 26 → Z, 27 → AA（跟 軟體的字母序號一致）
    let mut s = String::new();
    while n > 0 {
        let r = ((n - 1) % 26) as u8;
        s.insert(0, (b'A' + r) as char);
        n = (n - 1) / 26;
    }
    if s.is_empty() { s.push('A'); }
    s
}

impl Acd {

    /// 範本展開：`*` → 原主檔名，連續 `#` → 補零序號（字母模式則是 A、B…）
    pub fn render_template(&self, base: &str, seq: u32) -> String {
        let mut out = String::new();
        let chars: Vec<char> = self.template.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '*' => out.push_str(base),
                '#' => {
                    let mut run = 0;
                    while i + run < chars.len() && chars[i + run] == '#' { run += 1; }
                    if self.digit_seq {
                        out.push_str(&format!("{:0width$}", seq, width = run));
                    } else {
                        out.push_str(&alpha_seq(seq));
                    }
                    i += run;
                    continue;
                }
                c => out.push(c),
            }
            i += 1;
        }
        out
    }

    fn apply_case(&self, s: &str, mode: u8) -> String {
        match mode {
            0 => s.to_lowercase(),
            1 => s.to_uppercase(),
            2 => {
                // 字首大寫：每個字的第一個字母大寫，其餘小寫
                let mut out = String::new();
                let mut up = true;
                for c in s.chars() {
                    if c.is_alphanumeric() {
                        out.push(if up { c.to_uppercase().next().unwrap_or(c) } else { c.to_lowercase().next().unwrap_or(c) });
                        up = false;
                    } else {
                        out.push(c);
                        up = true;
                    }
                }
                out
            }
            _ => s.to_string(),
        }
    }

    fn do_insert(&self, s: &str) -> String {
        let ins = &self.insert;
        if ins.is_empty() { return s.to_string(); }
        let add = ins.clone();
        match self.ins_pos {
            0 => format!("{}{}", add, s),
            1 => format!("{}{}", s, add),
            2 => {
                let n: usize = s.chars().count();
                let mut idx = self.ins_idx as usize;
                if self.ins_rtl { idx = n.saturating_sub(idx.saturating_sub(1)); }
                let mut out: String = s.chars().take(idx).collect();
                out.push_str(&add);
                out.extend(s.chars().skip(idx));
                out
            }
            3 => {
                let at = if self.ins_case { s.find(&self.ins_after) } else { s.to_lowercase().find(&self.ins_after.to_lowercase()) };
                match at {
                    Some(i) => {
                        let cut = i + self.ins_after.chars().count();
                        let mut out: String = s.chars().take(cut).collect();
                        out.push_str(&add);
                        out.extend(s.chars().skip(cut));
                        out
                    }
                    None => s.to_string(),
                }
            }
            4 => {
                let at = if self.ins_case { s.find(&self.ins_before) } else { s.to_lowercase().find(&self.ins_before.to_lowercase()) };
                match at {
                    Some(i) => {
                        let mut out: String = s.chars().take(i).collect();
                        out.push_str(&add);
                        out.extend(s.chars().skip(i));
                        out
                    }
                    None => s.to_string(),
                }
            }
            _ => s.to_string(),
        }
    }

    fn do_remove(&self, s: &str) -> String {
        let chars: Vec<char> = s.chars().collect();
        let n = chars.len();
        let mut s2;
        {
            // 開始於 位置（1 起算），移除至 計數等於（0 = 到結尾）
            let mut from = self.rm_pos.max(1) as usize - 1;
            if from >= n { from = n.saturating_sub(1); }
            if self.rm_rtl {
                // 從右至左：位置改由尾端數
                let cnt = self.rm_pos.max(1) as usize;
                from = n.saturating_sub(cnt);
            }
            let cnt = self.rm_count as usize;
            // 「計數等於 0」且沒勾「結束」＝不移除任何字（照 傳統介面，0 就是 0）
            let to = if self.rm_to_end { n } else { (from + cnt).min(n) };
            let mut out: String = chars[..from].iter().collect();
            out.extend(chars[to..].iter());
            s2 = out;
        }
        // 空白移除類型（跟 傳統介面 一樣，這一組對「移除後的字串」再作用一次）
        match self.rm_space {
            0 => { s2 = s2.chars().filter(|c| *c != ' ' && *c != '\t').collect(); }
            1 => { s2 = s2.trim_end().to_string(); }
            2 => {
                let mut out = String::new();
                let mut prev_space = false;
                for c in s2.chars() {
                    let is_sp = c == ' ' || c == '\t';
                    if is_sp {
                        if !prev_space { out.push(' '); }
                        prev_space = true;
                    } else {
                        out.push(c);
                        prev_space = false;
                    }
                }
                s2 = out;
            }
            3 => {
                let rep = self.rm_space_with.clone();
                s2 = s2.replace(' ', &rep);
            }
            _ => {}
        }
        s2
    }

    /// 單一檔案的新檔名
    pub fn new_name(&self, orig: &str, seq: u32) -> String {
        let (mut base, mut ext) = split_name(orig);

        if self.on[Op::Template as usize] {
            base = self.render_template(&base, seq);
        }
        if self.on[Op::Replace as usize] && !self.find.is_empty() {
            base = replace_ci(&base, &self.find, &self.repl, self.find_case);
            if self.find_ext { ext = replace_ci(&ext, &self.find, &self.repl, self.find_case); }
        }
        if self.on[Op::Case as usize] {
            base = self.apply_case(&base, self.case_name);
            ext = self.apply_case(&ext, self.case_ext);
        }
        if self.on[Op::Insert as usize] {
            if self.ins_overwrite { base = String::new(); }
            if self.ins_ext && self.ins_pos <= 1 { ext = self.do_insert(&ext); } else { base = self.do_insert(&base); }
        }
        if self.on[Op::Remove as usize] {
            if self.rm_ext { ext = self.do_remove(&ext); } else { base = self.do_remove(&base); }
        }
        if base.is_empty() && ext.is_empty() { return orig.to_string(); }
        if ext.is_empty() { base } else { format!("{}.{}", base, ext) }
    }

    /// 這一批的序號起點（自動偵測＝抓原檔名裡第一段數字）
    pub fn seq_start(&self, first_orig: &str) -> u32 {
        if self.start_fixed { return self.start_val.max(1); }
        let digits: String = first_orig.chars().skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u32>().unwrap_or(self.start_val).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acd() -> Acd { Acd::default() }

    #[test]
    fn template_star_and_hash_padding() {
        let mut a = acd();
        a.template = "*_###".into();
        assert_eq!(a.new_name("IMG_0001.jpg", 5), "IMG_0001_005.jpg");
        a.template = "korea-#######".into();
        assert_eq!(a.new_name("ajs1980518-korea-3980538.jpg", 1), "korea-0000001.jpg");
    }

    #[test]
    fn template_letters() {
        let mut a = acd();
        a.template = "*-#".into();
        a.digit_seq = false;
        assert_eq!(a.new_name("a.jpg", 1), "a-A.jpg");
        assert_eq!(a.new_name("a.jpg", 26), "a-Z.jpg");
        assert_eq!(a.new_name("a.jpg", 27), "a-AA.jpg");
    }

    #[test]
    fn replace_case_and_ext_flag() {
        let mut a = acd();
        a.on[Op::Template as usize] = false;
        a.on[Op::Replace as usize] = true;
        a.find = "korea".into();
        a.repl = "seoul".into();
        assert_eq!(a.new_name("ajs-korea-11.jpg", 1), "ajs-seoul-11.jpg");
        a.find_ext = true;
        a.find = "jpg".into();
        a.repl = "jpeg".into();
        assert_eq!(a.new_name("IMG.JPG", 1), "IMG.jpeg");
    }

    #[test]
    fn case_name_and_ext_independently() {
        let mut a = acd();
        a.on[Op::Template as usize] = false;
        a.on[Op::Case as usize] = true;
        a.case_name = 1;
        a.case_ext = 0;
        assert_eq!(a.new_name("abc.JPG", 1), "ABC.jpg");
        a.case_name = 2;
        assert_eq!(a.new_name("hello world.JPG", 1), "Hello World.jpg");
    }

    #[test]
    fn insert_prefix_suffix_and_position() {
        let mut a = acd();
        a.on[Op::Template as usize] = false;
        a.on[Op::Insert as usize] = true;
        a.insert = "2024_".into();
        assert_eq!(a.new_name("img.jpg", 1), "2024_img.jpg");
        a.ins_pos = 1;
        a.insert = "_hdr".into();
        assert_eq!(a.new_name("img.jpg", 1), "img_hdr.jpg");
        a.ins_pos = 2;
        a.ins_idx = 2;
        a.insert = "X".into();
        assert_eq!(a.new_name("abcdef.jpg", 1), "abXcdef.jpg");
    }

    #[test]
    fn remove_head_chars_and_spaces() {
        let mut a = acd();
        a.on[Op::Template as usize] = false;
        a.on[Op::Remove as usize] = true;
        a.rm_pos = 1;
        a.rm_count = 4;
        assert_eq!(a.new_name("DSC_0042.jpg", 1), "0042.jpg");
        a.rm_count = 0;
        assert_eq!(a.new_name("DSC_0042.jpg", 1), "DSC_0042.jpg");
        a.rm_to_end = true;
        // 整個主檔名被移除，只剩副檔名（傳統介面 也是這樣）
        assert_eq!(a.new_name("DSC_0042.jpg", 1), ".jpg");
    }

    #[test]
    fn sequence_start_fixed_and_auto() {
        let mut a = acd();
        assert_eq!(a.seq_start("x.jpg"), 1);
        a.start_val = 100;
        assert_eq!(a.seq_start("x.jpg"), 100);
        a.start_fixed = false;
        assert_eq!(a.seq_start("DSC_0042.jpg"), 42);
    }
}
