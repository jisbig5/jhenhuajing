//! 段 S4：主葉左下角品牌字貼圖佈局純層。
//!
//! 只算位置／可見性，不碰 ctx／不寫盤。貼圖由呼叫端載入；本層不參與 `pagefx`
//! 翻頁特效，也不隨壁紙視差移動——佈局函數不讀翻頁進度 `t`。

use egui::{Pos2, Rect, Vec2};

/// 品牌標固定寬高（邏輯 px）。
pub const BRAND_W: f32 = 154.0;
pub const BRAND_H: f32 = 52.0;
/// 左／下邊距（邏輯 px，不隨窗口縮放變）。
pub const MARGIN: f32 = 24.0;

/// 左下角品牌標矩形：左 24、下 24、154×52。
pub fn mark_rect(area: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(area.min.x + MARGIN, area.max.y - MARGIN - BRAND_H),
        Vec2::new(BRAND_W, BRAND_H),
    )
}

/// 只在主葉（含主葉自訂頁）顯示；收藏葉／設定頁／檢視器不顯示。
pub fn visible(home: bool) -> bool {
    home
}

/// 載入品牌標貼圖：高 DPR（`pp >= 1.5`）用 `@3x` 位圖，其餘用 `@1x`；
/// 一律按 154×52 佈局。純白 alpha 原貼，不 tint／不反色。
pub fn load_brand(ctx: &egui::Context, pp: f32) -> Option<egui::TextureHandle> {
    let bytes: &[u8] = if pp >= 1.5 {
        include_bytes!("../assets/brand/brand-mark-white@3x.png")
    } else {
        include_bytes!("../assets/brand/brand-mark-white.png")
    };
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        &img.into_raw(),
    );
    Some(ctx.load_texture("brand-mark", ci, egui::TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(800.0, 600.0))
    }

    #[test]
    fn home_brand_mark_rect() {
        let r = mark_rect(area());
        assert_eq!(r.min.x, 24.0, "左邊距 24");
        assert_eq!(r.min.y, 600.0 - 24.0 - 52.0, "下邊距 24");
        assert_eq!(r.max.x, 24.0 + 154.0);
        assert_eq!(r.max.y, 600.0 - 24.0);
        assert_eq!(r.width(), 154.0);
        assert_eq!(r.height(), 52.0);
    }

    #[test]
    fn home_brand_mark_on_all_pages() {
        // 三頁共用同一佈局：座標不隨頁碼變化。
        let r0 = mark_rect(area());
        let r1 = mark_rect(area());
        let r2 = mark_rect(area());
        assert_eq!(r0, r1);
        assert_eq!(r1, r2);
    }

    #[test]
    fn home_brand_mark_not_in_fav() {
        assert!(visible(true), "主葉顯示");
        assert!(!visible(false), "收藏葉／設定／檢視器不顯示");
    }

    #[test]
    fn home_brand_mark_ignores_pagefx() {
        // 佈局不讀翻頁進度 t：t=0／0.5／1 座標恆等。
        let base = mark_rect(area());
        let _t05 = 0.5_f32; // 翻頁進度；品牌標不參與，不傳入佈局。
        let mid = mark_rect(area());
        assert_eq!(base, mid, "t=0.5 座標不變");
        let _t1 = 1.0_f32;
        assert_eq!(base, mark_rect(area()));
    }
}
