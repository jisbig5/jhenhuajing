use egui::{Color32, Context};

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    /// 背景漸層下緣（比 bg 略深）——面板「頂亮底暗」的質感靠它
    pub bg2: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub card: Color32,
    pub card2: Color32,
    pub border: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub hover: Color32,
    pub sel: Color32,
    /// 面板標題條底色（類似色，比面板略深）
    pub head: Color32,
    pub orange: Color32,
    pub star: Color32,
    pub dark_area: Color32,
    /// 面板／標題列上緣的高光細線
    pub sheen: Color32,
    /// v30.65：這一套皮膚是不是「復古／直角」外觀。以前用底色反推（p.bg == XP_FACE），
    /// 唯一皮膚底色剛好就是 XP_FACE → 永遠判成復古、圓角全被歸零。改成顯式欄位。
    pub retro: bool,
}

/// 把整組調色盤的「大面積底色」降透明度（面板透出背景圖用）。文字色保持不透明。
pub fn fade(p: &Pal, a: f32) -> Pal {
    let a = a.clamp(0.30, 1.0);
    if a >= 0.999 { return *p; }
    let f = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * a) as u8);
    Pal { bg: f(p.bg), bg2: f(p.bg2), panel: f(p.panel), panel2: f(p.panel2), card: f(p.card), card2: f(p.card2), head: f(p.head),
          dark_area: f(p.dark_area), hover: f(p.hover), sel: f(p.sel), accent_soft: f(p.accent_soft),
          border: p.border, text: p.text, weak: p.weak, accent: p.accent, orange: p.orange, star: p.star, sheen: f(p.sheen),
          retro: p.retro }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), 255)
}

pub fn lighten(c: Color32, by: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r().saturating_add(by), c.g().saturating_add(by), c.b().saturating_add(by), 255)
}

pub fn darken(c: Color32, by: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r().saturating_sub(by), c.g().saturating_sub(by), c.b().saturating_sub(by), 255)
}

pub fn tint(base: Color32, toward: Color32, t: f32) -> Color32 { mix(base, toward, t) }

// ---------------- PhotoImpact X3 質感（XP 世代「浮雕」外觀） ----------------
// ---- Vista Aero 質感（PhotoImpact X3 在 Vista 上的樣子）----
// 面板底是冷灰藍，按鈕是玻璃面（上白下藍灰），標題列是 Aero 玻璃。
pub const XP_FACE: Color32 = Color32::from_rgb(0xEE, 0xF3, 0xF9);
pub const XP_FACE_D: Color32 = Color32::from_rgb(0xD3, 0xDE, 0xEC);
pub const XP_BLUE_TOP: Color32 = Color32::from_rgb(0x2B, 0x4C, 0x7E);
pub const XP_BLUE_BOT: Color32 = Color32::from_rgb(0xE6, 0xEE, 0xF8);
/// Aero 框線／分割線
pub const AERO_LINE: Color32 = Color32::from_rgb(0x8D, 0xA2, 0xB9);

/// 這一套調色盤是不是 PhotoImpact X3 復古外觀（用底色認，不必給 Pal 加欄位）
pub fn retro(p: &Pal) -> bool { p.retro }

/// 2px 浮雕邊：亮面（上／左）＋暗面（下／右）。raised＝凸起，false＝凹下。
pub fn bevel(painter: &egui::Painter, rect: egui::Rect, raised: bool, p: &Pal) {
    // Vista：只有 1px 高光＋1px 框線，不再是 XP 那種 2px 雙線浮雕
    let hi = Color32::from_rgba_unmultiplied(255, 255, 255, if raised { 230 } else { 110 });
    let lo = AERO_LINE;
    let (a, b) = if raised { (hi, lo) } else { (lo, hi) };
    painter.hline(rect.x_range(), rect.min.y, egui::Stroke::new(1.0_f32, a));
    painter.vline(rect.min.x, rect.y_range(), egui::Stroke::new(1.0_f32, a));
    painter.hline(rect.x_range(), rect.max.y, egui::Stroke::new(1.0_f32, b));
    painter.vline(rect.max.x, rect.y_range(), egui::Stroke::new(1.0_f32, b));
    let _ = p;
}

