//! 轉場＝一堆貼圖四邊形疊起來。原樣移植自 DeckCraft（MIT）。
//!
//! A frame is drawn over black: each [`Layer`] maps part of a source image (old slide, new slide,
//! their backgrounds or contents alone, or a solid colour) onto a quad in slide-unit space (0..1, y
//! down), with an opacity per corner. Perspective comes from projecting 3-D cards
//! ([`crate::layer_mesh`] keeps their textures straight); soft edges come from per-corner opacity
//! ramps; wedges are triangles (4th corner repeats the 3rd).
//!
//! The motions, curves, directions and option meanings were measured frame by frame on
//! PowerPoint's video export of synthetic decks (`plan/powerpoint/tools/synth_transitions.ps1`).
//! The effects themselves live in [`fx`].

pub mod ease;
pub mod fx;
pub mod geom;


/// 夾在 [lo,hi] 之間；NaN 就取 `def`（照原版）。
pub fn clampf(v: f64, lo: f64, hi: f64, def: f64) -> f64 {
    if v.is_finite() { v.max(lo).min(hi) } else { def }
}


/// 轉場清單：(id, 中文名, 分類, 預設時長 ms, 選項)。中文名照 PowerPoint 繁中版。
pub static KINDS: &[(&str, &str, &str, u32, &[&str])] = &[
    ("none", "無", "基本", 0, &[]),
    ("morph", "轉化", "基本", 2000, &["objects", "words", "characters"]),
    ("fade", "淡出", "基本", 700, &["smoothly", "throughBlack"]),
    ("push", "推入", "基本", 1000, &["u", "d", "l", "r"]),
    ("wipe", "擦除", "基本", 1000, &["r", "l", "u", "d", "ru", "lu", "rd", "ld"]),
    ("split", "分割", "基本", 1500, &["vertOut", "vertIn", "horzOut", "horzIn"]),
    ("reveal", "揭示", "基本", 2000, &["smoothlyLeft", "smoothlyRight", "blackLeft", "blackRight"]),
    ("cut", "切換", "基本", 0, &["", "throughBlack"]),
    ("randomBar", "隨機條紋", "基本", 1000, &["vert", "horz"]),
    ("shape", "形狀", "基本", 2000, &["circle", "diamond", "plus", "in", "out"]),
    ("uncover", "揭開", "基本", 1000, &["l", "r", "u", "d", "lu", "ru", "ld", "rd"]),
    ("cover", "覆蓋", "基本", 1000, &["l", "r", "u", "d", "lu", "ru", "ld", "rd"]),
    ("flash", "閃光", "基本", 1000, &[]),
    ("fallOver", "翻倒", "絢麗", 2000, &["l", "r"]),
    ("drape", "垂簾", "絢麗", 2000, &["l", "r"]),
    ("curtains", "幕布", "絢麗", 2000, &[]),
    ("wind", "風", "絢麗", 2000, &["l", "r"]),
    ("prestige", "威望", "絢麗", 2000, &[]),
    ("fracture", "碎裂", "絢麗", 2000, &[]),
    ("crush", "壓碎", "絢麗", 2000, &[]),
    ("peelOff", "剝落", "絢麗", 1500, &["l", "r"]),
    ("pageCurlDouble", "葉面捲曲", "絢麗", 1500, &["l", "r", "singleL", "singleR"]),
    ("airplane", "飛行", "絢麗", 2000, &["l", "r"]),
    ("origami", "折紙", "絢麗", 2000, &["l", "r"]),
    ("dissolve", "溶解", "絢麗", 1200, &[]),
    ("checker", "棋盤", "絢麗", 1500, &["horz", "vert"]),
    ("blinds", "百葉窗", "絢麗", 1600, &["vert", "horz"]),
    ("clock", "時鐘", "絢麗", 2000, &["clockwise", "counterClockwise", "wedge"]),
    ("ripple", "漣漪", "絢麗", 1400, &["center", "lu", "ru", "ld", "rd"]),
    ("honeycomb", "蜂巢", "絢麗", 3000, &[]),
    ("glitter", "閃爍", "絢麗", 2500, &["l", "r", "u", "d", "hexL", "hexR", "hexU", "hexD"]),
    ("vortex", "漩渦", "絢麗", 3000, &["l", "r", "u", "d"]),
    ("shred", "撕碎", "絢麗", 2000, &["stripsIn", "stripsOut", "particlesIn", "particlesOut"]),
    ("switch", "交替", "絢麗", 1250, &["l", "r"]),
    ("flip", "翻轉", "絢麗", 1250, &["l", "r"]),
    ("gallery", "畫廊", "絢麗", 1500, &["l", "r"]),
    ("cube", "立方體", "絢麗", 1250, &["l", "r", "u", "d"]),
    ("doors", "門", "絢麗", 1400, &["vert", "horz"]),
    ("box", "盒子", "絢麗", 1250, &["l", "r", "u", "d"]),
    ("comb", "梳狀", "絢麗", 1000, &["horz", "vert"]),
    ("zoom", "縮放", "絢麗", 1000, &["in", "out", "rotate"]),
    ("random", "隨機", "絢麗", 2000, &[]),
    ("pan", "平移", "動態內容", 1000, &["u", "d", "l", "r"]),
    ("ferris", "摩天輪", "動態內容", 2000, &["l", "r"]),
    ("conveyor", "傳送帶", "動態內容", 2000, &["l", "r"]),
    ("rotate", "旋轉", "動態內容", 2000, &["l", "r", "u", "d"]),
    ("window", "窗", "動態內容", 1250, &["vert", "horz"]),
    ("orbit", "軌道", "動態內容", 2000, &["l", "r", "u", "d"]),
    ("flythrough", "穿越", "動態內容", 1000, &["in", "out", "inBounce", "outBounce"]),
    // Android 系的翻頁語彙（Launcher3 Workspace／ViewPager PageTransformer／Activity 轉場），
    // 使用者要求把它們收進「過渡動畫」一起選。
    ("depth", "深度", "安卓", 1200, &["l", "r"]),
    ("stack", "卡片堆疊", "安卓", 1100, &[]),
    ("accordion", "手風琴", "安卓", 1000, &["horz", "vert"]),
    ("spin", "旋轉淡入", "安卓", 1200, &[]),
    ("spring", "彈性推入", "安卓", 900, &["l", "r"]),
    ("parallax", "視差滑動", "安卓", 1000, &["l", "r"]),
    ("bgfg", "背景轉前景", "安卓", 1000, &[]),
    ("fgbg", "前景轉背景", "安卓", 1000, &["l", "r"]),
    ("fadeout", "淡出淡入", "安卓", 900, &[]),
    ("flipcard", "卡片翻轉", "安卓", 900, &["l", "r"]),
    ("coverflow", "封面流", "安卓", 1000, &["l", "r"]),
    ("sheet", "底部上滑", "安卓", 800, &[]),
    ("popup", "彈出縮放", "安卓", 700, &[]),
];

