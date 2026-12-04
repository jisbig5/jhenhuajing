//! v30.75：按鈕圖示改用 Pulse 的 `assets/fluent` 那一套 Fluent 24 彩色圖示
//! （MIT License, Copyright (c) Microsoft Corporation；Pulse 就是直接拿這套來畫工具列）。
//!
//! 做法：SVG 在編譯前先用 cairosvg 轉成 96px PNG（`assets/pulse_icons/`），
//! 再由 `include_bytes!` 內嵌進程式，執行期第一次用到才上傳成貼圖並快取，
//! 之後每幀只是畫一張圖——不在啟動時解碼、不引入 SVG 解析依賴。

use egui::{Color32, Painter, Pos2, Rect, TextureHandle, Vec2};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 本程式的圖示鍵 → Pulse Fluent 圖示檔名
pub fn pulse_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "star" | "fav" | "p_fav" => "star",
        "trash" => "recycle",
        "bm" => "tag",
        "db" => "drive",
        "sliders" => "apps",
        "thumb" => "image",
        "search" => "search",
        "scannew" => "search_visual",
        "p_kw" | "p_kwb" => "tag",
        "p_info" => "document_text",
        "p_loc" => "globe",
        "p_album" => "image",
        "p_drive" => "desktop",
        "p_pc" => "pc",
        "new_folder" => "add_circle",
        "paste" => "clipboard_paste",
        "copy" => "copy",
        "cut" => "cut",
        "delete" => "delete",
        "rename" => "rename",
        "folder" => "document_folder",
        "history" => "history",
        "video" => "video",
        "audio" => "headphones",
        "panel_right" => "panel_right",
        "tab_close_left" => "close_left",
        "tab_close_other" => "close_other",
        "tab_close_right" => "close_right",
        _ => return None,
    })
}

fn bytes_for(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "star" => include_bytes!("../assets/pulse_icons/star.png"),
        "recycle" => include_bytes!("../assets/pulse_icons/recycle.png"),
        "tag" => include_bytes!("../assets/pulse_icons/tag.png"),
        "drive" => include_bytes!("../assets/pulse_icons/drive.png"),
        "apps" => include_bytes!("../assets/pulse_icons/apps.png"),
        "image" => include_bytes!("../assets/pulse_icons/image.png"),
        "search" => include_bytes!("../assets/pulse_icons/search.png"),
        "search_visual" => include_bytes!("../assets/pulse_icons/search_visual.png"),
        "document_text" => include_bytes!("../assets/pulse_icons/document_text.png"),
        "document_folder" => include_bytes!("../assets/pulse_icons/document_folder.png"),
        "globe" => include_bytes!("../assets/pulse_icons/globe.png"),
        "desktop" => include_bytes!("../assets/pulse_icons/desktop.png"),
        "pc" => include_bytes!("../assets/pulse_icons/pc.png"),
        "add_circle" => include_bytes!("../assets/pulse_icons/add_circle.png"),
        "clipboard_paste" => include_bytes!("../assets/pulse_icons/clipboard_paste.png"),
        "copy" => include_bytes!("../assets/pulse_icons/copy.png"),
        "cut" => include_bytes!("../assets/pulse_icons/cut.png"),
        "delete" => include_bytes!("../assets/pulse_icons/delete.png"),
        "rename" => include_bytes!("../assets/pulse_icons/rename.png"),
        "history" => include_bytes!("../assets/pulse_icons/history.png"),
        "video" => include_bytes!("../assets/pulse_icons/video.png"),
        "headphones" => include_bytes!("../assets/pulse_icons/headphones.png"),
        "panel_right" => include_bytes!("../assets/pulse_icons/panel_right.png"),
        "close_left" => include_bytes!("../assets/pulse_icons/close_left.png"),
        "close_other" => include_bytes!("../assets/pulse_icons/close_other.png"),
        "close_right" => include_bytes!("../assets/pulse_icons/close_right.png"),
        _ => return None,
    })
}

static CACHE: OnceLock<Mutex<HashMap<&'static str, TextureHandle>>> = OnceLock::new();

fn texture(ctx: &egui::Context, name: &'static str) -> Option<TextureHandle> {
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(t) = cache.lock().ok()?.get(name) { return Some(t.clone()); }
    let bytes = bytes_for(name)?;
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let tex = ctx.load_texture(format!("pulse_icon_{}", name), color, egui::TextureOptions::LINEAR);
    cache.lock().ok()?.insert(name, tex.clone());
    Some(tex)
}

/// 有對應圖示就畫掉並回 true；沒有就回 false（呼叫端再退回線稿）
pub fn draw(painter: &Painter, c: Pos2, kind: &str, size: f32) -> bool {
    let name = match pulse_name(kind) { Some(n) => n, None => return false };
    let tex = match texture(painter.ctx(), name) { Some(t) => t, None => return false };
    let px = size.min(22.0).max(10.0);
    let r = Rect::from_center_size(c, Vec2::splat(px));
    painter.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    true
}