/// XP 標題列：深藍→淺藍漸層，上緣亮線、下緣深線
/// PhotoImpact X3 質感的控制項面：
/// 未選中＝銀白→淺灰玻璃（頂端白高光、底部暗收邊、細銀框）；
/// 選中＝琥珀／金橙漸層（頂端奶油高光、底部深金收邊、金褐細框）。
/// 半徑由呼叫端給，形狀維持原本的樣子，只換質感。
pub fn ctrl_face(painter: &egui::Painter, rect: egui::Rect, _radius: f32, p: &Pal,
                 active: bool, hot: bool, pressed: bool) {
    // 98.css 的斜面：兩層 1px 邊——外圈白 / 內圈 #DFDFDF（左上），
    // 外圈黑 / 內圈 #808080（右下）。按下去或已開啟時反過來，看起來是凹的。
    let _ = p;
    let face = if hot { Color32::from_rgb(0xD4, 0xD0, 0xC8) } else { Color32::from_rgb(0xC0, 0xC0, 0xC0) };
    painter.rect_filled(rect, 0.0, face);
    let sunk = pressed || active;
    let (tl1, tl2, br1, br2) = if sunk {
        (Color32::from_rgb(0x80, 0x80, 0x80), Color32::from_rgb(0x00, 0x00, 0x00),
         Color32::from_rgb(0xFF, 0xFF, 0xFF), Color32::from_rgb(0xDF, 0xDF, 0xDF))
    } else {
        (Color32::from_rgb(0xFF, 0xFF, 0xFF), Color32::from_rgb(0xDF, 0xDF, 0xDF),
         Color32::from_rgb(0x80, 0x80, 0x80), Color32::from_rgb(0x00, 0x00, 0x00))
    };
    let r0 = rect;
    let r1 = rect.shrink(1.0);
    // 外圈
    painter.hline(r0.x_range(), r0.min.y + 0.5, egui::Stroke::new(1.0_f32, tl1));
    painter.vline(r0.min.x + 0.5, r0.y_range(), egui::Stroke::new(1.0_f32, tl1));
    painter.hline(r0.x_range(), r0.max.y - 0.5, egui::Stroke::new(1.0_f32, br2));
    painter.vline(r0.max.x - 0.5, r0.y_range(), egui::Stroke::new(1.0_f32, br2));
    // 內圈
    painter.hline(r1.x_range(), r1.min.y + 0.5, egui::Stroke::new(1.0_f32, tl2));
    painter.vline(r1.min.x + 0.5, r1.y_range(), egui::Stroke::new(1.0_f32, tl2));
    painter.hline(r1.x_range(), r1.max.y - 0.5, egui::Stroke::new(1.0_f32, br1));
    painter.vline(r1.max.x - 0.5, r1.y_range(), egui::Stroke::new(1.0_f32, br1));
}

/// Vista 原生玻璃標題列（主視窗／普通對話框共用）
/// 六段淺冷藍漸層＋上下內光＋底部厚度，做成「上面一片亮、下面透藍」的玻璃感。
/// DWM 的毛玻璃是否真的生效（只有生效時標題條才敢透，否則會透出桌面/黑色）
pub static GLASS_LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// v30.49（照 Pulse menu_acrylic）：選單／浮層這一幀要不要透出下層材質。
/// 由 ui::draw 每幀設定，popup_fill() 據此把底色的 alpha 降下來。
pub static POPUP_ACRYLIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 彈出選單／浮層的底色：壓克力開著時降到 87% 不透明，
/// 讓下面視窗（以及 DWM 的 Mica／壓克力 backdrop）透上來，像 Pulse 的選單板。
pub fn popup_fill(c: egui::Color32) -> egui::Color32 {
    // 選單一律不透明（Win98 的選單板就是實心灰，沒有半透明這回事）
    egui::Color32::from_rgb(c.r(), c.g(), c.b())
}


