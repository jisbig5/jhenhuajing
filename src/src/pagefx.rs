//! 段4：主葉翻頁特效純數學層——Slide／Cube／Depth 三檔變換與翻頁判定。
//!
//! 只照數學模型以 egui 網格重建（參考 AOSP ViewPager.PageTransformer／Launcher3 Workspace，
//! Apache-2.0，不搬 Java 檔）。本模組不碰 ctx、不寫盤；進度 `t` 重用 `pagedrag.rs` 鏈路。

/// 壁紙視差係數：壁紙層同向平移內容位移的 0.42（三檔一致）。
pub const WALL_PARALLAX: f32 = 0.42;
/// Cube：相機距離（頁寬 W 的倍數）。
pub const CAMERA_DIST: f32 = 1.6;
/// 翻頁速度閾值：> 0.35 W/s 視為過頁（W＝內容頁寬）。
pub const VEL_THRESHOLD: f32 = 0.35;
/// 過半位移閾值：位移 > 半頁寬視為過頁。
pub const HALF_THRESHOLD: f32 = 0.5;

/// Slide：內容頁水平位移 `x = -W·t`。
pub fn slide_content_x(t: f32, w: f32) -> f32 {
    -w * t.clamp(0.0, 1.0)
}

/// Slide：壁紙層同向平移，係數 `WALL_PARALLAX`（視差）。
pub fn slide_wall_x(t: f32, w: f32) -> f32 {
    WALL_PARALLAX * slide_content_x(t, w)
}

/// Cube：繞 Y 軸角度（度）。`dir` -1／+1 決定轉向；`±90°·t`。
pub fn cube_angle(t: f32, dir: f32) -> f32 {
    dir * 90.0 * t.clamp(0.0, 1.0)
}

/// Cube 繞 Y 軸透視投影：`xn` 為頁內水平歸一位置（-0.5..0.5，相對頁中心），
/// 回傳屏幕水平歸一位置。相機距 `CAMERA_DIST·W`；四角 `x=±W/2`、`z=0`。
///
/// 旋轉後 `x'=x·cosθ+z·sinθ`、`z'=-x·sinθ+z·cosθ`；透視 `s = cam·x'/(cam+z')`。
pub fn cube_project(theta_deg: f32, xn: f32) -> f32 {
    let th = theta_deg.to_radians();
    let x = xn;
    let z = 0.0;
    let xr = x * th.cos() + z * th.sin();
    let zr = -x * th.sin() + z * th.cos();
    let cam = CAMERA_DIST;
    cam * xr / (cam + zr)
}

/// Cube 繞 Y 軸後的垂直縮放係數：同一深度 `zr` 下，上下邊按 `cam/(cam+zr)` 收縮，
/// 與水平投影同透視除數；左右側深度不同 → 上下邊兩端垂直縮放各異，形成梯形透視。
pub fn cube_vscale(theta_deg: f32, xn: f32) -> f32 {
    let th = theta_deg.to_radians();
    let zr = -xn * th.sin();
    (CAMERA_DIST / (CAMERA_DIST + zr)).clamp(0.3, 1.3)
}

/// Depth 變換結果：進入頁／退出頁各自的縮放、透明度、水平位移。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthFx {
    pub scale_in: f32,
    pub alpha_in: f32,
    pub x_in: f32,
    pub scale_out: f32,
    pub alpha_out: f32,
    pub x_out: f32,
}

/// Depth：進入頁 `scale 0.85→1`、`alpha 0.3→1`、`translate 0.25W→0`；退出頁反向。
pub fn depth(t: f32, w: f32) -> DepthFx {
    let t = t.clamp(0.0, 1.0);
    DepthFx {
        scale_in: 0.85 + 0.15 * t,
        alpha_in: 0.30 + 0.70 * t,
        x_in: 0.25 * w * (1.0 - t),
        scale_out: 1.0 - 0.15 * t,
        alpha_out: 1.0 - 0.70 * t,
        x_out: 0.25 * w * t,
    }
}

/// 主葉翻頁特效。前三檔沿用既有 Slide／Cube／Depth；其餘 12 檔照
/// AOSP Launcher3 Workspace／ViewPager PageTransformer／Activity 轉場語意重畫，
/// 與 `tranx::KINDS` 的「安卓」分類一一對應（depth 與既有 Depth 檔合流）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
    Slide,
    Cube,
    Depth,
    Stack,
    Accordion,
    Spin,
    Spring,
    Parallax,
    BgToFg,
    FgToBg,
    FadeThrough,
    FlipCard,
    CoverFlow,
    Sheet,
    Popup,
}

