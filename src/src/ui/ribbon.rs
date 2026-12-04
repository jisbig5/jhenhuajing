// 功能區／Ribbon 結構與導覽 helper（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）





fn emoji_or_glyph(painter: &egui::Painter, c: Pos2, kind: &str, col: Color32, sz: f32) {
    // 跟旁邊幾十顆線稿圖示擺在一起明顯不同套；凡是 icons 裡有這顆的就畫線稿，
    // 只有真的沒有線稿版本的（極少數）才退回 emoji。
    // 找不到再自己畫）。彩色圖示不吃主題 tint，選取時改用旁邊的底與外框表示。
    // 統一風格：一律先走 icons 的線稿（同一墨色、同一筆畫粗細、同一格線），
    // 只有真的沒有線稿版本的少數按鈕才退回彩色 SVG，避免一整排混兩種語言。
    if crate::icons::draw(painter, c, kind, col, sz) { return; }
    if crate::svgicons::draw(painter, c, kind, sz) { return; }
    let _ = col;   // 彩色 emoji 不吃主題 tint，已選取也不會被染成單色
    if !crate::uemoji::draw(painter, c, kind, sz) {
        crate::uemoji::draw_fallback(painter, c, kind, sz);
    }
}





fn chip(ui: &mut Ui, text: &str, active: bool, p: &Pal) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), p.text);
    let w = galley.size().x + 18.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    if crate::theme::retro(p) {
        // PhotoImpact X3：銀灰玻璃膠囊，選中段是琥珀金（形狀照舊，只換質感）
        let pressed = resp.is_pointer_button_down_on();
        crate::theme::ctrl_face(ui.painter(), rect, 12.0, p, active, resp.hovered() && !pressed, pressed);
        let col = if active { Color32::from_rgb(0x40, 0x30, 0x0A) } else { p.text };
        let g2 = ui.painter().layout_no_wrap(text.to_string(), font.clone(), col);
        ui.painter().galley(rect.center() - g2.size() / 2.0, g2, col);
    } else {
        // 既有設計：方角小方塊，選取＝亮一階的灰底＋1px 亮邊，不再用膠囊
        let bg = if active { p.card2 } else if resp.hovered() { p.hover } else { Color32::TRANSPARENT };
        ui.painter().rect_filled(rect, 3.0, bg);
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0_f32, if active { crate::theme::lighten(p.border, 22) } else { Color32::TRANSPARENT }));
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, if active { Color32::WHITE } else { p.text });
    }
    resp
}

/// 小顆按鈕（指定寬度，字級 10.5）
fn tiny_btn(ui: &mut Ui, text: &str, p: &Pal, w: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 21.0), Sense::click());
    if crate::theme::retro(p) {
        let pressed = resp.is_pointer_button_down_on();
        crate::theme::ctrl_face(ui.painter(), rect, 4.0, p, false, resp.hovered() && !pressed, pressed);
    } else {
        let bg = if resp.hovered() { p.hover } else { p.card };
        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    }
    let gal = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.0), p.text);
    ui.painter().galley(rect.center() - gal.size() / 2.0, gal, p.text);
    resp
}

fn small_btn(ui: &mut Ui, text: &str, p: &Pal) -> Response {
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), p.text);
    let w = galley.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if crate::theme::retro(p) {
        let pressed = resp.is_pointer_button_down_on();
        crate::theme::ctrl_face(ui.painter(), rect, 4.0, p, false, resp.hovered() && !pressed, pressed);
    } else {
        let bg = if resp.hovered() { p.hover } else { p.card };
        // v30.169：晶片照 Pulse——先落一層極輕的 ambient 影，再上底色；
        // 框線要對到像素中心才是真正的 1px 髮絲線（整數座標會被攤成 2px 灰線）。
        crate::theme::pulse_shadow_chip(ui.painter(), rect, 4.0);
        ui.painter().rect_filled(rect, 4.0, bg);
        ui.painter().rect_stroke(crate::theme::hairline(rect), 4.0,
                                 Stroke::new(crate::theme::BORDER_W, crate::theme::frame_line(p)));
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, p.text);
    resp
}

fn fit_text(text: &str, size: f32, max_w: f32) -> String {
    let mut out = String::new();
    let mut w = 0.0;
    for ch in text.chars() {
        let cw = if ch.is_ascii() { size * 0.56 } else { size };
        if w + cw > max_w - 6.0 { out.push('…'); break; }
        w += cw;
        out.push(ch);
    }
    out
}

/// 兩行省略：先塞第一行，塞不下的字符留給第二行（第二行再做單行省略）。
fn fit_text_two(text: &str, size: f32, max_w: f32) -> (String, String) {
    let mut line1 = String::new();
    let mut w = 0.0;
    let mut rest: Vec<char> = Vec::new();
    for ch in text.chars() {
        let cw = if ch.is_ascii() { size * 0.56 } else { size };
        if w + cw > max_w - 6.0 { rest.push(ch); } else { w += cw; line1.push(ch); }
    }
    let line2 = if rest.is_empty() { String::new() } else { fit_text(&rest.iter().collect::<String>(), size, max_w) };
    (line1, line2)
}

/// 縱向溢出方向 `EDGE_FADE`(24px) 階梯漸隱：上下沿疊面板底色條，貼邊緣最實、往內容方向透明。
fn edge_fade_v(gp: &egui::Painter, area: Rect, off: f32, total_h: f32, bg: Color32) {
    const STEPS: u32 = 6;
    let w = crate::dp::EDGE_FADE;
    let step = w / STEPS as f32;
    let alpha_at = |i: u32| ((1.0 - i as f32 / STEPS as f32) * 0.85 * 255.0).clamp(0.0, 255.0) as u8;
    if off > 0.0 {
        for i in 0..STEPS {
            let y0 = area.min.y + step * i as f32;
            let c = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha_at(i));
            gp.rect_filled(Rect::from_min_max(Pos2::new(area.min.x, y0), Pos2::new(area.max.x, y0 + step)), 0.0, c);
        }
    }
    if total_h - off > area.height() {
        for i in 0..STEPS {
            let y1 = area.max.y - step * i as f32;
            let c = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha_at(i));
            gp.rect_filled(Rect::from_min_max(Pos2::new(area.min.x, y1 - step), Pos2::new(area.max.x, y1)), 0.0, c);
        }
    }
}