pub fn glass_caption(painter: &egui::Painter, rect: egui::Rect, radius: f32) {
    use std::sync::atomic::Ordering;
    use egui::epaint::{Mesh, Vertex};
    if rect.width() <= 2.0 || rect.height() <= 2.0 { return; }
    let r = radius.min(rect.height() * 0.5).min(rect.width() * 0.25);
    let inset = |y: f32| -> f32 {
        let dy = (rect.min.y + r) - y;
        if dy > 0.0 && dy < r { r - (r * r - dy * dy).max(0.0).sqrt() } else { 0.0 }
    };
    // 0 純白高光 → 0.30 淡冰藍 → 0.55 主藍 → 1.0 收深的玻璃底
    // 每一段都帶 alpha：Windows 上由 DWM 的毛玻璃透上來（Vista 玻璃是「透光」不是「畫一條漸層」），
    // Linux／關掉玻璃時底下是我們自己的不透明底色，疊起來只是稍微亮一點，不會變透明怪視窗。
    let stops: [(f32, (u8, u8, u8), u8); 6] = [
        (0.00, (0xFF, 0xFF, 0xFF), 190),
        (0.10, (0xF9, 0xFD, 0xFF), 198),
        (0.30, (0xE7, 0xF3, 0xFD), 206),
        (0.55, (0xC4, 0xD9, 0xF0), 214),
        (0.78, (0xA8, 0xC2, 0xDF), 220),
        (1.00, (0x92, 0xB0, 0xD2), 226),
    ];
    let mix = |a: (u8, u8, u8), b: (u8, u8, u8), k: f32| -> (u8, u8, u8) {
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k) as u8;
        (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
    };
    let cols = |t: f32| -> Color32 {
        for w in stops.windows(2) {
            if t <= w[1].0 {
                let m = mix(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0));
                let a = if GLASS_LIVE.load(Ordering::Relaxed) {
                    (w[0].2 as f32 + (w[1].2 as f32 - w[0].2 as f32) * (t - w[0].0) / (w[1].0 - w[0].0)) as u8
                } else { 255 };
                return Color32::from_rgba_unmultiplied(m.0, m.1, m.2, a);
            }
        }
        let c = stops[stops.len() - 1];
        let a = if GLASS_LIVE.load(Ordering::Relaxed) { c.2 } else { 255 };
        Color32::from_rgba_unmultiplied(c.1 .0, c.1 .1, c.1 .2, a)
    };
    let n = 20usize;
    let mut mesh = Mesh::default();
    let uv = egui::Pos2::ZERO;
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let y0 = rect.min.y + rect.height() * t0;
        let y1 = rect.min.y + rect.height() * t1;
        let i0 = inset(y0).max(inset(y0 + 0.5));
        let i1 = inset(y1);
        let c0 = cols(t0);
        let c1 = cols(t1);
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex { pos: egui::pos2(rect.min.x + i0, y0), uv, color: c0 });
        mesh.vertices.push(Vertex { pos: egui::pos2(rect.max.x - i0, y0), uv, color: c0 });
        mesh.vertices.push(Vertex { pos: egui::pos2(rect.max.x - i1, y1), uv, color: c1 });
        mesh.vertices.push(Vertex { pos: egui::pos2(rect.min.x + i1, y1), uv, color: c1 });
        mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    painter.add(egui::Shape::mesh(mesh));
    // 頂端兩道亮線（Vista 玻璃的上緣反光）
    painter.hline(egui::Rangef::new(rect.min.x + r * 0.6, rect.max.x - r * 0.6),
                  rect.min.y + 0.5, egui::Stroke::new(1.0_f32, Color32::from_white_alpha(255)));
    painter.hline(egui::Rangef::new(rect.min.x + r * 0.6, rect.max.x - r * 0.6),
                  rect.min.y + 1.6, egui::Stroke::new(1.0_f32, Color32::from_white_alpha(160)));
    // 底部玻璃厚度：先一道白內光，再壓主線
    painter.hline(egui::Rangef::new(rect.min.x + 1.0, rect.max.x - 1.0),
                  rect.max.y - 2.0, egui::Stroke::new(1.0_f32, Color32::from_white_alpha(150)));
    painter.hline(egui::Rangef::new(rect.min.x + 1.0, rect.max.x - 1.0),
                  rect.max.y - 1.0, egui::Stroke::new(1.0_f32, AERO_LINE));
}



/// 垂直漸層：頂部 top、底部 bottom，一整片用單一 mesh 畫（比堆多層矩形便宜）
pub fn vgrad(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    use egui::epaint::{Mesh, Vertex};
    if rect.width() <= 0.0 || rect.height() <= 0.0 { return; }
    let mut m = Mesh::default();
    let base = m.vertices.len() as u32;
    let uv = egui::Pos2::ZERO;
    m.vertices.push(Vertex { pos: rect.left_top(), uv, color: top });
    m.vertices.push(Vertex { pos: rect.right_top(), uv, color: top });
    m.vertices.push(Vertex { pos: rect.right_bottom(), uv, color: bottom });
    m.vertices.push(Vertex { pos: rect.left_bottom(), uv, color: bottom });
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    painter.add(egui::Shape::mesh(m));
}

