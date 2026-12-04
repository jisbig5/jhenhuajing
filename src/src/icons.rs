//! v30.2：整套介面圖示（來源與授權見 THIRD-PARTY-NOTICES.md），高解析內嵌。
//! 繪製時對齊整數裝置像素（半像素會讓 20px 圖示變糊）。
//!
//! 以前工具列、右鍵選單、收藏樹那些圖示都是 `ui.rs` 裡一支 `tool_glyph_sz`
//! 用直線／圓弧硬畫出來的，格線、線寬、留白都不一致，縮到 16px 就會有的粗有的細。
//! 這裡改成：把 Lucide 的單線稿轉成 96×96 的白線 PNG（透明底）內嵌進執行檔，
//! 第一次用到才上傳成貼圖，之後只換 tint（亮／暗主題同一個檔案），
//! 因此 exe 只多了約 50KB，不需要外部檔案，也沒有執行期的檔案 IO。
//!
//! 命名一律照「功能」而不是照圖形：`rename` 是重新命名、`fx` 是過渡動畫、
//! `path` 是複製完整路徑…，呼叫端拿到的鍵跟原本的語意一一對上。

use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::cell::RefCell;
use std::collections::HashMap;

/// 名稱 → PNG 位元組（白線、透明底、96×96）
static ICONS: &[(&str, &[u8])] = &[
    // 全部照 Lucide 的單線稿規格（96×96、線寬 22/384，縮到 16px 線寬約 1.2px）
    ("album", include_bytes!("../assets/uiicons/album.png")),
    ("scannew", include_bytes!("../assets/uiicons/scannew.png")),
    ("align", include_bytes!("../assets/uiicons/align_l.png")),
    ("align_c", include_bytes!("../assets/uiicons/align_c.png")),
    ("align_l", include_bytes!("../assets/uiicons/align_l.png")),
    ("align_r", include_bytes!("../assets/uiicons/align_r.png")),
    ("bm", include_bytes!("../assets/uiicons/bm.png")),
    ("check", include_bytes!("../assets/uiicons/check.png")),
    ("clip", include_bytes!("../assets/uiicons/clip.png")),
    ("copy", include_bytes!("../assets/uiicons/copy.png")),
    ("crop", include_bytes!("../assets/uiicons/crop.png")),
    ("cut", include_bytes!("../assets/uiicons/cut.png")),
    ("db", include_bytes!("../assets/uiicons/db.png")),
    ("delete", include_bytes!("../assets/uiicons/delete.png")),
    ("detail", include_bytes!("../assets/uiicons/detail.png")),
    ("eye", include_bytes!("../assets/uiicons/eye.png")),
    ("fav", include_bytes!("../assets/uiicons/fav.png")),
    ("fava", include_bytes!("../assets/uiicons/fava.png")),
    ("fit", include_bytes!("../assets/uiicons/fit.png")),
    ("folder", include_bytes!("../assets/uiicons/folder.png")),
    ("folder_open", include_bytes!("../assets/uiicons/folder_open.png")),
    ("fx", include_bytes!("../assets/uiicons/fx.png")),
    ("gear", include_bytes!("../assets/uiicons/gear.png")),
    ("group", include_bytes!("../assets/uiicons/group.png")),
    ("grid", include_bytes!("../assets/uiicons/grid.png")),
    ("kw", include_bytes!("../assets/uiicons/kw.png")),
    ("kwb", include_bytes!("../assets/uiicons/kwb.png")),
    ("list", include_bytes!("../assets/uiicons/list.png")),
    ("mason", include_bytes!("../assets/uiicons/mason.png")),
    ("menu", include_bytes!("../assets/uiicons/menu.png")),
    ("open", include_bytes!("../assets/uiicons/open.png")),
    ("panel", include_bytes!("../assets/uiicons/panel.png")),
    ("paste", include_bytes!("../assets/uiicons/paste.png")),
    ("path", include_bytes!("../assets/uiicons/path.png")),
    ("pencil", include_bytes!("../assets/uiicons/pencil.png")),
    ("photo", include_bytes!("../assets/uiicons/photo.png")),
    ("pinfo", include_bytes!("../assets/uiicons/pinfo.png")),
    ("ploc", include_bytes!("../assets/uiicons/ploc.png")),
    ("rename", include_bytes!("../assets/uiicons/rename.png")),
    ("search", include_bytes!("../assets/uiicons/search.png")),
    ("shot", include_bytes!("../assets/uiicons/shot.png")),
    ("sliders", include_bytes!("../assets/uiicons/sliders.png")),
    ("star", include_bytes!("../assets/uiicons/star.png")),
    ("star_fill", include_bytes!("../assets/uiicons/star_fill.png")),
    ("thumb", include_bytes!("../assets/uiicons/thumb.png")),
    ("trash", include_bytes!("../assets/uiicons/trash.png")),
    ("zoom_in", include_bytes!("../assets/uiicons/zoom_in.png")),
    ("zoom_out", include_bytes!("../assets/uiicons/zoom_out.png")),
];

