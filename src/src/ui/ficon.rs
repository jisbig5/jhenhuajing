// ── 文件夾／收藏夾圖標：形狀與材質（單一出口）────────────────────────
// 規則：
// ・容器（收藏夾）：圓角三卡扇開；只讀文件夾：直角單張山巒卡。
// ・底色只取日本傳統色板原色（crate::wairo::TABLE / alloc_color），
//   本檔只用白／黑 alpha 做描邊，不改板色的色相／明度／飽和度／透明度。
// ・層級配色：根層相鄰色相拉開；子層色相跟隨父級。

/// 容器圓角＝邊長 22%。
pub const FICON_RAD_FRAC: f32 = 0.22;

pub fn ficon_cont_radius(r: egui::Rect) -> f32 {
    (r.width().min(r.height()) * FICON_RAD_FRAC).clamp(2.0, 30.0)
}

pub fn ficon_rnd(r: egui::Rect, cont: bool) -> egui::Rounding {
    if cont { egui::Rounding::same(ficon_cont_radius(r)) } else { egui::Rounding::ZERO }
}


/// ── 山巒風景卡圖標（使用者定案，照參考圖配色）────────────────────
/// 卡片＝上淺天空＋米白圓日＋同色系四層山巒。
/// 所有顏色只取和色表原色：天空與山巒各層由 scene_palette 挑同色相鄰近板色、圓日 WASHI_RGB；
/// 一律不改色相／明度／飽和度／透明度，只用表內既有原色。

/// 把山脊线逐段画成「顶端两点＋底边两点」的梯形。
/// 山脊是凹折线，直接 convex_polygon 会画错；拆成凸梯形逐段画即可精确填充。
/// `pts` 为 (x 比例, y 比例)，底边补到矩形底部。
fn scene_ridge(p: &egui::Painter, r: egui::Rect, pts: &[(f32, f32)], color: egui::Color32) {
    let at = |x: f32, y: f32| egui::Pos2::new(r.min.x + r.width() * x, r.min.y + r.height() * y);
    for w in pts.windows(2) {
        let a = at(w[0].0, w[0].1);
        let b = at(w[1].0, w[1].1);
        let quad = vec![a, b, egui::Pos2::new(b.x, r.max.y), egui::Pos2::new(a.x, r.max.y)];
        p.add(egui::Shape::convex_polygon(quad, color, egui::Stroke::NONE));
    }
}

/// 画一张山巒卡（横矩形）：天空／圆日／四层山。
/// `rgb` 为该收藏夹/文件夹的层级配色基色（wairo::alloc_color 分配，根层色相拉开、子层随父）。
/// `alpha` 只作叠卡前后的层次区分，颜色 RGB 一律是和色表原色、不改色值。
fn scene_card(p: &egui::Painter, r: egui::Rect, rgb: [u8; 3], rounding: f32, alpha: u8) {
    let rnd = egui::Rounding::same(rounding);
    let col = |c: [u8; 3]| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha);
    // 天空與四層山各自取同色相鄰近板內原色，中等明度、不撞色。
    let (sky, m) = crate::wairo::scene_palette(rgb);
    // 天空：同色相鄰近的中等明度原色
    p.rect_filled(r, rnd, col(sky));
    // 圆日：和色表米白原色「生成り色」，右上
    let sun_c = egui::Pos2::new(r.min.x + r.width() * 0.76, r.min.y + r.height() * 0.24);
    let sun_r = r.width().min(r.height()) * 0.115;
    p.circle_filled(sun_c, sun_r, col(crate::wairo::WASHI_RGB));
    // 四層山巒：m1 主卡基色，m2–m4 由淺到深的同色相鄰近板色。
    let [m1, m2, m3, m4] = m;
    // 山脊线照參考圖：远山顶约占 0.30~0.52，近山顶约 0.82~0.97。
    scene_ridge(p, r, &[
        (0.00, 0.52), (0.150, 0.37), (0.310, 0.50), (0.480, 0.30),
        (0.660, 0.47), (0.840, 0.33), (1.00, 0.46),
    ], col(m1));
    scene_ridge(p, r, &[
        (0.00, 0.64), (0.180, 0.47), (0.360, 0.63), (0.540, 0.41),
        (0.730, 0.60), (0.890, 0.46), (1.00, 0.59),
    ], col(m2));
    scene_ridge(p, r, &[
        (0.00, 0.77), (0.200, 0.61), (0.410, 0.76), (0.600, 0.57),
        (0.790, 0.73), (1.00, 0.60),
    ], col(m3));
    scene_ridge(p, r, &[
        (0.00, 0.89), (0.220, 0.76), (0.440, 0.89), (0.640, 0.71),
        (0.850, 0.86), (1.00, 0.77),
    ], col(m4));
    // 卡片细白边（不改板色，只叠白 alpha 描边）。
    p.rect_stroke(r, rnd, egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(90)));
}

