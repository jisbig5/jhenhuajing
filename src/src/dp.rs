//! DP:: 設計 tokens 常量層（spec-設計语言 §一）。
//! 純常量，無行為改動；面板尺寸／圓角／間距一律引用這層，不許各自寫魔法數。
//! 顏色不在此層（顏色走 Pal，見設計系統批）。

/// 圓角：chip
pub const R_CHIP: f32 = 6.0;
/// 圓角：收藏夾卡片
pub const R_CARD: f32 = 12.0;

/// 組內間距
pub const GAP_IN: f32 = 6.0;
/// 組間間距
pub const GAP_BETWEEN: f32 = 8.0;

/// 行高：單行
pub const ROW_H: f32 = 26.0;

/// 面板內邊距：桌面
pub const MARGIN_DESKTOP: f32 = 24.0;
/// 面板內邊距：窄窗 / 移動端
pub const MARGIN_NARROW: f32 = 12.0;
/// 裝不下時底部 sheet 高度（佔可用區比例）
pub const SHEET_H_RATIO: f32 = 0.70;
/// 照片格最小高
pub const CELL_MIN_H: f32 = 88.0;

/// 磚視圖卡寬（小檔）
pub const TILE_SMALL: f32 = 96.0;
/// 卡與卡、行與行間距
pub const TILE_GAP: f32 = 12.0;
/// 溢出方向邊緣漸隱寬度（px）
pub const EDGE_FADE: f32 = 24.0;