/// 找某一種轉場的預設時長（ms）
pub fn kind_dur_ms(kind: &str) -> u32 {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.3).unwrap_or(800)
}

/// 把設定裡的字串拆成（種類, 選項）：`"push:l"` → ("push","l")；

/// What a layer shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The outgoing slide.
    Old,
    /// The incoming slide.
    New,
    Black,
    White,
    /// The outgoing slide's background (background fill plus master and layout graphics) alone.
    OldBack,
    /// The incoming slide's background alone.
    NewBack,
    /// The outgoing slide's own shapes alone, over transparency.
    OldContent,
    /// The incoming slide's own shapes alone, over transparency.
    NewContent,
}

impl Source {
}

fn ones() -> [f64; 4] {
    [1.0; 4]
}

/// One textured quad of a transition frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub source: Source,
    /// Source sub-rectangle in uv space (0..1): l, t, r, b (bounds of `uv`).
    pub src: [f64; 4],
    /// Destination corners in slide-unit space: tl, tr, br, bl.
    pub quad: [[f64; 2]; 4],
    /// Texture coordinate of each destination corner (tl, tr, br, bl). For plain rectangles these
    /// are the corners of `src`; triangles and mirrored flaps carry their own. Draw with these.
    pub uv: [[f64; 2]; 4],
    pub alpha: f64,
    /// Opacity of each corner (tl, tr, br, bl), multiplied by `alpha` and interpolated across the
    /// quad: soft edges and feathered masks.
    pub fade: [f64; 4],
}

pub(crate) type R = [f64; 4];
pub(crate) type P = [f64; 2];
pub(crate) type Q = [[f64; 2]; 4];
pub(crate) const FULL: R = [0.0, 0.0, 1.0, 1.0];

pub(crate) fn corners(r: R) -> Q {
    [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]
}

