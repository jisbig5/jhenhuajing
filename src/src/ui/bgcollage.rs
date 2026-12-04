// 主頁拼貼背景：從指定資料夾遞迴取圖，隨機分配給主頁「每一頁」一套。
// 規則（使用者定案 2026-11-29）：
//   · 照片不可變形，只 cover 裁掉少許邊緣。
//   · 遇到「寬圖（橫屏）」→ 單張 cover 鋪滿該頁，不留黑邊。
//   · 遇到「高圖（豎屏）」→ 多張「完整豎條」並排鋪滿該頁；每張豎圖只進一條完整豎帶，
//     绝不把一張圖切成兩半或塞進橫條（那會變成「半張照片」）。
//   · 主頁有幾頁就分配幾頁（動態頁數），每頁用自己的亂數種子，翻頁各看各的。
//   · 隨機播放：每 ROTATE_SEC 換一批圖；切換走全域壁紙特效（crossfade／focus／drift／parallax）。

/// 拼貼輪播間隔（秒）。
const ROTATE_SEC: f64 = 20.0;

/// 豎屏拼貼每頁最多橫向並排幾條。
const MAX_COLS: usize = 5;

/// 遞迴列舉資料夾內所有圖片（含子資料夾），排序去重。
fn list_pool(dir: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    scan_dir(&PathBuf::from(dir), &mut out);
    out.sort();
    out.dedup();
    out
}

fn scan_dir(p: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(p) else { return };
    for e in rd.flatten() {
        let pt = e.path();
        if pt.is_dir() {
            scan_dir(&pt, out);
        } else if let Some(ext) = pt.extension().and_then(|s| s.to_str()) {
            if crate::model::is_img_ext(ext) { out.push(pt); }
        }
    }
}

/// 輕量 xorshift64 亂數（不引額外依賴）。
fn next_rng(rng: &mut u64) -> u64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    *rng
}

fn rng_frac(rng: &mut u64) -> f32 {
    (next_rng(rng) >> 11) as f32 / (1u64 << 53) as f32
}

/// 每頁的穩定種子：同一資料夾＋同一頁＋同一輪 → 同一套拼貼。
/// 頁數是動態的，所以不預先配置，直接由頁號派生即可覆蓋任意頁。
fn page_seed(base: u64, page: usize, round: u64) -> u64 {
    let mut h = base
        ^ (page as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ round.wrapping_mul(0xBF58476D1CE4E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D049BB133111EB);
    h ^= h >> 31;
    h
}

/// 來源貼圖在目標矩形內的 cover UV：等比填滿、裁掉少許邊緣，不拉變形。
fn cover_uv(dest: Rect, sz: Vec2) -> Rect {
    let dr = dest.width() / dest.height().max(1.0);
    let sr = sz.x / sz.y.max(1.0);
    let (mut u0, mut u1, mut v0, mut v1) = (0.0_f32, 1.0_f32, 0.0_f32, 1.0_f32);
    if sr > dr {
        let keep = dr / sr;
        let off = (1.0 - keep) / 2.0;
        u0 = off; u1 = 1.0 - off;
    } else {
        let keep = sr / dr;
        let off = (1.0 - keep) / 2.0;
        v0 = off; v1 = 1.0 - off;
    }
    Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1))
}

/// 一張圖是不是豎圖（高明顯大於寬）。
fn is_portrait(sz: Vec2) -> bool {
    sz.y > sz.x * 1.05
}

