// 關鍵字磚繪製：直角純色磁貼，上方是關鍵字類型圖標，圖標下是關鍵字名稱。
// 圖標直接取 kwicon.rs 的內建向量庫：名稱→分類→兜底，與關鍵字樹／使用者指定一致。
// 圖標底盤用同色系淺階，色帶仍區分自訂／釘選；同組錯落但不單調。

/// 一顆磚要畫的資料
pub struct KwTile<'a> {
    pub name: &'a str,
    pub count: usize,
    pub pinned: bool,
    pub color: egui::Color32,
    /// 分類圖標 key：由 kwicon.rs 的名稱／分類對應取得，畫在磚的圖標位。
    pub icon: String,
}

/// 關鍵字名 → 穩定尺寸檔：0=小 1=寬 2=特大。
/// 用 FNV-1a 穩定散列，同一名字每次都同一檔（不隨幀閃動），分佈約 50%／30%／20%。
pub fn kw_tile_kind(name: &str) -> u8 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in name.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    match (h % 10) as u8 {
        0 | 1 => 2,
        2 | 3 | 4 => 1,
        _ => 0,
    }
}

/// 尺寸檔 → 磚寬（高度統一，Ribbon 單行）。
pub fn kw_tile_width_kind(kind: u8) -> f32 {
    match kind { 2 => 150.0, 1 => 104.0, _ => 52.0 }
}

pub fn kw_tile_width(name: &str) -> f32 {
    kw_tile_width_kind(kw_tile_kind(name))
}

/// 整條磚的內容總寬（供上層算橫向捲動最大位移）。
pub fn kw_strip_total_width(names: &[&str]) -> f32 {
    let gap = 5.0_f32;
    if names.is_empty() { return 0.0; }
    names.iter().map(|n| kw_tile_width(n)).sum::<f32>() + gap * (names.len() as f32 - 1.0)
}

/// 單行橫向排版：每顆寬度由名字穩定隨機決定，高度統一填滿 area（Ribbon 不長高）。
/// 回傳的矩形已減去 scroll_x（可直接給 painter／interact／落點登記）。
pub fn kw_layout(area: egui::Rect, names: &[&str], scroll_x: f32) -> Vec<egui::Rect> {
    let gap = 5.0_f32;
    let h = area.height().max(40.0).min(76.0);
    let y = area.min.y + (area.height() - h) * 0.5;
    let mut out = Vec::with_capacity(names.len());
    let mut x = area.min.x - scroll_x;
    for n in names {
        let w = kw_tile_width(n);
        out.push(egui::Rect::from_min_size(egui::Pos2::new(x, y), egui::Vec2::new(w, h)));
        x += w + gap;
    }
    out
}

/// 頂部取色色帶：6 格全部取和色表「淺色原色」（不混色、不改色值）。
/// 關鍵字整體走淺色系，所以色階只往更淺走：三級浅阶 → 基色浅阶 → 基色 → 一級浅阶。
/// 深階 deeper_shade 已從關鍵字色帶移除，避免深色混入。
fn paint_color_band(p: &egui::Painter, r: egui::Rect, rgb: [u8; 3]) {
    let n = 6usize;
    let band_h = 6.0_f32;
    let band = egui::Rect::from_min_max(r.min, egui::Pos2::new(r.max.x, r.min.y + band_h));
    let cw = band.width() / n as f32;
    let light1 = crate::wairo::lighter_shade(rgb);
    let light2 = crate::wairo::lighter_shade(light1);
    let light3 = crate::wairo::lighter_shade(light2);
    let base = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let shade = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    for i in 0..n {
        let c = match i % 4 {
            0 => shade(light3),
            1 => shade(light2),
            2 => base,
            _ => shade(light1),
        };
        p.rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(band.min.x + i as f32 * cw, band.min.y),
                egui::Vec2::new(cw + 0.5, band_h)),
            egui::Rounding::ZERO, c);
    }
}