/// 圓角矩形內的垂直漸層（v30.219）。
///
/// 以前 `vgrad` 是「一個方形 mesh 鋪滿整個 rect」，畫在圓角底之後，
/// 四個角就會多出四塊方形色塊（使用者說的「工作區圓角 四角有殘餘的四個白色方框」）。
/// 這裡改成沿圓角輪廓取樣、以中心做扇形三角化，四角天生就是圓的，
/// 不會再有方形殘角。
pub fn vgrad_round(painter: &egui::Painter, rect: egui::Rect, radius: f32, top: Color32, bottom: Color32) {
    use egui::epaint::{Mesh, Vertex};
    if rect.width() <= 1.0 || rect.height() <= 1.0 { return; }
    let r = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
    if r < 0.6 { vgrad(painter, rect, top, bottom); return; }
    let mix = |t: f32| -> Color32 {
        let t = t.clamp(0.0, 1.0);
        Color32::from_rgba_unmultiplied(
            (top.r() as f32 + (bottom.r() as f32 - top.r() as f32) * t) as u8,
            (top.g() as f32 + (bottom.g() as f32 - top.g() as f32) * t) as u8,
            (top.b() as f32 + (bottom.b() as f32 - top.b() as f32) * t) as u8,
            (top.a() as f32 + (bottom.a() as f32 - top.a() as f32) * t) as u8)
    };
    // 沿輪廓取樣（順時針，起點右上角之後），每個角 6 段
    let mut pts: Vec<egui::Pos2> = Vec::new();
    let seg = 6usize;
    let corners = [
        (rect.right_top(), -std::f32::consts::FRAC_PI_2),      // 右上：-90° → 0°
        (rect.right_bottom(), 0.0),                              // 右下：0° → 90°
        (rect.left_bottom(), std::f32::consts::FRAC_PI_2),       // 左下
        (rect.left_top(), std::f32::consts::PI),                 // 左上
    ];
    // 從右上角開始，先走上方直線（左端）
    pts.push(egui::pos2(rect.left() + r, rect.top()));
    for (c, a0) in corners {
        for k in 0..=seg {
            let a = a0 + std::f32::consts::FRAC_PI_2 * (k as f32 / seg as f32);
            pts.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    // 扇形三角化：中心點顏色取中段
    let mut m = Mesh::default();
    let center = rect.center();
    m.vertices.push(Vertex { pos: center, uv: egui::Pos2::ZERO, color: mix(0.5) });
    let t_of = |y: f32| (y - rect.top()) / rect.height();
    for p in &pts {
        m.vertices.push(Vertex { pos: *p, uv: egui::Pos2::ZERO, color: mix(t_of(p.y)) });
    }
    for i in 0..pts.len() {
        let a = 1 + i as u32;
        let b = 1 + ((i + 1) % pts.len()) as u32;
        m.indices.extend_from_slice(&[0, a, b]);
    }
    painter.add(egui::Shape::mesh(m));
}

/// 圓角＋漸層＋邊框（浮動面板用）。圓角用外框描邊補回來，避免漸層露直角。
pub fn vgrad_soft(painter: &egui::Painter, rect: egui::Rect, radius: f32, top: Color32, bottom: Color32, p: &Pal) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 { return; }
    if retro(p) {
        painter.rect_filled(rect, 0.0, p.card);
        bevel(painter, rect, true, p);
        return;
    }
    painter.rect_filled(rect, radius, bottom);
    // v30.219：漸層改成圓角輪廓（以前是方形漸層鋪在上面，四個角會留下方形色塊）
    vgrad_round(painter, rect.shrink2(egui::vec2(0.0, radius * 0.5)), radius, top, bottom);
    painter.rect_stroke(rect, radius, egui::Stroke::new(1.0_f32, p.border));
    // 视觉上像一片微微凸起的塑料片，而不是一块平涂色。
}

/// 表面：圓角＋漸層＋1px 邊框＋上緣高光。整體質感統一走這支。


/// ── Pulse 浮層陰影（v30.167，照抄 Pulse 源碼的淺色主題）────────────────────
///
/// 幾何取自 `src/ui/snack_style.cpp` 的 `DrawSnackPlate`：
///   ```text
///   DrawElevationShadow(dc, rect, radius, 8.0f * scale, 6.0f * scale, palette.shadow_key);
///   DrawElevationShadow(dc, rect, radius, 1.0f * scale, 0.5f * scale, palette.shadow_ambient);
///   ```
/// 顏色取自 `src/ui/snack_style.h` 的 `MakeSnackPalette`（淺色分支）：
///   ```text
///   shadow_key     = D2D1::ColorF(0x000000, 0.16f);
///   shadow_ambient = D2D1::ColorF(0x000000, 0.10f);
///   ```
/// Pulse 本身用 CLSID_D2D1Shadow（真高斯，標準差＝deviation）。egui 沒有 blur effect，
/// 所以照 Pulse 自己在「沒有 blur effect」時的取樣法（`src/ui/drag_feedback.h`）：
/// 把高斯核當成一圈圈 erfc 等值線疊出來——外圈先畫、內圈後畫，每圈 alpha 取
/// `(a - prev) / (1 - prev)`，這樣疊完的累積不透明度才等於高斯積分。
pub const PULSE_KEY_SD: f32 = 8.0;        // shadow_key 的標準差
pub const PULSE_KEY_DROP: f32 = 6.0;      // shadow_key 的下移
pub const PULSE_AMBIENT_SD: f32 = 1.0;    // shadow_ambient 的標準差
pub const PULSE_AMBIENT_DROP: f32 = 0.5;  // shadow_ambient 的下移
pub const PULSE_KEY_ALPHA: f32 = 0.16;    // 淺色 shadow_key
pub const PULSE_AMBIENT_ALPHA: f32 = 0.10; // 淺色 shadow_ambient
/// Pulse `FluentMenu::kShadowMargin = 20`：浮層四周留給陰影的透明邊。
/// 框線粗細：照 Pulse 的 `DrawRoundedRectangle(..., 1.0f)`——浮層／卡片／按鈕的邊線一律
/// 1 個 DIP 的細線（Pulse 全樹 208 處都是 1.0f，只有 tray 邊 1.5、拖曳藥丸 3.0 等少數例外）。
/// 本程式以前用 1.1/1.2/1.4/1.5/1.6/1.8 混著畫，遠看粗細不一；集中在這裡一個號。
pub const BORDER_W: f32 = 1.0;

// ── F-60 色板原色（src/wairo.rs 唯讀引用，不派生不調色）─────────────────────
/// 藍色 [22,94,131]：強調／選中／拖曳落點外框
pub const F60_ACCENT: Color32 = Color32::from_rgb(0x16, 0x5E, 0x83);
/// 絹鼠 [221,220,214]：框線／細虛線
pub const F60_LINE: Color32 = Color32::from_rgb(0xDD, 0xDC, 0xD6);
/// 黒 [43,43,43]：主文字
pub const F60_INK: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
/// 墨 [89,88,87]：次要文字
pub const F60_SUB: Color32 = Color32::from_rgb(0x59, 0x58, 0x57);
/// 白 [255,255,255]：選中底／反白字
pub const F60_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
/// 把矩形對到「像素中心」：egui 的 1px 描邊是沿著路徑中心線往兩側各畫 0.5px，
/// 若路徑剛好落在整數像素邊界上，會被反走樣攤成 2px 的灰線（看起來比 Pulse 粗一級）。
/// 把四邊推到 *.5 的位置，1px 就只吃一個像素、得到真正最細的髮絲線。
pub fn hairline(r: egui::Rect) -> egui::Rect {
    use egui::{pos2, Rect};
    Rect::from_min_max(
        pos2(r.min.x.floor() + 0.5, r.min.y.floor() + 0.5),
        pos2((r.max.x.floor() - 0.5).max(r.min.x.floor() + 0.5), (r.max.y.floor() - 0.5).max(r.min.y.floor() + 0.5)),
    )
}


pub const PULSE_SHADOW_MARGIN: f32 = 20.0;

/// `std::erfc` 的等價（Rust 標準庫沒有 erfc）：Abramowitz & Stegun 7.1.26，|誤差| < 1.5e-7。
#[allow(dead_code)]
fn erfc(x: f32) -> f32 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = t * (0.254_829_592
        + t * (-0.284_496_736
            + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let r = y * (-z * z).exp();
    if x >= 0.0 { r } else { 2.0 - r }
}

/// 一層高斯核：σ＝`sigma`、下移 `drop`、峰值不透明度 `opacity`（0～1）。
fn pulse_kernel(painter: &egui::Painter, rect: egui::Rect, radius: f32, sigma: f32, drop: f32, opacity: f32) {
    // 定案：Pulse 移植的卡片／晶片／縮圖落影一併移除，介面走扁平、無投影。
    // 保留函式與上方 PULSE_* 常量（不刪常數），這裡不再畫任何陰影層。
    let _ = (painter, rect, radius, sigma, drop, opacity);
}

/// Pulse 的兩層浮層陰影（key＋ambient）。畫在板子之前：內容自己會蓋掉內側那一半。
pub fn pulse_shadow(painter: &egui::Painter, rect: egui::Rect, radius: f32) {
    pulse_kernel(painter, rect, radius, PULSE_KEY_SD, PULSE_KEY_DROP, PULSE_KEY_ALPHA);
    pulse_kernel(painter, rect, radius, PULSE_AMBIENT_SD, PULSE_AMBIENT_DROP, PULSE_AMBIENT_ALPHA);
}

/// 小元件（晶片／葉籤／小按鈕）用的輕量落影：Pulse 的 ambient 那一層放大一點，
/// 給人「紙片浮在面板上」的感覺，又不會像浮層面板那樣壓出一圈重影。
pub fn pulse_shadow_chip(painter: &egui::Painter, r: egui::Rect, radius: f32) {
    pulse_kernel(painter, r, radius, 2.0, 1.0, 0.10);
}

/// 照抄 PicRand（`GalleryCanvas.vue` 的 `--pic-shadow`）的 CSS `box-shadow`：
///   light = `0 2px 8px rgba(0,0,0,.3)`
///   heavy = `0 4px 20px rgba(0,0,0,.6)`
/// CSS 的 blur 半徑與 Pulse 的 deviation 是同一個口徑（σ = blur × 0.5），
/// 所以直接餵給 pulse_kernel，框外的衰減曲線就跟瀏覽器算出來的一致。
pub fn css_box_shadow(painter: &egui::Painter, rect: egui::Rect, radius: f32,
                      blur: f32, drop: f32, opacity: f32) {
    pulse_kernel(painter, rect, radius, (blur * 0.5).max(0.5), drop, opacity.clamp(0.0, 1.0));
}

/// 零陰影規格：扁平介面用，取代原本的 Pulse key 核。
pub fn no_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: egui::Vec2::ZERO,
        blur: 0.0,
        spread: 0.0,
        color: egui::Color32::TRANSPARENT,
    }
}

