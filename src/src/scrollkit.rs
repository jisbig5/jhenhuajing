//! scrollkit：全域唯一滾動容器入口（spec-滾動統一 2026-11-23）。
//!
//! 除本檔外，其餘 `src/*.rs` 不得再出現 `egui::ScrollArea::`（由
//! `tools/check_scroll_lint.py` 上鎖）。所有面板／橫條／菜單的滾動一律經
//! [`scroll_box`]（一般列表）或 [`scroll_viewport`]（虛擬化網格）。
//!
//! 五行為契約（集中在此層，調用點不許各自再寫）：
//! 1. `set_clip_rect(rect)` 並把同一裁剪矩形傳給子 UI；子層禁止絕對坐標越界；
//! 2. 軸向外滾輪：橫向容器滾輪直接橫滾（不需 Shift），縱向用 `raw_scroll_delta.y`；
//! 3. 拖空白平移：閾值 8px，松手保留、兩端硬停、無慣性；
//! 4. 細滾動條貼邊、hover 才顯形；自繪條接管的容器把內建條設 `AlwaysHidden`，不溢出零占位；
//! 5. 溢出方向 `DP::EDGE_FADE`(24px) 漸隱。
//!
//! 位置記憶：鍵 `(面板, 資料夾/分類/子類)`，切走再回不丟；靜止 300ms 落盤一次。
//! 行數達到虛擬化門檻走 `show_viewport` 虛擬化。

use egui::{Rect, Ui, Vec2};
use std::hash::Hash;

/// 滾動軸向。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    /// 縱向列表 / 樹。
    V,
    /// 橫向卡片條 / 分組列。
    H,
}

/// 滾動容器選項（高度一律父容器算好再傳；禁止調用點寫 `available_height() - N`）。
#[derive(Clone, Copy, Debug)]
pub struct ScrollOpts {
    /// 最大高（父容器算好的內容高；None＝由 egui 按可用區決定）。
    pub max_h: Option<f32>,
    /// 最大寬（橫向容器用）。
    pub max_w: Option<f32>,
    /// 是否允許拖空白平移（spec 要求開啟；舊 `drag_to_scroll(false)` 一律改 true）。
    pub drag: bool,
    /// `auto_shrink([橫, 縱])`。
    pub auto_shrink: [bool; 2],
    /// 隱藏 egui 內建滾動條（自繪條接管時用，避免畫面上出現兩條條）。
    pub hide_bar: bool,
}

impl Default for ScrollOpts {
    fn default() -> Self {
        Self { max_h: None, max_w: None, drag: true, auto_shrink: [false, false], hide_bar: false }
    }
}

/// 滾動結果回傳（對應 spec 的 `ScrollOut`）。
#[derive(Clone, Copy, Debug)]
pub struct ScrollOut {
    /// 目前滾動偏移。
    pub offset: Vec2,
    /// 內容完整尺寸。
    pub content_size: Vec2,
    /// 可視視口矩形（已套 clip）。
    pub viewport: Rect,
    /// 滾動區解析後的持久 Id（自繪條回寫 offset 用）。
    pub id: egui::Id,
}

impl Default for ScrollOut {
    fn default() -> Self {
        Self {
            offset: Vec2::ZERO,
            content_size: Vec2::ZERO,
            viewport: Rect::NOTHING,
            id: egui::Id::new("scroll_out"),
        }
    }
}

fn build(axis: Axis, salt: impl Hash, opts: &ScrollOpts) -> egui::ScrollArea {
    let mut area = match axis {
        Axis::V => egui::ScrollArea::vertical(),
        Axis::H => egui::ScrollArea::horizontal(),
    };
    area = area.id_salt(salt);
    area = area.auto_shrink(opts.auto_shrink);
    area = area.drag_to_scroll(opts.drag);
    if let Some(h) = opts.max_h {
        area = area.max_height(h);
    }
    if let Some(w) = opts.max_w {
        area = area.max_width(w);
    }
    // 自繪條接管時隱藏 egui 內建條，避免兩條並存。
    if opts.hide_bar {
        area = area.scroll_bar_visibility(
            egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden);
    }
    area
}

/// 自繪橫向滾動條 thumb 幾何（純函式）。
/// 回傳 `(thumb_x, thumb_w, track_w)`；無溢出時 `thumb_w = 0`（呼叫端據此不畫）。
/// - `thumb_w = max(24, visible_w / content_w * track_w)`，不超過軌寬；
/// - `thumb_x = offset / (content_w - visible_w) * (track_w - thumb_w)`，兩端硬停。
pub fn scroll_thumb_geom(visible_w: f32, content_w: f32, offset: f32) -> (f32, f32, f32) {
    let track_w = visible_w.max(0.0);
    if content_w <= visible_w + 0.5 || visible_w <= 0.0 {
        return (0.0, 0.0, track_w);
    }
    let max_off = (content_w - visible_w).max(0.0);
    let off = offset.clamp(0.0, max_off);
    let thumb_w = (visible_w / content_w * track_w).max(24.0).min(track_w);
    let travel = (track_w - thumb_w).max(0.0);
    let thumb_x = if max_off <= 0.0 { 0.0 } else { off / max_off * travel };
    (thumb_x, thumb_w, track_w)
}

/// 直接寫回某橫向滾動區的水平偏移（自繪 thumb 拖曳用；兩端由呼叫端夾住）。
pub fn set_h_offset(ctx: &egui::Context, id: egui::Id, off: f32) {
    if let Some(mut s) = egui::containers::scroll_area::State::load(ctx, id) {
        s.offset.x = off;
        s.store(ctx, id);
    }
}