/// 把照片照原比例決策成「一頁的版面」。
/// 回傳 (目標矩形, 圖片路徑)。全部矩形無縫拼滿 wr、不變形、任何一張都不會被切成兩半。
///
/// 決策邏輯：
///   1. 先隨機抽一張「代表圖」。
///   2. 代表圖是寬圖 → 該頁只用它一張 cover 鋪滿。
///   3. 代表圖是高圖 → 從池裡收集所有高圖，隨機取 n 張，每張佔一條「完整豎帶」；
///      豎帶寬度依該圖寬高比加權 → 每張豎圖在自己的帶內 cover，不會被塞進橫條、也不會半張。
fn layout_page(wr: Rect, pool: &[(String, Vec2)], rng: &mut u64) -> Vec<(Rect, String)> {
    if pool.is_empty() { return Vec::new(); }

    // 隨機起點，讓每頁的代表圖不同。
    let pick = (rng_frac(rng) * pool.len() as f32) as usize % pool.len();
    let rep_sz = pool[pick].1;

    if !is_portrait(rep_sz) {
        // 寬圖：單張 cover 鋪滿整頁。
        return vec![(wr, pool[pick].0.clone())];
    }

    // 高圖：收集所有豎圖（代表圖優先）。
    let mut portraits: Vec<(String, Vec2)> = pool.iter()
        .filter(|(_, sz)| is_portrait(*sz))
        .cloned()
        .collect();
    if portraits.is_empty() {
        return vec![(wr, pool[pick].0.clone())];
    }
    // 代表圖移到最前，保證它一定進版面。
    if let Some(k) = portraits.iter().position(|(p, _)| *p == pool[pick].0) {
        portraits.swap(0, k);
    }

    // 畫面越寬，並排越多條（但不要多到每條太窄）。
    let max_by_width = (wr.width() / wr.height().max(1.0) * 1.6).ceil() as usize;
    let n = max_by_width.clamp(2, MAX_COLS).min(portraits.len()).max(1);

    // Fisher-Yates 洗牌（保留第 0 張代表圖）。
    for i in (1..portraits.len()).rev() {
        let j = 1 + (next_rng(rng) % i as u64) as usize;
        portraits.swap(i, j);
    }

    // 依「每張圖的寬高比」加權分配豎帶寬度：窄圖拿窄帶、寬圖拿寬帶，
    // 使每條帶的比例盡量接近原圖 → cover 只裁極少邊，整張都在。
    let chosen = &portraits[..n];
    let total_aspect: f32 = chosen.iter().map(|(_, sz)| (sz.x / sz.y.max(1.0)).max(0.05)).sum();
    let mut x = wr.min.x;
    let mut out = Vec::with_capacity(n);
    for (idx, (path, sz)) in chosen.iter().enumerate() {
        let w = if idx + 1 == n {
            wr.max.x - x // 最後一條吃掉所有剩餘，避免浮點縫
        } else {
            let a = (sz.x / sz.y.max(1.0)).max(0.05);
            wr.width() * a / total_aspect
        };
        let r = Rect::from_min_max(Pos2::new(x, wr.min.y), Pos2::new(x + w, wr.max.y));
        out.push((r, path.clone()));
        x += w;
    }
    out
}

/// 讀取圖片尺寸（只解 header，不解整張），供方向決策與帶寬加權。
fn image_size(path: &str) -> Option<Vec2> {
    let (w, h) = image::image_dimensions(std::path::Path::new(path)).ok()?;
    if w == 0 || h == 0 { return None; }
    Some(Vec2::new(w as f32, h as f32))
}

/// 取樣圖池尺寸：池太大時按步長抽樣，避免每輪解太多 header。
fn sample_pool(pool: &[PathBuf]) -> Vec<(String, Vec2)> {
    let sample_cap = 80usize;
    let step = (pool.len() / sample_cap).max(1);
    let mut sized = Vec::new();
    for p in pool.iter().step_by(step) {
        let path = p.to_string_lossy().to_string();
        if let Some(sz) = image_size(&path) {
            sized.push((path, sz));
        }
    }
    sized
}

/// 重建指定頁的版面。
fn rebuild(app: &mut App, wr: Rect, page: usize, round: u64) {
    let base = app.bg_pool.len() as u64;
    let mut rng = page_seed(base, page, round);
    let sized = sample_pool(&app.bg_pool);
    if sized.is_empty() {
        if let Some(p) = app.bg_pool.first() {
            app.bg_blocks = vec![(wr, p.to_string_lossy().to_string())];
        }
        return;
    }
    app.bg_blocks = layout_page(wr, &sized, &mut rng);
}

/// 特效參數：回傳 (舊幀 alpha, 新幀 alpha, 舊幀縮放, 新幀縮放, 舊幀 dx, 新幀 dx)。
/// 與全域壁紙特效同一套手感，讓拼貼換圖也有 crossfade／focus／drift／parallax。
fn fx_params(fx: &str, t: f32, wide: bool, portrait: bool) -> (f32, f32, f32, f32, f32, f32) {
    match fx {
        "focus" => (1.0 - t, t, 1.0 + 0.06 * t, 1.06 - 0.06 * t, 0.0, 0.0),
        "drift" => (1.0 - t, t, 1.0, 1.06 - 0.06 * t, 0.0, 0.0),
        "parallax" if !(wide || portrait) => (1.0 - t, t, 1.0, 1.0, 0.0, 0.0),
        "parallax" => (1.0 - t, t, 1.0, 1.0, -0.03 * t, 0.03 * (1.0 - t)),
        _ => (1.0 - t, t, 1.0, 1.0, 0.0, 0.0), // crossfade
    }
}