/// 給 egui `Frame::shadow`／`Visuals::popup_shadow` 用的單層規格：
/// 定案移除投影，一律回零陰影（原 Pulse key 核已停用，常量保留不刪）。
pub fn pulse_frame_shadow() -> egui::epaint::Shadow {
    no_shadow()
}



















/// 所有框線統一色（v30.158）：當前主題色相 + 高飽和 + 低明度的深色線。
/// 紫主題→深紫線、藍主題→深藍線、綠主題→深綠線——帶明確主題色，且比 accent 深，
/// 但**不是黑、也不是灰**。面板／工作區／狀態列／標題列／卡片的所有框線一律走這裡，
/// 取代原本 chrome_tint(灰) 那種低飽和灰線（在看不見時就像沒加框）與 darken(灰) 的黑灰線。
pub fn frame_line(p: &Pal) -> Color32 {
    // digiKam/Breeze：普通框线就是那条 189,195,199 的灰；不再跟着强调色相跑。
    let _ = p;
    egui::Color32::from_rgb(229, 229, 229)
}

/// 主框线（面板外壳那一圈）：Breeze 的 frame 边比控件边略深一阶，仍是中性灰。
pub fn frame_line_strong(p: &Pal) -> Color32 {
    let _ = p;
    egui::Color32::from_rgb(229, 229, 229)
}



