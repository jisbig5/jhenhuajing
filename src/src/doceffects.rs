// 文件模式操作特效：移植 Pulse 的 ui_motion.h / item_check_motion.h /
// pane_header_animation.h / filter_animation.h 到 egui 即時模式。
//
// 定案口徑：
// - 特效只「確認動作、解釋去處」，绝不延遲輸入：命中測試一律用最終版面，
//   動畫只作用在繪製的矩形／透明度上，不改變任何按鈕位置或清單順序。
// - 動畫期間請求 repaint；結束後不再請求，避免空轉。
// - 全部狀態在 DocUi.fx（執行期），不進 cfg、不存檔；僅文件模式使用，
//   與圖片／影片／字體／主頁模式完全隔離。
// - 時間來源 egui 的 i.time（秒），與 Pulse 的 NowMs 等價但不是同一個時鐘。

use egui::Rect;
use std::collections::HashMap;

/// EaseOutCubic（Pulse RectMotion 的滑動曲線；動畫已移除，曲線僅留測試與備用）。
#[allow(dead_code)]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let r = 1.0 - t;
    1.0 - r * r * r
}

/// EaseOutBack（Pulse CopyFeedback 的小幅 pop 確認；帶一點過衝；動畫已移除，僅留測試與備用）。
#[allow(dead_code)]
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0;
    let u = t - 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

/// 矩形滑動（Pulse RectMotion）：高亮從上一位置滑到新位置；
/// 同一項目只是移動（捲動／改版面）時平移路徑即時跟隨，不從舊畫面飛入。
#[derive(Clone, Debug)]
pub struct RectGlide {
    from: [f32; 4],
    to: [f32; 4],
    cur: [f32; 4],
    start: f64,
    dur: f64,
    key: u64,
    ctx: u64,
    valid: bool,
}

impl Default for RectGlide {
    fn default() -> Self {
        Self {
            from: [0.0; 4], to: [0.0; 4], cur: [0.0; 4],
            start: 0.0, dur: 0.0, key: 0, ctx: 0, valid: false,
        }
    }
}

impl RectGlide {
    pub fn update(&mut self, ctx: u64, key: u64, target: Rect, now: f64, dur_ms: f32) -> Rect {
        // 定案移除滑動動畫：高亮即時落到目標矩形，不從舊位置滑入。
        let _ = (ctx, key, now, dur_ms);
        self.valid = false;
        target
    }

    pub fn active(&self, now: f64) -> bool {
        self.valid && now <= self.start + self.dur + 0.1
    }
}

/// 一次性 pop（Pulse CopyFeedback / ItemCheckMotion）：
/// dur 內以 EaseOutBack 放大，hold 期間維持，之後回到一般面貌。
#[derive(Clone, Debug, Default)]
pub struct Pop {
    start: f64,
    dur: f64,
    hold: f64,
    on: bool,
}

impl Pop {
    pub fn trigger(&mut self, now: f64, dur_ms: f32, hold_ms: f32) {
        // 定案移除 pop 動畫：觸發不記狀態，sample 永遠回常態。
        let _ = (now, dur_ms, hold_ms);
        self.on = false;
    }

    /// 回傳 (縮放, 是否正在特效中)。
    pub fn sample(&self, now: f64) -> (f32, bool) {
        let _ = now;
        (1.0, false)
    }

    pub fn active(&self, now: f64) -> bool {
        let _ = now;
        false
    }
}

/// 透明度淡入淡出（Pulse PaneHeaderAnimation / filter_animation）。
#[derive(Clone, Debug)]
pub struct Fade {
    from: f32,
    to: f32,
    cur: f32,
    start: f64,
    dur: f64,
    init: bool,
}

impl Default for Fade {
    fn default() -> Self {
        Self { from: 0.0, to: 0.0, cur: 0.0, start: 0.0, dur: 0.0, init: false }
    }
}

impl Fade {
    pub fn tick(&mut self, target: f32, now: f64, dur_ms: f32) -> f32 {
        // 定案移除淡入淡出：透明度即時對到目標，不做過渡。
        let _ = (now, dur_ms);
        self.init = true;
        self.cur = target;
        target
    }