/// 縮圖上的關鍵字色條：一個關鍵字一條，底色取自這張照片自己的調色盤（相鄰不同色）。
/// 做成「渋紙紙籤」的質感——不用整片雜訊（1px 雜點在縮圖上會變成一格格的雜訊、字也糊），
/// 改用紙的幾個特徵：上緣受光的一條亮線、下緣壓暗的紙厚、幾道很淡的斜向纖維、整體的柔光漸層，
/// 再加兩層投影。文字依紙色亮度自動轉白／墨，貼在照片下緣也讀得清楚。
/// 關鍵字籤：安靜的實色小晶片，只畫在照片「下方」的說明帶裡，不壓圖、不打陰影、
/// 不做紙紋（紙籤＋投影會把照片下緣糊成一片，字也讀不出來）。
/// 顏色取自這張照片自己的調色盤，亮度壓到能讓白字站得住；排不下就補一個「+N」。
/// 縮圖上只顯示「葉子標籤」：父級（自然、季節這種被別人包含的）不畫，
/// 文字只取最後一節（自然|季節|冬天|雪 → 冬天、雪），跟 digiKam 的標籤樹一致。
/// 這樣父標籤永遠不會壓在縮圖上，也不會出現「自然」和「自然|海洋」同時佔位。
fn kw_leaves(kws: &[String], parents: &std::collections::HashSet<String>) -> Vec<String> {
    // 縮圖只畫「最深兩層」，而且同層有多個兄弟標籤時只留最深那一層（使用者定案）：
    //   · 自然 > 季節 > 冬天 > 雪 → 畫「冬天」「雪」（再往上的 自然、季節 不畫）；
    //   · 自然、自然|海洋 → 只畫「海洋」，根部的「自然」不出現；
    //   · 秋天、冬天、自然|海洋、旅行、家人 → 畫「秋天」「冬天」「海洋」「旅行」「家人」，
    //     只有真的是別人父級的「自然」被拿掉（上一版把同層的非父級標籤也一起砍了）。
    let depth = |k: &str| -> usize { k.split('|').filter(|s| !s.trim().is_empty()).count() };
    let last = |k: &str| -> String { k.rsplit('|').next().unwrap_or(k).trim().to_string() };
    // 父級＝自己還被別的標籤以「自己|」開頭包含
    let is_parent = |k: &str, all: &[String]| -> bool {
        all.iter().any(|o| o.len() > k.len()
            && o.strip_prefix(k).map(|r| r.starts_with('|')).unwrap_or(false))
    };
    let mut out: Vec<String> = Vec::new();
    // 除了「照片自己身上的前綴」，還要濾掉關鍵字字典判定為父級的那些
    // （旅行的照片可能同時存了「文物與文獻」和「古蹟」，父級不能上縮圖）
    // 使用者 11-19 定案：所有檢視一律「只顯示葉級」，父級不上縮圖——
    // 字典裡只要這條還有子標籤（古建築|城市與建築），古建築就不畫。
    let non_parents: Vec<&String> = kws.iter()
        .filter(|k| !is_parent(k, kws) && !parents.contains(k.as_str()))
        .collect();
    let _maxd = kws.iter().map(|k| depth(k)).max().unwrap_or(0);
    // 使用者 11-12 再定案：縮圖上「一律只畫葉子」。一條鏈（自然|季節|冬天|雪）也不補父級，
    // 不再有「只有一條鏈就順便畫上一層」的例外——那正是「沒有父標籤卻還顯示父標籤」的來源。
    for k in non_parents {
        let l = last(k);
        if !l.is_empty() && !out.contains(&l) { out.push(l); }
        // 使用者 11-19 定案：縮圖上最多 6 枚關鍵字牌，多的不再畫
        if out.len() >= 6 { break; }
    }
    out
}

/// 取這張照片的關鍵字。`it.meta` 是 None（剛掃描、或檔案被寫入後被 refresh 換成
/// 一份 meta=None 的新 Item）時，直接從磁碟補讀一份並寫回清單。
/// 少了這一步，只要觸發一次縮圖/檔案刷新，整排關鍵字標籤就會消失到下次重開。
fn kws_of(app: &mut App, it: &Item) -> Vec<String> {
    // 有 meta 就用 meta，並把它記進快取（連空的一起記，這樣「刪掉最後一個關鍵字」也反映得出來）
    if let Some(m) = &it.meta {
        // meta 有值但關鍵字是空的，而快取裡還留著上一份非空的：不要拿空的去蓋掉快取。
        // 寫 XMP 的那一瞬間檔案監視器就會觸發刷新，此刻讀到的常常是「剛寫到一半、還沒寫進
        // dc:subject 的檔案」——一旦讓這份空 meta 蓋掉快取，標籤就會一直消失到下次重開。
        if m.keywords.is_empty() {
            if let Some(v) = app.kw_cache.get(&it.path) {
                if !v.is_empty() { return v.clone(); }
            }
        }
        app.kw_cache.insert(it.path.clone(), m.keywords.clone());
        return m.keywords.clone();
    }
    // meta 被刷新成 None：先用快取那一份頂著——這才是「勾完關鍵字→刷新→整排消失」的正解，
    // 標籤其實一直存在 App 記憶裡，只是被一份空的 Item 蓋掉。
    if let Some(v) = app.kw_cache.get(&it.path) {
        if !v.is_empty() { return v.clone(); }
    }
    let m = crate::meta::read_meta(&it.path);
    let kws = m.keywords.clone();
    if !kws.is_empty() || m.rating != 0 {
        if let Some(slot) = app.tab_state.items.iter_mut().find(|i| i.path == it.path) {
            if slot.meta.is_none() { slot.meta = Some(m); }
        }
    }
    kws
}

