//! 動效原語：照 GitHub jimmgreen/pulse 的 `src/ui/ui_motion.h` 移植
//! （只搬動效，皮膚不搬）。原則同原版：動畫只負責「確認動作」與「說明東西
//! 去哪了」，絕不延遲輸入——命中判定永遠用目標版面，動畫結束才畫到目標。
/// 阻尼彈簧參數（質量 1），數值照 Pulse 的 motion token
#[derive(Clone, Copy, Debug)]
pub struct SpringSpec {
    pub k: f32,
    pub c: f32,
}

pub const POP: SpringSpec = SpringSpec { k: 620.0, c: 30.0 }; // 選單、徽章、落地

/// 從 0 彈向 1 在第 t_ms 毫秒的位置（可能過衝 1）。
/// 定案移除 Pulse 彈簧動畫：一律即時到位（t>0 回 1），保留函式簽名與參數不動消費端。
pub fn spring_progress(_s: SpringSpec, t_ms: f32) -> f32 {
    if t_ms <= 0.0 { 0.0 } else { 1.0 }
}