/// 由配置字串解析特效檔；未知值回落 Slide（默認）。
pub fn fx_kind(s: &str) -> Fx {
    match s {
        "cube" => Fx::Cube,
        "depth" => Fx::Depth,
        "stack" => Fx::Stack,
        "accordion" => Fx::Accordion,
        "spin" => Fx::Spin,
        "spring" => Fx::Spring,
        "parallax" => Fx::Parallax,
        "bgfg" => Fx::BgToFg,
        "fgbg" => Fx::FgToBg,
        "fadeout" => Fx::FadeThrough,
        "flipcard" => Fx::FlipCard,
        "coverflow" => Fx::CoverFlow,
        "sheet" => Fx::Sheet,
        "popup" => Fx::Popup,
        _ => Fx::Slide,
    }
}

/// 一頁在翻頁動畫中的完整二階變換（幾何＋透明度）。
/// 只用 scale／平移／alpha，不重排縮圖資料，也不碰 ctx、不寫盤。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageTransform {
    pub scale_x: f32,
    pub scale_y: f32,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}

impl Default for PageTransform {
    fn default() -> Self {
        Self { scale_x: 1.0, scale_y: 1.0, x: 0.0, y: 0.0, alpha: 1.0 }
    }
}

fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn cubic_out(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); 1.0 - (1.0 - t).powi(3) }
fn win(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }

/// 統翻頁變換入口。
///
/// `t` 是 `fx_t`（1→0 動畫前進；拖曳期 0→1）。`role` 0＝當前頁、1＝相鄰頁、-1＝無關頁。
/// 關鍵：拖曳期「將要到來」的是相鄰頁（role 1，t 由 0→1）；甩手後動畫期
/// 「將要到來」的是目前頁（role 0，t 由 1→0）。所以 presence 統一換算成
/// `role==1 ? t : 1-t`：0＝完全離開、1＝完整在場，兩階段共用同一條曲線。
pub fn page_transform(fx: Fx, t: f32, role: i32, w: f32, h: f32) -> PageTransform {
    if role < 0 { return PageTransform::default(); }
    let p = if role == 1 { t.clamp(0.0, 1.0) } else { 1.0 - t.clamp(0.0, 1.0) };
    let away = 1.0 - p;
    let mut z = PageTransform::default();
    match fx {
        Fx::Slide | Fx::Cube => {}
        // DepthPageTransformer：舊頁後退縮小變暗，新頁位移進場。沿用既有 depth() 純層。
        Fx::Depth => {
            let d = depth(p, w);
            z.scale_x = d.scale_in;
            z.scale_y = d.scale_in;
            z.alpha = d.alpha_in;
            z.x = d.x_in;
        }
        // 卡片堆疊：新頁從下方推上來，舊頁退成後面一張卡。
        Fx::Stack => {
            z.y = 0.65 * h * away;
            let s = 1.0 - 0.08 * away;
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = 1.0 - 0.30 * away;
        }
        // 手風琴：沿中線收合／展開。
        Fx::Accordion => { z.scale_x = p.max(0.02); }
        // 旋轉淡入：新頁轉半圈、由小放大進來（水平翻面用 scale_x 收放模擬）。
        Fx::Spin => {
            let s = 0.55 + 0.45 * smooth(p);
            z.scale_x = s * ((p * std::f32::consts::PI).cos().abs().max(0.05));
            z.scale_y = s;
            z.alpha = smooth(win(p, 0.0, 0.7));
        }
        // 彈性推入：overshoot interpolator，到位前再回彈一下。
        Fx::Spring => {
            let s = (cubic_out(p) + 0.10 * (p * std::f32::consts::PI).sin() * away).min(1.06);
            z.x = 0.4 * w * (1.0 - s);
        }
        // 視差滑動：壁紙走 0.42，內容走滿；這裡只補透明度淡入。
        Fx::Parallax => { z.alpha = smooth(win(p, 0.2, 1.0)); }
        // BackgroundToForeground：新頁從後方略小放大到前景。
        Fx::BgToFg => {
            let s = 0.85 + 0.15 * smooth(p);
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = smooth(win(p, 0.05, 1.0));
        }
        // ForegroundToBackground：舊頁往前放大淡出，新頁從側邊滑進。
        Fx::FgToBg => {
            let s = 1.0 + 0.18 * smooth(away);
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = 1.0 - 0.35 * smooth(away);
            z.x = 0.25 * w * away;
        }
        // Android fade through：舊頁先淡出，新頁再從略小放大淡入。
        Fx::FadeThrough => {
            let s = 0.94 + 0.06 * smooth(p);
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = smooth(win(p, 0.35, 1.0));
        }
        // 卡片翻轉：像翻一張卡片——舊頁橫向收成一片，新頁從另一側展開。
        Fx::FlipCard => { z.scale_x = (p * 2.0 - 1.0).max(0.02); }
        // 封面流：舊頁退旁邊、略縮變暗，新頁從另一頭滑進蓋上。
        Fx::CoverFlow => {
            let s = 0.86 + 0.14 * smooth(p);
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = smooth(win(p, 0.1, 1.0));
            z.x = -0.30 * w * away;
        }
        // 底部上滑（Bottom sheet）：新頁從畫面下緣整片推上來。
        Fx::Sheet => {
            z.y = h * (1.0 - cubic_out(p));
            z.alpha = 0.75 + 0.25 * p;
        }
        // 彈出縮放（Dialog 進場）：新頁由中心 0.8 倍放大，舊頁暗下去。
        Fx::Popup => {
            let s = 0.80 + 0.20 * cubic_out(p);
            z.scale_x = s;
            z.scale_y = s;
            z.alpha = smooth(win(p, 0.0, 0.6));
        }
    }
    z
}