/// 矩形繞中心縮放＋水平位移（特效用，不改變 cover UV 比例）。
fn fx_rect(r: Rect, wr: Rect, scale: f32, dx: f32) -> Rect {
    let c = r.center();
    let wc = wr.center();
    let nc = Pos2::new(wc.x + (c.x - wc.x) * scale + dx * wr.width(),
                       wc.y + (c.y - wc.y) * scale);
    Rect::from_center_size(nc, Vec2::new(r.width() * scale, r.height() * scale))
}

/// 畫一組版面（可帶透明度與特效變換）。
fn paint_blocks(ctx: &egui::Context, app: &mut App, ui: &Ui, blocks: &[(Rect, String)],
                wr: Rect, alpha: f32, scale: f32, dx: f32) -> bool {
    let painter = ui.painter();
    let tint = Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0) as u8);
    let mut any = false;
    for (rect, path) in blocks {
        let Some(t) = app.bg_collage_texture(ctx, path) else { continue };
        let dest = if (scale - 1.0).abs() > 1e-3 || dx.abs() > 1e-4 {
            fx_rect(*rect, wr, scale, dx)
        } else { *rect };
        let uv = cover_uv(dest, t.size_vec2());
        painter.with_clip_rect(wr).image(t.id(), dest, uv, tint);
        any = true;
    }
    any
}

/// 繪製主頁拼貼背景。回傳 true＝已畫拼貼；false＝無來源資料夾，呼叫端回落舊壁紙／純色底。
pub(crate) fn paint_home_collage(
    ctx: &egui::Context,
    app: &mut App,
    ui: &Ui,
    wr: Rect,
) -> bool {
    // 沒有手動指定資料夾時，拼貼背景也吃同一批 Bing 5 張（與單張壁紙同源、不重下）。
    let bing_default = app.cfg.home_bg_dir.trim().is_empty() && app.cfg.bing_wall_on;
    let dir = if bing_default {
        format!("__bing__:{}", app.cfg.bing_wall_paths.join("|"))
    } else {
        app.cfg.home_bg_dir.trim().to_string()
    };
    if dir == "__bing__:" { return false; }

    // 資料夾（或 Bing 那 5 張）變了就重掃圖片池、清掉舊版面。
    if app.bg_pool_dir != dir {
        app.bg_pool = if bing_default {
            app.cfg.bing_wall_paths.iter().map(PathBuf::from).collect()
        } else {
            list_pool(&dir)
        };
        app.bg_pool_dir = dir.clone();
        app.bg_blocks.clear();
        app.bg_collage_tex.clear();
        app.bg_collage_t = 0.0;
        app.bg_collage_round = 0;
        app.bg_collage_page = usize::MAX;
    }
    if app.bg_pool.is_empty() { return false; }

    let now = ctx.input(|i| i.time);
    let round = (now / ROTATE_SEC) as u64;
    let page = app.home_page;

    // 版面尺寸變了（視窗縮放）、輪到下一輪、或翻到新頁 → 重建該頁版面。
    let size_mismatch = app.bg_blocks.first().map(|(r, _)| {
        (r.width() - wr.width()).abs() > 4.0 || (r.height() - wr.height()).abs() > 4.0
    }).unwrap_or(true);
    let page_changed = app.bg_collage_page != page;
    let round_changed = app.bg_collage_round != round;
    if app.bg_blocks.is_empty() || size_mismatch || page_changed || round_changed {
        // 換圖前留一份舊版面做過渡（只在輪播換圖時淡出，翻頁直接切）。
        let keep_prev = round_changed && !page_changed && !app.bg_blocks.is_empty();
        if keep_prev {
            app.bg_prev_blocks = app.bg_blocks.clone();
            app.bg_fx_t0 = now;
        } else {
            app.bg_prev_blocks.clear();
        }
        rebuild(app, wr, page, round);
        app.bg_collage_t = now;
        app.bg_collage_round = round;
        app.bg_collage_page = page;
    }

    // 特效過渡：輪播換圖時，舊版面淡出、新版面淡入。
    let dur = match app.cfg.wall_fx.as_str() {
        "focus" => 0.60_f32, "drift" => 0.50, "parallax" => 0.45, _ => 0.45,
    };
    let t = ((now - app.bg_fx_t0) / dur as f64).clamp(0.0, 1.0) as f32;
    let has_prev = !app.bg_prev_blocks.is_empty();
    if has_prev && t < 1.0 {
        let fx = app.cfg.wall_fx.clone();
        let wide = app.bg_blocks.first().map(|(r, _)| r.width() >= r.height()).unwrap_or(false);
        let portrait = app.bg_blocks.len() > 1;
        let (a0, a1, s0, s1, d0, d1) = fx_params(&fx, t, wide, portrait);
        let p0 = paint_blocks(ctx, app, ui, &app.bg_prev_blocks.clone(), wr, a0, s0, d0);
        let p1 = paint_blocks(ctx, app, ui, &app.bg_blocks.clone(), wr, a1, s1, d1);
        ctx.request_repaint();
        return p0 || p1;
    }
    if has_prev && t >= 1.0 { app.bg_prev_blocks.clear(); }

    paint_blocks(ctx, app, ui, &app.bg_blocks.clone(), wr, 1.0, 1.0, 0.0)
}

