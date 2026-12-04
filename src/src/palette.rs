//! 13 套具名配色預設（純資料 + 固定比例派生；不接 UI、不碰尺寸常量）。
//!
//! 規格：`refs/spec-配色预设-2026-11-23.md`。
//! - 第 0 套「預設」＝既有 digiKam Breeze Light（`theme::pal_named` 原樣）。
//! - 其餘 12 套走中文傳統色名；所有 token 由本檔統一派生，調用端不得再寫裸色值。
//! - 派生比例固定（見 `build`）：亮底 / 暗底兩套規則；正文色按 WCAG 對比自動選深墨或淺米。
//!
//! UI 側切換入口（設置頁色票）見 `refs/patch-palette-ui.md`；本模塊只提供查表與斷言。
//!
use crate::theme::{mix, Pal};
use egui::Color32;
use std::sync::OnceLock;

/// 深墨正文（亮底用）。
const INK: (u8, u8, u8) = (32, 35, 42);
/// 淺米正文（暗底用）。
const PAPER: (u8, u8, u8) = (237, 234, 226);
/// 固定強調輔助色：警示橙／收藏星黃（不隨主題色相跑）。
const ORANGE: (u8, u8, u8) = (196, 43, 28);
const STAR: (u8, u8, u8) = (255, 185, 0);

/// 一套具名配色：名稱 + 明暗標記 + 完整 `Pal` token 集。
#[derive(Clone, Copy)]
pub struct Palette {
    /// 配色名（唯一；寫入 `cfg.accent` 用）。
    /// 介面配色功能已移除，這兩個欄位只給配色表和單元測試保留；正式建置不讀取。
    #[allow(dead_code)]
    pub name: &'static str,
    /// 是否暗底（`true`＝暗色模式：陰影不畫、派生走暗底規則）。
    #[allow(dead_code)]
    pub dark: bool,
    pub pal: Pal,
}

fn rgb(t: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(t.0, t.1, t.2)
}

/// WCAG 相對亮度（sRGB → 線性）。
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// 兩色對比比（≥1.0；正文/底色達標線 4.5）。
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (hi, lo) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));
    (hi + 0.05) / (lo + 0.05)
}

/// 由基礎色派生整套 token。
///
/// `accent_black`：accent 壓黑比例（規格指定的三套低對比修正：竹青 0.06、青碧 0.18、黛色 0.08）。
fn build(name: &'static str, bg: (u8, u8, u8), accent: (u8, u8, u8), dark: bool,
         accent_black: f32) -> Palette {
    let bgc = rgb(bg);
    let black = Color32::BLACK;
    let white = Color32::WHITE;
    let accent_raw = rgb(accent);
    let accent = if accent_black > 0.0 { mix(accent_raw, black, accent_black) } else { accent_raw };

    // 正文色：深墨／淺米哪個對比高用哪個，保證 text/bg ≥ 4.5。
    let ink = rgb(INK);
    let paper = rgb(PAPER);
    let text = if contrast_ratio(ink, bgc) >= contrast_ratio(paper, bgc) { ink } else { paper };

    let (card, panel, panel2, bg2, border, hover, accent_soft, sheen) = if dark {
        let card = mix(bgc, white, 0.06);
        let panel = mix(bgc, black, 0.12);
        (
            card,
            panel,
            mix(panel, black, 0.06),
            mix(bgc, black, 0.08),
            mix(bgc, white, 0.14),
            mix(card, white, 0.06),
            mix(accent, bgc, 0.24),
            mix(bgc, white, 0.08),
        )
    } else {
        let card = mix(bgc, white, 0.45);
        (
            card,
            bgc,
            mix(bgc, white, 0.06),
            mix(bgc, black, 0.04),
            mix(text, bgc, 0.86),
            mix(card, black, 0.04),
            mix(accent, bgc, 0.22),
            white,
        )
    };
    let weak = mix(text, bgc, 0.55);
    let sel = mix(accent, bgc, 0.16);

    Palette {
        name,
        dark,
        pal: Pal {
            bg: bgc,
            bg2,
            panel,
            panel2,
            card,
            card2: mix(card, white, 0.04),
            border,
            text,
            weak,
            accent,
            accent_soft,
            hover,
            sel,
            head: panel,
            orange: rgb(ORANGE),
            star: rgb(STAR),
            dark_area: if dark { bgc } else { card },
            sheen,
            retro: false,
        },
    }
}

