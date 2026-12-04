//! 傳統色查詢入口：**純分發，不持有任何色表**。
//!
//! 色表已拆成獨立模塊歸檔，彼此不合池（合池不再允許）：
//! - `cncolor`   中式傳統色 164（Picrand 官方）
//! - `jpcolor`   日式傳統色 250（Picrand 官方）
//! - `wairo`     和色 465（ACO，帶假名讀音）
//! - `commcolor` 商用色票 1149（現代色，嚴禁與傳統色同池）
//!
//! `mode`：`"cn"`／`"jp"`／`"wairo"`／`"comm"`。
//! 舊呼叫端傳 `"traditional"` 一律映射為 `"cn"`、`"pantone"` 映射為 `"comm"`
//! （中＋日合池的舊行為已廢除）。

#[allow(unused_imports)]
pub use crate::colorlab::{ciede2000, hex, rgb_to_lab, Hit};

/// 依 `mode` 分發到單一色表的最近鄰查詢。
pub fn match_colors(pal: &[[u8; 4]], mode: &str) -> Vec<Hit> {
    match mode {
        "jp" => crate::jpcolor::match6(pal),
        "wairo" => crate::wairo::match6(pal),
        "comm" | "pantone" => crate::commcolor::match6(pal),
        _ => crate::cncolor::match6(pal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mode_only_hits_its_own_table() {
        let head = |t: &[crate::colorlab::Entry]| {
            let c = t[0].rgb;
            vec![[c[0], c[1], c[2], 255]]
        };
        let cn = match_colors(&head(crate::cncolor::CN), "cn");
        let jp = match_colors(&head(crate::jpcolor::JP), "jp");
        let w = match_colors(&head(crate::wairo::entries()), "wairo");
        let cm = match_colors(&head(crate::commcolor::COMM), "comm");
        assert_eq!(cn[0].rgb, crate::cncolor::CN[0].rgb);
        assert_eq!(jp[0].rgb, crate::jpcolor::JP[0].rgb);
        assert_eq!(w[0].rgb, crate::wairo::entries()[0].rgb);
        assert_eq!(cm[0].rgb, crate::commcolor::COMM[0].rgb);
        assert!(cm[0].commercial);
        assert!(!cn[0].commercial);
    }

    #[test]
    fn legacy_modes_never_merge() {
        let pal: Vec<[u8; 4]> = vec![[180, 40, 40, 255], [30, 120, 90, 255]];
        let t = match_colors(&pal, "traditional");
        let p = match_colors(&pal, "pantone");
        assert_eq!(t.len(), 2);
        assert_eq!(p.len(), 2);
        assert!(!t[0].commercial);
        assert!(p[0].commercial);
    }

    #[test]
    fn tables_are_distinct_archives() {
        assert_eq!(crate::cncolor::CN.len(), 164);
        assert_eq!(crate::jpcolor::JP.len(), 250);
        assert_eq!(crate::commcolor::COMM.len(), 1149);
        assert_eq!(crate::wairo::TABLE.len(), 465);
    }
}