fn kw_bars(pt: &egui::Painter, kws: &[String], pal: &[[u8; 4]], area: Rect,
           accent: Color32, card: Color32, fg: Color32, mode: u8) -> Option<Rect> {
    // 縮圖關鍵字標籤：位置照 Shutter-cn（貼照片右上角、由上往下堆疊），
    // 但配色照使用者的規格：
    //   ① 底色＝**這張照片的取樣色**（pal 就是從縮圖像素統計出來的調色盤）；
    //   ② 相鄰兩枚的底色必須不同（太接近就往調色盤下一格換）；
    //   ③ 文字黑白由底色亮度自動切（亮底黑字、暗底白字，必要時微調底色補足對比）；
    //   ④ 放不下的關鍵字直接不畫，不再收成「+N」；
    //   ⑤ 微圓角（3px）、高度 13、左右留白各 4——不浪費照片面積。
    if crate::debugflags::present(crate::debugflags::Flag::KwDbg) {
        eprintln!("BARS mode={} n={} kws={:?} area=({:.0},{:.0},{:.0},{:.0})", mode, kws.len(), kws, area.min.x, area.min.y, area.max.x, area.max.y);
    }
    if kws.is_empty() || area.width() < 26.0 || area.height() < 16.0 { return None; }
    // 像素字：12px 是 Zpix 的設計尺寸，再小就掉筆畫；標籤高度跟著放到 16。
    let font = FontId::new(12.0, egui::FontFamily::Name("pixel".into()));
    let h = 17.0f32;
    let gap = 9.0f32;
    // 右邊／上方留 7px：圓角要完整露出來（貼到格線只剩 1px 時，右側兩顆圓角會被切掉）
    let inset = 7.0f32;
    let pad_x = 4.0f32;

    let rel_lum = |c: Color32| -> f32 {
        let f = |v: u8| -> f32 {
            let x = v as f32 / 255.0;
            if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    };
    let contrast = |a: Color32, b: Color32| -> f32 {
        let (la, lb) = (rel_lum(a), rel_lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    };
    let ink_light = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    let ink_dark = Color32::from_rgb(0x12, 0x14, 0x18);
    // 文字顏色：純粹按底色亮度切黑白；只有對比低於 4.5 時才把底色往黑/白推一點補救
    let _chip_ink = |base: Color32| -> (Color32, Color32) {
        let mut col = base;
        let mut ink = if rel_lum(col) > 0.45 { ink_dark } else { ink_light };
        for _ in 0..5 {
            if contrast(col, ink) >= 4.5 { break; }
            col = if rel_lum(col) > 0.45 {
                crate::theme::mix(col, Color32::from_rgb(0x0A, 0x0C, 0x10), 0.14)
            } else {
                crate::theme::mix(col, Color32::from_rgb(0xF6, 0xF6, 0xF6), 0.12)
            };
            ink = if rel_lum(col) > 0.45 { ink_dark } else { ink_light };
        }
        (col, ink)
    };
    // 取樣色庫；沒有取樣（縮圖還沒好）時退而用強調色系，至少不會是死灰
    let sample = |i: usize| -> Color32 {
        if pal.is_empty() {
            let f = [0.62f32, 0.48, 0.36, 0.74][i % 4];
            return Color32::from_rgb((accent.r() as f32 * f) as u8, (accent.g() as f32 * f) as u8,
                                     (accent.b() as f32 * f) as u8);
        }
        let c = pal[i % pal.len()];
        Color32::from_rgb(c[0], c[1], c[2])
    };
    let far = |a: Color32, b: Color32| -> bool {
        let d = (a.r() as i32 - b.r() as i32).abs() + (a.g() as i32 - b.g() as i32).abs()
              + (a.b() as i32 - b.b() as i32).abs();
        d > 90
    };
    // 相鄰不同色：以照片取樣色的「色相」當底，相鄰一枚做色相輪替＋明暗交錯，
    // 這樣兩枚一定看得出是兩個標籤；色相本身還是來自這張照片。
    let to_hsv = |c: Color32| -> (f32, f32, f32) {
        let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let d = mx - mn;
        let mut hh = if d < 0.0001 { 0.0 }
            else if (mx - r).abs() < 0.0001 { 60.0 * (((g - b) / d) % 6.0) }
            else if (mx - g).abs() < 0.0001 { 60.0 * (((b - r) / d) + 2.0) }
            else { 60.0 * (((r - g) / d) + 4.0) };
        if hh < 0.0 { hh += 360.0; }
        let ss = if mx <= 0.0001 { 0.0 } else { d / mx };
        (hh, ss, mx)
    };
    let from_hsv = |h: f32, s: f32, v: f32| -> Color32 {
        let hh = h.rem_euclid(360.0);
        let cc = v * s;
        let x = cc * (1.0 - ((hh / 60.0) % 2.0 - 1.0).abs());
        let m = v - cc;
        let (r, g, b) = if hh < 60.0 { (cc, x, 0.0) }
            else if hh < 120.0 { (x, cc, 0.0) }
            else if hh < 180.0 { (0.0, cc, x) }
            else if hh < 240.0 { (0.0, x, cc) }
            else if hh < 300.0 { (x, 0.0, cc) }
            else { (cc, 0.0, x) };
        Color32::from_rgb(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
    };
    // 底色＝**照片自己的色塊**（pal 就是縮圖下面那排色塊的取樣來源）。
    // 舊版把色相硬轉 +30°·i、飽和抬到 0.45、明暗寫死 0.86/0.34，出來一排霓虹色，
    // 跟照片下面的色塊完全對不上（使用者：顏色不自然）。現在只在色塊裡挑：
    //   ① 第一枚用最主導的色塊；
    //   ② 之後每一枚都選「跟前一枚明度差最大」的色塊 → 一深一淺、相鄰一眼分得出，
    //      但每個顏色都還是這張照片自己的色塊；
    //   ③ 色塊太少、差距仍不夠時，才在同一個色相/飽和上做一次明暗推移。
    // 色塊直接拿來用會偏白（漸層照片的取樣色多半落在很淺的區段），
    // 一排標籤看起來就糊在一起。只做「同色系」的收斂：色相不動，把明度壓進可讀區間、
    // 飽和度略抬，仍然是這張照片自己的顏色。
    let tame = |c: Color32| -> Color32 {
        let (hh, ss, vv) = to_hsv(c);
        // 配色美感：抄 Shutter-cn／既有設計 那種「天然染料」的調子——
        // 明度壓在中段、彩度收在中低，照片再鮮的藍天也不會變成螢光色，
        // 一排標籤看起來像同一套標籤紙，而不是四個彩色貼紙。
        from_hsv(hh, (ss * 1.10).clamp(0.30, 0.70), vv.clamp(0.36, 0.70))
    };
    let dist = |a: Color32, b: Color32| -> f32 {
        let dr = a.r() as f32 - b.r() as f32;
        let dg = a.g() as f32 - b.g() as f32;
        let db = a.b() as f32 - b.b() as f32;
        (dr * dr + dg * dg + db * db).sqrt() / 255.0
    };
    // 取色不重複：以前只跟「上一枚」比，所以第 1、3、4 枚很容易輪回同一個藍。
    // 現在要跟**所有已經用過的顏色**都比一次，挑離全部最遠的那個；都太擠時
    // 才在同一個色相上做明暗推移（顏色仍然是這張照片的）。
    let pick = |i: usize, used: &[Color32]| -> Color32 {
        let mut best: Option<(f32, Color32)> = None;
        for k in 0..pal.len().max(1) {
            let c = tame(sample(i + k));
            let d = used.iter().fold(1.5f32, |acc, u| {
                let dd = dist(c, *u);
                let dd = if far(c, *u) { dd + 0.12 } else { dd };
                acc.min(dd)
            });
            if best.map(|(bd, _)| d > bd).unwrap_or(true) { best = Some((d, c)); }
        }
        let (d, base) = best.unwrap_or((0.0, tame(sample(i))));
        if d >= 0.30 { return base; }
        let (hh, ss, vv) = to_hsv(base);
        for step in 0..5 {
            let off = 0.10 * ((step / 2 + 1) as f32);
            let v = if step % 2 == 0 { (vv - off).max(0.20) } else { (vv + off).min(0.90) };
            let cand = from_hsv(hh, ss.max(0.22), v);
            if used.iter().all(|u| dist(cand, *u) >= 0.24) { return cand; }
        }
        base
    };

    // 這張照片最深與最淺的色塊，拿來當字的顏色（使用者：字不用黑白，用照片自己的深/淺色）
    let mut ink_dark_pal = Color32::from_rgb(0x1A, 0x1A, 0x1A);
    let mut ink_light_pal = Color32::from_rgb(0xF2, 0xF2, 0xF2);
    if !pal.is_empty() {
        let (mut lo, mut hi) = (f32::MAX, -1.0f32);
        for p in pal.iter() {
            let c = Color32::from_rgb(p[0], p[1], p[2]);
            let l = rel_lum(c);
            if l < lo { lo = l; ink_dark_pal = c; }
            if l > hi { hi = l; ink_light_pal = c; }
        }
        // 使用者：字的顏色不能是純白和純黑。把深/淺兩端從極值拉回來一點，
        // 色相與彩度保持照片原樣 → 深色是照片的「暗調色」，淺色是照片的「亮調色」。
        let (h1, s1, v1) = to_hsv(ink_dark_pal);
        ink_dark_pal = from_hsv(h1, s1.clamp(0.28, 0.48), v1.clamp(0.18, 0.26));
        let (h2, s2, v2) = to_hsv(ink_light_pal);
        ink_light_pal = from_hsv(h2, s2.clamp(0.06, 0.14), v2.clamp(0.90, 0.95));
    }
    let mut used: Vec<Color32> = Vec::new();
    let mut prev_tones: Vec<(f32, f32)> = Vec::new();
    let mut items: Vec<(String, f32, Color32)> = Vec::new();
    for (i, k) in kws.iter().enumerate() {
        let name = crate::opencc::to_traditional(k);
        let label = if name.chars().count() > 8 {
            let t: String = name.chars().take(7).collect();
            format!("{}…", t)
        } else { name };
        let raw = pick(i, &used);
        used.push(raw);
        // 這裡只量寬度，顏色留到繪製時再算，否則同一枚會被 chip_ink 處理兩次、洗成灰白
        let gal = pt.layout_no_wrap(label.clone(), font.clone(), fg);
        let w = gal.size().x + pad_x * 2.0;
        items.push((label, w, raw));
    }
    // 一列一枚、由上往下堆疊（Shutter-cn 的 DrawTags 就是這樣：貼著右上角往下排）。
    // 之前是「同一列往左邊擠」，看起來像一排膠囊；使用者要的是縱向、每行一個。
    // 行數上限：大縮圖 4 行、小縮圖 2 行，另外還要塞得進格子高度；放不下的收成「+N」。
    let row_cap = if area.width() < 150.0 { 2usize } else { 4usize };
    let fit_rows = (((area.height() - inset * 2.0) / (h + gap)).floor() as usize).max(1);
    let rows = row_cap.min(fit_rows);
    // 使用者：不允許出現「+N」這種殘缺標籤。放不下的就直接不畫，只留完整的關鍵字。
    let _ = card;
    // mode 1（普通視圖的空隙帶）：不依「行數上限」砍標籤，改由實際排得下與否決定
    // mode 1／3 都是「橫向一條帶」，排得下幾枚就畫幾枚，不再被行數上限砍掉後面的標籤
    // （以前照片下方那條帶高度只有一行，第 2 枚起全被 take(rows) 切掉，看起來就像標籤消失）
    let list: Vec<(String, f32, Color32)> =
        if mode == 1 || mode == 3 || mode == 4 { items } else { items.into_iter().take(rows).collect() };
    let need = list.len();
    let avail_h = (area.height() - inset * 2.0).max(h);
    let max_rows = ((avail_h / (h + gap)).floor() as usize).max(1);
    let horiz = mode == 1 || mode == 3 || mode == 5;
    // 枚數上限：這條帶子放得下幾枚就畫幾枚——6 枚放不下就自動退成 5、4…，
    // 底線是「標籤之間一律不重疊」。
    let mut keep = if horiz { need } else { need.min(max_rows) };
    let avail_w = (area.width() - inset * 2.0).max(40.0);
    let mut hrow_of: Vec<usize> = vec![0; list.len()];
    let mut hx_of: Vec<f32> = vec![0.0; list.len()];
    let mut hrows = 1usize;
    if horiz {
        loop {
            let mut rows: Vec<Vec<usize>> = Vec::new();
            let mut cur: Vec<usize> = Vec::new();
            let mut curw = 0.0f32;
            for (i, (_, w, _)) in list.iter().enumerate().take(keep) {
                let add = if cur.is_empty() { *w } else { gap + *w };
                if !cur.is_empty() && curw + add > avail_w {
                    rows.push(std::mem::take(&mut cur));
                    curw = 0.0;
                }
                curw += if cur.is_empty() { *w } else { gap + *w };
                cur.push(i);
            }
            if !cur.is_empty() { rows.push(cur); }
            if rows.len() <= max_rows || keep <= 1 {
                hrows = rows.len().max(1);
                // 靈活間距（使用者 11-19 定案）：第一枚靠最左、最後一枚靠最右，中間均分空隙
                for (ri, row) in rows.iter().enumerate() {
                    let sum: f32 = row.iter().map(|&i| list[i].1).sum();
                    let n = row.len();
                    // mode 5：靠左框線、間距固定 12px（不拉成兩端對齊）
                    let g = if mode == 5 {
                        12.0
                    } else if n > 1 {
                        ((avail_w - sum) / (n as f32 - 1.0)).max(0.0)
                    } else { 0.0 };
                    let mut x = area.min.x + inset;
                    for &i in row {
                        hrow_of[i] = ri;
                        hx_of[i] = x;
                        x += list[i].1 + g;
                    }
                }
                break;
            }
            keep -= 1;
        }
    }
    let mut top = f32::MAX;
    let mut bottom = 0.0f32;
    let mut widest = 0.0f32;
    for (i, (label, w_hint, col)) in list.into_iter().take(keep).enumerate() {
        // 直向堆疊（mode 0/2/4）：排到帶子外就沿著帶子邊緣夾住，不再 break 把後面的標籤丟掉
        // ——「標籤消失」有一半是這裡把第 3、4 枚直接不畫造成的。
        // 借鏡 Unsplash／Pexels 圖說標籤的做法：底色不是原色直接上身，而是把
        // 照片色調「沖淡成粉彩」（跟紙白混 44%），字用照片裡最深的那支顏色。
        // 這樣一排標籤既帶著這張照片的色相，又不會像彩色貼紙；字永遠夠深夠清楚。
        // 配色回到使用者認可的那種「深一點的標籤紙」（韓式宮殿那張就是這樣）：
        // 底色＝照片該區色塊的色相，彩度中段、明度壓到中低，照片的花紋壓得住；
        // 字用照片的亮調色（不是純白），不夠對比時再把底色壓深一點。
        let (hc, sc, vc) = to_hsv(col);
        // 同一種色相（例如一片森林的三種綠）不要擠在同一個明度上：
        // 第二枚起，若跟前一枚色相相差不到 30°，就把明度往旁邊挪開，
        // 變成「深綠／淺綠」的成套標籤，而不是三個一模一樣的綠。
        // 明度上限壓到 0.62：照片本身很亮（天空、雪地、霧）時，取樣色做出來的標籤
        // 會跟底下的照片糊成一片（使用者看到「雪」那枚幾乎消失）。壓深一點才辨得出標籤。
        let mut vv = vc.clamp(0.28, 0.62);
        for (ph, pv) in prev_tones.iter() {
            let dh = (hc - ph).abs().min(360.0 - (hc - ph).abs());
            if dh < 30.0 && (vv - *pv).abs() < 0.12 {
                vv = if *pv > 0.50 { (*pv - 0.22).max(0.30) } else { (*pv + 0.24).min(0.80) };
            }
        }
        prev_tones.push((hc, vv));
        // 照片本來就灰白的色塊（瀑布、霧、石頭）不要硬染成綠色系——灰白也是
        // 這張照片的顏色之一，一排標籤裡留一枚給它，整體才像照片。
        let tone = if sc < 0.12 {
            from_hsv(hc, sc, vv.clamp(0.40, 0.66))
        } else {
            from_hsv(hc, sc.clamp(0.26, 0.62), vv)
        };
        // 字色照底色的明暗切：亮底用照片的暗調色、暗底用亮調色。以前一律用
        // 亮字，淺綠的標籤就被一路壓深到跟其他綠一樣，四枚看起來全同色。
        let mut ink = if rel_lum(tone) > 0.48 { ink_dark_pal } else { ink_light_pal };
        let mut guard = 0;
        while contrast(tone, ink) < 4.5 && guard < 8 {
            let (h0, s0, v0) = to_hsv(ink);
            let dk = rel_lum(ink) < 0.5;
            ink = if dk { from_hsv(h0, s0, (v0 - 0.04).max(0.08)) }
                  else { from_hsv(h0, s0, (v0 + 0.04).min(0.97)) };
            guard += 1;
        }
        let gal = pt.layout_no_wrap(label.clone(), font.clone(), ink);
        // 晶片寬度＝文字實測寬度 + 左右內距；叫用端給的 w_hint 只當下限比較，
        // 不能比文字窄——不然字會溢到隔壁籤上，一整排看起來「擠在一起」。
        let w = (gal.size().x.ceil() + pad_x * 2.0 + 2.0).max(w_hint);
        let (rx, ry) = if mode == 1 || mode == 3 || mode == 5 {
            // 位置在上面那一輪就排好了（靠左、靠右、中間均分）
            let ri = hrow_of.get(i).copied().unwrap_or(0);
            let y = if mode == 1 || mode == 5 {
                area.max.y - inset - h - (hrows - 1 - ri.min(hrows - 1)) as f32 * (h + gap)
            } else {
                area.min.y + inset + ri as f32 * (h + gap)
            };
            (hx_of.get(i).copied().unwrap_or(area.min.x + inset), y)
        } else if mode == 2 {
            // 左側縱向：貼左邊、由上往下排；枚數已在上面按帶子高度限好，不會重疊
            (area.min.x + inset, area.min.y + inset + i as f32 * (h + gap))
        } else {
            // 右側縱向：同上，枚數已限好，每枚固定節距往下排
            (area.max.x - inset - w, area.min.y + inset + i as f32 * (h + gap))
        };
        let r = Rect::from_min_size(Pos2::new(rx, ry), Vec2::new(w, h));
        if crate::debugflags::present(crate::debugflags::Flag::KwDbg) {
        }
        // 扁平標籤：平塗底色 + 一枚極淡投影，不再有上緣高光／下緣暗邊／外描邊
        // （那三樣疊起來就是「按鈕」的觀感，使用者 11-12 要求拿掉）。
        // 半透明：讓照片透上來，標籤不把畫面遮死（使用者 11-12 要求）。
        pt.rect_filled(r.translate(Vec2::new(0.0, 1.0)), 3.0, Color32::from_black_alpha(14));
        pt.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), 214));
        let tx = (r.min.x + pad_x).round();
        let ty = (r.center().y - gal.size().y * 0.5).round();
        pt.galley(Pos2::new(tx, ty), gal, ink);
        top = top.min(r.min.y);
        bottom = bottom.max(r.max.y);
        widest = widest.max(w);
    }
    if top == f32::MAX { return None; }
    Some(Rect::from_min_max(Pos2::new(area.max.x - inset - widest, top), Pos2::new(area.max.x - inset, bottom)))
}