/// 這些是「彩色」素材（Fluent Emoji，MIT）：不再染主題色，直接照原色畫。
/// 單色線稿（Material Design Icons）照舊吃 tint，才會跟著亮／暗主題走。
static COLORED: &[&str] = &[];

thread_local! {
    static TEX: RefCell<HashMap<&'static str, TextureHandle>> = RefCell::new(HashMap::new());
    /// 膠囊磚專用：保留 96×96 原圖的平滑貼圖，不走 16 色／16×16 點陣化。
    static SMOOTH_TEX: RefCell<HashMap<&'static str, TextureHandle>> = RefCell::new(HashMap::new());
}

fn texture(ctx: &egui::Context, name: &'static str, bytes: &'static [u8]) -> Option<TextureHandle> {
    if let Some(t) = TEX.with(|m| m.borrow().get(name).cloned()) {
        return Some(t);
    }
    // 全部 UI 圖示一律降到 16×16（最近鄰取样）——線稿在 16px 下就是一格一格的像素，
    // 再配合 NEAREST 放大，整排圖示才是像素風格而不是模糊的縮圖。
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let mut img = image::imageops::resize(&img, 16, 16, image::imageops::FilterType::Nearest);
    // 量化到 Win98 的 16 色系統盤（保留彩色，只是把連續色階壓成 16 色），
    // 這樣圖示才像 Win98 那批 16 色點陣圖，而不是現代抗鋸齒彩色圖。
    let pal: [(u8, u8, u8); 16] = [
        (0x00,0x00,0x00),(0x80,0x00,0x00),(0x00,0x80,0x00),(0x80,0x80,0x00),
        (0x00,0x00,0x80),(0x80,0x00,0x80),(0x00,0x80,0x80),(0xC0,0xC0,0xC0),
        (0xC0,0xC0,0xC0),(0xFF,0x00,0x00),(0x00,0xFF,0x00),(0xFF,0xFF,0x00),
        (0x00,0x00,0xFF),(0xFF,0x00,0xFF),(0x00,0xFF,0xFF),(0xFF,0xFF,0xFF),
    ];
    for px in img.pixels_mut() {
        let c = px.0;
        if c[3] < 8 { px.0 = [0,0,0,0]; continue; }
        let mut best = 0usize;
        let mut bd = i32::MAX;
        for (i, q) in pal.iter().enumerate() {
            let dr = c[0] as i32 - q.0 as i32;
            let dg = c[1] as i32 - q.1 as i32;
            let db = c[2] as i32 - q.2 as i32;
            let d = dr*dr + dg*dg + db*db;
            if d < bd { bd = d; best = i; }
        }
        let q = pal[best];
        px.0 = [q.0, q.1, q.2, 255];
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let pixels = img.into_raw();
    let ci = ColorImage::from_rgba_unmultiplied([w, h], &pixels);
    let tex = ctx.load_texture(
        format!("uiicon:{name}"),
        ci,
        TextureOptions { magnification: egui::TextureFilter::Nearest, minification: egui::TextureFilter::Nearest, ..Default::default() },
    );
    TEX.with(|m| m.borrow_mut().insert(name, tex.clone()));
    Some(tex)
}

/// 膠囊磚用的平滑貼圖：不降 16×16、不量化成 16 色，保留原圖抗鋸齒。
fn smooth_texture(ctx: &egui::Context, name: &'static str, bytes: &'static [u8]) -> Option<TextureHandle> {
    if let Some(t) = SMOOTH_TEX.with(|m| m.borrow().get(name).cloned()) {
        return Some(t);
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = 48u32;
    let img = image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3);
    let (w, h) = (img.width() as usize, img.height() as usize);
    let ci = ColorImage::from_rgba_unmultiplied([w, h], &img.into_raw());
    let tex = ctx.load_texture(
        format!("uiicon_smooth:{name}"),
        ci,
        TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            ..Default::default()
        },
    );
    SMOOTH_TEX.with(|m| m.borrow_mut().insert(name, tex.clone()));
    Some(tex)
}