impl Layer {
    /// The whole source over the whole slide.
    pub fn full(source: Source, alpha: f64) -> Layer {
        Layer::rect(source, FULL, FULL, alpha)
    }
    /// `src` rectangle of the source drawn into the `dst` rectangle.
    pub fn rect(source: Source, src: R, dst: R, alpha: f64) -> Layer {
        Layer { source, src, quad: corners(dst), uv: corners(src), alpha, fade: ones() }
    }
    /// `src` rectangle of the source drawn onto a quad.
    pub fn quad(source: Source, src: R, quad: Q, alpha: f64) -> Layer {
        Layer { source, src, quad, uv: corners(src), alpha, fade: ones() }
    }
    /// The part of the source under `dst` drawn in place.
    pub(crate) fn inplace(source: Source, dst: R, alpha: f64) -> Layer {
        Layer::rect(source, dst, dst, alpha)
    }
    /// A triangle with its own texture coordinates and corner opacities.
    pub(crate) fn tri_uv(source: Source, p: [P; 3], uv: [P; 3], fade: [f64; 3], alpha: f64) -> Layer {
        let xs = [uv[0][0], uv[1][0], uv[2][0]];
        let ys = [uv[0][1], uv[1][1], uv[2][1]];
        let mn = |v: [f64; 3]| v.iter().copied().fold(f64::INFINITY, f64::min);
        let mx = |v: [f64; 3]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Layer {
            source,
            src: [mn(xs), mn(ys), mx(xs), mx(ys)],
            quad: [p[0], p[1], p[2], p[2]],
            uv: [uv[0], uv[1], uv[2], uv[2]],
            alpha,
            fade: [fade[0], fade[1], fade[2], fade[2]],
        }
    }
    /// With corner opacities.
    pub(crate) fn faded(mut self, fade: [f64; 4]) -> Layer {
        self.fade = fade;
        self
    }
    /// A black copy of this layer's shape at `k` of its opacity: shading a card.
    pub(crate) fn shade(&self, k: f64) -> Layer {
        Layer { source: Source::Black, alpha: self.alpha * k.clamp(0.0, 1.0), ..*self }
    }
    fn sanitized(mut self) -> Layer {
        let f = |v: f64| if v.is_finite() { v.clamp(-1.0e6, 1.0e6) } else { 0.0 };
        for v in self.src.iter_mut() {
            *v = f(*v).clamp(0.0, 1.0);
        }
        for c in self.quad.iter_mut().chain(self.uv.iter_mut()) {
            c[0] = f(c[0]);
            c[1] = f(c[1]);
        }
        for c in self.uv.iter_mut() {
            c[0] = c[0].clamp(0.0, 1.0);
            c[1] = c[1].clamp(0.0, 1.0);
        }
        for a in self.fade.iter_mut() {
            *a = clampf(*a, 0.0, 1.0, 0.0);
        }
        self.alpha = clampf(self.alpha, 0.0, 1.0, 0.0);
        self
    }
}

/// Slide aspect assumed by [`transition_layers`] (16:9).
pub const DEFAULT_ASPECT: f64 = 16.0 / 9.0;


/// Layers of the transition `kind` with `option` at linear progress `t` (0..1; the effect applies
/// its own easing) on a slide `aspect` wide per unit of height. Draw in order over black. At
/// `t >= 1` the result is the new slide alone; at `t <= 0` (or NaN) the old slide alone. Morph
/// returns a plain crossfade (the UI renders morph frames with [`crate::morph_frame`]). Layers
/// with [`Source::is_part`] sources need the slides rendered as background and content
/// ([`uses_slide_parts`]).
pub fn transition_frame(kind: &str, option: &str, t: f64, aspect: f64) -> Vec<Layer> {
    let t = clampf(t, 0.0, 1.0, 0.0);
    let aspect = if aspect.is_finite() && aspect > 0.01 { aspect.min(100.0) } else { DEFAULT_ASPECT };
    let v = if t >= 1.0 {
        vec![Layer::full(Source::New, 1.0)]
    } else if t <= 0.0 {
        vec![Layer::full(Source::Old, 1.0)]
    } else {
        fx::layers(kind, option, t, aspect, 0)
    };
    v.into_iter().map(Layer::sanitized).filter(|l| l.alpha > 0.0 && l.fade.iter().any(|a| *a > 0.0)).collect()
}


// ---------------- 在本程式裡畫出來 ----------------

/// 一張轉場要用的貼圖：舊畫面／新畫面各一張（都是整窗截圖，靠 uv 裁到檔案顯示區）
#[derive(Clone)]
pub struct Texes {
    pub old: Option<egui::TextureId>,
    pub new: Option<egui::TextureId>,
    /// 貼圖裡對應「檔案顯示區」的 uv 範圍（0..1），依 舊／新 各自記
    pub uv_old: [f32; 4],
    pub uv_new: [f32; 4],
}