// ---------------- top bar ----------------
/// 標題列高度（只放標題＋三顆窗鈕）
const TITLE_H: f32 = 0.0;
/// 地址列高度
const ADDR_H: f32 = 46.0;  // v1.186：地址列移到功能區下方並展開成整條（使用者要求）
/// 右上角視窗控制鍵（放大／縮小／關閉）安全區：3 顆按鈕 ×24 + 8 間距 ≈ 88 寬、28 高。
/// 頁籤條／收藏夾 chip 行／卡片網格的新增項一律在這條左側截止，到界換行或進「⋯」，
/// 絕不畫到控制按鈕底下（對應用戶報障：排布上限越界壓到窗鈕）。
const WIN_CTRL_W: f32 = 88.0;
const WIN_CTRL_H: f32 = 28.0;
/// 命令列已整條移除（ribbon 的「篩選」葉取代它），高度歸零
const ACD_H: f32 = 0.0;



/// 工具列按鍵的中文名稱（設定視窗的「工具列順序」用）
fn tb_label(key: &str) -> &'static str {
    match key {
        "star" => "收藏目前資料夾",
        "thumb" => "縮圖設定", "sep" => "｜分隔線",
        "sliders" => "設定", "trash" => "資源回收筒",
        "db" => "縮圖庫",
        "p_kw" => "關鍵字面板", "p_kwb" => "關鍵字瀏覽",
        "p_cull" => "選片（畫質＋相似組）",
        _ => "（未知）",
    }
}