/// 只画山巒卡圖標本體（不帶磚體／檔名），供獨立圖標位置復用：
/// 資料夾預覽卡、LUT 子資料夾磚前綴、新建收藏夾前綴等。
/// `cont=true` 三張扇開（容器），`false` 單張直角山巒卡（普通資料夾）。
/// 扇出的後兩張卡各走一個不同色相：先把基色對應到灰調 TINT 環上色相最近的一顆，
/// 再取環上相隔兩步的兩顆（左後卡、右後卡），兩者與正面都拉開色相；只取板內原色。
fn fan_companions(rgb: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    let t = crate::wairo::TILE_TINT_RGB;
    let bh = crate::wairo::hue_of(crate::wairo::lab_of(rgb));
    let hues: Vec<f32> = t.iter()
        .map(|c| crate::wairo::hue_of(crate::wairo::lab_of(*c)))
        .collect();
    let i = hues.iter().enumerate()
        .min_by(|(_, ha), (_, hb)| {
            crate::wairo::hue_diff_pub(**ha, bh)
                .partial_cmp(&crate::wairo::hue_diff_pub(**hb, bh)).unwrap()
        })
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    (t[(i + 2) % t.len()], t[(i + 4) % t.len()])
}

/// 色值照層級配色 `rgb`（wairo 分配），不改色相／明度／飽和度。
pub fn ficon_scene_icon(p: &egui::Painter, r: egui::Rect, rgb: [u8; 3], cont: bool) {
    let rad = (r.width().min(r.height()) * 0.09).clamp(1.0, 8.0);
    if cont {
        let dx = r.width() * 0.10;
        let dy = r.height() * 0.08;
        let (c1, c2) = fan_companions(rgb);
        scene_card(p, r.translate(egui::Vec2::new(-dx, -dy)), c1, rad, 170);
        scene_card(p, r.translate(egui::Vec2::new(dx, -dy)), c2, rad, 170);
        scene_card(p, r, rgb, rad, 255);
    } else {
        // 只讀磚：去掉蓋片與多餘裝飾，只留直角山巒圖。
        scene_card(p, r, rgb, 0.0, 255);
    }
}

/// 在磚面画「縮小的山巒卡圖標」。容器＝三張卡扇開（表示多項可展開）；
/// 非容器＝單張卡＋上方文件夾標籤（表示直接指向單一文件夾）。
/// 圖標只佔磚面上方一部份，檔名由呼叫端在下方繪製。
///
/// `p` 畫筆、`body` 磚面矩形、`rgb` 層級配色基色、`cont` 是否容器。
/// 回傳圖標實際佔用的矩形（供呼叫端排版檔名）。
pub fn ficon_scene(p: &egui::Painter, body: egui::Rect, rgb: [u8; 3], cont: bool) -> egui::Rect {
    // 圖標置中偏上，邊長取磚面較短邊的 52%，下方留空間給檔名。
    let side = (body.width().min(body.height()) * 0.52).max(20.0);
    let icon = egui::Rect::from_center_size(
        egui::Pos2::new(body.center().x, body.min.y + body.height() * 0.38),
        egui::Vec2::new(side, side * 0.72));
    ficon_scene_icon(p, icon, rgb, cont);
    icon
}

/// 資料夾路徑的取色鍵。
fn ficon_dir_key(path: &std::path::Path) -> String {
    format!("dir:{}", path.to_string_lossy())
}