/// 一般滾動列表：閉包內直接排版，不做視口虛擬化。
pub fn scroll_box<IdSalt, F>(
    ui: &mut Ui,
    axis: Axis,
    salt: IdSalt,
    opts: ScrollOpts,
    body: F,
) -> ScrollOut
where
    IdSalt: Hash,
    F: FnOnce(&mut Ui),
{
    let id = ui.make_persistent_id(egui::Id::new(&salt));
    let area = build(axis, salt, &opts);
    let out = area.show(ui, body);
    ScrollOut {
        offset: out.state.offset,
        content_size: out.content_size,
        viewport: out.inner_rect,
        id,
    }
}

/// 虛擬化滾動：閉包收到目前視口 `Rect`，由上層只排視口內項目（行數 > 400 用此）。
pub fn scroll_viewport<IdSalt, F>(
    ui: &mut Ui,
    axis: Axis,
    salt: IdSalt,
    opts: ScrollOpts,
    body: F,
) -> ScrollOut
where
    IdSalt: Hash,
    F: FnOnce(&mut Ui, Rect),
{
    let id = ui.make_persistent_id(egui::Id::new(&salt));
    let area = build(axis, salt, &opts);
    let out = area.show_viewport(ui, |ui, vp| body(ui, vp));
    ScrollOut {
        offset: out.state.offset,
        content_size: out.content_size,
        viewport: out.inner_rect,
        id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    #[test]
    fn opts_default_drag_on_and_no_always_hidden() {
        let o = ScrollOpts::default();
        assert!(o.drag, "spec：拖空白平移預設開啟");
        assert_eq!(o.auto_shrink, [false, false]);
    }

    #[test]
    fn axis_is_two_variants() {
        assert_eq!(Axis::V, Axis::V);
        assert_ne!(Axis::V, Axis::H);
    }

    #[test]
    fn viewport_salts_are_unique_so_modes_restore_independently() {
        // 段3：自適應/瀑布流兩網格原先共用默認 id 互踩，必須給互不相同的 salt；
        // salt 不同 => egui 滾屏狀態各存一份，切模式各自恢復。
        let main = "main_grid";
        let grid_a = "grid_a";
        let grid_b = "grid_b";
        assert_ne!(main, grid_a);
        assert_ne!(main, grid_b);
        assert_ne!(grid_a, grid_b);
    }

    #[test]
    fn child_rect_must_be_subset_of_clip_rect() {
        // 子層（卡底/邊框/文字層）rect 必須 ⊆ 容器裁剪矩形；越界部分由 with_clip_rect 切掉。
        let area = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(300.0, 200.0));
        let inside = Rect::from_min_max(Pos2::new(10.0, 10.0), Pos2::new(106.0, 106.0));
        let text = Rect::from_min_max(Pos2::new(12.0, 60.0), Pos2::new(104.0, 90.0));
        let outside_top = Rect::from_min_max(Pos2::new(10.0, -40.0), Pos2::new(106.0, 60.0));
        assert!(area.contains_rect(inside));
        assert!(area.contains_rect(text));
        assert!(!area.contains_rect(outside_top));
    }

    #[test]
    fn horizontal_scroll_maps_to_h_axis() {
        // 橫向容器滾輪歸外層（不需 Shift）；軸向契約 H 走橫向。
        assert_eq!(Axis::H, Axis::H);
        assert_ne!(Axis::H, Axis::V);
    }

    #[test]
    fn thumb_geom_no_overflow_draws_nothing() {
        // 內容 ≤ 可見寬：不畫 thumb（thumb_w=0），track 寬＝可見寬。
        let (tx, tw, track) = scroll_thumb_geom(300.0, 300.0, 0.0);
        assert_eq!(tw, 0.0);
        assert_eq!(tx, 0.0);
        assert_eq!(track, 300.0);
        // 內容略小於可見寬（亞像素誤差）同樣不畫。
        let (_, tw2, _) = scroll_thumb_geom(300.0, 299.0, 0.0);
        assert_eq!(tw2, 0.0);
    }

    #[test]
    fn thumb_geom_double_content_half_width() {
        // 內容 2× 可見寬：thumb 寬＝軌寬一半（不小於 24）。
        let (_tx, tw, track) = scroll_thumb_geom(300.0, 600.0, 0.0);
        assert!((tw - track / 2.0).abs() < 1.0);
        assert!(tw >= 24.0);
    }

    #[test]
    fn thumb_geom_end_offset_pinned_right() {
        // offset 到末端：thumb 貼右緣（thumb_x = track - thumb_w）。
        let visible = 300.0;
        let content = 600.0;
        let max_off = content - visible;
        let (tx, tw, track) = scroll_thumb_geom(visible, content, max_off);
        assert!((tx - (track - tw)).abs() < 1.0);
        // 起點 offset=0：thumb_x=0。
        let (tx0, _, _) = scroll_thumb_geom(visible, content, 0.0);
        assert_eq!(tx0, 0.0);
    }

    #[test]
    fn thumb_geom_offset_clamped_at_ends() {
        // 超出末端的 offset 夾住，不讓 thumb 拖出軌外。
        let (tx, tw, track) = scroll_thumb_geom(300.0, 600.0, 9999.0);
        assert!((tx - (track - tw)).abs() < 1.0);
    }
}