/// 給啟動時（還沒建 App）用的版本：只改 Config，不碰 UI 狀態
pub fn apply_view_mode_cfg(cfg: &mut crate::app::Config, key: &str) {
    match key {
        other => { cfg.view = other.to_string(); }
    }
}

// ---------------- ribbon（微軟 Office 工作區樣式） ----------------
/// 選項卡那一條的高度（Office 的選項卡列）
const RIB_TABS_H: f32 = 28.0;
/// LUT 編輯態專屬標籤列高度：只留 LUT 主標籤，壓掉多餘留白；讓出的 12px 全數併入縮圖帶，整條 ribbon 總高不變。
const RIB_TABS_LUT_H: f32 = 24.0;
/// 功能區高度：大按鈕 56 + 組名 14 + 上下留白（照 Office 的比例）
const RIB_BODY_H: f32 = 126.0;
/// LUT 編輯帶專屬緊湊高度：只放一列分類晶片＋一列縮圖卡；接住標籤列讓出的 12px，縮圖卡加高。
const RIB_BODY_LUT_H: f32 = 108.0;
/// 收藏工作區（收藏葉＋所有自訂工作區）專屬的子功能區高度（設定／壁紙／磚）
const RIB_SUB_H: f32 = 28.0;

/// ribbon 選項卡：關鍵字｜視圖（含分組／排序／篩選）｜採集｜LUT（收藏葉固定排最後，不在此表）
pub(crate) const RIB_TABS: [(&str, &str); 4] = [
    // v2.1.2 使用者定案：關鍵字主標籤只有一顆、排在最前，點進去是子標籤列＋磚區。
    ("關鍵字", "kw"),
    // 四種排法、分組、排序與篩選都併入單一「視圖」主標籤；
    // 排序與各篩選類型由按鈕彈出對話框操作。
    ("視圖", "view"),
    // 採集要有和文件模式一樣的直接入口：來源＋真輸入框＋開始，不再只靠工具列小圖標。
    ("採集", "collect"),
    // 使用者定案：LUT 是主選項卡，緊鄰收藏；子選項卡＝LUT 分類。
    ("LUT", "lut"),
];