/// 畫一顆 Win8 磁貼磚；回傳它的矩形（供拖放落點登記）
pub fn draw_kw_tile(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    t: &KwTile,
    hovered: bool,
) -> egui::Response {
    let p = ui.painter();
    let rgb = [t.color.r(), t.color.g(), t.color.b()];
    p.rect_filled(rect, egui::Rounding::ZERO, t.color);
    // 種類區分：自訂關鍵字有頂部取色色帶；釘選關鍵字沒有。
    let band_h = if t.pinned { 0.0 } else { paint_color_band(p, rect, rgb); 6.0 };

    // 字色固定深和色，圖標沿用同一墨色但底盤用同色系淺階。
    let ink = crate::wairo::kw_ink(rgb);
    let plate_rgb = crate::wairo::lighter_shade(rgb);
    let plate = egui::Color32::from_rgba_unmultiplied(plate_rgb[0], plate_rgb[1], plate_rgb[2], 224);
    let w = rect.width();
    let (font, max_chars, icon_sz) = if w >= 130.0 { (16.0_f32, 8usize, 30.0_f32) }
        else if w >= 90.0 { (14.0, 6, 26.0) }
        else { (11.0, 4, 22.0) };
    let inner_top = rect.min.y + band_h;
    let inner_h = (rect.max.y - inner_top).max(1.0);
    let icon_sz = icon_sz.min(inner_h * 0.46);
    let icon_c = egui::Pos2::new(rect.center().x, inner_top + inner_h * 0.38);
    p.circle_filled(icon_c, icon_sz * 0.78, plate);
    let icon_key = if crate::ui::kw_icon_known(&t.icon) { t.icon.as_str() } else { crate::ui::KW_ICON_FALLBACK };
    let _ = crate::ui::kw_icon_draw(p, icon_c, icon_key, ink, icon_sz);

    // 名稱置中在圖標下方；仍按寬度檔位限字，不換行、不溢出。
    let label: String = t.name.chars().take(max_chars).collect();
    p.text(egui::Pos2::new(rect.center().x, rect.max.y - 4.0),
        egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(font), ink);
    if t.count > 0 && w >= 70.0 {
        p.text(egui::Pos2::new(rect.max.x - 6.0, rect.min.y + band_h + 4.0),
            egui::Align2::RIGHT_TOP, t.count.to_string(),
            egui::FontId::proportional(9.0), ink.linear_multiply(0.82));
    }
    if hovered {
        p.rect_stroke(rect, egui::Rounding::ZERO,
            egui::Stroke::new(2.0_f32, egui::Color32::from_black_alpha(60)));
    }
    ui.interact(rect, egui::Id::new(("kwtile", t.name)), egui::Sense::click_and_drag())
}

#[cfg(test)]
mod kwtile_tests {
    use super::*;

    #[test]
    fn kind_stable_and_three_tiers() {
        for n in ["秋分", "晨曦", "薄霧", "海岸", "夜景", "光影", "極光"] {
            assert_eq!(kw_tile_kind(n), kw_tile_kind(n));
            assert!(kw_tile_kind(n) <= 2);
        }
        // 三種尺寸檔都存在（不會全是同一檔）
        let kinds: std::collections::HashSet<u8> = [
            "秋分", "晨曦", "薄霧", "海岸", "夜景", "光影", "街拍", "雪國", "古城", "楓葉",
            "西湖", "黃山", "長城", "故宮", "蘇州", "桂林", "張家界", "九寨", "海南", "西藏",
        ].iter().map(|n| kw_tile_kind(n)).collect();
        assert_eq!(kinds.len(), 3);
    }

    #[test]
    fn widths_three_levels() {
        assert!(kw_tile_width_kind(2) > kw_tile_width_kind(1));
        assert!(kw_tile_width_kind(1) > kw_tile_width_kind(0));
    }

    #[test]
    fn strip_width_matches_layout_span() {
        let names = ["秋分", "晨曦", "薄霧", "海岸", "極光"];
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(560.0, 72.0));
        let rects = kw_layout(area, &names, 0.0);
        assert_eq!(rects.len(), names.len());
        let span = rects.last().unwrap().max.x - rects.first().unwrap().min.x;
        assert!((span - kw_strip_total_width(&names)).abs() < 0.01);
        // 全部同一行（高度一致、y 相同）
        assert!(rects.iter().all(|r| (r.min.y - rects[0].min.y).abs() < 0.01));
    }

    #[test]
    fn scroll_shifts_all_tiles() {
        let names = ["秋分", "晨曦", "極光"];
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(560.0, 72.0));
        let a = kw_layout(area, &names, 0.0);
        let b = kw_layout(area, &names, 30.0);
        for (ra, rb) in a.iter().zip(b.iter()) {
            assert!((ra.min.x - rb.min.x - 30.0).abs() < 0.01);
        }
    }
}