pub fn pal_named(_name: &str, _accent_hex: &str) -> Pal {
    // v30.171：只剩一套配色——digiKam 的亮色（KDE Breeze Light 调色盘，digiKam 在 KDE 下
    // 就是用它；数值直接取自 breeze `colors/BreezeLight.colors`）。
    // 所有「换色／换皮肤／自选强调色／透明度」功能一并删除：cfg 里旧值不再是入口，
    // 传进来的 name 与 accent_hex 一律忽略，渲染永远走这一套，避免同一版出现两套外观。
    //
    //   [Colors:Window]  BackgroundNormal 239,240,241 ／ Alternate 227,229,231
    //   [Colors:View]    BackgroundNormal 255,255,255 ／ Alternate 247,247,247
    //   [Colors:Button]  BackgroundNormal 252,252,252
    //   [Colors:Header]  BackgroundNormal 222,224,226
    //   ForegroundNormal 35,38,41 ／ Inactive 112,125,138 ／ DecorationFocus 61,174,233
    use egui::Color32;
    let g = |r: u8, gg: u8, b: u8| Color32::from_rgb(r, gg, b);
    // v30.248：改成 Windows 11 / WinUI 3 Fluent 的亮色值（照 FileOrganizer 那套卡片语汇）：
    //   Mica 窗口底 #F3F3F3、卡片 #FFFFFF、细线 #E5E5E5、次文字 #606060、强调色 #0067C0。
    // 侧栏与缩图区都是「白卡压在 Mica 底上」，靠 1px 细线＋柔和阴影分层，不用深紫色框。
    let mut p = Pal {
        bg:          g(243, 243, 243), // Mica 窗口底
        bg2:         g(235, 235, 235), // 交替／下缘
        panel:       g(243, 243, 243), // 面板底（表面层）
        panel2:      g(235, 235, 235),
        card:        g(255, 255, 255), // 卡片表面（面板、缩图区）
        card2:       g(249, 249, 249),
        border:      g(229, 229, 229), // ControlStrokeColorDefault
        text:        g(26, 26, 26),
        weak:        g(96, 96, 96),    // TextFillColorSecondary
        accent:      g(0, 103, 192),   // AccentFillColorDefault
        accent_soft: g(199, 224, 244),
        hover:       g(240, 240, 240),
        sel:         g(229, 241, 251),
        head:        g(243, 243, 243),
        orange:      g(196, 43, 28),
        star:        g(255, 185, 0),
        dark_area:   g(255, 255, 255),
        sheen:       g(255, 255, 255),
        retro:       false,
    };
    p.accent_soft = p.sel;
    p
}