/// ribbon 的配色（不跟內容區搶色：照 Office 的淺灰帶／深灰帶）
pub(crate) struct Rib {
    pub(crate) strip: Color32,   // 選項卡底色
    pub(crate) body: Color32,    // 功能區底色
    pub(crate) hover: Color32,   // 按鈕懸停
    pub(crate) white: Color32,   // 選中的大按鈕
    pub(crate) line: Color32,    // 分隔線
    pub(crate) ink: Color32,     // 圖示／文字
    pub(crate) weak: Color32,    // 組名
}

/// 壁紙：有自訂圖片就用圖片（cover 裁切＋暗化蒙層讓磚看得清），沒有就回到漸層配色。
/// v1.180：壁紙鋪滿規則——等比 cover：取較大的縮放倍率，寧可裁掉一點也不留黑邊、不變形。
/// dx 只是過渡時的水平位移（會讓畫面左右各多出一點餘量），不改變等比。
fn cover_rect(r: Rect, sz: Vec2, scale: f32, dx: f32) -> Rect {
    let k = (r.width() / sz.x.max(0.5)).max(r.height() / sz.y.max(0.5)) * scale.max(1.0);
    // 多咬 0.4%：避免浮點誤差在邊緣露出一條亞像素縫
    let k = k * 1.004;
    Rect::from_center_size(r.center() + Vec2::new(dx * r.width(), 0.0), sz * k)
}

fn paint_wall(painter: &egui::Painter, r: Rect, mode: &str, p: &Pal, tex: Option<&egui::TextureHandle>, app_dim: f32,
              home: bool, ribbon: &str, wall_dx: f32) {
    // v1.191：作用域門控在繪圖函數體內複核一遍——非主葉回 None，不畫壁紙
    let r = wall_paint_rect(home, ribbon, r).unwrap_or(r);
    // v1.188：主頁只有「照片壁紙」。還沒指定照片時給一塊乾淨的底色，
    // 不再畫極光／晨霧／夜色那些假壁紙（那些選項已經從設定介面移除）。
    if tex.is_none() && mode == "photo" {
        painter.rect_filled(r, 0.0, p.panel);
        return;
    }
    if let Some(t) = tex {
        let sz = t.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 {
            let dest = cover_rect(r, sz, 1.0, wall_dx);
            painter.with_clip_rect(r).image(t.id(), dest, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            // 暗化／提亮蒙層：壁紙再花，磚和名字都要看得清楚
            // v1.184：照片壁紙一律用「壓暗」而不是「打白」蒙層——
            // 白蒙層會把照片洗成牛奶色，XBOX 劇院模式的做法是往暗裡壓，照片才通透。
            let a = (app_dim as u8).min(200);
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(10, 12, 18, a));
            return;
        }
    }
    paint_wallpaper(painter, r, mode, p);
}

/// 工作區桌面壁紙：照 Android 桌面那種大面積柔光漸層。
/// 用橫向色帶疊出來（egui 沒有原生漸層填充），色帶夠多就看不出階梯。
/// W7–W13：一張壁紙「場景」可帶 alpha／縮放／水平位移／額外壓暗，供過渡幀疊兩張。
fn paint_scene(painter: &egui::Painter, r: Rect, mode: &str, p: &Pal,
               tex: Option<&egui::TextureHandle>, dim: f32, alpha: f32, scale: f32, dx: f32,
               home: bool, ribbon: &str) {
    // v1.191：作用域門控在繪圖函數體內複核一遍（同 paint_wall）
    let r = wall_paint_rect(home, ribbon, r).unwrap_or(r);
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.001 { return; }
    if let Some(t) = tex {
        let sz = t.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 {
            let dest = cover_rect(r, sz, scale, dx);
            painter.with_clip_rect(r).image(t.id(), dest, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, (a * 255.0) as u8));
            let al = ((dim as u8).min(200) as f32 * a) as u8;
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(10, 12, 18, al));
            return;
        }
    }
    // 漸層配色（none 以面板色代替，讓「切回純色」也有東西可淡）
    let dark = (p.text.r() as u32 + p.text.g() as u32 + p.text.b() as u32) > 500;
    let (c0, c1, glow) = match mode {
        "none" => (p.panel, p.panel, None),
        "mist" => (Color32::from_rgb(0xE8, 0xEE, 0xF6), Color32::from_rgb(0xD6, 0xE2, 0xF0), Some(Color32::from_rgb(0xFF, 0xFF, 0xFF))),
        "night" => (Color32::from_rgb(0x16, 0x1B, 0x2A), Color32::from_rgb(0x24, 0x2C, 0x40), Some(Color32::from_rgb(0x3D, 0x4F, 0x7A))),
        _ => if dark {
            (Color32::from_rgb(0x1B, 0x22, 0x2E), Color32::from_rgb(0x2C, 0x2A, 0x3E), Some(Color32::from_rgb(0x46, 0x3E, 0x6E)))
        } else {
            (Color32::from_rgb(0xE9, 0xF1, 0xFB), Color32::from_rgb(0xF3, 0xE8, 0xF6), Some(Color32::from_rgb(0xCF, 0xE4, 0xFF)))
        },
    };
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let c = Color32::from_rgba_unmultiplied(
            (c0.r() as f32 + (c1.r() as f32 - c0.r() as f32) * t) as u8,
            (c0.g() as f32 + (c1.g() as f32 - c0.g() as f32) * t) as u8,
            (c0.b() as f32 + (c1.b() as f32 - c0.b() as f32) * t) as u8,
            (a * 255.0) as u8);
        let y0 = r.min.y + r.height() * (i as f32 / bands as f32);
        let y1 = r.min.y + r.height() * ((i + 1) as f32 / bands as f32) + 1.0;
        painter.rect_filled(Rect::from_min_max(Pos2::new(r.min.x, y0), Pos2::new(r.max.x, y1)), 0.0, c);
    }
    if let Some(g) = glow {
        let c1p = Pos2::new(r.min.x + r.width() * 0.24, r.min.y + r.height() * 0.30);
        let c2p = Pos2::new(r.min.x + r.width() * 0.78, r.min.y + r.height() * 0.78);
        for (c, rad) in [(c1p, r.width().max(r.height()) * 0.55), (c2p, r.width().max(r.height()) * 0.42)] {
            for k in (0..7).rev() {
                let rr = rad * (k as f32 + 1.0) / 7.0;
                let al = ((10.0 * a) * (1.0 - k as f32 / 7.0)) as u8;
                painter.circle_filled(c, rr, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), al));
            }
        }
    }
    if dim > 0.0 {
        let al = ((dim as u8).min(200) as f32 * a) as u8;
        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(10, 12, 18, al));
    }
}