#[cfg(test)]
mod bg_collage_tests {
    use super::*;

    fn pair(w: f32, h: f32) -> (String, Vec2) {
        (format!("p{}x{}", w as u32, h as u32), Vec2::new(w, h))
    }

    #[test]
    fn wide_photo_uses_single_cover() {
        let wr = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0));
        let pool = vec![pair(4000.0, 3000.0), pair(3000.0, 4000.0), pair(2000.0, 1500.0)];
        // 直接餵一張寬圖代表，應只有一塊且等於整頁。
        let one = vec![pair(4000.0, 3000.0)];
        let out = layout_page(wr, &one, &mut 42);
        assert_eq!(out.len(), 1);
        assert!((out[0].0.width() - wr.width()).abs() < 0.5);
        assert!((out[0].0.height() - wr.height()).abs() < 0.5);
        let _ = pool;
    }

    #[test]
    fn portrait_page_never_cuts_photo_in_half() {
        let wr = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0));
        let pool: Vec<(String, Vec2)> = (0..8).map(|i| pair(1000.0, 1800.0 + i as f32 * 10.0)).collect();
        let out = layout_page(wr, &pool, &mut 7);
        assert!(out.len() >= 2, "豎屏頁應有多條完整豎帶");
        // 每塊都是完整豎帶：高度必須等於整頁高，案例中每張都沒被切成兩半。
        for (r, _) in &out {
            assert!((r.height() - wr.height()).abs() < 0.5, "豎帶高度須等於頁高");
            assert!(r.width() > 0.0);
        }
        // 張數不超過每張圖，代表圖只出現一次。
        let mut paths: Vec<&String> = out.iter().map(|(_, p)| p).collect();
        let n = paths.len();
        paths.sort(); paths.dedup();
        assert_eq!(paths.len(), n, "同一張圖不可重複出現");
        // 無縫：相鄰帶首尾相接、總寬覆蓋整頁。
        assert!((out[0].0.min.x - wr.min.x).abs() < 0.5);
        for i in 1..out.len() {
            assert!((out[i].0.min.x - out[i - 1].0.max.x).abs() < 0.5);
        }
        assert!((out.last().unwrap().0.max.x - wr.max.x).abs() < 0.5);
    }

    #[test]
    fn each_page_gets_stable_distinct_seed() {
        let a = page_seed(100, 2, 0);
        let b = page_seed(100, 3, 0);
        let a2 = page_seed(100, 2, 0);
        assert_ne!(a, b, "不同頁種子應不同");
        assert_eq!(a, a2, "同頁同輪種子應穩定");
    }

    #[test]
    fn cover_uv_keeps_aspect_and_fills() {
        let dest = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 900.0));
        // 豎圖進寬帶 → 只裁上下、左右留滿。
        let uv = cover_uv(dest, Vec2::new(900.0, 1600.0));
        assert!((uv.min.x - 0.0).abs() < 1e-4);
        assert!((uv.max.x - 1.0).abs() < 1e-4);
        assert!(uv.min.y > 0.0 && uv.max.y < 1.0);
        // 寬圖進寬帶 → 只裁左右、上下留滿。
        let uv2 = cover_uv(dest, Vec2::new(1600.0, 900.0));
        assert!((uv2.min.y - 0.0).abs() < 1e-4);
        assert!((uv2.max.y - 1.0).abs() < 1e-4);
    }

    #[test]
    fn pages_cover_any_dynamic_count() {
        // 頁數動態：任意頁號都能派生不同版面，不需預先知道總頁數。
        let mut seeds = std::collections::HashSet::new();
        for page in 0..30 {
            seeds.insert(page_seed(777, page, 0));
        }
        assert_eq!(seeds.len(), 30, "每一頁都應有獨立種子");
    }
}