/// 平滑版 `draw`：給膠囊磚等需要清晰圖示的地方用；找不到 key 時回 `false`。
pub fn draw_smooth(painter: &egui::Painter, c: Pos2, kind: &str, col: Color32, sz: f32) -> bool {
    let Some(&(name, bytes)) = ICONS.iter().find(|(n, _)| *n == kind) else { return false };
    let Some(tex) = smooth_texture(painter.ctx(), name, bytes) else { return false };
    let pp = painter.ctx().pixels_per_point();
    let px = (sz * pp).round().max(1.0);
    let left = (c.x * pp - px * 0.5).round();
    let top = (c.y * pp - px * 0.5).round();
    let rect = Rect::from_min_size(Pos2::new(left / pp, top / pp), Vec2::splat(px / pp));
    painter.image(tex.id(), rect, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), col);
    true
}

/// 畫一顆圖示：`c` 是中心、`sz` 是正方形邊長、`col` 是 tint（白線稿會被染成這個顏色）。
/// 名稱不在表裡就回 `false`，呼叫端可以退回舊的向量畫法（不會畫成空白）。
pub fn draw(painter: &egui::Painter, c: Pos2, kind: &str, col: Color32, sz: f32) -> bool {
    let Some(&(name, bytes)) = ICONS.iter().find(|(n, _)| *n == kind) else { return false };
    let Some(tex) = texture(painter.ctx(), name, bytes) else { return false };
    // 對齊到整數裝置像素：以前直接 from_center_size(c, sz)，中心點常落在
    // 半像素上，20px 的圖示就被線性取樣糊掉一圈（看起來「不清晰、發灰」）。
    // 現在把尺寸與左上角都對到 pixels_per_point 的整數格。
    let pp = painter.ctx().pixels_per_point();
    // 以前呼叫端各自傳 17、18.4、21…，同一排圖示視覺重量忽大忽小；
    // 大圖示（檢視器工具列 ≥27）維持原尺寸不動。
    let sz = {
        let mut best = sz;
        let mut bd = f32::MAX;
        for c in [14.0f32, 16.0, 18.0, 20.0, 22.0, 24.0] {
            let d = (sz - c).abs();
            if d < bd { bd = d; best = c; }
        }
        if sz < 27.0 { best } else { sz }
    };
    // 彩色素材（emoji）本身四周留白多，畫的時候放大一點，視覺大小才跟單色圖示一致
    let sz = if COLORED.contains(&kind) { sz * 1.08 } else { sz };
    let px = (sz * pp).round().max(1.0);
    let left = (c.x * pp - px * 0.5).round();
    let top = (c.y * pp - px * 0.5).round();
    let rect = Rect::from_min_size(Pos2::new(left / pp, top / pp), Vec2::splat(px / pp));
    // 工具列整排統一：所有圖示都吃同一個墨色（以前彩色素材用 WHITE 保留原色，
    // 於是同一排裡彩色與單色混在一起）。彩素材本身是白底多色，染成單色後
    // 只剩形狀，反而跟線稿圖示站同一套。
    let _ = COLORED.contains(&kind);
    let tint = col;
    painter.image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        tint,
    );
    true
}