    pub fn active(&self, now: f64) -> bool {
        let _ = now;
        false
    }
}

/// 選取打勾（Pulse ItemCheckMotion）：記錄每列上次選取狀態，
/// 由未選→選取時觸發 140ms pop；離開可見範圍兩幀後清掉。
#[derive(Clone, Debug)]
pub struct CheckState {
    pub selected: bool,
    pub seen: u64,
    pub pop: Pop,
}

impl Default for CheckState {
    fn default() -> Self {
        Self { selected: false, seen: 0, pop: Pop::default() }
    }
}

/// 文件模式特效總狀態（放在 DocUi.fx，不進 cfg）。
#[derive(Clone, Debug)]
pub struct DocFx {
    /// 左右欄選取高亮滑動（each pane 一份）。
    pub sel_glide: [RectGlide; 2],
    /// 左右欄 hover 高亮滑動。
    pub hover_glide: [RectGlide; 2],
    /// 作用欄標頭／邊框淡入（180ms）。
    pub head_fade: [Fade; 2],
    /// 搜尋列展開（140ms）。
    pub filter_fade: Fade,
    /// 複製確認 pop（按鈕原位 ✓，pop 240ms + hold 1200ms）。
    pub copy_pop: Pop,
    /// 各列選取打勾 pop。
    pub checks: HashMap<String, CheckState>,
    /// 新列 accent flash（Pulse ListShiftMotion arrival，900ms）：path → 起始時間。
    pub arrivals: HashMap<String, f64>,
    /// 上一幀可見路徑（用來偵測「新出現的列」）。
    pub prev_visible: Vec<String>,
    pub prev_ready: bool,
}

impl Default for DocFx {
    fn default() -> Self {
        Self {
            sel_glide: std::array::from_fn(|_| RectGlide::default()),
            hover_glide: std::array::from_fn(|_| RectGlide::default()),
            head_fade: std::array::from_fn(|_| Fade::default()),
            filter_fade: Fade::default(),
            copy_pop: Pop::default(),
            checks: HashMap::new(),
            arrivals: HashMap::new(),
            prev_visible: Vec::new(),
            prev_ready: false,
        }
    }
}

impl DocFx {
    /// 是否還有動畫在跑（用來決定要不要 request_repaint）。
    pub fn active(&self, now: f64) -> bool {
        if self.copy_pop.active(now) { return true; }
        if self.sel_glide.iter().any(|g| g.active(now)) { return true; }
        if self.hover_glide.iter().any(|g| g.active(now)) { return true; }
        if self.head_fade.iter().any(|f| f.active(now)) { return true; }
        if self.filter_fade.active(now) { return true; }
        if self.checks.values().any(|c| c.pop.active(now)) { return true; }
        if self.arrivals.values().any(|t| now - *t < 0.9) { return true; }
        false
    }

    /// 清掉離開可見範圍的打勾狀態（Pulse ItemCheckMotion 同款，避免無限增長）。
    pub fn prune_checks(&mut self, frame: u64) {
        self.checks.retain(|_, c| frame <= c.seen.saturating_add(2));
    }
}

/// 路徑 → 穩定 u64（FNV-1a），給 RectGlide 當 key；避免用列索引（排序會錯位）。
pub fn path_key(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_endpoints() {
        assert!((ease_out_cubic(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out_back(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!(ease_out_back(0.7) > 1.0, "EaseOutBack 要有過衝");
    }

    #[test]
    fn pop_lifecycle() {
        // Pulse pop 動畫已移除：trigger 不觸發，永遠常態、不在特效中。
        let mut p = Pop::default();
        assert!(!p.active(0.0));
        p.trigger(10.0, 240.0, 1200.0);
        assert!(!p.active(10.1));
        assert!(!p.active(11.0));
        assert_eq!(p.sample(10.1), (1.0, false));
    }

    #[test]
    fn path_key_stable_and_distinct() {
        assert_eq!(path_key("/a/b.txt"), path_key("/a/b.txt"));
        assert_ne!(path_key("/a/b.txt"), path_key("/a/c.txt"));
    }
}