/// 磁碟資料夾磚的板色：自頂層往下逐級分配（根層隨機、子層跟父色相），
/// 同層兄弟用已分配色拉開色相。父鏈已分配過就直接取快取。
pub fn ficon_dir_rgb(path: &std::path::Path, siblings: &[&std::path::Path]) -> [u8; 3] {
    // 先自頂層補齊父鏈，保證子層拿到的是父級真實色而不是臨時隨機色。
    let mut chain: Vec<std::path::PathBuf> = Vec::new();
    let mut cur = Some(path);
    while let Some(q) = cur {
        chain.push(q.to_path_buf());
        if crate::wairo::assigned(&ficon_dir_key(q)).is_some() { break; }
        cur = q.parent();
    }
    // 自最上層（鏈尾）往下分配。
    for q in chain.iter().rev() {
        let key = ficon_dir_key(q);
        if crate::wairo::assigned(&key).is_some() { continue; }
        let parent_rgb = q.parent().and_then(|x| crate::wairo::assigned(&ficon_dir_key(x)));
        let used: Vec<[u8; 3]> = if q.as_path() == path {
            siblings.iter()
                .filter(|s| **s != path)
                .filter_map(|s| crate::wairo::assigned(&ficon_dir_key(s)))
                .collect()
        } else { Vec::new() };
        crate::wairo::alloc_color(&key, parent_rgb, &used);
    }
    crate::wairo::assigned(&ficon_dir_key(path))
        .unwrap_or_else(|| crate::wairo::alloc_color(&ficon_dir_key(path), None, &[]))
}

/// 磚面文字色：只取日本傳統色板原色；排除黑白、灰階與近黑近白，
/// 在對比夠高、色相錯開的候選中按底色穩定選色，避免字色跟磚面同色。
pub fn ficon_ink(rgb: [u8; 3], glass: bool) -> egui::Color32 {
    // 通透磚是板色 78/255 疊在白底上；文字對比要按疊完後的有效底色算，
    // 否則深色板色會被誤判成深底而配出淺色字。候選字色仍只取板內原色。
    let eff: [u8; 3] = if glass {
        let a = 78.0 / 255.0;
        rgb.map(|v| ((v as f32 * (1.0 - a)) + 255.0 * a).round().clamp(0.0, 255.0) as u8)
    } else { rgb };
    let block = egui::Color32::from_rgb(eff[0], eff[1], eff[2]);
    let labs = crate::wairo::table_labs_pub();
    let blab = crate::wairo::lab_of(eff);
    let bhue = crate::wairo::hue_of(blab);
    let bl = blab[0];
    let mut picked: Vec<(f32, f32, egui::Color32)> = Vec::new();
    let mut opposite: Vec<(f32, f32, egui::Color32)> = Vec::new();
    let mut strict: Vec<(f32, f32, egui::Color32)> = Vec::new();
    for (i, w) in crate::wairo::table_pub().iter().enumerate() {
        let lab = labs[i];
        let l = lab[0];
        let ch = crate::wairo::chroma_of(lab);
        // 排除近黑／近白與無彩色灰階；候選必須仍是有色彩的板色。
        if l < 28.0 || l > 80.0 || ch < 12.0 { continue; }
        let cand = egui::Color32::from_rgb(w.rgb[0], w.rgb[1], w.rgb[2]);
        let ratio = crate::palette::contrast_ratio(cand, block);
        let hue_gap = crate::wairo::hue_diff_pub(crate::wairo::hue_of(lab), bhue);
        let item = (ratio, hue_gap, cand);
        picked.push(item);
        // 淺底配深色字、深底配淺色字；同側明度只作最後備援。
        let opposite_lightness = (bl > 60.0 && l < 50.0) || (bl < 45.0 && l > 62.0);
        let strict_lightness = (bl > 60.0 && l < 45.0) || (bl < 45.0 && l > 62.0);
        if opposite_lightness { opposite.push(item); }
        if strict_lightness { strict.push(item); }
    }
    if !strict.is_empty() { picked = strict; } else if !opposite.is_empty() { picked = opposite; }
    if picked.is_empty() { return block; }
    // 先保識別度（對比），再拉開色相；同底色每次穩定落在同一顆板色上。
    picked.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)
        .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)));
    let top_n = picked.len().min(4);
    let seed = (rgb[0] as usize) ^ ((rgb[1] as usize) << 3) ^ ((rgb[2] as usize) << 7);
    picked[seed % top_n].2
}