/// ── 幾何常數：照抄 Pulse `src/ui/FluentTokens.h` 的幾何段 ──
/// 原文（DIP @100%）：
///   float radius_window  = 12.0f;
///   float radius_flyout  = 12.0f;
///   float radius_control = 8.0f;
///   float spacing_unit   = 4.0f;
/// Pulse 另外在 `fluent_components.cpp` 用 `kControlCorner = 6.0f`（小元件）、
/// `ui_hover_preview.cpp` 用 `kRadius = 10.0f`（浮層卡片）、
/// `drag_stack.cpp` / `dialog_jump` 的圓角條用 6.0f。
/// 本程式照這個層級收斂：視窗／選單浮層 12、一般控制項 8、小晶片 6、卡片 10。
/// 啟動畫面播放期間：整張視窗必須是不透明底色。

pub const R_WINDOW: f32 = 8.0;
pub const R_FLYOUT: f32 = 8.0;
pub const R_CONTROL: f32 = 4.0;
pub const R_CHIP: f32 = 4.0;

pub fn apply(ctx: &Context, p: &Pal, light: bool) {
    let mut visuals = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    // 所有彈出層（選單、對話框）一律不透明：Win98 沒有半透明選單板
    visuals.panel_fill = egui::Color32::from_rgb(p.panel.r(), p.panel.g(), p.panel.b());
    // 對話框／設定視窗也是同一片 #C0C0C0 灰（以前用 p.card＝白，標題列再疊一層白漸層，
    // 整窗看起來像 Aero，跟主視窗的灰完全不是同一套）
    visuals.window_fill = egui::Color32::from_rgb(p.panel.r(), p.panel.g(), p.panel.b());
    // v30.167：浮層陰影一律照 Pulse 淺色主題的 key 核（見 pulse_frame_shadow）。
    visuals.window_shadow = pulse_frame_shadow();
    visuals.extreme_bg_color = if light { Color32::WHITE } else { p.dark_area };
    visuals.faint_bg_color = p.panel2;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.inactive.bg_fill = p.card;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.weak_bg_fill = p.card;
    visuals.widgets.hovered.bg_fill = p.hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    // 按鈕風格統一：所有 widget（一般鈕／勾選／下拉／文字框）同一個 6px 圓角、
    // 同一組填色與 1px 邊框，不再出現「有的 4px、有的 8px、有的沒邊框」
    let r6 = egui::Rounding::same(R_CONTROL);
    visuals.widgets.noninteractive.rounding = r6;
    visuals.widgets.inactive.rounding = r6;
    visuals.widgets.hovered.rounding = r6;
    visuals.widgets.active.rounding = r6;
    visuals.widgets.open.rounding = r6;
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.inactive.bg_fill = p.card;
    visuals.widgets.hovered.bg_fill = crate::theme::mix(p.card, p.accent, 0.12);
    visuals.widgets.active.bg_fill = crate::theme::mix(p.card, p.accent, 0.26);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.popup_shadow = pulse_frame_shadow();
    visuals.window_shadow = visuals.popup_shadow;
    // 捲軸把手：egui 預設拿 visuals.fg_stroke（這裡幾乎是純黑）當把手顏色，
    // 於是滾動區旁邊會豎著一根死黑棒子（設定葉「監控資料夾」那塊最明顯）。
    // 把 fg_stroke 提亮成「文字色混面板色」的灰，再把手把收成細的浮動式。
    // 把手顏色其實取的是 widget 的 fg_stroke（見 egui scroll_area），不是 Visuals 這一層
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, mix(p.text, p.panel, 0.72));
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, mix(p.text, p.panel, 0.58));
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, mix(p.text, p.panel, 0.44));
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    // 使用者本輪指定：寬版實心捲軸。照參考圖那條 17px 寬的軌道＋把手：
    // 軌道永遠在（floating = false → 不吃 hover 淡入淡出、也確實佔掉版面），
    // 把手是實心灰（foreground_color → 取 widget 的 fg_stroke，不是 bg_fill），
    // 靜止就已經看得見，不再像舊版那根 7px 只有 hover 才浮出來的細把手。
    {
        let mut sc = style.spacing.scroll.clone();
        sc.bar_width = 17.0;
        sc.handle_min_length = 34.0;
        sc.floating = false;
        sc.foreground_color = true;
        sc.bar_inner_margin = 0.0;
        sc.bar_outer_margin = 0.0;
        sc.dormant_background_opacity = 1.0;
        sc.active_background_opacity = 1.0;
        sc.interact_background_opacity = 1.0;
        sc.dormant_handle_opacity = 1.0;
        sc.active_handle_opacity = 1.0;
        sc.interact_handle_opacity = 1.0;
        style.spacing.scroll = sc;
    }
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size = egui::vec2(30.0, 26.0);
    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::proportional(17.0)),
        (egui::TextStyle::Body, egui::FontId::proportional(13.0)),
        (egui::TextStyle::Button, egui::FontId::proportional(13.0)),
        (egui::TextStyle::Small, egui::FontId::proportional(12.0)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(12.0)),
    ].into();
    // 圓角：照 Pulse 的三級制（視窗／浮層 12、控制項 8）。XP 復古主題維持直角。
    let rad = if retro(p) { 0.0 } else { R_CONTROL };
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(rad);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(rad);
    style.visuals.widgets.active.rounding = egui::Rounding::same(rad);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(rad);
    // 選單／浮層／子視窗一律 12（Pulse radius_flyout = radius_window = 12）
    let rfly = if retro(p) { 0.0 } else { R_FLYOUT };
    style.visuals.menu_rounding = egui::Rounding::same(rfly);
    style.visuals.window_rounding = egui::Rounding::same(if retro(p) { 0.0 } else { R_WINDOW });
    if retro(p) {
        style.spacing.item_spacing = egui::vec2(5.0, 4.0);
        style.spacing.button_padding = egui::vec2(7.0, 3.0);
        style.spacing.interact_size = egui::vec2(26.0, 21.0);
        style.text_styles = [
            (egui::TextStyle::Heading, egui::FontId::proportional(15.0)),
            (egui::TextStyle::Body, egui::FontId::proportional(13.0)),
            (egui::TextStyle::Button, egui::FontId::proportional(12.0)),
            (egui::TextStyle::Small, egui::FontId::proportional(11.0)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(12.0)),
        ].into();
        style.visuals.selection.bg_fill = XP_BLUE_TOP;
        style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, XP_BLUE_BOT);
        style.visuals.extreme_bg_color = Color32::from_rgb(0xFF, 0xFF, 0xFF);
        style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x80, 0x80, 0x80));
        style.visuals.widgets.noninteractive.bg_fill = p.panel;
        style.visuals.widgets.inactive.bg_fill = XP_FACE;
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xF7, 0xF5, 0xEC);
        style.visuals.widgets.active.bg_fill = XP_FACE_D;
        style.visuals.widgets.inactive.weak_bg_fill = XP_FACE;
        style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(0x80, 0x80, 0x80));
    }
    ctx.set_style(style);
}

#[cfg(test)]
pub fn popup_sheen(_dark: bool) -> u8 { 0 }


#[cfg(test)]
mod acrylic_tests {
    use super::*;

    #[test]
    fn popup_fill_is_always_opaque() {
        use std::sync::atomic::Ordering;
        let c = egui::Color32::from_rgb(0xF3, 0xF2, 0xF0);
        for on in [false, true] {
            POPUP_ACRYLIC.store(on, Ordering::Relaxed);
            let f = popup_fill(c);
            assert_eq!(f.a(), 255);
            assert_eq!((f.r(), f.g(), f.b()), (0xF3, 0xF2, 0xF0));
            assert_eq!(popup_sheen(true), 0);
            assert_eq!(popup_sheen(false), 0);
        }
        POPUP_ACRYLIC.store(false, Ordering::Relaxed);
    }

}