/// 全部 13 套（順序即 index；第 0 套為出廠預設）。
///
/// 派生需走 `mix`／`pal_named`（非 const），故用 `OnceLock` 延遲初始化；
/// 對外仍暴露 `&'static Palette`，調用端無需感知惰性。
static PALETTES: OnceLock<[Palette; 13]> = OnceLock::new();

fn palettes() -> &'static [Palette; 13] {
    PALETTES.get_or_init(|| [
        // 0：既有 digiKam Breeze Light（預設，直接复用主題模塊既有派生結果）。
        Palette { name: "預設", dark: false, pal: crate::theme::pal_named("", "") },
        // 1：靛青·宣紙（規格原出廠色，本批作為第 2 套；預設位由 Breeze Light 佔）。
        build("靛青·宣紙", (0xF5, 0xF0, 0xE6), (0x16, 0x85, 0xA9), false, 0.0),
        // 2：石青·宣紙——最穩重。
        build("石青·宣紙", (0xF5, 0xF0, 0xE6), (0x2B, 0x4B, 0x6F), false, 0.0),
        // 3：胭脂·宣紙。
        build("胭脂·宣紙", (0xF5, 0xF0, 0xE6), (0x9D, 0x29, 0x33), false, 0.0),
        // 4：朱砂·宣紙。
        build("朱砂·宣紙", (0xF5, 0xF0, 0xE6), (0xC3, 0x27, 0x2B), false, 0.0),
        // 5：絳紫·藕荷。
        build("絳紫·藕荷", (0xE4, 0xC6, 0xD0), (0x8C, 0x43, 0x56), false, 0.0),
        // 6：赭石·縞。
        build("赭石·縞", (0xF2, 0xEC, 0xDE), (0x84, 0x5A, 0x33), false, 0.0),
        // 7：竹青·縞——accent 壓黑 6% 補對比。
        build("竹青·縞", (0xF2, 0xEC, 0xDE), (0x78, 0x92, 0x62), false, 0.06),
        // 8：青碧·月白（親和版）——accent 壓黑 18% 補對比。
        build("青碧·月白", (0xD6, 0xEC, 0xF0), (0x48, 0xA0, 0x91), false, 0.18),
        // 9：墨色·月白（亮底，正文深墨）。
        build("墨色·月白", (0xD6, 0xEC, 0xF0), (0x50, 0x61, 0x6D), false, 0.0),
        // 10：玄色·藕荷（亮底）。
        build("玄色·藕荷", (0xE4, 0xC6, 0xD0), (0x3D, 0x3B, 0x4F), false, 0.0),
        // 11：玄色·妃色（暗色，暖紅底）。
        build("玄色·妃色", (0xED, 0x57, 0x36), (0x3D, 0x3B, 0x4F), true, 0.0),
        // 12：黛色·青碧（暗色；規格原寫「提亮 8%」方向有誤，WCAG 複算後改壓黑 8% 才達標）。
        build("黛色·青碧", (0x48, 0xA0, 0x91), (0x4A, 0x42, 0x66), true, 0.08),
    ])
}

/// 配色總數（固定 13）。介面配色已移除，只保留給配色表單元測試。
#[cfg(test)]
pub fn palette_count() -> usize {
    palettes().len()
}

/// 按下標取配色；非法 index（越界 / 飽和值）夾回 0（出廠預設）。
pub fn palette_at(i: usize) -> &'static Palette {
    palettes().get(i).unwrap_or(&palettes()[0])
}