/// 統一版面偏移入口：回傳 (內容頁水平位移, 壁紙水平位移)。
/// 各檔壁紙皆不旋轉，只以 0.42 視差平移；內容透視／縮放分量由各檔變換函式在磚繪製層取。
pub fn layout_offset(t: f32, w: f32, fx: Fx) -> (f32, f32) {
    let content = slide_content_x(t, w);
    let wall = slide_wall_x(t, w);
    let _ = fx; // 各檔水平平移口徑一致；差異在 page_transform 的縮放／透明度
    (content, wall)
}

/// 翻頁判定：速度 > `VEL_THRESHOLD`·W/s，或位移過半 → 翻頁；否則回彈。
/// `vel_x` 為指標速度（px/s，帶符號）；`dx` 為累計位移（px，帶符號）。
pub fn should_flip(vel_x: f32, dx: f32, w: f32) -> bool {
    if w <= 0.0 { return false; }
    let v_norm = vel_x.abs() / w;
    v_norm > VEL_THRESHOLD || dx.abs() > w * HALF_THRESHOLD
}

/// 貼圖快取鍵：同頁同槽位鍵穩定，連翻不重解碼。
pub fn cache_key(page: usize, slot: &str) -> String {
    format!("{slot}:{page}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fx_slide_parallax_ratio() {
        let w = 800.0;
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            let c = slide_content_x(t, w);
            let wall = slide_wall_x(t, w);
            if c != 0.0 {
                assert!((wall / c - WALL_PARALLAX).abs() < 1e-6);
            }
        }
        // t=0.5 內容位移半頁，壁紙 0.42·半頁。
        assert_eq!(slide_content_x(0.5, w), -w * 0.5);
        assert_eq!(slide_wall_x(0.5, w), WALL_PARALLAX * -w * 0.5);
    }

    #[test]
    fn page_fx_cube_angle_at_t() {
        // t=0.5 → 45°；t=1 → 90°；dir 反轉角度反號。
        assert_eq!(cube_angle(0.5, 1.0), 45.0);
        assert_eq!(cube_angle(1.0, 1.0), 90.0);
        assert_eq!(cube_angle(0.5, -1.0), -45.0);
        assert_eq!(cube_angle(0.0, 1.0), 0.0);
    }

    #[test]
    fn page_fx_depth_scale_alpha() {
        let w = 800.0;
        let start = depth(0.0, w);
        assert!((start.scale_in - 0.85).abs() < 1e-6);
        assert!((start.alpha_in - 0.30).abs() < 1e-6);
        assert!((start.scale_out - 1.0).abs() < 1e-6);
        assert!((start.alpha_out - 1.0).abs() < 1e-6);
        let end = depth(1.0, w);
        assert!((end.scale_in - 1.0).abs() < 1e-6);
        assert!((end.alpha_in - 1.0).abs() < 1e-6);
        assert!((end.scale_out - 0.85).abs() < 1e-6);
        assert!((end.alpha_out - 0.30).abs() < 1e-6);
        // 位移：進入頁 0.25W→0，退出頁 0→0.25W。
        assert!((start.x_in - 0.25 * w).abs() < 1e-6);
        assert!(start.x_in > end.x_in);
        assert!(start.x_out < end.x_out);
    }

    #[test]
    fn page_fx_snap_threshold() {
        let w = 800.0;
        // 速度 > 0.35 W/s（=280 px/s）→ 翻頁。
        assert!(should_flip(300.0, 0.0, w));
        // 位移過半（>400px）→ 翻頁。
        assert!(should_flip(0.0, 420.0, w));
        // 慢速小位移 → 回彈。
        assert!(!should_flip(100.0, 100.0, w));
        // 速度閾值邊界：280 px/s 恰為 0.35 W/s，不含等號。
        assert!(!should_flip(280.0, 0.0, w));
    }

    #[test]
    fn page_fx_slide_half_page_offset() {
        // 證據：t=0.5 時 Slide 內容位移 == 0.5W、壁紙位移 == 0.21W（0.42·0.5W）。
        let w = 800.0;
        let (content, wall) = layout_offset(0.5, w, Fx::Slide);
        assert!((content - (-0.5 * w)).abs() < 1e-6);
        assert!((wall - (-WALL_PARALLAX * 0.5 * w)).abs() < 1e-6);
        assert!((wall - (-0.21 * w)).abs() < 1e-6);
        // 三檔水平平移口徑一致（壁紙皆不旋轉）。
        for fx in [Fx::Slide, Fx::Cube, Fx::Depth] {
            let (c, wa) = layout_offset(0.5, w, fx);
            assert_eq!(c, content);
            assert_eq!(wa, wall);
        }
    }

    #[test]
    fn page_fx_cube_project_perspective() {
        // t=0.5 → 45°：兩側投影不對稱，遠側（zr>0）水平收縮。
        let near = cube_project(45.0, 0.5);
        let far = cube_project(45.0, -0.5);
        assert!(near.abs() > far.abs(), "遠側水平收縮");
        assert!(near > 0.0 && far < 0.0);
        // θ=0：正交無收縮，左右對稱。
        assert!((cube_project(0.0, 0.5) - 0.5).abs() < 1e-6);
        assert!((cube_project(0.0, -0.5) + 0.5).abs() < 1e-6);
    }

    #[test]
    fn page_fx_cube_vscale_perspective() {
        // 45°：近側（zr<0）垂直放大 >1，遠側（zr>0）垂直收縮 <1；θ=0 正交＝1。
        let near = cube_vscale(45.0, 0.5);
        let far = cube_vscale(45.0, -0.5);
        assert!(near > 1.0 && far < 1.0, "近側放大／遠側收縮");
        assert!((cube_vscale(0.0, 0.5) - 1.0).abs() < 1e-6);
        assert!((cube_vscale(0.0, -0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn page_fx_depth_half_progress() {
        // t=0.5：進入頁 scale 0.925／alpha 0.65；退出頁對稱同值。
        let w = 800.0;
        let d = depth(0.5, w);
        assert!((d.scale_in - 0.925).abs() < 1e-6);
        assert!((d.alpha_in - 0.65).abs() < 1e-6);
        assert!((d.scale_out - 0.925).abs() < 1e-6);
        assert!((d.alpha_out - 0.65).abs() < 1e-6);
        // 位移半程：進入頁 0.125W、退出頁 0.125W。
        assert!((d.x_in - 0.125 * w).abs() < 1e-6);
        assert!((d.x_out - 0.125 * w).abs() < 1e-6);
    }

    #[test]
    fn page_fx_cache_no_redecode() {
        // 同頁連翻 20 次，快取鍵不變 → 貼圖 id 可穩定複用，不重解碼。
        let key0 = cache_key(3, "home");
        for _ in 0..20 {
            assert_eq!(cache_key(3, "home"), key0);
        }
        // 換頁才換鍵。
        assert_ne!(cache_key(3, "home"), cache_key(4, "home"));
    }

    #[test]
    fn page_fx_android_kinds_parse() {
        // tranx::KINDS「安卓」分類逐項可解析；未知值回落 Slide。
        for (k, fx) in [
            ("depth", Fx::Depth), ("stack", Fx::Stack), ("accordion", Fx::Accordion),
            ("spin", Fx::Spin), ("spring", Fx::Spring), ("parallax", Fx::Parallax),
            ("bgfg", Fx::BgToFg), ("fgbg", Fx::FgToBg), ("fadeout", Fx::FadeThrough),
            ("flipcard", Fx::FlipCard), ("coverflow", Fx::CoverFlow),
            ("sheet", Fx::Sheet), ("popup", Fx::Popup),
        ] {
            assert_eq!(fx_kind(k), fx, "{k}");
        }
        assert_eq!(fx_kind("slide"), Fx::Slide);
        assert_eq!(fx_kind("cube"), Fx::Cube);
        assert_eq!(fx_kind("未來特效"), Fx::Slide);
    }

    #[test]
    fn page_fx_presence_unifies_drag_and_animation() {
        // 拖曳期到來的是相鄰頁(role 1, t 0→1)；甩手後到來的是目前頁(role 0, t 1→0)。
        // 兩階段的 presence 必須一致：起點皆 0（未到）、終點皆 1（到齊）。
        let d0 = page_transform(Fx::Depth, 0.0, 1, 800.0, 600.0);
        let d1 = page_transform(Fx::Depth, 1.0, 0, 800.0, 600.0);
        assert!((d0.scale_x - d1.scale_x).abs() < 1e-6);
        assert!((d0.alpha - d1.alpha).abs() < 1e-6);
        assert!((d0.x - d1.x).abs() < 1e-6);
        // 完整在場時所有特效都回到 identity（Cube 透视另算）。
        // role 1 即將到來頁：t=1 在場；role 0 目前頁：t=0 在場。
        for fx in [Fx::Slide, Fx::Depth, Fx::Stack, Fx::Accordion, Fx::Spin,
                   Fx::Spring, Fx::Parallax, Fx::BgToFg, Fx::FgToBg,
                   Fx::FadeThrough, Fx::FlipCard, Fx::CoverFlow, Fx::Sheet, Fx::Popup] {
            let z = page_transform(fx, 1.0, 1, 800.0, 600.0);
            let z0 = page_transform(fx, 0.0, 0, 800.0, 600.0);
            assert!((z0.alpha - 1.0).abs() < 1e-6, "{fx:?} 目前頁在場 alpha 未回到 1");
            assert!((z.alpha - 1.0).abs() < 1e-6, "{fx:?} alpha 未回到 1");
            assert!((z.x).abs() < 1e-6 && (z.y).abs() < 1e-6, "{fx:?} 位移未回到 0");
        }
    }

    #[test]
    fn page_fx_android_effects_have_motion() {
        let w = 800.0;
        let h = 600.0;
        // 每檔在「尚未到場」時都必須和 identity 有可見差異，否則等於沒特效。
        for fx in [Fx::Depth, Fx::Stack, Fx::Accordion, Fx::Spin, Fx::Spring,
                   Fx::Parallax, Fx::BgToFg, Fx::FgToBg, Fx::FadeThrough,
                   Fx::FlipCard, Fx::CoverFlow, Fx::Sheet, Fx::Popup] {
            let z = page_transform(fx, 0.0, 1, w, h);
            let moved = (z.scale_x - 1.0).abs() > 1e-3 || (z.scale_y - 1.0).abs() > 1e-3
                || z.x.abs() > 1e-3 || z.y.abs() > 1e-3 || (z.alpha - 1.0).abs() > 1e-3;
            assert!(moved, "{fx:?} 起始幀沒有任何變化");
        }
        // 幾個代表性數值：Sheet 從下方一整頁推上；FlipCard 由 0 寬展開。
        let sheet = page_transform(Fx::Sheet, 0.0, 1, w, h);
        assert!((sheet.y - h).abs() < 1e-6);
        let flip = page_transform(Fx::FlipCard, 0.0, 1, w, h);
        assert!(flip.scale_x <= 0.02 + 1e-6);
    }
}