/// 一次轉場的狀態
#[derive(Clone)]
pub struct Anim {
    pub kind: String,
    pub opt: String,
    pub t0: f64,
    pub dur: f64,
    pub old: Option<egui::TextureHandle>,
    pub new: Option<egui::TextureHandle>,
    pub uv_old: [f32; 4],
    pub uv_new: [f32; 4],
}

impl Anim {
    pub fn texes(&self) -> Texes {
        Texes {
            old: self.old.as_ref().map(|t| t.id()),
            new: self.new.as_ref().map(|t| t.id()),
            uv_old: self.uv_old,
            uv_new: self.uv_new,
        }
    }
}

/// 設定裡存的是 `"kind:opt"`（舊值如 `crossfade`／`slide_left` 也認得）
pub fn parse_spec(spec: &str) -> (String, String) {
    let s = spec.trim();
    let s = s.trim_start_matches("fast_");
    let m = || match s {
        "crossfade" => ("fade".to_string(), "smoothly".to_string()),
        "zoom_in" => ("zoom".to_string(), "in".to_string()),
        "zoom_out" => ("zoom".to_string(), "out".to_string()),
        "slide_left" => ("push".to_string(), "l".to_string()),
        "slide_right" => ("push".to_string(), "r".to_string()),
        "slide_up" => ("push".to_string(), "u".to_string()),
        "slide_down" => ("push".to_string(), "d".to_string()),
        _ => ("fade".to_string(), "smoothly".to_string()),
    };
    match s.split_once(':') {
        Some((k, o)) => (k.to_string(), o.to_string()),
        None => {
            if s == "none" || KINDS.iter().any(|x| x.0 == s) {
                let opt = KINDS.iter().find(|x| x.0 == s).and_then(|x| x.4.first().copied()).unwrap_or("");
                (s.to_string(), opt.to_string())
            } else {
                m()
            }
        }
    }
}

fn uv_at(uvr: [f32; 4], u: f64, v: f64) -> egui::Pos2 {
    egui::pos2(
        uvr[0] + (uvr[2] - uvr[0]) * u as f32,
        uvr[1] + (uvr[3] - uvr[1]) * v as f32,
    )
}

/// 把一帧的图层画到 `pane` 上（先垫一层底色，旧版是画在黑底上）
pub fn paint(painter: &egui::Painter, layers: &[Layer], pane: egui::Rect, tx: &Texes, bg: egui::Color32) {
    painter.rect_filled(pane, 0.0, bg);
    let w = pane.width().max(1.0);
    let h = pane.height().max(1.0);
    for l in layers {
        let alpha = (l.alpha * 255.0).clamp(0.0, 255.0) as u8;
        // 純色圖層（黑／白）：不必貼圖
        let solid = match l.source {
            // 原版鋪的是黑場；本程式的圖片區不是全幅畫面，改成鋪主題底色，邊緣才不會突然一片黑
            Source::Black => Some(egui::Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha)),
            Source::White => Some(egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
            _ => None,
        };
        if let Some(c) = solid {
            let q = l.quad;
            let pts = [
                egui::pos2(pane.min.x + q[0][0] as f32 * w, pane.min.y + q[0][1] as f32 * h),
                egui::pos2(pane.min.x + q[1][0] as f32 * w, pane.min.y + q[1][1] as f32 * h),
                egui::pos2(pane.min.x + q[2][0] as f32 * w, pane.min.y + q[2][1] as f32 * h),
                egui::pos2(pane.min.x + q[3][0] as f32 * w, pane.min.y + q[3][1] as f32 * h),
            ];
            let fa = [l.fade[0], l.fade[1], l.fade[2], l.fade[3]];
            painter.add(tri_mesh(None, &pts, &[egui::pos2(0.0, 0.0); 4], c, &fa));
            continue;
        }
        // 舊／新 兩張貼圖
        let (tid, uvr) = match l.source {
            Source::Old | Source::OldBack => (tx.old, tx.uv_old),
            Source::New | Source::NewBack => (tx.new, tx.uv_new),
            // 內容單獨一層：我們沒有「只有形狀」的貼圖，當透明處理（原版就是疊在透明上）
            Source::OldContent | Source::NewContent => (None, tx.uv_new),
            Source::Black | Source::White => (None, tx.uv_new),
        };
        let Some(tid) = tid else { continue };
        let q = l.quad;
        let pts = [
            egui::pos2(pane.min.x + q[0][0] as f32 * w, pane.min.y + q[0][1] as f32 * h),
            egui::pos2(pane.min.x + q[1][0] as f32 * w, pane.min.y + q[1][1] as f32 * h),
            egui::pos2(pane.min.x + q[2][0] as f32 * w, pane.min.y + q[2][1] as f32 * h),
            egui::pos2(pane.min.x + q[3][0] as f32 * w, pane.min.y + q[3][1] as f32 * h),
        ];
        let uvs = [
            uv_at(uvr, l.uv[0][0], l.uv[0][1]),
            uv_at(uvr, l.uv[1][0], l.uv[1][1]),
            uv_at(uvr, l.uv[2][0], l.uv[2][1]),
            uv_at(uvr, l.uv[3][0], l.uv[3][1]),
        ];
        let base = egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
        let fa = [l.fade[0], l.fade[1], l.fade[2], l.fade[3]];
        painter.add(tri_mesh(Some(tid), &pts, &uvs, base, &fa));
    }
}