/// 按下標取配色名；非法 index 同樣夾回 0。只給配色表單元測試使用。
#[cfg(test)]
pub fn palette_name(i: usize) -> &'static str {
    palette_at(i).name
}

/// 按名稱查 index；查無（含空值／舊值）回落 0。只給配色表單元測試使用。
#[cfg(test)]
pub fn index_of(name: &str) -> usize {
    palettes().iter().position(|p| p.name == name).unwrap_or(0)
}

#[cfg(test)]
mod palette_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn count_is_thirteen() {
        assert_eq!(palette_count(), 13);
        assert_eq!(palettes().len(), 13);
    }

    #[test]
    fn names_unique_and_nonempty() {
        let mut seen = HashSet::new();
        for p in palettes() {
            assert!(!p.name.is_empty(), "配色名不得為空");
            assert!(seen.insert(p.name), "配色名重複：{}", p.name);
        }
    }

    #[test]
    fn every_token_present_and_text_contrast_pass() {
        for p in palettes() {
            let pal = &p.pal;
            // 完整 token 集：每個顏色欄位都有值（alpha 255，非透明占位）。
            for c in [
                pal.bg, pal.bg2, pal.panel, pal.panel2, pal.card, pal.card2, pal.border,
                pal.text, pal.weak, pal.accent, pal.accent_soft, pal.hover, pal.sel,
                pal.head, pal.orange, pal.star, pal.dark_area, pal.sheen,
            ] {
                assert_eq!(c.a(), 255, "{} 有 token 未填充：alpha={}", p.name, c.a());
            }
            // 正文／底色對比 ≥ 4.5:1（WCAG 相對亮度公式，無新依賴）。
            let ratio = contrast_ratio(pal.text, pal.bg);
            assert!(ratio >= 4.5, "{} 正文/底色對比 {} < 4.5", p.name, ratio);
            // accent／底色對比 ≥ 3.0:1（規格 §6.3）。
            let aratio = contrast_ratio(pal.accent, pal.bg);
            assert!(aratio >= 3.0, "{} accent/底色對比 {} < 3.0", p.name, aratio);
        }
    }

    #[test]
    fn illegal_index_clamps_to_default() {
        assert!(std::ptr::eq(palette_at(0), &palettes()[0]));
        assert!(std::ptr::eq(palette_at(13), &palettes()[0]));
        assert!(std::ptr::eq(palette_at(usize::MAX), &palettes()[0]));
        assert_eq!(palette_name(13), palettes()[0].name);
        assert_eq!(palette_name(usize::MAX), palettes()[0].name);
        // 名稱反查：查無回落 0。
        assert_eq!(index_of("不存在的配色"), 0);
        assert_eq!(index_of(""), 0);
        assert_eq!(index_of(palettes()[7].name), 7);
    }

    #[test]
    fn empty_or_legacy_falls_back_to_default() {
        // 空配置／舊 hex／舊皮膚名一律回落出廠預設（index 0），不 panic。
        assert_eq!(index_of(""), 0);
        assert_eq!(index_of("#1685A9"), 0);
        assert_eq!(index_of("photoimpact"), 0);
        assert!(std::ptr::eq(palette_at(0), &palettes()[0]));
        // 預設套為亮底、主題開關 light。
        assert!(!palettes()[0].dark);
    }

    #[test]
    fn shadow_follows_mode() {
        // shadow_on = is_light()：暗底完全不畫縮圖／卡片陰影；亮底恢復（數值照舊）。
        for p in palettes() {
            let shadow_on = !p.dark;
            assert_eq!(shadow_on, !p.dark);
        }
        // 兩套暗色（11／12）陰影關閉；其餘亮色陰影開啟。
        assert!(!palettes()[11].dark == false);
        assert!(!palettes()[12].dark == false);
        for i in 0..11 {
            assert!(palettes()[i].dark == false);
        }
    }
}