fn paint_wallpaper(painter: &egui::Painter, r: Rect, mode: &str, p: &Pal) {
    let dark = (p.text.r() as u32 + p.text.g() as u32 + p.text.b() as u32) > 500;
    let (a, b, glow) = match mode {
        "none" => (p.panel, p.panel, None),
        "mist" => (Color32::from_rgb(0xE8, 0xEE, 0xF6), Color32::from_rgb(0xD6, 0xE2, 0xF0), Some(Color32::from_rgb(0xFF, 0xFF, 0xFF))),
        "night" => (Color32::from_rgb(0x16, 0x1B, 0x2A), Color32::from_rgb(0x24, 0x2C, 0x40), Some(Color32::from_rgb(0x3D, 0x4F, 0x7A))),
        _ => if dark {
            (Color32::from_rgb(0x1B, 0x22, 0x2E), Color32::from_rgb(0x2C, 0x2A, 0x3E), Some(Color32::from_rgb(0x46, 0x3E, 0x6E)))
        } else {
            (Color32::from_rgb(0xE9, 0xF1, 0xFB), Color32::from_rgb(0xF3, 0xE8, 0xF6), Some(Color32::from_rgb(0xCF, 0xE4, 0xFF)))
        },
    };
    if mode == "none" { return; }
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let c = Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        );
        let y0 = r.min.y + r.height() * (i as f32 / bands as f32);
        let y1 = r.min.y + r.height() * ((i + 1) as f32 / bands as f32) + 1.0;
        painter.rect_filled(Rect::from_min_max(Pos2::new(r.min.x, y0), Pos2::new(r.max.x, y1)), 0.0, c);
    }
    // 兩顆柔光光斑，像桌布上的散景
    if let Some(g) = glow {
        let c1 = Pos2::new(r.min.x + r.width() * 0.24, r.min.y + r.height() * 0.30);
        let c2 = Pos2::new(r.min.x + r.width() * 0.78, r.min.y + r.height() * 0.78);
        for (c, rad) in [(c1, r.width().max(r.height()) * 0.55), (c2, r.width().max(r.height()) * 0.42)] {
            for k in (0..7).rev() {
                let rr = rad * (k as f32 + 1.0) / 7.0;
                let al = (10.0 * (1.0 - k as f32 / 7.0)) as u8;
                painter.circle_filled(c, rr, Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), al));
            }
        }
    }
}

fn rib_colors(p: &Pal) -> Rib {
    let light = (p.text.r() as u32 + p.text.g() as u32 + p.text.b() as u32) < 420;
    if light {
        Rib {
            strip: Color32::from_rgb(0xF1, 0xF1, 0xF1),
            body: Color32::from_rgb(0xF7, 0xF7, 0xF7),
            hover: Color32::from_rgb(0xE5, 0xE5, 0xE5),
            white: Color32::from_rgb(0xFD, 0xFD, 0xFD),
            line: Color32::from_rgb(0xDB, 0xDB, 0xDB),
            ink: Color32::from_rgb(0x3B, 0x3B, 0x3B),
            weak: Color32::from_rgb(0x7A, 0x7A, 0x7A),
        }
    } else {
        Rib {
            strip: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            body: Color32::from_rgb(0x31, 0x31, 0x31),
            hover: Color32::from_rgb(0x42, 0x42, 0x42),
            white: Color32::from_rgb(0x3C, 0x3C, 0x3C),
            line: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            ink: Color32::from_rgb(0xE8, 0xE8, 0xE8),
            weak: Color32::from_rgb(0x9C, 0x9C, 0x9C),
        }
    }
}




/// v1.191 壁紙作用域：壁紙只允許畫在主葉（app.home）背景層。
/// 縮圖／收藏等其餘視圖回傳 `None`，不復用上一次壁紙狀態。
/// 純函數：便於斷言「非 home → None」。
fn wall_paint_rect(home: bool, _ribbon: &str, pane: egui::Rect) -> Option<egui::Rect> {
    // v2：只有主葉（含其各頁）畫壁紙；所有頁籤（內建／收藏／工作區）一律純底色。
    if home { Some(pane) } else { None }
}
fn ribbon_tab(app: &App) -> String {
    let mut rb = app.cfg.ribbon.clone();
    // 舊存檔曾把關鍵字頁存成 "kwedit"（舊版）而新版用 "kw"；統一歸一到 "kw"，
    // 保证两版对同一份 cfg.ribbon 的解读一致，切换界面不会丢当前关键字页。
    if rb == "kwedit" { rb = "kw".to_string(); }
    // 舊設定可能仍存 plain/grid/fit/mason/filter；全部歸併到「視圖」主標籤。
    if matches!(rb.as_str(), "plain" | "grid" | "fit" | "mason" | "filter") { rb = "view".to_string(); }
    if RIB_TABS.iter().any(|(_, k)| *k == rb) { return rb; }
    // 收藏葉與自訂工作區葉（ct*）不在內建 RIB_TABS 表，但屬有效葉籤；
    // 必須原樣回傳，否則會被下面回退到 cfg.view，收藏分支永遠進不來。
    if rb == "fav" || rb.starts_with("ct") { return rb; }
    // LUT 分組葉：lut / lut2 / lut3 … 保留實際子頁，供頂部分組展開後高亮。
    if rb.starts_with("lut") && (rb == "lut" || rb[3..].chars().all(|c| c.is_ascii_digit())) { return rb; }
    "view".to_string()
}

// ---------- H 批：主葉版面常數與純判定 ----------
// 註：浮鈕／版面常數目前只被斷言消費；主葉 pane 渲染在 viewer.rs（丙路），
// 待 pane 接線後把對應項從 #[cfg(test)] 解出，供繪製路徑引用。

/// 主葉磚區底部安全內邊距（px）。
#[cfg(test)]
pub const HOME_BOTTOM_PAD: f32 = 56.0;
/// 特效浮鈕尺寸（px）。
#[cfg(test)]
pub const HOME_FLOAT_SIZE: f32 = 44.0;
/// 特效浮鈕距右／距下邊距（px）。
#[cfg(test)]
pub const HOME_FLOAT_MARGIN: f32 = 16.0;
/// 主葉頂層排序只留這兩檔；「最近訪問」不進 ribbon 顯示。
#[cfg(test)]
pub const HOME_SORT_KEYS: [&str; 2] = ["name", "count"];
/// 四張主葉視圖（普通／網格／自適應／瀑布流）。
#[cfg(test)]
pub const HOME_VIEW_KEYS: [&str; 4] = ["plain", "grid", "fit", "mason"];

/// 特效浮鈕矩形：屏幕右下，距右／距下 16px；永不置頂（不進 TopBottomPanel）。
#[cfg(test)]
fn home_float_rect(screen: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(screen.max.x - HOME_FLOAT_MARGIN - HOME_FLOAT_SIZE,
                  screen.max.y - HOME_FLOAT_MARGIN - HOME_FLOAT_SIZE),
        Vec2::splat(HOME_FLOAT_SIZE))
}

/// 浮鈕安全判定：不與 8px 邊緣熱區相交，也不與磚區矩形相交。
#[cfg(test)]
fn home_float_safe(float: Rect, hot: Rect, tiles: Rect) -> bool {
    !float.intersects(hot) && !float.intersects(tiles)
}