/// 四邊形（兩個三角形）；每個角有自己的透明度（羽毛邊）
fn tri_mesh(
    tid: Option<egui::TextureId>,
    pts: &[egui::Pos2; 4],
    uvs: &[egui::Pos2; 4],
    base: egui::Color32,
    fade: &[f64; 4],
) -> egui::Shape {
    let mut m = match tid {
        Some(t) => egui::Mesh::with_texture(t),
        None => egui::Mesh::default(),
    };
    for i in 0..4 {
        let k = fade[i].clamp(0.0, 1.0) as f32;
        let mut c = base;
        c = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * k) as u8);
        m.vertices.push(egui::epaint::Vertex { pos: pts[i], uv: uvs[i], color: c });
    }
    m.indices = vec![0, 1, 2, 0, 2, 3];
    egui::Shape::mesh(m)
}

/// 選項的中文標籤（照 PowerPoint 繁中版的「效果選項」）
pub fn option_label(kind: &str, opt: &str) -> String {
    let dir = |o: &str| match o {
        "l" => "向左", "r" => "向右", "u" => "向上", "d" => "向下",
        "lu" => "左上", "ru" => "右上", "ld" => "左下", "rd" => "右下",
        "" => "無",
        _ => "",
    };
    let s = match kind {
        "fade" => match opt { "throughBlack" => "經黑場", _ => "平滑" },
        "cut" => match opt { "throughBlack" => "經黑場", _ => "直接切換" },
        "morph" => match opt { "words" => "文字", "characters" => "字元", _ => "物件" },
        "split" => match opt {
            "vertOut" => "垂直向外", "vertIn" => "垂直向內",
            "horzOut" => "水平向外", _ => "水平向內",
        },
        "reveal" => match opt {
            "smoothlyLeft" => "平滑向左", "smoothlyRight" => "平滑向右",
            "blackLeft" => "黑場向左", _ => "黑場向右",
        },
        "randomBar" => match opt { "horz" => "水平", _ => "垂直" },
        "shape" => match opt {
            "circle" => "圓形", "diamond" => "菱形", "plus" => "十字",
            "in" => "向內", _ => "向外",
        },
        "checker" | "blinds" | "doors" | "window" | "comb" => match opt { "vert" => "垂直", _ => "水平" },
        "clock" => match opt {
            "counterClockwise" => "逆時針", "wedge" => "楔形", _ => "順時針",
        },
        "ripple" => match opt {
            "center" => "中心", "lu" => "左上", "ru" => "右上", "ld" => "左下", _ => "右下",
        },
        "glitter" => match opt {
            "hexL" => "六角左", "hexR" => "六角右", "hexU" => "六角上", "hexD" => "六角下",
            _ => dir(opt),
        },
        "shred" => match opt {
            "stripsIn" => "條狀向內", "stripsOut" => "條狀向外",
            "particlesIn" => "粒子向內", _ => "粒子向外",
        },
        "zoom" => match opt { "out" => "縮小", "rotate" => "旋轉", _ => "放大" },
        "flythrough" => match opt {
            "out" => "離開", "inBounce" => "彈入", "outBounce" => "彈出", _ => "進入",
        },
        "pageCurlDouble" => match opt {
            "l" => "向左", "r" => "向右", "singleL" => "單葉向左", _ => "單葉向右",
        },
        _ => dir(opt),
    };
    if s.is_empty() { opt.to_string() } else { s.to_string() }
}

/// 選項的短代號（給設定頁存檔用，也是原版的檔案格式值）
pub fn default_opt(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).and_then(|k| k.4.first().copied()).unwrap_or("")
}