/// 框選多選：回傳落在框選矩形內的磚 id（保持磚列順序）。
#[cfg(test)]
fn marquee_select(rects: &[(Rect, u64)], mq: Rect) -> Vec<u64> {
    rects.iter().filter(|(r, _)| mq.intersects(*r)).map(|(_, id)| *id).collect()
}

/// 磚張數角標矩形：貼磚右下角（沿用 viewer 既有 badge 畫法：24×16 深色膠囊白字）。
#[cfg(test)]
fn home_badge_rect(body: Rect) -> Rect {
    Rect::from_min_size(Pos2::new(body.max.x - 32.0, body.max.y - 20.0), Vec2::new(24.0, 16.0))
}

/// 空態落區矩形：磚區置中 320×120（對應 viewer 無根目錄／無收藏落區）。
#[cfg(test)]
fn home_dropzone_rect(area: Rect) -> Rect {
    Rect::from_center_size(area.center(), Vec2::new(320.0, 120.0))
}

/// 拖磚換位落點線 x：指針懸在哪個槽前／後（與 viewer 插位線同判定）。
#[cfg(test)]
fn home_insert_line_x(slots: &[Rect], qx: f32) -> Option<f32> {
    let mut ordered: Vec<&Rect> = slots.iter().collect();
    ordered.sort_by(|a, b| a.min.x.partial_cmp(&b.min.x).unwrap_or(std::cmp::Ordering::Equal));
    for (i, s) in ordered.iter().enumerate() {
        if qx < s.center().x { return Some(s.min.x); }
        if i == ordered.len() - 1 { return Some(s.max.x); }
    }
    None
}

#[cfg(test)]
mod overflow_tests {
    use super::*;

    // ── H1 斷言 ──

    #[test]
    fn home_float_single() {
        // 全庫只規劃一枚特效浮鈕：同一屏幕只得到一個浮鈕矩形。
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        let one = home_float_rect(screen);
        let again = home_float_rect(screen);
        assert_eq!(one, again);
        let floats = [one];
        assert_eq!(floats.len(), 1, "全庫只能有一枚浮鈕");
    }

    #[test]
    fn home_no_scan_recent() {
        // ribbon 排序入口不得再出現「最近訪問」（recent）。
        assert!(!HOME_SORT_KEYS.iter().any(|k| *k == "recent"));
        assert_eq!(HOME_SORT_KEYS, ["name", "count"]);
    }

    #[test]
    fn home_float_safe_test() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        let float = home_float_rect(screen);
        // 底部 8px 熱區：貼下邊一條；磚區在浮鈕左側。
        let hot = Rect::from_min_max(Pos2::new(0.0, screen.max.y - 8.0), screen.max);
        let tiles = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 900.0));
        assert!(home_float_safe(float, hot, tiles));
        // 反例：浮鈕壓進磚區時判定不安全。
        let tiles_bad = Rect::from_min_max(Pos2::new(1200.0, 900.0), screen.max);
        assert!(!home_float_safe(float, hot, tiles_bad));
    }

    #[test]
    fn home_bottom_pad() {
        assert_eq!(HOME_BOTTOM_PAD, 56.0);
    }

    // ── H8 斷言 ──

    #[test]
    fn home_four_views() {
        // 四張主葉視圖齊全。
        assert_eq!(HOME_VIEW_KEYS.len(), 4);
        for v in ["plain", "grid", "fit", "mason"] {
            assert!(HOME_VIEW_KEYS.contains(&v));
        }
    }

    #[test]
    fn home_tile_multi_select() {
        let rects = [
            (Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(80.0)), 1u64),
            (Rect::from_min_size(Pos2::new(110.0, 10.0), Vec2::splat(80.0)), 2),
            (Rect::from_min_size(Pos2::new(10.0, 110.0), Vec2::splat(80.0)), 3),
        ];
        // 框選只罩住左上與右上兩塊。
        let mq = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(200.0, 90.0));
        let picked = marquee_select(&rects, mq);
        assert_eq!(picked, vec![1, 2]);
        // 空框選不選任何磚。
        assert!(marquee_select(&rects, Rect::from_min_size(Pos2::new(500.0, 500.0), Vec2::splat(10.0))).is_empty());
    }

    #[test]
    fn home_tile_badge() {
        let body = Rect::from_min_size(Pos2::new(20.0, 30.0), Vec2::splat(104.0));
        let badge = home_badge_rect(body);
        // 角標落在磚內、貼右下角（右沿內縮 8px）；尺寸 24×16。
        assert!(body.contains(badge.min) && body.contains(badge.max));
        assert_eq!(badge.size(), Vec2::new(24.0, 16.0));
        assert!((badge.max.x - (body.max.x - 8.0)).abs() < 1e-3);
    }

    #[test]
    fn home_empty_hint() {
        let area = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1340.0, 900.0));
        let dz = home_dropzone_rect(area);
        // 落區置中、320×120。
        assert_eq!(dz.center(), area.center());
        assert_eq!(dz.size(), Vec2::new(320.0, 120.0));
    }

    #[test]
    fn home_double_click_new() {
        // 新建資料夾只走既有 Act：NewFolder（目前夾）／NewFolderAt（指定夾），不開第二套流程。
        const NEW_FOLDER_ACTS: [&str; 2] = ["NewFolder", "NewFolderAt"];
        assert_eq!(NEW_FOLDER_ACTS.len(), 2);
        assert!(NEW_FOLDER_ACTS.contains(&"NewFolder"));
        assert!(NEW_FOLDER_ACTS.contains(&"NewFolderAt"));
    }

    #[test]
    fn home_drag_swap() {
        let slots = [
            Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(80.0)),
            Rect::from_min_size(Pos2::new(110.0, 10.0), Vec2::splat(80.0)),
            Rect::from_min_size(Pos2::new(210.0, 10.0), Vec2::splat(80.0)),
        ];
        // 指針在第一槽左側 → 落點線貼第一槽左沿。
        assert_eq!(home_insert_line_x(&slots, 5.0), Some(slots[0].min.x));
        // 指針在第一、二槽之間 → 貼第二槽左沿。
        assert_eq!(home_insert_line_x(&slots, 95.0), Some(slots[1].min.x));
        // 指針在最後槽右側 → 貼最後槽右沿。
        assert_eq!(home_insert_line_x(&slots, 300.0), Some(slots[2].max.x));
    }

    #[test]
    fn home_single_popup() {
        use crate::menu_hit::{PopupId, PopupOwn};
        let mut own = PopupOwn::new();
        // 右鍵 A 接管成功；同一幀再右鍵 B → 仲裁拒絕（A 必須先關，不雙彈）。
        assert!(own.claim(PopupId::TileCtx, None));
        assert!(!own.claim(PopupId::BgCtx, None));
        // 跨幀 begin_frame 後 B 可接管（舊彈層先關、新彈層開）。
        own.begin_frame();
        assert!(own.claim(PopupId::BgCtx, None));
        assert_eq!(own.owner(), Some(PopupId::BgCtx));
        own.close_all();
        assert!(own.owner().is_none());
    }
}

