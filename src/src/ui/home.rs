// 手勢／主葉頂條與主葉渲染（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）


// ── v1.191.0：滑鼠手勢（右鍵拖動四方向）───────────────────────────────────────
/// 觸發門檻（px）：累積位移超過此值才鎖主軸
const GEST_THRESHOLD: f32 = 40.0;
/// HUD 出現在螢幕中心偏上的距離（px）
const GEST_HUD_UP: f32 = 48.0;
/// HUD 基準透明度
const GEST_HUD_ALPHA: f32 = 0.65;
/// HUD 淡出時長（s）
const GEST_HUD_FADE: f64 = 0.18;

/// HUD 淡出時長；`JHENHUAJING_HUD_SLOW=1` 僅截圖驗收留到 1.2s（發布預設 0.18s）。
fn gest_hud_fade() -> f64 {
    if crate::debugflags::on(crate::debugflags::Flag::HudSlow) { 1.2 } else { GEST_HUD_FADE }
}
/// 主軸選擇（只比比例，不過門檻）：|dx|>|dy| 水平(1)，否則豎直(2)
fn gest_pick_axis(dx: f32, dy: f32) -> u8 {
    if dx.abs() > dy.abs() { 1 } else { 2 }
}

/// 主軸鎖定：累積位移過門檻才回主軸；未過門檻回 0
fn gest_lock_axis(dx: f32, dy: f32, threshold: f32) -> u8 {
    if dx.hypot(dy) <= threshold { return 0; }
    gest_pick_axis(dx, dy)
}

/// 簡易單向手勢（上）門檻：比四向的 40px 小，向上滑一點就生效。
const GEST_SIMPLE_UP_THRESHOLD: f32 = 18.0;
/// 簡易上滑純判定：向上位移達門檻、且縱向明顯主導（|dy| ≥ 1.4×|dx|）。
/// 不要求先鎖主軸，比四向寬鬆；與四向並存，命中後由 consumed 防止重複觸發。
fn gest_simple_up(dx: f32, dy: f32, threshold: f32) -> bool {
    dy <= -threshold && (-dy) >= dx.abs() * 1.4
}

/// 點到線段的垂直距離（RDP 用）。
fn gest_perp_dist(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len = ab.length();
    if len < 1e-3 { return (p - a).length(); }
    (ab.y * p.x - ab.x * p.y + b.x * a.y - b.y * a.x).abs() / len
}

/// Ramer–Douglas–Peucker 折線簡化；回傳保留的角點（含起訖）。
fn gest_rdp(points: &[egui::Pos2], eps: f32) -> Vec<egui::Pos2> {
    if points.len() < 3 { return points.to_vec(); }
    let first = points[0];
    let last = points[points.len() - 1];
    let mut max_d = 0.0_f32;
    let mut idx = 0usize;
    for (i, p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let d = gest_perp_dist(*p, first, last);
        if d > max_d { max_d = d; idx = i; }
    }
    if max_d > eps {
        let mut left = gest_rdp(&points[..=idx], eps);
        let right = gest_rdp(&points[idx..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

/// 兩向量夾角（度，0–180）。
fn gest_angle(a: egui::Vec2, b: egui::Vec2) -> f32 {
    let la = a.length();
    let lb = b.length();
    if la < 1e-3 || lb < 1e-3 { return 0.0; }
    let cos = (a.x * b.x + a.y * b.y) / (la * lb);
    cos.clamp(-1.0, 1.0).acos().to_degrees()
}

/// 純函式：把整條右鍵軌跡分類為手勢方向。
/// 回 `Some(4)`＝正三角形（回主頁）；其餘一律 `None`。
///
/// 判定：RDP 簡化（epsilon＝max(12px, 0.06×包圍盒對角線)）；簡化後三頂點
/// （首尾閉合時為四點，去掉重複閉合點）；三轉角同號、內角 40°–140°；
/// 末點到起點 ≤ 0.22×周長；最長邊／最短邊 ≤ 1.9。
pub fn gest_classify(trail: &[egui::Pos2]) -> Option<u8> {
    if trail.len() < 3 { return None; }
    let mut minx = f32::MAX; let mut miny = f32::MAX;
    let mut maxx = f32::MIN; let mut maxy = f32::MIN;
    for p in trail {
        minx = minx.min(p.x); miny = miny.min(p.y);
        maxx = maxx.max(p.x); maxy = maxy.max(p.y);
    }
    let diag = (maxx - minx).hypot(maxy - miny);
    if diag < 30.0 { return None; }
    let eps = 12.0_f32.max(0.06 * diag);
    let mut simp = gest_rdp(trail, eps);
    if simp.len() < 3 { return None; }
    let n = simp.len();
    let mut edges = Vec::with_capacity(n);
    for i in 0..n {
        let a = simp[i];
        let b = simp[(i + 1) % n];
        edges.push((b - a).length());
    }
    let perimeter: f32 = edges.iter().sum();
    if perimeter < 1e-3 { return None; }
    let closure = edges[n - 1];
    if closure > 0.22 * perimeter { return None; }
    // 首尾閉合：去掉重複的閉合點，應得三頂點。
    if closure < 0.1 * diag && n == 4 { simp.pop(); }
    if simp.len() != 3 { return None; }
    let [a, b, c] = [simp[0], simp[1], simp[2]];
    let ab = b - a; let bc = c - b; let ca = a - c;
    // 三轉角同號（一致的順／逆時針）。
    let s1 = ab.x * bc.y - ab.y * bc.x;
    let s2 = bc.x * ca.y - bc.y * ca.x;
    let s3 = ca.x * ab.y - ca.y * ab.x;
    if s1 * s2 <= 0.0 || s1 * s3 <= 0.0 { return None; }
    // 內角 40°–140°。
    let ang_a = gest_angle(-ca, ab);
    let ang_b = gest_angle(-ab, bc);
    let ang_c = gest_angle(-bc, ca);
    if !(40.0..=140.0).contains(&ang_a)
        || !(40.0..=140.0).contains(&ang_b)
        || !(40.0..=140.0).contains(&ang_c) { return None; }
    // 邊長比：最長邊／最短邊 ≤ 1.9。
    let e0 = ab.length(); let e1 = bc.length(); let e2 = ca.length();
    let longest = e0.max(e1).max(e2);
    let shortest = e0.min(e1).min(e2);
    if shortest < 1e-3 || longest / shortest > 1.9 { return None; }
    Some(4)
}

/// 四方向內建固定動作 [左=後退, 右=前進, 上=上一級, 下=關閉]；不可改、不進配置。
const GEST_DEFAULT: [&str; 4] = ["back", "forward", "up", "close"];

/// 方向綁定 → 動作；無對應動作回 None
fn gest_binding_act(dir: u8) -> Option<Act> {
    match GEST_DEFAULT.get(dir as usize).copied().unwrap_or("none") {
        "back" => Some(Act::NavBack),
        "forward" => Some(Act::NavForward),
        "up" => Some(Act::NavUp),
        "close" => Some(Act::GestClose),
        _ => None,
    }
}

/// 手勢禁用區的純判定：拖拽中或文字框有焦點 → 禁用
fn gesture_disabled_state(drag: bool, keyboard: bool) -> bool { drag || keyboard }

/// 手勢禁用區：拖拽中／文字輸入框／縮圖與資料夾瓦片／標題欄與窗控安全區（右上 88×28）。
/// 縮圖／資料夾瓦片上的右鍵是開右鍵選單，不參與手勢；只有壁紙背景縫隙才允許手勢拖動。
fn gesture_disabled(ctx: &egui::Context, app: &App, pos: Option<egui::Pos2>) -> bool {
    let drag = app.bm_drag.is_some() || app.col_drag.is_some()
        || app.drag_files.is_some() || app.drag_dir.is_some();
    if gesture_disabled_state(drag, ctx.wants_keyboard_input()) { return true; }
    let Some(q) = pos else { return false; };
    let sr = ctx.screen_rect();
    if q.x > sr.max.x - WIN_CTRL_W && q.y < sr.min.y + WIN_CTRL_H { return true; }
    // 縮圖瓦片 / 資料夾瓦片反查：落在任一瓦片上 → 禁用手勢，交給右鍵選單。
    if app.thumb_rects.iter().any(|(_, r)| r.contains(q)) { return true; }
    if app.dir_rects.iter().any(|(_, r)| r.contains(q)) { return true; }
    false
}

/// 分層選單鏈路是否仍應展開：共用 `menu_hit` 的走廊／安全三角／220ms 寬限／線段穿越判定。
/// `parents` = 父項（頂層選單）命中矩形；`child` = 展開的二級選單矩形（無則 None）。
/// 所有分層選單的關閉決策都走這一份，不在每處各寫「指標不在矩形內就關」。
fn menu_chain_still_open(ctx: &egui::Context, app: &mut App, parents: &[Rect], child: Option<Rect>) -> bool {
    // v1.195 P0：一次取鎖把 time 與指標位置都取走，不在閉包內二次取鎖。
    let (now, pos) = ctx.input(|i| (i.time, i.pointer.hover_pos().or(i.pointer.interact_pos())));
    app.menu_chain.update(now, pos, parents, child)
}

/// `JHENHUAJING_MENU_HIT=1` 除錯繪製：把父項命中矩形與子菜單矩形畫成半透明框。
fn menu_hit_debug_paint(painter: &egui::Painter, parents: &[Rect], child: Option<Rect>) {
    if !menu_hit::menu_hit_debug() { return; }
    let col = Color32::from_rgba_unmultiplied(0x93, 0x28, 0x4F, 70);
    for r in menu_hit::ChainHit::debug_rects(parents, child) {
        painter.rect_stroke(r, 4.0, Stroke::new(1.0_f32, col));
    }
}

/// 每幀手勢狀態機：Secondary 按下記起點不攔截；累積位移過門檻鎖主軸，只觸發一次。
fn gesture_tick(ctx: &egui::Context, app: &mut App, acts: &mut Vec<Act>) {    let now = ctx.input(|i| i.time);
    if let Some((_, t0)) = app.gest_hud {
        if now - t0 > gest_hud_fade() { app.gest_hud = None; }
    }
    let (pressed, down, released, pos, origin0) = ctx.input(|i| (
        i.pointer.button_pressed(egui::PointerButton::Secondary),
        i.pointer.secondary_down(),
        i.pointer.button_released(egui::PointerButton::Secondary),
        i.pointer.hover_pos().or(i.pointer.interact_pos()),
        i.pointer.press_origin(),
    ));
    if pressed {
        let origin = origin0.or(pos).unwrap_or(egui::Pos2::ZERO);
        if gesture_disabled(ctx, app, Some(origin)) {
            app.gest_press = false; app.gest_consumed = false; app.gest_axis = 0;
            app.gest_trail.clear();
        } else {
            app.gest_press = true;
            app.gest_start = origin;
            app.gest_cur = origin;
            app.gest_axis = 0;
            app.gest_consumed = false;
            app.gest_dir = 0;
            app.gest_trail = vec![origin];
        }
        return;
    }
    if !app.gest_press {
        if !down { app.gest_consumed = false; app.gest_axis = 0; app.gest_trail.clear(); }
        return;
    }
    if down {
        if let Some(q) = pos {
            app.gest_cur = q;
            // 取樣：與上一取樣點距離達 6px 才入軌跡；上限 240 點，超出丟頭部。
            if app.gest_trail.last().map(|l| (q - *l).length() >= 6.0).unwrap_or(true) {
                if app.gest_trail.len() >= 240 { app.gest_trail.remove(0); }
                app.gest_trail.push(q);
            }
        }
        // 拖曳中只即時預覽四方向 HUD；三角在 release 才分類、才推 Act。
        if app.gest_dir != 4 {
            let dx = app.gest_cur.x - app.gest_start.x;
            let dy = app.gest_cur.y - app.gest_start.y;
            // 簡易單向手勢（上）：在四向鎖主軸之前先判；命中即置 consumed，
            // 讓下面的四向判定不再重複觸發。四向的「上」逻辑本身不變，仍走 40px 門檻。
            if !app.gest_consumed && gest_simple_up(dx, dy, GEST_SIMPLE_UP_THRESHOLD) {
                app.gest_dir = 2; // 上 → NavUp（上一級）
                app.gest_consumed = true;
                app.gest_hud = Some((2, now));
            }
            if app.gest_axis == 0 { app.gest_axis = gest_lock_axis(dx, dy, GEST_THRESHOLD); }
            if app.gest_axis != 0 && !app.gest_consumed {
                let dir = if app.gest_axis == 1 { if dx < 0.0 { 0 } else { 1 } }
                          else if dy < 0.0 { 2 } else { 3 };
                app.gest_dir = dir;
                app.gest_consumed = true;
                app.gest_hud = Some((dir, now));
            }
        }
    }
    if released {
        // 松手才執行：先分類三角（→ Act::Home）；不是三角才依方向綁定推對應動作。
        if matches!(gest_classify(&app.gest_trail), Some(4)) {
            app.gest_dir = 4;
            app.gest_hud = Some((4, now));
            acts.push(Act::Home);
        } else {
            let d = app.gest_dir;
            if d != 0 { if let Some(a) = gest_binding_act(d) { acts.push(a); } }
        }
        app.gest_press = false;
        app.gest_trail.clear();
        // consumed 保留到本幀抑制右鍵選單；下一幀 down=false 時由上分支清掉
    } else if !down {
        app.gest_consumed = false; app.gest_axis = 0; app.gest_trail.clear();
    }
}

/// 手勢 HUD：方向箭頭，螢幕中心偏上 48 px，0.18 s 淡出
fn draw_gest_hud(ctx: &egui::Context, app: &App, p: &Pal) {
    let Some((dir, t0)) = app.gest_hud else { return };
    let now = ctx.input(|i| i.time);
    let age = now - t0;
    let fade_total = gest_hud_fade();
    if age < 0.0 || age > fade_total { return; }
    let fade = (1.0 - age / fade_total).clamp(0.0, 1.0) as f32;
    let alpha = (GEST_HUD_ALPHA * fade * 255.0).clamp(0.0, 255.0) as u8;
    let sr = ctx.screen_rect();
    let c = egui::pos2(sr.center().x, sr.center().y - GEST_HUD_UP);
    let col = Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), alpha);
    let bg_alpha = (alpha as f32 * 0.45) as u8;
    let (main, sub, font_main, font_sub) = match dir {
        4 => ("△", Some("主葉"), 28.0_f32, 11.0_f32),
        0 => ("←", None, 28.0, 11.0),
        1 => ("→", None, 28.0, 11.0),
        2 => ("↑", None, 28.0, 11.0),
        _ => ("↓", None, 28.0, 11.0),
    };
    let gm = ctx.fonts(|f| f.layout_no_wrap(main.to_string(), FontId::proportional(font_main), p.text));
    let gs = sub.map(|s| ctx.fonts(|f| f.layout_no_wrap(s.to_string(), FontId::proportional(font_sub), p.text)));
    let gap = 8.0;
    let total = gm.size().x + gs.as_ref().map(|g| gap + g.size().x).unwrap_or(0.0);
    let size = egui::vec2(total + 24.0, gm.size().y + 16.0);
    let pos = egui::pos2(c.x - size.x / 2.0, c.y - size.y / 2.0);
    // 透過配置版面的 Area 走 ui.painter()：自由 layer_painter 在本機截圖路徑不進根視窗。
    egui::Area::new(egui::Id::new("gest_hud"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.allocate_exact_size(size, egui::Sense::hover());
            let lay = ui.painter();
            lay.rect_filled(Rect::from_min_size(pos, size), 8.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, bg_alpha));
            let x0 = c.x - total / 2.0;
            lay.text(egui::pos2(x0 + gm.size().x / 2.0, c.y), Align2::CENTER_CENTER,
                main, FontId::proportional(font_main), col);
            if let Some(g) = gs {
                lay.text(egui::pos2(x0 + gm.size().x + gap + g.size().x / 2.0, c.y), Align2::CENTER_CENTER,
                    sub.unwrap(), FontId::proportional(font_sub), col);
            }
        });
    ctx.request_repaint();
}

/// Office 的「大按鈕」：上面圖示、下面文字，滑過有淺底，開啟中有白底＋細框
fn rib_big(ui: &mut Ui, rc: &Rib, icon: &str, label: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(64.0, 56.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, 4.0, rc.white);
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0_f32, rc.line));
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, rc.hover);
    }
    let c = Pos2::new(r.center().x, r.min.y + 19.0);
    rib_tile_icon(ui, c, icon);
    ui.painter().text(Pos2::new(r.center().x, r.max.y - 11.0), Align2::CENTER_CENTER,
        label, FontId::proportional(10.5), rc.ink);
    resp
}

/// Office 的小膠囊（勾選式開關）
fn rib_chip(ui: &mut Ui, rc: &Rib, label: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(11.0), rc.ink);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 16.0, 22.0), Sense::click());
    rib_press(ui, &resp, rc, on, 3.0);
    ui.painter().galley(r.center() - g.size() / 2.0, g, rc.ink);
    resp
}





fn top_bar(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let rc = rib_colors(p);
    // 隔離模式（文件）：有專用 ribbon，主圖片功能區整條收起，
    // 選項卡與磚區一律不畫，只留最上窗控條；overlay 從條下沿開始。
    let isolated = app.doc.open;
    // 使用者要求：雙擊功能區空白處＝收起／展開功能區（照 Office）
    // 拖檔案／拖資料夾期間暫時強制展開（不寫回 cfg.rib_collapsed），落點要看得見。
    let drag_busy = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false)
        || app.drag_dir.is_some();
    let collapsed = app.cfg.rib_collapsed && !drag_busy;
    // 收起／展開照 craft：高度 200ms 補間（不是硬跳）
    let body_t = ctx.animate_bool_with_time(egui::Id::new("rib_body_open"), !collapsed, 0.2);
    // 收藏工作區（收藏葉籤與所有自訂工作區葉籤）多一條子功能區
    let cur_tab = ribbon_tab(app);
    let fav_ws = cur_tab == "fav" || cur_tab.starts_with("ct");
    let sub_on = fav_ws && !collapsed;
    // 收藏／自訂工作區：ribbon body 放白卡磚排（夾磚＋新建格＋「全部 N」chip）。
    let body_real = !collapsed;
    let body_real_t = ctx.animate_bool_with_time(egui::Id::new("rib_body_real"), body_real, 0.2);
    // v2.1.2 使用者定案：面板只顯示一排磚，不允許變大（拖曳中也不預留多排）。
    // v1.186：順序 頁籤列 → 功能區 → 子功能區 → 地址欄（展開整條）；
    // 地址欄平時收合，滑鼠移到功能區下方那一帶才滑出，移開就收回去。
    // LUT：白卡縮圖列維持 108px；晶片 22px 另排白卡外，不擠縮圖卡高度。
    // 收藏／工作區：主列只留一般大鈕列高度，子標籤列另排卡外，不預留大卡空白。
    let lut_ws = cur_tab.starts_with("lut") && app.lut.edit.is_some();
    let body_h = if lut_ws {
        (RIB_BODY_LUT_H + LUT_CHIP_H) * body_real_t
    } else if fav_ws {
        RIB_FAV_ROW_H * body_real_t
    } else {
        RIB_BODY_H * body_real_t
    };
    let tabs_h = if lut_ws { RIB_TABS_LUT_H } else { RIB_TABS_H };
    let sub_h = RIB_SUB_H * body_t * (sub_on as u8 as f32);
    // 隔離模式：功能區與子功能區高度歸零，只保留選項卡那條窗控條。
    let (body_h, sub_h) = if isolated { (0.0, 0.0) } else { (body_h, sub_h) };
    let addr_hot_y = tabs_h + body_h + sub_h;
    // 除錯注入：ADDR_DRAG_DBG=1 時人造一次資料夾拖曳狀態，驗證地址欄常駐不收合。
    // 這是旗標注入、不是從縮圖真的拖起；僅供截圖驗證，平時不設此變數即不生效。
    if crate::debugflags::present(crate::debugflags::Flag::AddrDragDbg) && app.drag_files.is_none() && app.drag_dir.is_none() {
        app.drag_dir = Some(std::path::PathBuf::from("/"));
    }
    // 熱區固定在 ribbon 區塊下邊緣那條「門縫」（8px 高），不是窗口頂邊；
    // 右端在窗控安全區前 8px 截止，滑鼠在窗鈕上不喚出。展開後留在地址欄本體也保持顯示。
    let sr0 = ctx.screen_rect();
    // 主頁：地址欄永久隱藏，即使指標滑到邊界熱區也不喚出；僅非主頁視圖顯示。
    let on_home = app.home;
    let band = Rect::from_min_max(
        Pos2::new(0.0, addr_hot_y - 8.0),
        Pos2::new(sr0.max.x - WIN_CTRL_W - 8.0, addr_hot_y + ADDR_H + 8.0));
    let hov = !on_home && ctx.input(|i| i.pointer.hover_pos()).map(|q| band.contains(q)).unwrap_or(false);
    // 停留 ≥120ms 才喚出；離開（外擴 8px 容差已含在 band 下緣）後 300ms 收回。
    let now_t = ctx.input(|i| i.time);
    let enter_id = egui::Id::new("addr_enter_t");
    let leave_id = egui::Id::new("addr_leave_t");
    let dwell_id = egui::Id::new("addr_dwell_on");
    let mut dwell_on = ctx.data(|d| d.get_temp::<bool>(dwell_id)).unwrap_or(false);
    if hov {
        if ctx.data(|d| d.get_temp::<f64>(enter_id)).is_none() {
            ctx.data_mut(|d| d.insert_temp(enter_id, now_t));
        }
        let enter = ctx.data(|d| d.get_temp::<f64>(enter_id)).unwrap_or(now_t);
        if now_t - enter >= 0.12 { dwell_on = true; }
        ctx.data_mut(|d| d.remove_temp::<f64>(leave_id));
    } else {
        if ctx.data(|d| d.get_temp::<f64>(leave_id)).is_none() {
            ctx.data_mut(|d| d.insert_temp(leave_id, now_t));
        }
        let leave = ctx.data(|d| d.get_temp::<f64>(leave_id)).unwrap_or(now_t);
        if now_t - leave >= 0.30 {
            dwell_on = false;
            ctx.data_mut(|d| d.remove_temp::<f64>(enter_id));
        }
    }
    ctx.data_mut(|d| d.insert_temp(dwell_id, dwell_on));
    let addr_open = !on_home && (drag_busy || app.addr_edit || app.addr_pop.is_some() || dwell_on);
    let addr_t = ctx.animate_bool_with_time(egui::Id::new("addr_hover_t"), addr_open, 0.15);
    if addr_t > 0.0 && addr_t < 1.0 { ctx.request_repaint(); }
    // 浮層改造：地址欄改為前景浮條，不再佔頂部面板高度，主內容上界固定、不被浮條頂動。
    let h = addr_hot_y;
    if (body_t > 0.0 && body_t < 1.0) || (body_real_t > 0.0 && body_real_t < 1.0) { ctx.request_repaint(); }
    // 隔離模式：各模式專用 ribbon 直接貼到最頂（與窗鈕同排），overlay 錨點歸零；
    // 窗控鈕仍由本面板（28px 條）承載，overlay 讓出右側 WIN_CTRL_W 安全區。
    let top_cache = if isolated { 0.0 } else { TITLE_H + h + ACD_H };
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("top_rows_cache"), top_cache));
    // ribbon 底線每幀重寫：只有真正畫出白卡的那一幀由 rib_card 覆寫成卡片下沿。
    // 舊寫法用 prev.max(wtop) 只增不減，從 LUT／收藏葉切回一般葉、收起功能區或進文件模式後，
    // 懸浮關鍵字面板仍照歷史最高那條線避讓，永遠退不回來。
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("rib_bottom"), if isolated { 0.0 } else { h });
    });
    // 收藏／自訂工作區：ribbon body 收成 0 之後，拖放落點與空白右鍵感應區改掛主區空白
    let scr = ctx.screen_rect();
    if fav_ws {
        app.bm_fav_area = Some(Rect::from_min_max(Pos2::new(scr.min.x, h), Pos2::new(scr.max.x, scr.max.y)));
    } else {
        app.bm_fav_area = None;
    }
    egui::TopBottomPanel::top("topbar")
        .exact_height(h)
        .show_separator_line(false)
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let maximized = app.window_maximized(ctx);
            let modal_open = !matches!(app.dialog, crate::app::Dialog::None)
                || app.bm_mgr_open;

            let strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), tabs_h));
            // v1.186：地址列移到功能區（與子功能區）下方，並展開成整條（不再用頁籤端的膠囊）
            let body = Rect::from_min_max(Pos2::new(rect.min.x, strip.max.y),
                Pos2::new(rect.max.x, strip.max.y + body_h));
            let sub = Rect::from_min_max(Pos2::new(rect.min.x, body.max.y),
                Pos2::new(rect.max.x, body.max.y + sub_h));

            ui.painter().rect_filled(strip, 0.0, rc.strip);
            // v1.80（照 storytold 的 wordcraft／gridcraft／deckcraft）：功能區不再是「一整條底色」，
            // 內容放進一張浮起來的白色圓角卡（rib_card 畫），卡跟葉籤之間留一點空隙。
            // 這裡只負責把葉籤那一條的底色鋪好，底部收邊留給卡片自己的投影；
            // F-74：舊的全寬 hline 會橫跨白卡、切在子標帶下方，把帶子視覺擠到卡邊，已移除。

            let win_w = 76.0;
            let drag_zone = Rect::from_min_max(strip.min, Pos2::new(strip.max.x - win_w, strip.max.y));
            let bg = ui.interact(drag_zone, egui::Id::new("toolbar_drag"), Sense::click_and_drag());
            if bg.drag_started() && app.rib_tab_drag.is_none() { app.start_drag_window(ctx); }
            // 使用者要求：雙擊 ribbon 空白處＝收起／展開功能區（照 Office）
            if bg.double_clicked() && !modal_open {
                app.cfg.rib_collapsed = !app.cfg.rib_collapsed;
                app.mark_cfg_dirty();
            }
            // H8⑥：記錄頁籤條熱區矩形（剔除右側 win_w 窗控帶）供主葉拖磚放鬆判定；拖磚進條高亮。
            // 熱區在頂部頁籤條，與磚區左右窗緣的翻頁熱區（pagedrag）上下不重疊。
            app.home_tab_strip = Some(drag_zone);
            // 全域兜底：指標已放開就清子標籤拖曳態與收藏磚短按 hold，避免切葉後對應條不渲染而卡在 Some。
            if !ui.ctx().input(|i| i.pointer.primary_down()) {
                app.kw_sub_drag = None;
                app.rib_tab_drag = None;
                app.subtab_drag = None;
                app.col_hold = None;
            }
            if app.col_drag.is_some() {
                if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                    if drag_zone.contains(q) {
                        ui.painter().rect_filled(drag_zone, 0.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 28));
                        ui.painter().rect_stroke(drag_zone, 0.0, Stroke::new(1.5_f32, p.accent));
                        let lab = Rect::from_center_size(Pos2::new(drag_zone.center().x, drag_zone.center().y), Vec2::new(176.0, 24.0));
                        ui.painter().rect_filled(lab, 11.0, Color32::from_rgba_unmultiplied(24, 28, 36, 220));
                        ui.painter().text(lab.center(), Align2::CENTER_CENTER, "放鬆合併為新資料夾", FontId::proportional(11.0), Color32::WHITE);
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
            }
            if !collapsed {
                let bare = Rect::from_min_max(Pos2::new(body.min.x, body.min.y),
                    Pos2::new((strip.max.x - win_w).max(body.min.x), body.max.y));
                let br = ui.interact(bare, egui::Id::new("rib_body_bg"), Sense::click());
                if br.double_clicked() && !modal_open {
                    app.cfg.rib_collapsed = true;
                    app.mark_cfg_dirty();
                }
            }

            // ── 選項卡（Office 排法：靠左、選中那張與功能區同色連成一塊）──
            let mut cur = ribbon_tab(app);
            let editing = app.lut.edit.is_some();
            // 非編輯狀態 LUT 標籤一律隱藏；只有從圖片右鍵進入的 LUT 編輯模式才保留主標籤。
            if !editing && cur.starts_with("lut") {
                app.bm_switch_tab(crate::app::TAB_FAV);
                cur = ribbon_tab(app);
            }
            if !isolated {
            {
                let th = if editing { 22.0 } else { 23.0 };
                let ty = strip.max.y - th - 1.0;
                // 尾部「＋」固定在條尾安全區前，不隨橫向捲動跑掉；先在父 Ui 畫與命中，
                // 不進下面的橫滾裁剪子 Ui，避免被裁剪線整塊切掉。
                let plus_sz = if editing { 20.0 } else { 24.0 };
                let plus_rect = Rect::from_min_size(
                    Pos2::new(strip.max.x - WIN_CTRL_W - 32.0, ty + (th - plus_sz) / 2.0), Vec2::splat(plus_sz));
                // 「＋」新增工作區：LUT 標籤只在編輯態顯示，點它切到工作區頁。
                {
                    let plus_resp = plus_tile(ui, &rc, plus_rect, egui::Id::new("rib_add_workspace"), true);
                    if plus_resp.clicked() {
                        if let Ok(i) = app.add_workspace_root() {
                            app.bm_switch_tab(&format!("ct{i}"));
                        }
                    }
                }
                // 橫向平鋪可滾：繪製與命中裁剪到標籤條可視區（右側留窗控安全帶＋固定「＋」區），超出左右的標籤不畫到條外、不蓋住「＋」。
                let tab_area = Rect::from_min_max(strip.min, Pos2::new(strip.max.x - WIN_CTRL_W - 32.0, strip.max.y));
                let mut clip_ui = ui.new_child(egui::UiBuilder::new().max_rect(tab_area));
                clip_ui.set_clip_rect(tab_area);
                let ui = &mut clip_ui;
                // 火狐式溢出（使用者定案）：不縮字、不換行、不畫 »、不出溢出清單；
                // 標籤全部照排，放不下的靠滾輪一格一格推進來。
                // 內建 4 張（LUT 僅編輯態出現）
                // LUT 標籤只在編輯態出現；分類一頁放不下時自動開下一張 LUT 頁簽（lut / lut2 …）。
                let mut tabs: Vec<(String, String, usize)> = Vec::new();
                for (l, k) in RIB_TABS.iter().filter(|(_, k)| *k != "fav") {
                    if *k == "lut" {
                        if editing {
                            let avail = (tab_area.width() - 32.0).max(160.0);
                            for (i, key) in lut_tab_keys(app, avail).iter().enumerate() {
                                let label = if i == 0 { "LUT".to_string() } else { format!("LUT {}", i + 1) };
                                tabs.push((label, key.clone(), 0usize));
                            }
                        }
                    } else {
                        tabs.push((l.to_string(), k.to_string(), 0usize));
                    }
                }
                let roots: Vec<usize> = (0..app.cfg.custom_tabs.len())
                    .filter(|j| app.cfg.custom_sub.get(*j).copied() == Some(crate::app::FAV_PARENT))
                    .collect();
                for j in roots {
                    tabs.push((app.cfg.custom_tabs[j].clone(), format!("ct{j}"), 0usize));
                }
                let fav_label = app.cfg.fav_tab_name.as_deref().map(|s| s.trim())
                    .filter(|s| !s.is_empty()).unwrap_or("收藏");
                tabs.push((fav_label.to_string(), "fav".to_string(), 0usize));
                // 編輯狀態只留 LUT 主標籤（含自動分頁的多張）：關鍵字／視圖／收藏／工作區暫時全藏，退出編輯恢復。
                if editing {
                    tabs.retain(|(_, k, _)| k.starts_with("lut"));
                }
                // 寬度跟著實際字長走，不再封頂 150：長名標籤自己變寬、把後面標籤往右推（可捲動到），
                // 不再出現「框只有 150、字照原長畫」壓到相鄰標籤的重疊。
                let mk_widths = |tabs: &Vec<(String, String, usize)>, cap_bonus: f32| -> Vec<f32> {
                    tabs.iter().map(|(label, _, _)| {
                        let g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.5), rc.ink);
                        g.size().x + 28.0 + cap_bonus
                    }).collect()
                };
                let mut tab_rects: Vec<(Rect, String)> = Vec::new();
                app.tab_drop_rects.clear();
                let avail_root0 = strip.max.x - WIN_CTRL_W - 32.0 - strip.min.x;
                let tab_widths = mk_widths(&tabs, 0.0);
                let avail_root = avail_root0;
                let total_w = tab_widths.iter().sum::<f32>();
                let max_off = (total_w - avail_root).max(0.0);
                let id_tscroll = egui::Id::new("rib_tabs_wheel");
                let tabs_off: f32 = {
                    let mut v: f32 = ui.ctx().data(|d| d.get_temp(id_tscroll).unwrap_or(0.0));
                    let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
                    if ui.rect_contains_pointer(strip) && wheel.abs() > 0.1 {
                        v -= wheel.signum() * 96.0;
                    }
                    // 視窗尺寸改變 → max_off 每幀重算，偏移也每幀夾回；溢出永遠靠滾輪到達。
                    v = v.clamp(0.0, max_off);
                    ui.ctx().data_mut(|d| d.insert_temp(id_tscroll, v));
                    v
                };
                let mut x = strip.min.x + 2.0 - tabs_off;
                for (idx, (label, key, depth)) in tabs.iter().enumerate() {
                    x += *depth as f32 * 18.0;
                    let g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.5), rc.ink);
                    let w = tab_widths[idx];
                    let r = Rect::from_min_size(Pos2::new(x, ty), Vec2::new(w, th));
                    // 工作區葉籤可以像瀏覽器標籤一樣拖著換順序（「收藏」固定在最後，不參與）
                    let sense = Sense::click_and_drag();
                    let resp = ui.interact(r, egui::Id::new(("ribtab", key)), sense);
                    tab_rects.push((r, key.clone()));
                    app.tab_drop_rects.push((r, key.clone()));
                    // 起手記憶：只有頂層工作區葉籤（ct{i}）參與拖曳排序。
                    // 關鍵：is_pointer_button_down_on 在按住期間「每幀」都為真，
                    // 若每幀都寫入起手點，起手點就不斷被目前座標覆蓋，6px 門檻永遠算不出來。
                    // 所以只在「尚未記錄」或「記錄的不是這一張」時才寫一次。
                    if key.starts_with("ct") && resp.is_pointer_button_down_on() {
                        let press_id0 = egui::Id::new("ribtab_press");
                        let existing: Option<(String, Pos2)> = ui.ctx().data(|d| d.get_temp(press_id0));
                        let fresh = existing.as_ref().map(|(k, _)| k != key).unwrap_or(true);
                        if fresh {
                            if let Some(q) = resp.interact_pointer_pos() {
                                ui.ctx().data_mut(|d| d.insert_temp(press_id0, (key.clone(), q)));
                            }
                        }
                    }
                    let on = cur == *key;
                    // Win11 頁籤：選中態不吃底色，只靠粗體＋下方主題色橫線表態；
                    // hover 只給極淡底，不畫藥丸片。
                    if !on {
                        let hov = ui.ctx().animate_bool_with_time(egui::Id::new(("ribtab_hov", key)), resp.hovered(), 0.14);
                        if hov > 0.0 {
                            let a = (hov * 100.0) as u8;
                            ui.painter().rect_filled(r.shrink2(Vec2::new(1.0, 2.0)), 5.0,
                                Color32::from_rgba_unmultiplied(rc.hover.r(), rc.hover.g(), rc.hover.b(), a));
                        }
                    }
                    // 選中的選項卡底下畫一條主題色指示線（寬度＝文字寬，1.5–2px）
                    if on {
                        let dt = ui.ctx().input(|i| i.stable_dt).min(0.05);
                        let k = (1.0 - (-dt * 28.0).exp()).clamp(0.0, 1.0);
                        let tx = r.center().x;
                        let tw = g.size().x.max(20.0);
                        let (mut ax, mut aw): (f32, f32) = ui.ctx().data(|d| {
                            (d.get_temp(egui::Id::new("ribtab_ul_x")).unwrap_or(tx),
                             d.get_temp(egui::Id::new("ribtab_ul_w")).unwrap_or(tw))
                        });
                        let (px, pw) = (ax, aw);
                        ax += (tx - ax) * k;
                        aw += (tw - aw) * k;
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(egui::Id::new("ribtab_ul_x"), ax);
                            d.insert_temp(egui::Id::new("ribtab_ul_w"), aw);
                        });
                        if (px - tx).abs() > 0.4 || (pw - tw).abs() > 0.4 { ui.ctx().request_repaint(); }
                        let u = Rect::from_center_size(Pos2::new(ax, r.max.y - 4.0), Vec2::new(aw, 2.0));
                        // F-87：選中葉籤的指示線走前景層——面板底與白卡在後續繪製中會蓋掉
                        // 同層的小面積填色，只有前景層保證一直看得見。
                        // F-87：選中葉籤＝2px 主題色底線（貼頁籤下緣，寬度隨文字寬度過渡）
                        ui.painter().rect_filled(u, 1.0, p.accent);
                    }
                    // v1.150：收藏葉徽標＝收藏夾數量（不攔截點擊）
                    if key == "fav" && app.cfg.cols.len() > 0 {
                        let c = Pos2::new(r.max.x - 7.0, r.min.y + 7.0);
                        let on_t = app.col_dd;
                        ui.painter().circle_filled(c, 8.0, if on_t { p.accent } else { rib_tint("fav") });
                        ui.painter().text(c, Align2::CENTER_CENTER,
                            if app.cfg.cols.len() >= 100 { "99+".to_string() } else { format!("{}", app.cfg.cols.len()) },
                            FontId::proportional(9.0), Color32::WHITE);
                    }
                    // 子工作區的層級表達：只靠既有縮排 + 晶片內左側一條主題灰豎條。
                    // 舊版那兩段 line_segment 畫在晶片左側 12px 空隙裡，既不連父晶片也不貼子晶片，
                    // 是一根漂浮的「└」（用戶報障 v1.190），已移除；不使用任何特殊字元／Unicode 制表符。
                    if *depth > 0 {
                        let bar_h = th * 0.6;
                        let bar = Rect::from_min_size(
                            Pos2::new(r.min.x + 3.0, r.center().y - bar_h / 2.0),
                            Vec2::new(2.0, bar_h));
                        ui.painter().rect_filled(bar, 1.0, rc.weak);
                    }
                    let ink = if on { rc.ink } else { Color32::from_rgba_unmultiplied(rc.ink.r(), rc.ink.g(), rc.ink.b(), 200) };
                    let font = if on { FontId::proportional(13.0) } else { FontId::proportional(12.5) };
                    let gg = ui.painter().layout_no_wrap(label.clone(), font.clone(), ink);
                    let base = r.center() - gg.size() / 2.0;
                    ui.painter().galley(base, gg.clone(), ink);
                    // F-87：Win11 選中態＝文字加粗。字型包裡沒有 bold 家族，用 0.6px 二次疊印擬粗，
                    // 只加在選中那一張，不改字級以外的任何東側（不換字型、不描邊、不加底）。
                    if on {
                        ui.painter().galley(base + Vec2::new(0.6, 0.0), gg, ink);
                    }
                    let _ = font;
                    let tipv = match key.as_str() {
                        "view" => "視圖：排法、分組、排序與各類篩選都在這個面板".to_string(),
                        "plain" => "普通：固定格子的縮圖牆".to_string(),
                        "grid" => "網格：等寬等高、可拉大小的格子".to_string(),
                        "fit" => "自適應：每列自動塞滿、不留空位".to_string(),
                        "mason" => "瀑布流：依原圖比例直落".to_string(),
                        "fav" => "收藏：收藏夾".to_string(),
                        "collect" => "採集：貼上網址直接下載；來源／過濾／落點都在這一葉".to_string(),
                        "kw" => "關鍵字：關鍵字面板、關鍵字瀏覽與資訊面板組合".to_string(),
                        k if k.starts_with("ct") => "工作區：自己的收藏磚，跟別的工作區互不干擾".to_string(),
                        k if k.starts_with("lut") => "LUT：分類＝子選項卡，縮圖＝這張照片套用後的樣子；左鍵選用，右鍵編輯".to_string(),
                        _ => "設定：縮圖、掃描、資料庫、回收筒…".to_string(),
                    };
                    // 葉籤右鍵：開「重新命名／複製／新建子工作區／關閉」選單。
                    // 這裡一定要記下開啟時間——同一幀的右鍵本身也算 any_click，
                    // 沒有時間戳的話選單會被自己那一下判定成「點外面」而立即消失。
                    if resp.secondary_clicked() {
                        let now = ui.ctx().input(|i| i.time);
                        if key.as_str() == crate::app::TAB_FAV {
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(egui::Id::new("fav_ctx"),
                                    Pos2::new(r.min.x + 6.0, r.max.y + 3.0));
                                d.insert_temp(egui::Id::new("fav_ctx_t"), now);
                            });
                        } else if let Some(j) = key.strip_prefix("ct").and_then(|s| s.parse::<usize>().ok()) {
                            // 頂層工作區葉籤右鍵：開「重新命名／關閉」選單（子標籤帶同理）。
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(egui::Id::new("ws_ctx"),
                                    (j, r.min.x + 6.0, r.max.y + 3.0));
                                d.insert_temp(egui::Id::new("ws_ctx_t"), now);
                            });
                        } else if key.starts_with("lut") {
                            // LUT 分組標籤右鍵：關閉目前已匯入的資料夾（不刪磁碟檔、不隱藏標籤）。
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(egui::Id::new("lut_ctx"),
                                    Pos2::new(r.min.x + 6.0, r.max.y + 3.0));
                                d.insert_temp(egui::Id::new("lut_ctx_t"), now);
                            });
                        }
                    }
                    let clicked = resp.clicked();
                    let dbl = resp.double_clicked();
                    resp.on_hover_text(tipv);
                    // 照 craft/Office：雙擊「選項卡」本身＝折疊／展開整條功能區，
                    // 空白處雙擊（下面的 bg）走同一件事；兩者都只在沒有對話框時生效。
                    if dbl && !modal_open {
                        app.cfg.rib_collapsed = !app.cfg.rib_collapsed;
                        app.mark_cfg_dirty();
                    } else if clicked {
                        if app.cfg.rib_collapsed { app.cfg.rib_collapsed = false; app.mark_cfg_dirty(); }
                        // 使用者定案：功能區任何頁籤（收藏／工作區／關鍵字／普通／網格／設定…）
                        // 都只換上方功能區內容，主頁磚牆與下方縮圖區一律不動；不再把 home 清掉。
                        app.home_exp = None;
                        app.bm_switch_tab(key);
                        if matches!(key.as_str(), "plain" | "grid" | "fit" | "mason") { app.cfg.view = key.clone(); }
                        app.mark_cfg_dirty();
                    }
                    x += w;
                }
                // 頂層工作區頁籤拖曳排序（瀏覽器式）：6px 起手，放開落在哪一張就移到它那裡。
                {
                    let press_id = egui::Id::new("ribtab_press");
                    let q_now = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
                    let released = ui.ctx().input(|i| i.pointer.any_released());
                    if app.rib_tab_drag.is_none() {
                        let press: Option<(String, Pos2)> = ui.ctx().data(|d| d.get_temp(press_id));
                        if let (Some((from_key, origin)), Some(q)) = (press, q_now) {
                            if (q - origin).length() >= 6.0 { app.rib_tab_drag = Some(from_key); }
                        }
                        if released { ui.ctx().data_mut(|d| d.remove_temp::<(String, Pos2)>(press_id)); }
                    }
                    if let Some(from_key) = app.rib_tab_drag.clone() {
                        if let Some(q) = q_now {
                            // 畫拖曳中的目標高亮：落在哪一張就把那一張描邊。
                            if let Some((r, _)) = tab_rects.iter().find(|(_, k)| *k == from_key) {
                                let ghost = Rect::from_center_size(q, Vec2::new(r.width(), r.height()));
                                ui.painter().rect_filled(ghost, 5.0,
                                    Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 70));
                            }
                            for (r, k) in tab_rects.iter() {
                                if k == &from_key || !k.starts_with("ct") { continue; }
                                if r.contains(q) { ui.painter().rect_stroke(*r, 5.0, Stroke::new(2.0_f32, p.accent)); }
                            }
                            if released {
                                // 用指標所在的頁籤當落點（往左拖落在自己左側那張＝插到它前面）。
                                let to_key = tab_rects.iter()
                                    .find(|(r, k)| k.starts_with("ct") && r.contains(q))
                                    .map(|(_, k)| k.clone())
                                    .or_else(|| {
                                        //  pointer 在最左側：插到第一張；在最右側：插到最後一張。
                                        let ct: Vec<&String> = tab_rects.iter().map(|(_, k)| k)
                                            .filter(|k| k.starts_with("ct")).collect();
                                        if let Some(first) = ct.first() {
                                            if q.x < tab_rects.iter().find(|(_, k)| *k == **first).map(|(r, _)| r.min.x).unwrap_or(0.0) {
                                                return Some((*first).clone());
                                            }
                                        }
                                        None
                                    });
                                if let Some(tk) = to_key {
                                    app.reorder_tab(&from_key, &tk);
                                }
                                app.rib_tab_drag = None;
                                ui.ctx().data_mut(|d| d.remove_temp::<(String, Pos2)>(press_id));
                            }
                        } else {
                            app.rib_tab_drag = None;
                        }
                    }
                }
                // 收藏葉籤右鍵：改名／新建子類／移到最前（無刪除）
                {
                    let fp: Option<Pos2> = ui.ctx().data(|d| d.get_temp(egui::Id::new("fav_ctx")));
                    let f_open: f64 = ui.ctx().data(|d| d.get_temp(egui::Id::new("fav_ctx_t"))).unwrap_or(0.0);
                    if let Some(fp0) = fp {
                        let mut done = false;
                        let shown = egui::Area::new(egui::Id::new("fav_ctx_area"))
                            .order(egui::Order::Tooltip).fixed_pos(fp0)
                            .show(ui.ctx(), |u2| {
                                egui::Frame::none().fill(rc.white)
                                    .stroke(Stroke::new(1.0_f32, rc.line))
                                    .rounding(egui::Rounding::same(9.0))
                                    .shadow(crate::theme::no_shadow())
                                    .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                                    .show(u2, |u2| {
                                        u2.set_width(170.0);
                                        if w11_row(u2, p, Some("rename"), "改名", "", false, true) {
                                            let cur = app.cfg.fav_tab_name.clone().unwrap_or_else(|| "收藏".into());
                                            let rr = Rect::from_min_size(fp0, Vec2::new(60.0, 26.0));
                                            ui.ctx().data_mut(|d| {
                                                d.insert_temp(egui::Id::new("tab_rename_t"), cur);
                                                d.insert_temp(egui::Id::new("tab_rename_r"),
                                                    [rr.min.x, rr.min.y, rr.max.x, rr.max.y]);
                                                d.insert_temp(egui::Id::new("tab_rename_fav"), true);
                                            });
                                            done = true;
                                        }
                                        // 新建子類：在收藏葉下加一個子標籤並切過去（資料寫共用 cfg，舊版同步可見）。
                                        if w11_row(u2, p, Some("sub"), "新建子類", "", false, true) {
                                            if let Ok(i) = app.add_subtab(crate::app::FAV_KIDS) {
                                                app.bm_switch_tab(&format!("ct{}", i));
                                            }
                                            done = true;
                                        }
                                        // 移到最前：把目前作用的收藏子標籤排到同父第一位。
                                        if w11_row(u2, p, Some("up"), "移到最前", "", false, true) {
                                            let kids = app.tab_children(crate::app::FAV_KIDS);
                                            if let Some(first) = kids.first().copied() {
                                                let cur = ribbon_tab(app);
                                                if let Some(active) = kids.iter().copied()
                                                    .find(|&j| cur == format!("ct{}", j)) {
                                                    if active != first {
                                                        app.reorder_tab(&format!("ct{}", active), &format!("ct{}", first));
                                                    }
                                                }
                                            }
                                            done = true;
                                        }
                                        // 關閉空白標籤：一次清掉沒有內容的工作區葉籤。
                                        if w11_row(u2, p, Some("broom"), "關閉空白標籤", "", false, true) {
                                            let n = app.close_empty_tabs();
                                            app.toast = Some((if n > 0 {
                                                format!("已關閉 {} 張空白標籤", n)
                                            } else { "沒有空白標籤".into() }, 0.0));
                                            done = true;
                                        }
                                    });
                            });
                        let mrect = shown.response.rect.expand(4.0);
                        let now = ui.ctx().input(|i| i.time);
                        let clicked_out = ui.ctx().input(|i| {
                            i.pointer.any_click() && i.pointer.interact_pos()
                                .map(|q| !mrect.contains(q)).unwrap_or(false)
                        });
                        if done || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
                            || (clicked_out && now - f_open > 0.25) {
                            ui.ctx().data_mut(|d| {
                                d.remove_temp::<Pos2>(egui::Id::new("fav_ctx"));
                                d.remove_temp::<f64>(egui::Id::new("fav_ctx_t"));
                            });
                        }
                    }
                }
                // 頂層工作區頁籤右鍵選單：重新命名／關閉（改名走共用 tab_rename_* 就地框）。
                {
                    let sc: Option<(usize, f32, f32)> = ui.ctx().data(|d|
                        d.get_temp(egui::Id::new("ws_ctx")));
                    let opened: f64 = ui.ctx().data(|d|
                        d.get_temp(egui::Id::new("ws_ctx_t"))).unwrap_or(0.0);
                    if let Some((j, sx, sy)) = sc {
                        let mut act: u8 = 0; // 1=改名 2=關閉 3=關閉空白標籤
                        let shown = egui::Area::new(egui::Id::new("ws_ctx_area"))
                            .order(egui::Order::Tooltip).fixed_pos(Pos2::new(sx, sy))
                            .show(ui.ctx(), |u2| {
                                egui::Frame::none().fill(rc.white)
                                    .stroke(Stroke::new(1.0_f32, rc.line))
                                    .rounding(egui::Rounding::same(9.0))
                                    .shadow(crate::theme::no_shadow())
                                    .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                                    .show(u2, |u2| {
                                        u2.set_width(150.0);
                                        if w11_row(u2, p, Some("rename"), "重新命名", "", false, true) { act = 1; }
                                        if w11_row(u2, p, Some("close"), "關閉", "", false, true) { act = 2; }
                                        if w11_row(u2, p, Some("broom"), "關閉空白標籤", "", false, true) { act = 3; }
                                    });
                            });
                        let mrect = shown.response.rect.expand(4.0);
                        let now = ui.ctx().input(|i| i.time);
                        let clicked_out = ui.ctx().input(|i| {
                            i.pointer.any_click() && i.pointer.interact_pos()
                                .map(|q| !mrect.contains(q)).unwrap_or(false)
                        });
                        if act != 0 || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
                            || (clicked_out && now - opened > 0.25) {
                            ui.ctx().data_mut(|d| {
                                d.remove_temp::<(usize, f32, f32)>(egui::Id::new("ws_ctx"));
                                d.remove_temp::<f64>(egui::Id::new("ws_ctx_t"));
                            });
                        }
                        if act == 1 {
                            let name = app.cfg.custom_tabs.get(j).cloned().unwrap_or_default();
                            let rr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(90.0, 26.0));
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(egui::Id::new("tab_rename_i"), j);
                                d.insert_temp(egui::Id::new("tab_rename_t"), name);
                                d.insert_temp(egui::Id::new("tab_rename_r"),
                                    [rr.min.x, rr.min.y, rr.max.x, rr.max.y]);
                                d.insert_temp(egui::Id::new("tab_rename_fav"), false);
                            });
                        } else if act == 2 {
                            let was_cur = ribbon_tab(app) == format!("ct{}", j);
                            app.bm_close_tab(j);
                            if was_cur { app.bm_switch_tab(crate::app::TAB_FAV); }
                        } else if act == 3 {
                            let n = app.close_empty_tabs();
                            app.toast = Some((if n > 0 {
                                format!("已關閉 {} 張空白標籤", n)
                            } else { "沒有空白標籤".into() }, 0.0));
                        }
                    }
                }
                // LUT 面板／分組標籤右鍵選單：加入 LUT 資料夾、清空已匯入 LUT（只清引用與記憶體庫，磁碟原始檔不動）。
                {
                    let lp: Option<Pos2> = ui.ctx().data(|d| d.get_temp(egui::Id::new("lut_ctx")));
                    let l_open: f64 = ui.ctx().data(|d| d.get_temp(egui::Id::new("lut_ctx_t"))).unwrap_or(0.0);
                    if let Some(lp0) = lp {
                        let mut done = false;
                        let shown = egui::Area::new(egui::Id::new("lut_ctx_area"))
                            .order(egui::Order::Tooltip).fixed_pos(lp0)
                            .show(ui.ctx(), |u2| {
                                egui::Frame::none().fill(rc.white)
                                    .stroke(Stroke::new(1.0_f32, rc.line))
                                    .rounding(egui::Rounding::same(9.0))
                                    .shadow(crate::theme::no_shadow())
                                    .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                                    .show(u2, |u2| {
                                        u2.set_width(190.0);
                                        let time = ui.ctx().input(|i| i.time);
                                        if w11_row(u2, p, Some("open"), "加入 LUT 資料夾…", "", false, true) {
                                            lut_pick_root(app, time);
                                            done = true;
                                        }
                                        if w11_row(u2, p, Some("close"), "清空已匯入 LUT", "", false, true) {
                                            lut_close_roots(app, time);
                                            done = true;
                                        }
                                    });
                            });
                        let mrect = shown.response.rect.expand(4.0);
                        let now = ui.ctx().input(|i| i.time);
                        let clicked_out = ui.ctx().input(|i| {
                            i.pointer.any_click() && i.pointer.interact_pos()
                                .map(|q| !mrect.contains(q)).unwrap_or(false)
                        });
                        if done || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
                            || (clicked_out && now - l_open > 0.25) {
                            ui.ctx().data_mut(|d| {
                                d.remove_temp::<Pos2>(egui::Id::new("lut_ctx"));
                                d.remove_temp::<f64>(egui::Id::new("lut_ctx_t"));
                            });
                        }
                    }
                }
                // 葉籤就地改名浮層（雙擊自訂工作區葉籤開的）
                {
                    let ki = egui::Id::new("tab_rename_i");
                    let kt = egui::Id::new("tab_rename_t");
                    let kr = egui::Id::new("tab_rename_r");
                    let kfav = egui::Id::new("tab_rename_fav");
                    let st = ui.ctx().data(|d| {
                        let fav = d.get_temp::<bool>(kfav).unwrap_or(false);
                        match (d.get_temp::<usize>(ki), d.get_temp::<String>(kt), d.get_temp::<[f32; 4]>(kr)) {
                            (Some(i), Some(t), Some(r)) => Some((Some(i), t,
                                egui::Rect::from_min_max(egui::Pos2::new(r[0], r[1]), egui::Pos2::new(r[2], r[3])), fav)),
                            // fav 模式只帶名稱與框，不帶工作區索引。
                            (None, Some(t), Some(r)) if fav => Some((None::<usize>, t,
                                egui::Rect::from_min_max(egui::Pos2::new(r[0], r[1]), egui::Pos2::new(r[2], r[3])), fav)),
                            _ => None }
                    });
                    if let Some((idx, mut txt, r0, fav)) = st {
                        let mut commit = false;
                        let mut cancel = false;
                        let panel = crate::ui::pinned_edit_rect_at(
                            ui.ctx(), "tab_rename", Some(r0), 126.0, 40.0);
                        let focus_ready = crate::ui::edit_focus_ready(ui.ctx(), "tab_rename");
                        egui::Area::new(egui::Id::new("tab_rename_area"))
                            .order(egui::Order::Foreground)
                            .fixed_pos(panel.min)
                            .show(ui.ctx(), |u2| {
                                egui::Frame::none().fill(rc.white)
                                    .stroke(Stroke::new(1.0_f32, rc.line))
                                    .rounding(egui::Rounding::same(8.0))
                                    .shadow(crate::theme::no_shadow())
                                    .inner_margin(egui::Margin::symmetric(7.0, 5.0))
                                    .show(u2, |u2| {
                                        let te = u2.add(egui::TextEdit::singleline(&mut txt)
                                            .desired_width(126.0)
                                            .font(FontId::proportional(12.5)));
                                        te.request_focus();
                                        if focus_ready && (te.lost_focus() || !te.has_focus()) {
                                            commit = true;
                                        }
                                        if focus_ready && u2.input(|k| k.key_pressed(egui::Key::Enter)) { commit = true; }
                                        if u2.input(|k| k.key_pressed(egui::Key::Escape)) { cancel = true; }
                                    });
                            });
                        if ui.ctx().input(|k| k.pointer.any_click() && !k.pointer.any_down()) { /* 外部點擊 */ }
                        if commit {
                            if fav {
                                app.set_fav_tab_name(&txt);
                                cancel = true;
                            } else if let Some(i) = idx {
                                match app.rename_subtab(i, &txt) {
                                    Ok(()) => { cancel = true; }
                                    Err(e) => {
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(egui::Id::new("rename_dup_hint"), e);
                                        });
                                    }
                                }
                            }
                        }
                        if cancel {
                            ui.ctx().data_mut(|d| {
                                d.remove_temp::<usize>(ki); d.remove_temp::<String>(kt);
                                d.remove_temp::<[f32; 4]>(kr); d.remove_temp::<bool>(kfav);
                            });
                        } else {
                            ui.ctx().data_mut(|d| d.insert_temp(kt, txt));
                        }
                    }
                }
                // 折疊鈕（Office 選項卡右端的 ⌃／⌄）：點一下就收起／展開整條功能區。
                // 這顆跟 Ctrl+F1、雙擊選項卡、雙擊空白處是同一個 rib_collapsed，四條路徑一致。
                let cr = Rect::from_center_size(Pos2::new(plus_rect.max.x + 8.0 + 14.0, ty + th * 0.5), Vec2::new(28.0, th - 4.0));
                if cr.max.x < strip.max.x - win_w - 12.0 {
                    let resp = ui.interact(cr, egui::Id::new("rib_collapse_btn"), Sense::click());
                    let hv = ui.ctx().animate_bool_with_time(egui::Id::new("rib_collapse_hv"), resp.hovered(), 0.12);
                    if hv > 0.02 {
                        let a = (hv * 255.0 * 0.55) as u8;
                        ui.painter().rect_filled(cr.shrink2(Vec2::new(1.0, 2.0)), 3.0,
                            Color32::from_rgba_unmultiplied(rc.hover.r(), rc.hover.g(), rc.hover.b(), a));
                    }
                    let c = cr.center();
                    let d = 5.0f32;
                    let col = if resp.hovered() { p.accent } else { rc.ink };
                    let (y1, y2) = if collapsed { (c.y - d * 0.4, c.y + d * 0.4) } else { (c.y + d * 0.4, c.y - d * 0.4) };
                    ui.painter().line_segment([Pos2::new(c.x - d, y1), Pos2::new(c.x, y2)], Stroke::new(1.4_f32, col));
                    ui.painter().line_segment([Pos2::new(c.x, y2), Pos2::new(c.x + d, y1)], Stroke::new(1.4_f32, col));
                    let tip = if collapsed { "展開功能區（Ctrl+F1）" } else { "折疊功能區（Ctrl+F1）" };
                    if resp.clicked() {
                        app.cfg.rib_collapsed = !app.cfg.rib_collapsed;
                        app.mark_cfg_dirty();
                    }
                    resp.on_hover_text(tip);
                }
            }
            }

            // ── 隔離模式（文件）：選項卡直接畫在窗控條這一層 ──
            // 與圖片模式一致，tabs 與右上三顆窗控鈕同一行；overlay 從條下沿開始，
            // 不再另起一行造成 tabs 上方那條空白。
            if isolated {
                // 文件模式主標籤＝六張內建功能頁＋使用者自建的「收藏」主標籤（可多張）。
                // 「工具」主標籤已移除（2026-12-04 作者要求）：它只放一顆漢字圖標，
                // 點進去功能區就只剩那顆磚，讓人以為「幾種視圖全沒了」。
                // 視圖按鈕本來就在「主葉」功能區，移除後恢復可達。
                // 新建只寫 cfg.doc_main_tabs（臨時入口，不進收藏樹／關鍵字樹）；
                // 畫面 key 用 dfav{索引}，與圖片模式 custom_tabs／工作區完全隔離。
                let mut doc_tabs: Vec<(String, String)> = Vec::new();
                if app.doc.open {
                    for (label, key) in doc_main_tab_defs() {
                        doc_tabs.push((label.to_string(), key.to_string()));
                    }
                    for (i, name) in app.cfg.doc_main_tabs.iter().enumerate() {
                        doc_tabs.push((name.clone(), format!("dfav{i}")));
                    }
                }
                let th = tabs_h;
                let ty = strip.max.y - th;
                // 條尾「＋」固定在窗控安全帶前，不隨滾動跑掉；點一下建一張收藏主標籤並切過去。
                let plus_sz = 24.0_f32;
                let plus_rect = Rect::from_min_size(
                    Pos2::new(strip.max.x - WIN_CTRL_W - 32.0, ty + (th - plus_sz) / 2.0),
                    Vec2::new(plus_sz, plus_sz));
                if app.doc.open {
                    let pr = ui.interact(plus_rect, egui::Id::new("doc_main_tab_add"), Sense::click());
                    if pr.hovered() {
                        ui.painter().rect_filled(plus_rect.shrink2(Vec2::new(1.0, 2.0)), 4.0, rc.hover);
                    }
                    ui.painter().text(plus_rect.center(), Align2::CENTER_CENTER, "＋",
                        FontId::proportional(14.0), rc.ink);
                    let pr = pr.on_hover_text("新建收藏主標籤（臨時入口，不進收藏樹）");
                    if pr.clicked() {
                        let nm = next_doc_fav_tab_name(&app.cfg.doc_main_tabs);
                        app.cfg.doc_main_tabs.push(nm);
                        let last = app.cfg.doc_main_tabs.len() - 1;
                        app.doc.doc_ribbon_tab = format!("dfav{last}");
                        app.doc.home = false;
                        app.doc.home_fav_open = None;
                        app.doc.tab = "all".into();
                        app.doc.active_group = None;
                        app.mark_cfg_dirty();
                    }
                }
                // 和圖片主標籤同款：可視區裁到窗控安全帶＋固定＋之前；超出靠滾輪到達。
                let tab_area = Rect::from_min_max(
                    strip.min, Pos2::new(strip.max.x - WIN_CTRL_W - 32.0, strip.max.y));
                let mut clip_ui = ui.new_child(egui::UiBuilder::new().max_rect(tab_area));
                clip_ui.set_clip_rect(tab_area);
                let ui = &mut clip_ui;
                let widths: Vec<f32> = doc_tabs.iter().map(|(label, _)| {
                    ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.5), rc.ink)
                        .size().x + 24.0
                }).collect();
                let total_w: f32 = widths.iter().sum::<f32>() + 2.0 * doc_tabs.len() as f32;
                let max_off = (total_w - tab_area.width()).max(0.0);
                let id_scr = egui::Id::new("doc_tabs_wheel");
                let mut tabs_off: f32 = ui.ctx().data(|d| d.get_temp(id_scr).unwrap_or(0.0));
                if ui.rect_contains_pointer(strip) {
                    let wheel = ui.ctx().input(|i| {
                        i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x
                    });
                    if wheel.abs() > 0.1 {
                        tabs_off -= wheel.signum() * 96.0;
                    }
                }
                // 視窗尺寸改變 → max_off 每幀重算，偏移也每幀夾回；溢出永遠靠滾輪到達。
                tabs_off = tabs_off.clamp(0.0, max_off);
                ui.ctx().data_mut(|d| d.insert_temp(id_scr, tabs_off));
                let mut tx = strip.min.x + 14.0 - tabs_off;
                for (idx, (label, key)) in doc_tabs.iter().enumerate() {
                    // 主頁是文件模式專屬落地頁：在主頁時只有「主頁」頁籤亮起。
                    let on = if app.doc.open {
                        if app.doc.home || app.doc.doc_ribbon_tab == "常用" {
                            // 從主葉導到資料夾後，功能區仍是「常用」內容；主葉頁籤要繼續亮著，
                            // 否則畫面有功能區、頁籤列卻一張都沒選中。
                            key == "主頁"
                        } else {
                            app.doc.doc_ribbon_tab == *key
                        }
                    } else { true };
                    let ink = if on { rc.ink } else {
                        Color32::from_rgba_unmultiplied(rc.ink.r(), rc.ink.g(), rc.ink.b(), 200)
                    };
                    let g = ui.painter().layout_no_wrap(label.clone(),
                        FontId::proportional(if on { 13.0 } else { 12.5 }), ink);
                    let tw = widths[idx];
                    let tr = Rect::from_min_size(Pos2::new(tx, ty), Vec2::new(tw, th));
                    // 功能主標籤可拖到瀏覽標籤區生葉（複製不是搬走）；「主葉」不參予。
                    let draggable = app.doc.open && key != "主頁";
                    let resp = ui.interact(tr, egui::Id::new(("doc_rib_tab", key.clone())),
                        if draggable { Sense::click_and_drag() } else { Sense::click() });
                    if draggable && resp.drag_started() {
                        app.doc.ribbon_tab_drag = Some(key.clone());
                    }
                    if !on && resp.hovered() {
                        ui.painter().rect_filled(tr.shrink2(Vec2::new(1.0, 3.0)), 4.0, rc.hover);
                    }
                    if on {
                        ui.painter().rect_filled(Rect::from_center_size(
                            Pos2::new(tr.center().x, tr.max.y - 1.0), Vec2::new(tw * 0.7, 2.0)), 0.0, p.accent);
                    }
                    let base = tr.center() - g.size() / 2.0;
                    ui.painter().galley(base, g.clone(), ink);
                    if on { ui.painter().galley(base + Vec2::new(0.6, 0.0), g, ink); }
                    if app.doc.open && resp.clicked() {
                        // 「主頁」頁籤：回文件主頁（收藏夾／磁碟／常用資料夾落地頁）。
                        if key == "主頁" {
                            app.doc.home = true;
                            app.doc.home_fav_open = None;
                            app.doc.tab = "all".into();
                            app.doc.active_group = None;
                            app.doc.rib_collapsed = false;
                            app.doc.doc_ribbon_tab = "常用".into();
                        }
                        // 照 deckcraft ribbon.rs::show：點「目前作用」的頁籤＝切換收合／展開；
                        // 點「別的」頁籤＝切過去並強制展開。雙擊也切換（見下方 double_clicked）。
                        else if !app.doc.home && app.doc.doc_ribbon_tab == *key {
                            app.doc.rib_collapsed = !app.doc.rib_collapsed;
                            // 收合／展開只改高度，不改清單來源；目前是哪一頁就留在哪一頁。
                            app.doc.tab = "all".into();
                            app.doc.active_group = None;
                        } else {
                            // 從主頁切到功能頁：離開落地頁、清掉主頁收藏過濾。
                            app.doc.home = false;
                            app.doc.home_fav_open = None;
                            // 切主標籤時收掉所有文件模式浮層，避免「壓縮」選項文字浮到其他標籤上。
                            app.doc.zip_panel_open = false;
                            app.doc.doc_set_open = false;
                            app.doc.search_open = false;
                            app.doc.doc_ribbon_tab = key.clone();
                            app.doc.rib_collapsed = false;
                            // 主功能頁籤只決定 ribbon 長相，不決定下方清單來源。
                            // 「收藏」頁也先看目前資料夾；只有點收藏磚／子標籤才進收藏過濾。
                            app.doc.tab = "all".into();
                            app.doc.active_group = None;
                        }
                    }
                    tx += tw + 2.0;
                }
            }

            // 使用者要求：右上角那串「N 張 · 已選 N」刪掉，標題列只留三顆窗鈕。
            {
                let d = 13.0f32;
                let gap = 7.0;
                let x0 = strip.max.x - 4.0 - (d * 3.0 + gap * 2.0);
                let cy = strip.center().y;
                let hit = |ui: &mut Ui, i: usize, id: &'static str| -> (Rect, bool, bool) {
                    let cx = x0 + d / 2.0 + i as f32 * (d + gap);
                    let r = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(d + 8.0));
                    let resp = ui.interact(r, egui::Id::new(id), Sense::click());
                    (r, resp.hovered(), resp.clicked())
                };
                let idle_red = Color32::from_rgb(0xFF, 0x5F, 0x57);
                let idle_y = Color32::from_rgb(0xFE, 0xBC, 0x2E);
                let idle_g = Color32::from_rgb(0x28, 0xC8, 0x40);
                {
                    let (r, hov, clk) = hit(ui, 2, "wbtn_close");
                    let c = r.center();
                    ui.painter().circle_filled(c, d / 2.0, if hov { crate::theme::darken(idle_red, 12) } else { idle_red });
                    ui.painter().circle_stroke(c, d / 2.0, Stroke::new(1.0_f32, Color32::from_black_alpha(if app.theme_light { 28 } else { 90 })));
                    if hov {
                        let gx = Color32::from_rgb(0x7A, 0x10, 0x0E);
                        ui.painter().line_segment([c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)], Stroke::new(crate::theme::BORDER_W, gx));
                        ui.painter().line_segment([c + Vec2::new(3.0, -3.0), c + Vec2::new(-3.0, 3.0)], Stroke::new(crate::theme::BORDER_W, gx));
                    }
                    // 窗控鈕是系統級動作：就算有新字窗／設置窗開著也要能按，
                    // 不再被 app.dialog 的 modal_open 鎖死（使用者回報三顆全失效）。
                    if clk { app.close_window(ctx); }
                }
                {
                    let (_r, hov, clk) = hit(ui, 0, "wbtn_min");
                    let c = Pos2::new(x0 + d / 2.0, cy);
                    ui.painter().circle_filled(c, d / 2.0, if hov { crate::theme::darken(idle_y, 12) } else { idle_y });
                    ui.painter().circle_stroke(c, d / 2.0, Stroke::new(1.0_f32, Color32::from_black_alpha(if app.theme_light { 28 } else { 90 })));
                    if hov {
                        ui.painter().line_segment([c + Vec2::new(-3.2, 0.0), c + Vec2::new(3.2, 0.0)], Stroke::new(crate::theme::BORDER_W, Color32::from_rgb(0x6B, 0x45, 0x00)));
                    }
                    if clk { app.minimize_window(ctx); }
                }
                {
                    let (_r, hov, clk) = hit(ui, 1, "wbtn_max");
                    let c = Pos2::new(x0 + d / 2.0 + (d + gap), cy);
                    ui.painter().circle_filled(c, d / 2.0, if hov { crate::theme::darken(idle_g, 12) } else { idle_g });
                    ui.painter().circle_stroke(c, d / 2.0, Stroke::new(1.0_f32, Color32::from_black_alpha(if app.theme_light { 28 } else { 90 })));
                    if hov {
                        let gx = Color32::from_rgb(0x0A, 0x4A, 0x16);
                        if maximized {
                            for (ox, oy) in [(-1.6, -1.6), (1.6, 1.6)] {
                                let q = c + Vec2::new(ox, oy);
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![q + Vec2::new(0.0, -2.6), q + Vec2::new(-2.6, 2.6), q + Vec2::new(2.6, 2.6)],
                                    gx, Stroke::NONE));
                            }
                        } else {
                            let a = c + Vec2::new(0.2, -3.4);
                            let b = c + Vec2::new(-3.4, 3.4);
                            let e = c + Vec2::new(3.4, 3.4);
                            ui.painter().add(egui::Shape::convex_polygon(vec![a, b, e], gx, Stroke::NONE));
                        }
                    }
                    if clk { app.toggle_maximize_window(ctx); }
                }
            }

            // ── 功能區 ──
            // 收藏／工作區子標籤列由 subband 畫在卡外；主磚列＋子標籤列合計仍對齊一般面板總高，不得再加高。
            // 隔離模式：功能區整塊不畫（高度已歸零），只留窗控條。
            if !isolated && !collapsed {
                let inner = Rect::from_min_max(
                    Pos2::new(body.min.x + 10.0, body.min.y + 2.0),
                    Pos2::new(body.max.x - 10.0, body.max.y));
                // 使用者要求：功能區右上那條搜尋列整個刪掉，功能區用滿整個寬度。
                // 換選項卡時整列分組從側面滑入＋淡入（craft 的 14px／200ms）
                let t = ctx.animate_bool_with_time(egui::Id::new(("rib_slide", cur.clone())), true, 0.2);
                if t < 1.0 { ctx.request_repaint(); }
                let slide = 14.0 * (1.0 - t);
                let a = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner.translate(Vec2::new(slide, 0.0))), |ui| {
                    ui.multiply_opacity(0.35 + 0.65 * t);
                    ribbon_body(ui, app, &rc, p, acts, inner.translate(Vec2::new(slide, 0.0)), body.max.y);
                });
                let _ = a;
                rib_view_pop(ctx, app, &rc);
                // F-19／F-74：子標籤光帶畫在白卡之後，避免被卡白蓋住；只在收藏／工作區葉顯示。
                if sub_on { rib_subband(ui, app, p, &rc, sub, p.accent); }
            }

        });

    // 地址欄前景浮層：整條固定在功能區下沿左側，不佔面板高度、不推擠主內容；
    // 漸隱由 addr_t 補間控制，中間麵包屑保留完整路徑長度並可橫向檢視。
    if addr_t > 0.02 && !on_home && !isolated {
        let y_off = addr_hot_y + 6.0 - sr0.min.y;
        egui::Area::new(egui::Id::new("addr_float_bar"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::Pos2::new(8.0, y_off))
            .show(ctx, |ui| {
                ui.multiply_opacity(addr_t);
                address_bar(ui, app, p, acts);
            });
    }
}



/// 大按鈕要用的短名（Office 的按鈕文字都很短）
fn rib_label(key: &str) -> &'static str {
    match key {
        "star" => "加入收藏", "p_kw" => "關鍵字面板", "p_kwb" => "關鍵字瀏覽",
        "thumb" => "縮圖設定", "sliders" => "設定",
        "db" => "縮圖庫", "trash" => "回收筒", "p_cull" => "選片",
        "p_collect" => "採集", "p_info" => "資訊",
        _ => "按鈕",
    }
}

fn rib_icon(key: &str) -> &'static str {
    match key {
        "star" => "star",
        "p_kw" => "kw", "p_kwb" => "kwb",
        "thumb" => "thumb", "sliders" => "sliders", "db" => "db",
        "trash" => "trash", "p_cull" => "cull", "p_collect" => "collect", "p_info" => "pinfo",
        _ => "kw",
    }
}

/// Office 式大按鈕＋原本的工具列動作
/// 設定窗「自訂工具列／工具列順序」真正生效：只回傳仍然有無限在 ribbon 上的按鍵，
/// 並照使用者排的順序回傳。已在設定裡取消勾選的鍵直接不顯示；移到葉籤的舊鍵（star／bm…）
/// 不再佔功能區，設定裡留著也不影響這裡。
fn rib_keys<'a>(app: &App, available: &'a [&'a str]) -> Vec<&'a str> {
    rib_keys_from(&app.cfg.toolbar_items, available)
}

fn rib_keys_from<'a>(items: &[String], available: &'a [&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for k in items {
        if let Some(key) = available.iter().find(|x| **x == k.as_str()) {
            if !out.contains(key) { out.push(key); }
        }
    }
    out
}

/// 關鍵字 Ribbon 葉的三顆按鈕：面板／瀏覽／資訊（擱置骨架）。
/// 設定窗勾選哪顆就畫哪顆，順序也跟 toolbars_items 走；死鍵 p_kt／p_ktree 不在其中。
const KW_RIB_KEYS: [&str; 3] = ["p_kw", "p_kwb", "p_info"];

/// 關鍵字子標籤「＋」的新名字：按現有名字找空號，不因刪過中間那顆而重名。
fn next_kw_sub_title(subs: &[(String, bool)]) -> String {
    let mut n = 1usize;
    loop {
        let name = format!("標籤{}", n);
        if !subs.iter().any(|(s, _)| s == &name) { return name; }
        n += 1;
    }
}

/// 文件模式內建主標籤定義。視圖按鈕在「主葉」功能區；「工具」只放一顆漢字磚，
/// 點進去視圖就消失，作者已要求移除，這裡不再回來。
fn doc_main_tab_defs() -> [(&'static str, &'static str); 6] {
    [
        ("主葉", "主頁"), ("壓縮", "壓縮"), ("暫存盤", "暫存盤"),
        ("分裝箱", "分裝箱"), ("會話", "會話"), ("採集", "採集"),
    ]
}

#[cfg(test)]
mod doc_main_tab_tests {
    use super::doc_main_tab_defs;
    use crate::ui::RIB_TABS;

    #[test]
    fn doc_main_tabs_keep_views_home_and_drop_tool() {
        let tabs = doc_main_tab_defs();
        assert!(tabs.iter().any(|(label, key)| *label == "主葉" && *key == "主頁"));
        assert!(tabs.iter().any(|(_, key)| *key == "採集"));
        assert!(!tabs.iter().any(|(_, key)| *key == "工具"));
    }

    #[test]
    fn image_mode_has_collect_main_tab() {
        assert!(RIB_TABS.iter().any(|(_, key)| *key == "collect"));
        assert!(!RIB_TABS.iter().any(|(_, key)| *key == "tool"));
    }
}

/// 文件模式新建收藏主標籤：從「收藏 1」開始找空號，不因 len+1 跳號或重名。
fn next_doc_fav_tab_name(existing: &[String]) -> String {
    let mut n = 1usize;
    loop {
        let name = format!("收藏 {}", n);
        if !existing.iter().any(|s| s == &name) { return name; }
        n += 1;
    }
}

fn rib_item(ui: &mut Ui, app: &mut App, rc: &Rib, _p: &Pal, acts: &mut Vec<Act>, key: &str) {
    let shown = match key {
        "p_kw" => crate::app::pnl_of(&app.cfg, "tags").dock != 0,
        "p_info" => crate::app::pnl_of(&app.cfg, "info").dock != 0,
        "p_cull" => matches!(app.dialog, crate::app::Dialog::Cull),
        "p_collect" => matches!(app.dialog, crate::app::Dialog::Collect),
        "trash" => matches!(app.tab().source, crate::app::Source::Trash),
        "db" => matches!(app.dialog, crate::app::Dialog::Settings) && app.set_page == 6,
        _ => false,
    };
    let r = rib_big(ui, rc, rib_icon(key), rib_label(key), shown);
    let rr = r.rect;
    let cl = r.clicked();
    // 關鍵字瀏覽器的首次引導：本來掛在已合併掉的那顆寫死按鈕上，移到這裡。
    if key == "p_kwb" {
        crate::ui::first_hint(ui.ctx(), r.clone(), "img_kw_browse",
            "開關鍵字瀏覽器，拖關鍵字到關鍵字磚",
            "第一次用：點關鍵字只會往下鑽，拖到關鍵字磚才打標；不會帶你換葉。");
    }
    let tip = match key {
        "star" => "把目前資料夾加入收藏夾",
        "p_kw" => "關鍵字面板",
        "p_kwb" => "關鍵字瀏覽器（拖關鍵字到磚上打標）",
        "thumb" => "縮圖：卡片說明、縮圖大小",
        "sliders" => "設定視窗：外觀、縮圖、面板、掃描…",
        "db" => "縮圖庫：設定 → 縮圖庫（每個資料夾一份、只存縮圖）",
        "trash" => "資源回收筒（刪除走回收筒，可再撿回）",
        "p_cull" => "選片：畫質評分、一鍵採納建議（只寫標記）",
        "p_collect" => "採集網圖：從公開帳號下載圖片與影片，入庫可追溯來源",
        "p_info" => "資訊面板（擱置保留骨架，可開來與關鍵字面板組合）",
        _ => "",
    };
    r.on_hover_text(tip);
    if !cl { return; }
    match key {
        "p_kw" => acts.push(Act::PanelToggle("tags".to_string())),
        // 「關鍵字瀏覽」過去誤接到關鍵字面板開關，等於點了跟「關鍵字面板」同一件事；
        // 正名為開啟關鍵字瀏覽器，與關鍵字葉的固定瀏覽鈕合併成同一落點。
        "p_kwb" => app.path_browse.open_keyword(),
        // p_kt「關鍵字工具（選單）」是死鍵：沒有選單實作，點了跟 p_kw 一樣只開面板。
        // 已從工具列清除，這裡不再保留假動作。
        "p_info" => acts.push(Act::PanelToggle("info".to_string())),
        "thumb" => {
            acts.push(Act::ThumbMenu(!app.thumb_menu));
            app.thumb_menu_pos = egui::Pos2::new((rr.min.x - 240.0).max(8.0), rr.max.y + 4.0);
        }
        "sliders" => acts.push(Act::Dialog(crate::app::Dialog::Settings)),
        "db" => { app.set_page = 6; acts.push(Act::Dialog(crate::app::Dialog::Settings)); }
        "trash" => acts.push(Act::TrashView),
        "p_cull" => acts.push(Act::Dialog(crate::app::Dialog::Cull)),
        "p_collect" => acts.push(Act::Dialog(crate::app::Dialog::Collect)),
        _ => {}
    }
}

// ---------- DeckCraft（storytold/deckcraft）式功能區佈局 ----------
// 白圓角卡片＋自動寬度分組＋橫向捲動；組名在分組下方、組間細線，
// 大按鈕（30px 圖示在上、1～2 行文字在下），小按鈕一行圖示＋文字。

/// 白色圓角卡片（Office/DeckCraft 的功能區底板），內容放不下時橫向捲動
fn rib_card(ui: &mut Ui, rc: &Rib, area: Rect, home_pin: bool, fav_ws: bool, sub_top: f32,
            card_top_offset: f32, acts: &mut Vec<Act>, mut add: impl FnMut(&mut Ui, &mut Vec<Act>)) {
    // v1.80：照 storytold（deckcraft 的 ribbon card／gridcraft 的 ribbon card）
    // 白卡浮在葉籤下方：r10、1px 細框、底下 1px 投影，內距左右 10、上下 5。
    // 展開／收起動畫過渡期傳入的 area 可能極矮，先把卡片高度夾正（max.y ≥ min.y），
    // 避免後續內邊距與 f32::clamp 因 min>max 直接 panic。
    let card_top_pad = if fav_ws { 1.0 } else { 3.0 };
    let card_bottom_pad = if fav_ws { 1.0 } else { 5.0 };
    let card_min_y = area.min.y + card_top_offset + card_top_pad;
    let card = Rect::from_min_max(
        Pos2::new(area.min.x + 8.0, card_min_y),
        Pos2::new(area.max.x - 8.0, (area.max.y - card_bottom_pad).max(card_min_y)));
    ui.painter().rect_filled(card.translate(Vec2::new(0.0, 1.0)), 10.0, rc.line);
    let shade = if rc.white.r() > 200 { Color32::from_rgba_unmultiplied(0, 0, 0, 18) }
                else { Color32::from_rgba_unmultiplied(0, 0, 0, 60) };
    ui.painter().rect_filled(card.translate(Vec2::new(0.0, 2.0)), 10.0, shade);
    ui.painter().rect_filled(card, 10.0, rc.white);
    let border = if rc.white.r() > 200 { Color32::from_rgba_unmultiplied(rc.line.r(), rc.line.g(), rc.line.b(), 170) } else { rc.line };
    ui.painter().rect_stroke(card, 10.0, Stroke::new(1.0_f32, border));
    // ribbon 工作區底線：所有停靠面板只能從這條線以下開始，不得侵入 ribbon。
    let wtop = card.max.y;
    ui.ctx().data_mut(|d| {
        // 直接寫本幀卡片下沿，不取歷史最大值——葉籤切換／收合／LUT 高度不同時要能即時退回去。
        d.insert_temp(egui::Id::new("rib_bottom"), wtop);
    });
    let inner_top = if fav_ws { 1.0 } else { 5.0 };
    let inner_bottom = if fav_ws { 1.0 } else { 6.0 };
    let inner_raw = Rect::from_min_max(
        Pos2::new(card.min.x + 10.0, card.min.y + inner_top),
        Pos2::new(card.max.x - 10.0, card.max.y - inner_bottom));
    let inner_max_y = inner_raw.max.y.max(inner_raw.min.y);
    let inner = Rect::from_min_max(inner_raw.min, Pos2::new(inner_raw.max.x, inner_max_y));
    // 收藏／工作區葉在卡內底部留給子標籤樹各行（行高隨可見層數）；磚排可用高＝卡內高 − 子帶高，兩者不重疊。
    let band_top = if fav_ws { sub_top.clamp(inner.min.y, inner.max.y) } else { inner.max.y };
    let tile_inner = Rect::from_min_max(inner.min, Pos2::new(inner.max.x, band_top));
    // 葉籤級固定首項（主葉鈕）：不隨分組橫向滾動、不參與溢出；窄窗優先保持可見。
    let lead_w = if home_pin { 58.0 } else { 0.0 };
    if home_pin {
        let lead_rect = Rect::from_min_max(inner.min, Pos2::new(inner.min.x + lead_w, inner.max.y));
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(lead_rect));
        lui.set_clip_rect(lead_rect.expand2(Vec2::new(0.0, 2.0)));
        lui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(1.0, 0.0);
            ui.add_space(4.0);
            rib_home_btn(ui, rc, acts);
        });
    }
    // 上一幀是否溢出：本幀底部先為自繪條保留 8px（出現時磚列整體上移，不壓子標籤帶與分隔線）；
    // 無溢出零占位、不畫死條。內建橫條設 AlwaysHidden，避免兩條並存。
    let metrics_id = egui::Id::new("rib_h_metrics");
    let prev_overflow: bool = ui.ctx().data(|d| d.get_temp::<bool>(metrics_id)).unwrap_or(false);
    let bar_h = if prev_overflow { 8.0 } else { 0.0 };
    let scroll_inner = Rect::from_min_max(
        Pos2::new(inner.min.x + lead_w, inner.min.y),
        Pos2::new(tile_inner.max.x, tile_inner.max.y - bar_h),
    );
    // 十二條口徑：撤銷行內 ⋯ 溢出收納——分組全量平鋪，超出走橫向 scroll_box，不畫 ⋯、不做溢出彈層。
    // A1／A2：收藏／工作區葉的磚是換行插槽式，走垂直捲動（三排以上卡內直捲）；
    // 其餘葉籤維持分組全量平鋪＋橫向 scroll_box。
    let fav_v = fav_ws;
    let axis = if fav_v { Axis::V } else { Axis::H };
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(scroll_inner));
    cui.set_clip_rect(inner.expand2(Vec2::new(0.0, 2.0)));
    let out = scroll_box(&mut cui, axis, "ribbon_group",
        ScrollOpts {
            max_w: Some(scroll_inner.width()),
            hide_bar: true,
            auto_shrink: [false, false],
            ..Default::default()
        },
        |ui| {
            ui.set_min_height(tile_inner.height());
            if fav_v {
                add(ui, acts);
            } else {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(1.0, 0.0);
                    ui.add_space(4.0);
                    add(ui, acts);
                    ui.add_space(6.0);
                });
            }
        });

    // 本幀溢出量入 temp，供下一幀決定留位高度（僅橫向條需要）。
    let overflow = !fav_v && out.content_size.x > out.viewport.width() + 0.5;
    ui.ctx().data_mut(|d| d.insert_temp(metrics_id, overflow));

    // 自繪 8px 橫條：溢出才畫；滑軌寬＝磚列可見寬，thumb 幾何由純函式 `scroll_thumb_geom` 給。
    // v2.1.0 使用者定案：全面火狐式溢出——不再畫底部細條，改由滾輪移動（步進見 scroll_box）。
    if false && overflow {
        let strip = Rect::from_min_max(
            Pos2::new(scroll_inner.min.x, scroll_inner.max.y),
            Pos2::new(tile_inner.max.x, tile_inner.max.y),
        );
        let (thumb_x, thumb_w, track_w) =
            scroll_thumb_geom(out.viewport.width(), out.content_size.x, out.offset.x);
        if thumb_w > 0.0 && strip.width() > 4.0 {
            let ip = ui.painter();
            // 滑軌：rc.line 原色低透明疊層；thumb：rc.weak 原色。不自創 hex、不改明暗。
            ip.rect_filled(strip, 4.0,
                Color32::from_rgba_unmultiplied(rc.line.r(), rc.line.g(), rc.line.b(), 26));
            let area_id = out.id;
            let thumb_rect = Rect::from_min_size(
                Pos2::new(strip.min.x + thumb_x, strip.center().y - 3.0),
                Vec2::new(thumb_w, 6.0),
            );
            let resp = ui.interact(thumb_rect, area_id.with("thumb"), Sense::drag());
            let grab_id = area_id.with("grab");
            let grab: Option<f32> = ui.ctx().data(|d| d.get_temp::<f32>(grab_id));
            if resp.drag_started() {
                if let Some(pt) = resp.interact_pointer_pos() {
                    // grab＝指標在 thumb 內的絕對橫向偏移（相對於視窗座標系）。
                    ui.ctx().data_mut(|d| d.insert_temp(grab_id, pt.x - thumb_rect.min.x));
                }
            }
            if resp.dragged() {
                if let Some(pt) = resp.interact_pointer_pos() {
                    let travel = (track_w - thumb_w).max(0.0);
                    let max_off = (out.content_size.x - out.viewport.width()).max(0.0);
                    let grab = grab.unwrap_or(0.0);
                    let new_tx = (pt.x - grab - strip.min.x).clamp(0.0, travel);
                    let new_off = if travel <= 0.0 { 0.0 } else { new_tx / travel * max_off };
                    // 按住 thumb 左右拖＝直接改 offset；拖曳期間磚列不跳頁。
                    set_h_offset(ui.ctx(), area_id, new_off);
                }
            }
            if resp.drag_stopped() {
                ui.ctx().data_mut(|d| d.remove_temp::<f32>(grab_id));
            }
            ip.rect_filled(thumb_rect, 3.0, rc.weak);
        }
    }
    // F-74：磚排與子標籤帶之間 1px 絹鼠分隔線，左右各縮 10px；帶底沿用卡白，不另鋪底色。
    if fav_ws && band_top < inner.max.y - 0.5 {
        ui.painter().hline(
            egui::Rangef::new(inner.min.x + 10.0, inner.max.x - 10.0),
            band_top + 0.5, Stroke::new(1.0_f32, rc.line));
    }
}

/// 一個分組：內容在上、組名置中在下、右緣一條細分隔線（寬度隨內容，照 Office）
fn rib_g(ui: &mut Ui, rc: &Rib, cap: &str, add: impl FnOnce(&mut Ui)) {
    // 十二條口徑：無行內溢出收納，分組全量渲染；不再走 inline／popup 兩遍跳過。
    let gap = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::new("rib_gap")).unwrap_or(8.0));
    ui.add_space(gap);
    let resp = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
        ui.set_min_height(RIB_BODY_H - 48.0);
        add(ui);
    }).response;
    let r = resp.rect;
    ui.painter().text(Pos2::new(r.center().x, r.max.y + 9.0), Align2::CENTER_CENTER,
        cap, FontId::proportional(10.5), rc.weak);
    // 分隔線只畫在內容高度內、上下各縮 2px（craft 的 group separator 就是這樣，
    // 不從卡片頂通到底，看起來才不會像表格）
    ui.painter().vline(r.max.x + 8.0, egui::Rangef::new(r.min.y + 2.0, r.max.y + 9.0),
        Stroke::new(1.0_f32, rc.line));
    // 把這一組的寬度記下來，下一幀用來算等距間隔
    ui.ctx().data_mut(|d| {
        let tab: String = d.get_temp(egui::Id::new("rib_w_tab")).unwrap_or_default();
        let nid = egui::Id::new(("rib_w", tab));
        let mut v: Vec<f32> = d.get_temp(nid).unwrap_or_default();
        v.push(r.width());
        d.insert_temp(nid, v);
    });
    ui.add_space(gap);
}


/// 彩色圖示：每個功能一個固定色（照 Office 的彩色圖示語言），不是黑白線稿
fn rib_tint(kind: &str) -> Color32 {
    match kind {
        "folder" | "folder_open" | "loc" => Color32::from_rgb(0xE8, 0xA2, 0x3C),
        "thumb" | "grid" | "fit" | "mason" | "plain" => Color32::from_rgb(0x4C, 0x8D, 0xD9),
        "list" => Color32::from_rgb(0x6E, 0x86, 0xB0),
        "detail" => Color32::from_rgb(0x5B, 0xA8, 0x55),
        "star_fill" | "fav" => Color32::from_rgb(0xD9, 0x8A, 0x1E),
        "kw" | "kwb" => Color32::from_rgb(0x2E, 0x9C, 0x9C),
        "delete" | "trash" => Color32::from_rgb(0xC0, 0x5A, 0x4D),

        "pinfo" | "info" => Color32::from_rgb(0x3E, 0x8B, 0xD1),
        "db" => Color32::from_rgb(0x7A, 0x9E, 0x3B),
        "sliders" => Color32::from_rgb(0x70, 0x70, 0x70),
        "cull" => Color32::from_rgb(0xE0, 0x7B, 0x39),
        "collect" => Color32::from_rgb(0x2E, 0x8B, 0x57),
        "fava" => Color32::from_rgb(0x8C, 0x6D, 0x46),
        "bm" => Color32::from_rgb(0xD6, 0x8A, 0x2E),
        _ => Color32::from_rgb(0x5A, 0x8F, 0xC8),
    }
}

/// 大按鈕的圖示：彩色圓角方塊底＋白色圖形（Office 的彩色圖示感）
fn rib_tile_icon(ui: &mut Ui, c: Pos2, kind: &str) {
    let r = Rect::from_center_size(c, Vec2::splat(26.0));
    ui.painter().rect_filled(r, 5.0, rib_tint(kind));
    if !crate::tbicons::draw(ui.painter(), c, kind, Color32::WHITE, 22.0) {
        emoji_or_glyph(ui.painter(), c, kind, Color32::WHITE, 20.0);
    }
}


/// 功能區按鈕的動畫回饋（照參考軟體：滑過淡入、按下壓暗，都是短促的 100ms 級過渡）
fn rib_press(ui: &Ui, resp: &Response, rc: &Rib, on: bool, radius: f32) -> f32 {
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && !on, 0.12);
    let pr = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on(), 0.06);
    if on {
        ui.painter().rect_filled(resp.rect, radius, rc.hover);
        ui.painter().rect_stroke(resp.rect, radius, Stroke::new(1.0_f32, rc.line));
    } else if hov > 0.0 {
        let a = (hov * 0.75 * 255.0).clamp(0.0, 255.0) as u8;
        ui.painter().rect_filled(resp.rect, radius,
            Color32::from_rgba_unmultiplied(rc.hover.r(), rc.hover.g(), rc.hover.b(), a));
    }
    if pr > 0.0 {
        ui.painter().rect_filled(resp.rect, radius, Color32::from_black_alpha((pr * 20.0) as u8));
    }
    pr
}

/// 緊湊按鈕：圖示在上、短文字在下，寬度固定，不隨文字撐開。
fn rib_compact_btn(ui: &mut Ui, rc: &Rib, icon: &str, label: &str, on: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(44.0, 58.0), Sense::click());
    let press = rib_press(ui, &resp, rc, on, 4.0);
    let c = Pos2::new(r.center().x, r.min.y + 18.0 - press * 1.0);
    rib_tile_icon(ui, c, icon);
    ui.painter().text(
        Pos2::new(r.center().x, r.max.y - 12.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.0),
        rc.ink,
    );
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// 大按鈕（自動寬度）：30px 圖示在上、1～2 行文字在下
fn rib_bigw(ui: &mut Ui, rc: &Rib, icon: &str, label: &str, on: bool) -> Response {
    let font = FontId::proportional(10.5);
    let lines = label.split('\n').map(|s| s.to_string()).collect::<Vec<_>>();
    let tw = lines.iter()
        .map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), rc.ink).size().x)
        .fold(0.0f32, f32::max);
    let (r, resp) = ui.allocate_exact_size(Vec2::new((tw + 12.0).max(44.0), 58.0), Sense::click());
    let press = rib_press(ui, &resp, rc, on, 4.0);
    let c = Pos2::new(r.center().x, r.min.y + 18.0 - press * 1.0);
    rib_tile_icon(ui, c, icon);
    let mut y = r.max.y - 4.0 - lines.len() as f32 * 12.0;
    for l in &lines {
        ui.painter().text(Pos2::new(r.center().x, y), Align2::CENTER_TOP,
            l.clone(), font.clone(), rc.ink);
        y += 12.0;
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// ribbon 最左固定主葉鈕（僅 plain/grid/fit/mason 四葉）：44×44，房子＋下方「主葉」小字；
/// 與地址欄房子鍵共用 `Act::Home` 動作；葉籤級固定項，不隨分組滾動、不參與溢出。
fn rib_home_btn(ui: &mut Ui, rc: &Rib, acts: &mut Vec<Act>) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(44.0, 44.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 4.0, rc.hover); }
    let col = rc.ink;
    let c = Pos2::new(r.center().x, r.min.y + 16.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![Pos2::new(c.x - 7.0, c.y + 0.5), Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x + 7.0, c.y + 0.5)],
        col, Stroke::NONE));
    ui.painter().rect_filled(Rect::from_min_max(Pos2::new(c.x - 5.0, c.y + 1.0), Pos2::new(c.x + 5.0, c.y + 6.5)), 1.0, col);
    ui.painter().text(Pos2::new(r.center().x, r.max.y - 4.0), Align2::CENTER_TOP,
        "主葉", FontId::proportional(10.5), rc.ink);
    if resp.clicked() { acts.push(Act::Home); }
    resp.on_hover_text("回主葉");
    // 與右側第一個分組之間一條 1 px 豎分隔線（不佔分組名、不算某分組）。
    ui.painter().vline(r.max.x + 8.0, egui::Rangef::new(r.min.y + 2.0, r.max.y - 2.0),
        Stroke::new(1.0_f32, rc.line));
}


/// 四個縮圖視圖的浮動設定窗：完全照 PicRand（SANS41478/Picrand）的 SettingsPanel.vue——
/// 每列＝左標籤（56）│ 中間滿寬滑桿 │ 右邊數值（「4列」「3px」「10px」這種寫法），
/// 陰影是三檔下拉（无／轻微／立体 → none／light／heavy），
/// 瀑布流那張卡就是 PicRand 的「列數／圖片圓角／圖片間距／陰影」四列。
fn rib_view_pop(ctx: &egui::Context, app: &mut App, rc: &Rib) {
    if !app.view_pop { return; }
    let rt = ribbon_tab(app);
    // 合併主標籤後，浮動設定窗依「目前排法」切換，不能再用主標籤鍵判斷。
    let tab = if rt == "view" { app.cfg.view.clone() } else { rt };
    let title = match tab.as_str() {
        "plain" => "普通設置", "grid" => "網格設置", "fit" => "自適應設置", "fav" => "收藏設置", _ => "瀑布流設置",
    };
    let mut open = true;
    let area = egui::Area::new(egui::Id::new("rib_view_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.view_pop_pos)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(rc.white)
                .rounding(egui::Rounding::same(9.0))
                .stroke(Stroke::new(1.0_f32, rc.line))
                .shadow(crate::theme::no_shadow())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    // 卡片內寬固定 316：左標籤 56 │ 滑桿 186 │ 右數值 58，間距 8 ── 剛好 316。
                    // 之前用 ui.available_width() 算滑桿寬，Area 第一幀寬度還沒定，
                    // 滑桿就被壓成一顆小圓點（實機截圖就是三顆點），所以改成寫死幾何。
                    const CARD_W: f32 = 316.0;
                    const LBL_W: f32 = 56.0;
                    const VAL_W: f32 = 58.0;
                    const GAP: f32 = 8.0;
                    const TRACK_W: f32 = CARD_W - LBL_W - VAL_W - GAP * 2.0;
                    ui.set_width(CARD_W);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).size(13.0).color(rc.ink).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("×").clicked() { open = false; }
                        });
                    });
                    ui.add_space(4.0);
                    let y = ui.cursor().min.y;
                    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0_f32, rc.line));
                    ui.add_space(7.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let row = |ui: &mut Ui, label: &str, v: &mut f32, lo: f32, hi: f32, unit: &str| -> bool {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = GAP;
                            ui.allocate_ui_with_layout(Vec2::new(LBL_W, 22.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(label).size(11.5).color(rc.weak));
                            });
                            // 滑桿軌道用 rc.line／描邊色自繪色彩：主題預設的 inactive.bg_fill
                            // 在這張白卡上幾乎等於白色，實機看起來只剩一顆圓點、沒有軌道。
                            let vis = ui.visuals_mut();
                            vis.widgets.inactive.bg_fill = rc.line;
                            vis.widgets.hovered.bg_fill = rc.hover;
                            vis.widgets.active.bg_fill = rc.hover;
                            vis.widgets.inactive.fg_stroke = Stroke::new(1.4_f32, rc.ink);
                            vis.widgets.hovered.fg_stroke = Stroke::new(1.8_f32, rc.ink);
                            vis.widgets.active.fg_stroke = Stroke::new(1.8_f32, rc.ink);
                            ui.spacing_mut().slider_width = TRACK_W;
                            let r = ui.add(egui::Slider::new(v, lo..=hi).show_value(false).fixed_decimals(0));
                            ui.allocate_ui_with_layout(Vec2::new(VAL_W, 22.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(format!("{:.0}{}", v, unit)).size(11.0).color(rc.ink));
                            });
                            r.changed()
                        }).inner
                    };
                    // 陰影：PicRand 的三檔下拉（全視圖共用同一組 thumb_shadow），寬度與滑桿同欄
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        ui.allocate_ui_with_layout(Vec2::new(LBL_W, 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("陰影").size(11.5).color(rc.weak));
                        });
                        let cur = match app.cfg.thumb_shadow.as_str() { "none" => "无", "light" => "轻微", _ => "立体" };
                        egui::ComboBox::from_id_salt("rib_shadow_preset")
                            .selected_text(cur)
                            .width(TRACK_W + VAL_W + GAP)
                            .show_ui(ui, |ui| {
                                for (lab, v) in [("无", "none"), ("轻微", "light"), ("立体", "heavy")] {
                                    if ui.selectable_label(cur == lab, lab).clicked() {
                                        app.cfg.thumb_shadow = v.to_string(); app.mark_cfg_dirty();
                                    }
                                }
                            });
                    });
                    if tab == "fav" {
                        // F-23：主頁磚大小 88–176，步進 1，寫 cfg.home_tile。
                        let mut t = app.cfg.home_tile.clamp(88.0, 176.0);
                        if row(ui, "磚大小", &mut t, 88.0, 176.0, "px") { app.cfg.home_tile = t; app.mark_cfg_dirty(); }
                    } else if tab == "plain" {
                        let mut ss = app.cfg.plain_shadow.clamp(0.0, 30.0);
                        if row(ui, "深淺", &mut ss, 0.0, 30.0, "px") { app.cfg.plain_shadow = ss; app.mark_cfg_dirty(); }
                        let mut v = app.cfg.thumb_size.clamp(96.0, 320.0);
                        if row(ui, "圖片大小", &mut v, 96.0, 320.0, "px") { app.cfg.thumb_size = v; app.mark_cfg_dirty(); }
                    } else if tab == "grid" {
                        let mut v = app.cfg.grid_size.clamp(100.0, 600.0);
                        if row(ui, "格子大小", &mut v, 100.0, 600.0, "px") { app.cfg.grid_size = v; app.mark_cfg_dirty(); }
                        let mut rr = app.cfg.thumb_radius.clamp(0.0, 28.0);
                        if row(ui, "圖片圓角", &mut rr, 0.0, 28.0, "px") { app.cfg.thumb_radius = rr; app.mark_cfg_dirty(); }
                        // PicRand 的 --pic-gap（SettingsPanel.vue：滑桿 4..40）
                        let mut gp = app.cfg.grid_gap.clamp(4.0, 40.0);
                        if row(ui, "圖片間距", &mut gp, 4.0, 40.0, "px") { app.cfg.grid_gap = gp; app.mark_cfg_dirty(); }
                    } else if tab == "fit" {
                        let mut v = app.cfg.thumb_size.clamp(96.0, 320.0);
                        if row(ui, "圖片大小", &mut v, 96.0, 320.0, "px") { app.cfg.thumb_size = v; app.mark_cfg_dirty(); }
                        let mut rr = app.cfg.thumb_radius.clamp(0.0, 28.0);
                        if row(ui, "圖片圓角", &mut rr, 0.0, 28.0, "px") { app.cfg.thumb_radius = rr; app.mark_cfg_dirty(); }
                        let mut gp = app.cfg.fit_gap.clamp(4.0, 40.0);
                        if row(ui, "圖片間距", &mut gp, 4.0, 40.0, "px") { app.cfg.fit_gap = gp; app.mark_cfg_dirty(); }
                    } else {
                        // 瀑布流：完全照 PicRand 的四列（列數／圖片圓角／圖片間距／陰影）
                        let mut cols = if app.cfg.mason_cols < 2 { 4.0f32 } else { app.cfg.mason_cols as f32 };
                        if row(ui, "列數", &mut cols, 2.0, 8.0, "列") { app.cfg.mason_cols = cols as u8; app.mark_cfg_dirty(); }
                        let mut rr = app.cfg.thumb_radius.clamp(0.0, 28.0);
                        if row(ui, "圖片圓角", &mut rr, 0.0, 28.0, "px") { app.cfg.thumb_radius = rr; app.mark_cfg_dirty(); }
                        let mut gp = app.cfg.thumb_gap.clamp(4.0, 40.0);
                        if row(ui, "圖片間距", &mut gp, 4.0, 40.0, "px") { app.cfg.thumb_gap = gp; app.mark_cfg_dirty(); }
                    }
                });
        });
    let rect = area.response.rect;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { open = false; }
    // BUG-1：開窗那一幀的 pointer press 不參與「點外面關窗」；守衛只守一次，之後 outside press 照常關。
    if app.view_pop_guard {
        app.view_pop_guard = false;
    } else if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(q) = ctx.input(|i| i.pointer.interact_pos()) {
            if !rect.expand(4.0).contains(q) { open = false; }
        }
    }
    if !open { app.view_pop = false; }
}

/// F-86：頁籤列尾端與子標帶共用的 24×24「＋」方塊：r5、1px 絹鼠框、墨「＋」13pt、零文字。
/// enabled=false 時灰置、不回應點擊；hover 用既有 rc.hover，不新造色。
fn plus_tile(ui: &mut Ui, rc: &Rib, rect: Rect, id: egui::Id, enabled: bool) -> Response {
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    if resp.hovered() && enabled {
        ui.painter().rect_filled(rect.shrink2(Vec2::new(1.0, 1.0)), 5.0, rc.hover);
    }
    // C：純「＋」方塊：不帶字、無 tooltip、無外框線；命中區 24×24。
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, "＋",
        FontId::proportional(13.0), if enabled { crate::theme::F60_SUB } else { rc.weak });
    resp
}

/// F-19：二級子標籤光帶（34px）。只列當前葉的子標籤晶片＋尾部純「＋」方塊；
/// 純點擊切換，不做右鍵／改名／刪除／徽章；拖資料夾進帶子仍走收藏夾落點，不生子標籤。
fn rib_subband(ui: &mut Ui, app: &mut App, p: &Pal, rc: &Rib, sub: Rect, accent: Color32) {
    let right_edge = sub.max.x - 10.0;
    let plus_size = 24.0;
    let cy = sub.center().y;
    // 固定「＋」先在父 Ui 畫與命中，不進下面的橫滾裁剪子 Ui，避免被晶片層／裁剪線蓋住。
    let plus_rect = Rect::from_min_size(Pos2::new(right_edge - plus_size, cy - plus_size / 2.0), Vec2::splat(plus_size));
    let presp = plus_tile(ui, rc, plus_rect, egui::Id::new("subtab_add"), true);
    // 橫向平鋪可滾：晶片裁剪到子標籤條可視區（右側已留固定「＋」區），超出左右的晶片不畫到條外、不蓋住「＋」。
    let clip_sub = Rect::from_min_max(Pos2::new(sub.min.x, sub.min.y),
        Pos2::new(right_edge - plus_size - 4.0, sub.max.y));
    let mut clip_ui = ui.new_child(egui::UiBuilder::new().max_rect(clip_sub));
    clip_ui.set_clip_rect(clip_sub);
    let ui = &mut clip_ui;
    let ribbon = app.cfg.ribbon.clone();
    // 二級光帶永遠列「當前頂層葉」的同輩子標籤：ct{i} 沿 custom_sub 向上走到根，
    // 不隨選中子標籤掉到它自己的子輩（兩級模型不設三級）。
    let is_root = |v: usize| v == usize::MAX || v == crate::app::FAV_PARENT || v == crate::app::FAV_KIDS;
    // 子標籤帶固定列「當前葉所處的那一層」，點帶上的哪一張只換選中、不換層：
    // 以前從當前葉一路往上走到根，點「工作區 6」後帶會改成列它的子類（子類 1／子類 10），
    // 使用者看起來就是「點工作區 6，面板卻跳到別處」。現在：
    //   點在帶上的子標籤 → 帶＝它父層的直系子標籤（同輩原地不動，只換高亮）；
    //   點頂部主標籤（頂層工作區）→ 帶＝這張工作區自己的子類（進去才展開一層）。
    let parent: usize = match ribbon.strip_prefix("ct").and_then(|n| n.parse::<usize>().ok()) {
        Some(i) => match app.cfg.custom_sub.get(i).copied() {
            // 父層是某張工作區（兩級以下）→ 帶列父層的直系子標籤：同輩原地不動，只換高亮。
            Some(par) if !is_root(par) => par,
            // 父層是頂層工作區哨兵＝自己就是頂部主標籤 → 帶列它自己的子類（進去才展開一層）。
            Some(par) if par == crate::app::FAV_PARENT => i,
            // 父層是收藏的子標籤群（MAX／FAV_KIDS）→ 帶仍留在收藏那一層，點哪張只換選中。
            _ => usize::MAX,
        },
        // 收藏葉的子標籤帶＝舊存檔的 MAX 群（收藏的子標籤）＋ 新加的 FAV_KIDS 群。
        None => usize::MAX,
    };
    let kids: Vec<usize> = (0..app.cfg.custom_tabs.len())
        .filter(|&j| match app.cfg.custom_sub.get(j).copied() {
            Some(p) if parent == usize::MAX => p == usize::MAX || p == crate::app::FAV_KIDS,
            Some(p) => p == parent,
            None => false,
        })
        .collect();
    // 同名去重：舊存檔裡曾同時存在「收藏的子標籤群」與「新建群」，兩邊都叫「工作區 N」，
    // 子標籤帶就會出現兩顆同名晶片（使用者回報的 bug）。這裡只顯示第一顆，資料不動。
    let mut seen: Vec<String> = Vec::new();
    let kids: Vec<usize> = kids.into_iter().filter(|&j| {
        let nm = app.cfg.custom_tabs.get(j).cloned().unwrap_or_default();
        if seen.iter().any(|s| s.eq_ignore_ascii_case(nm.trim())) { return false; }
        seen.push(nm);
        true
    }).collect();
    let subs: Vec<(String, String, f32)> = kids.iter().map(|&j| {
        let label = app.cfg.custom_tabs[j].clone();
        let key = format!("ct{j}");
        let g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), rc.ink);
        (label, key, g.size().x + 20.0)
    }).collect();
    let chip_h = 24.0;
    let gap = 8.0f32;
    let sub_widths: Vec<f32> = subs.iter().map(|(_, _, w)| *w).collect();
    let total_w = sub_widths.iter().sum::<f32>() + gap * sub_widths.len().saturating_sub(1) as f32;
    // 尾部「＋」固定在條尾，橫向可見寬要先預留它的位置。
    let avail_sub = right_edge - plus_size - 4.0 - (sub.min.x + 10.0);
    let max_off = (total_w - avail_sub).max(0.0);
    // 火狐式溢出：不縮字、不截斷、不出 » 清單；晶片全部平鋪，放不下的靠滾輪一格格推進來。
    let id_swheel = egui::Id::new("rib_subtabs_wheel");
    let off: f32 = {
        let mut v: f32 = ui.ctx().data(|d| d.get_temp(id_swheel).unwrap_or(0.0));
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if ui.rect_contains_pointer(sub) && wheel.abs() > 0.1 {
            v -= wheel.signum() * 96.0;
        }
        // 視窗尺寸改變 → max_off 每幀重算，偏移也每幀夾回；溢出永遠靠滾輪到達。
        v = v.clamp(0.0, max_off);
        ui.ctx().data_mut(|d| d.insert_temp(id_swheel, v));
        v
    };
    let mut x = sub.min.x + 10.0 - off;
    let mut sub_rects: Vec<(Rect, usize)> = Vec::new();
    for (idx, (label, key, w)) in subs.iter().enumerate() {
        let on = ribbon == *key;
        let r = Rect::from_min_size(Pos2::new(x, cy - chip_h / 2.0), Vec2::new(*w, chip_h));
        let resp = ui.interact(r, egui::Id::new(("subtab_chip", key)), Sense::click_and_drag());
        sub_rects.push((r, kids[idx]));
        // 子標籤拖曳排序：起手記憶（6px 門檻在迴圈後判定）。
        // 同頂層：按住期間每幀都 is_pointer_button_down_on，起手點只能記一次，
        // 否則被目前座標覆蓋，門檻永遠不到。
        if resp.is_pointer_button_down_on() {
            let press_id0 = egui::Id::new("subtab_press");
            let existing: Option<(usize, Pos2)> = ui.ctx().data(|d| d.get_temp(press_id0));
            let fresh = existing.as_ref().map(|(j, _)| *j != kids[idx]).unwrap_or(true);
            if fresh {
                if let Some(q) = resp.interact_pointer_pos() {
                    ui.ctx().data_mut(|d| d.insert_temp(press_id0, (kids[idx], q)));
                }
            }
        }
        if resp.hovered() {
            ui.painter().rect_filled(r.shrink2(Vec2::new(1.0, 1.0)), 5.0, rc.hover);
        }
        if on {
            ui.painter().rect_stroke(r.shrink2(Vec2::new(1.0, 1.0)), 5.0, Stroke::new(1.5_f32, accent));
        }
        let gshow = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), rc.ink);
        ui.painter().galley(r.center() - gshow.size() / 2.0, gshow, rc.ink);
        if resp.clicked() {
            app.bm_switch_tab(key);
        }
        // 子標籤右鍵：開 win11 式選單（改名／關閉）：共用資料，舊版同步可見。
        if resp.secondary_clicked() {
            let now = ui.ctx().input(|i| i.time);
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new("sub_ctx"),
                    (kids[idx], parent, r.min.x, r.max.y));
                d.insert_temp(egui::Id::new("sub_ctx_t"), now);
            });
        }
        x += w + gap;
    }
    // 子標籤拖曳排序（6px 起手）：放開落在哪一張就移到它的位置。只在同一父層內重排。
    {
        let press_id = egui::Id::new("subtab_press");
        let q_now = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        let released = ui.ctx().input(|i| i.pointer.any_released());
        if app.subtab_drag.is_none() {
            let press: Option<(usize, Pos2)> = ui.ctx().data(|d| d.get_temp(press_id));
            if let (Some((from, origin)), Some(q)) = (press, q_now) {
                if (q - origin).length() >= 6.0 { app.subtab_drag = Some(from); }
            }
            if released { ui.ctx().data_mut(|d| d.remove_temp::<(usize, Pos2)>(press_id)); }
        }
        if let Some(from) = app.subtab_drag {
            if let Some(q) = q_now {
                // 拖曳回饋：指標所在的晶片描邊。
                for (r, j) in sub_rects.iter() {
                    if *j == from { continue; }
                    let same_parent = app.cfg.custom_sub.get(from).copied() == app.cfg.custom_sub.get(*j).copied();
                    if same_parent && r.contains(q) {
                        ui.painter().rect_stroke(*r, 5.0, Stroke::new(2.0_f32, accent));
                    }
                }
                if released {
                    let to = sub_rects.iter()
                        .find(|(r, j)| *j != from
                            && app.cfg.custom_sub.get(from).copied() == app.cfg.custom_sub.get(*j).copied()
                            && r.contains(q))
                        .map(|(_, j)| *j);
                    if let Some(tj) = to {
                        app.reorder_tab(&format!("ct{}", from), &format!("ct{}", tj));
                    }
                    app.subtab_drag = None;
                    ui.ctx().data_mut(|d| d.remove_temp::<(usize, Pos2)>(press_id));
                }
            } else {
                app.subtab_drag = None;
            }
        }
    }
    // 子標籤右鍵選單（win11 式）：重新命名／關閉／關閉空白標籤。改名走共用 tab_rename_* 就地框。
    {
        let sc: Option<(usize, usize, f32, f32)> = ui.ctx().data(|d| d.get_temp(egui::Id::new("sub_ctx")));
        let opened: f64 = ui.ctx().data(|d| d.get_temp(egui::Id::new("sub_ctx_t"))).unwrap_or(0.0);
        if let Some((j, _parent, sx, sy)) = sc {
            let mut act: u8 = 0; // 1=改名 2=關閉 3=關閉空白標籤
            let shown = egui::Area::new(egui::Id::new("sub_ctx_area"))
                .order(egui::Order::Tooltip).fixed_pos(Pos2::new(sx, sy))
                .show(ui.ctx(), |u2| {
                    egui::Frame::none().fill(rc.white)
                        .stroke(Stroke::new(1.0_f32, rc.line))
                        .rounding(egui::Rounding::same(9.0))
                        .shadow(crate::theme::no_shadow())
                        .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                        .show(u2, |u2| {
                            u2.set_width(150.0);
                            if w11_row(u2, p, Some("rename"), "重新命名", "", false, true) { act = 1; }
                            if w11_row(u2, p, Some("close"), "關閉", "", false, true) { act = 2; }
                            if w11_row(u2, p, Some("broom"), "關閉空白標籤", "", false, true) { act = 3; }
                        });
                });
            let mrect = shown.response.rect.expand(4.0);
            let now = ui.ctx().input(|i| i.time);
            let clicked_out = ui.ctx().input(|i| {
                i.pointer.any_click() && i.pointer.interact_pos()
                    .map(|q| !mrect.contains(q)).unwrap_or(false)
            });
            let close = act != 0 || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
                || (clicked_out && now - opened > 0.25);
            if close {
                ui.ctx().data_mut(|d| {
                    d.remove_temp::<(usize, usize, f32, f32)>(egui::Id::new("sub_ctx"));
                    d.remove_temp::<f64>(egui::Id::new("sub_ctx_t"));
                });
            }
            if act == 1 {
                let name = app.cfg.custom_tabs.get(j).cloned().unwrap_or_default();
                let rr = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(90.0, 26.0));
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("tab_rename_i"), j);
                    d.insert_temp(egui::Id::new("tab_rename_t"), name);
                    d.insert_temp(egui::Id::new("tab_rename_r"), [rr.min.x, rr.min.y, rr.max.x, rr.max.y]);
                    d.insert_temp(egui::Id::new("tab_rename_fav"), false);
                });
            } else if act == 2 {
                let was_cur = ribbon_tab(app) == format!("ct{}", j);
                app.bm_close_tab(j);
                if was_cur { app.bm_switch_tab(crate::app::TAB_FAV); }
            } else if act == 3 {
                let n = app.close_empty_tabs();
                app.toast = Some((if n > 0 {
                    format!("已關閉 {} 張空白標籤", n)
                } else { "沒有空白標籤".into() }, 0.0));
            }
        }
    }
    if presp.clicked() {
        if let Ok(i) = app.add_subtab(parent) {
            app.bm_switch_tab(&format!("ct{i}"));
        }
    }
}


/// 排序更多彈窗：主區已放常用排序欄與升降序，這裡只列出其餘排序方式。
fn rib_sort_popup(
    ui: &mut Ui,
    app: &mut App,
    acts: &mut Vec<Act>,
    id: egui::Id,
    resp: egui::Response,
    primary: &[crate::app::Sort],
) {
    if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    egui::popup::popup_below_widget(ui, id, &resp,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(190.0);
            for (lab, s) in crate::app::Sort::list() {
                if primary.contains(s) { continue; }
                if ui.selectable_label(app.sort == *s, *lab).clicked() {
                    acts.push(Act::Sort(*s));
                }
            }
        });
}

/// 單一篩選類型控制項：0 色彩／1 評分／2 格式／3 尺寸／4 檔案大小／5 日期／6 其他。
fn filter_cat_body(ui: &mut Ui, app: &mut App, cat: u8, changed: &mut bool) {
    match cat {
                0 => {
                    for (lab, c) in [
                        ("紅", crate::model::ColorLabel::Red),
                        ("橙", crate::model::ColorLabel::Orange),
                        ("黃", crate::model::ColorLabel::Yellow),
                        ("綠", crate::model::ColorLabel::Green),
                        ("藍", crate::model::ColorLabel::Blue),
                        ("紫", crate::model::ColorLabel::Purple),
                    ] {
                        let on = app.filter.colors.contains(&c);
                        if ui.selectable_label(on, lab).clicked() {
                            if on { app.filter.colors.retain(|x| *x != c); } else { app.filter.colors.push(c); }
                            *changed = true;
                        }
                    }
                }
                1 => {
                    if ui.selectable_label(app.filter.min_stars == 0, "全部").clicked() && app.filter.min_stars != 0 {
                        app.filter.min_stars = 0; *changed = true;
                    }
                    for s in 1..=5u8 {
                        let lab = format!("★{}", s);
                        if ui.selectable_label(app.filter.min_stars == s, lab).clicked() {
                            app.filter.min_stars = if app.filter.min_stars == s { 0 } else { s };
                            *changed = true;
                        }
                    }
                }
                2 => {
                    for (lab, e) in [("JPG", "jpg"), ("PNG", "png"), ("TIFF", "tif"), ("RAW", "raw")] {
                        let on = app.filter.exts.iter().any(|x| x == e);
                        if ui.selectable_label(on, lab).clicked() {
                            if on { app.filter.exts.retain(|x| x != e); } else { app.filter.exts.push(e.to_string()); }
                            *changed = true;
                        }
                    }
                }
                3 => {
                    for (lab, b) in [("大", 1u8), ("中", 2), ("小", 3)] {
                        if ui.selectable_label(app.filter.size_bucket == b, lab).clicked() {
                            app.filter.size_bucket = if app.filter.size_bucket == b { 0 } else { b };
                            *changed = true;
                        }
                    }
                }
                4 => {
                    for (lab, b) in [(">10MB", 1u8), ("1–10MB", 2), ("<1MB", 3)] {
                        if ui.selectable_label(app.filter.file_bucket == b, lab).clicked() {
                            app.filter.file_bucket = if app.filter.file_bucket == b { 0 } else { b };
                            *changed = true;
                        }
                    }
                }
                5 => {
                    for (lab, b) in [("今天", 1u8), ("本週", 2), ("本月", 3), ("今年", 4)] {
                        if ui.selectable_label(app.filter.date_range == b, lab).clicked() {
                            app.filter.date_range = if app.filter.date_range == b { 0 } else { b };
                            *changed = true;
                        }
                    }
                }
                _ => {
                    if ui.selectable_label(app.filter.tagged, "已標記").clicked() { app.filter.tagged = !app.filter.tagged; *changed = true; }
                    if ui.selectable_label(app.filter.untagged, "未標記").clicked() { app.filter.untagged = !app.filter.untagged; *changed = true; }
                    if ui.selectable_label(app.filter.unrated, "未評分").clicked() { app.filter.unrated = !app.filter.unrated; *changed = true; }
                    if ui.selectable_label(app.filter.no_color, "未上色").clicked() { app.filter.no_color = !app.filter.no_color; *changed = true; }
                }
            }
}

/// 單一主區篩選類型對話框。
fn rib_filter_popup(ui: &mut Ui, app: &mut App, acts: &mut Vec<Act>, id: egui::Id, resp: egui::Response, cat: u8) {
    if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    egui::popup::popup_below_widget(ui, id, &resp,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(180.0);
            let mut changed = false;
            filter_cat_body(ui, app, cat, &mut changed);
            ui.separator();
            if ui.button("清除篩選").clicked() {
                app.filter = crate::model::Filter::default();
                changed = true;
            }
            if changed { acts.push(Act::Filter(app.filter.clone())); }
        });
}

/// 其餘篩選類型集中在更多彈窗：尺寸／日期／其他。
fn rib_filter_more_popup(ui: &mut Ui, app: &mut App, acts: &mut Vec<Act>, id: egui::Id, resp: egui::Response) {
    if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    egui::popup::popup_below_widget(ui, id, &resp,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(200.0);
            let mut changed = false;
            for (title, cat) in [("尺寸", 3u8), ("日期", 5u8), ("其他", 6u8)] {
                ui.label(egui::RichText::new(title).size(12.0).strong());
                filter_cat_body(ui, app, cat, &mut changed);
                ui.separator();
            }
            if ui.button("清除篩選").clicked() {
                app.filter = crate::model::Filter::default();
                changed = true;
            }
            if changed { acts.push(Act::Filter(app.filter.clone())); }
        });
}

fn ribbon_body(ui: &mut Ui, app: &mut App, rc: &Rib, p: &Pal, acts: &mut Vec<Act>, area: Rect, sub_top: f32) {
    let tab = ribbon_tab(app);
    {
        let prev: Vec<f32> = ui.ctx().data(|d| d.get_temp(egui::Id::new(("rib_w", tab.clone()))).unwrap_or_default());
        let avail = (area.width() - 16.0).max(200.0);
        let gap = if prev.is_empty() {
            10.0
        } else {
            ((avail - prev.iter().sum::<f32>()) / (prev.len() as f32 + 1.0)).clamp(4.0, 22.0)
        };
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::new("rib_gap"), gap);
            d.insert_temp(egui::Id::new("rib_w_tab"), tab.clone());
            d.insert_temp(egui::Id::new(("rib_w", tab.clone())), Vec::<f32>::new());
        });
    }
    // 收藏功能區＝拖放目標（跟收藏欄一模一樣）：把任何檔案／資料夾拖進來放開就加入收藏夾。
    // 自訂工作區也吃這一套：每一張工作區就是同一份收藏系統的另一個入口，
    // 名字只存在設定裡，不會動到收藏資料。
    // 收藏／自訂工作區：白卡磚排（夾磚＋新建格＋「全部 N」chip），橫向 scroll_box。
    let fav_ws = tab == "fav" || tab.starts_with("ct");
    let lut_ws = tab.starts_with("lut") && app.lut.edit.is_some();
    // LUT 分類晶片先排在白卡上方帶內；白卡本體只留縮圖列，不被晶片列擠高。
    let lut_top_offset = if lut_ws { LUT_CHIP_H } else { 0.0 };
    let lut_page = if lut_ws {
        let chip_area = Rect::from_min_max(
            Pos2::new(area.min.x, area.min.y),
            Pos2::new(area.max.x, area.min.y + LUT_CHIP_H));
        lut_chip_row(ui, app, rc, p, acts, chip_area, &tab)
    } else {
        None
    };
    // 主頁固定鈕已依要求移除；功能區最左不再放回主葉入口。
    let home_pin = false;
    rib_card(ui, rc, area, home_pin, fav_ws, sub_top, lut_top_offset, acts, |ui, acts| {
        if fav_ws {
            // 收藏功能區整條帶（白卡內）＝收納區：落在磚上先由磚自己的落點接走；
            // 定案 7：落在空白＝就在指標位置長一顆新磚（自由定位），不收進任何既有夾。
            app.col_blank.push(app.col_target(0, ui.max_rect(), ""));
            rib_fav_row(ui, app, rc, p, acts);
            return;
        }
        match tab.as_str() {
            tab if tab.starts_with("lut") => {
                // 非編輯態兜底：LUT 標籤已隱藏，若殘留 lut 頁籤不畫 LUT 帶，回落收藏帶。
                if !app.lut.edit.is_some() {
                    rib_fav_row(ui, app, rc, p, acts);
                    return;
                }
                // lut / lut2 / lut3 …：同一套 LUT 帶，只換「這一頁放哪幾個分類」
                lut_card_row(ui, app, rc, p, acts, ui.max_rect(), &tab, lut_page.clone());
            }
            "kw" => {
                // v2.0.1：子標籤列（📌 釘選／▦ 自訂），主標籤只有一顆「關鍵字」。
                // 子標籤預設空，靠右邊「＋」自己新建；靠圖標區分類型。
                {
                    let subs: Vec<crate::ui::KwSubTab> = app.cfg.kw_subs.iter()
                        .map(|(n, _)| crate::ui::KwSubTab {
                            title: n.clone(),
                        }).collect();
                    let (clicked, chip_rects, _) = crate::ui::kw_subtab_strip(ui, &subs, app.cfg.kw_subs_active, rc.ink, rc.line, p.accent);
                    if let Some(c) = clicked {
                        if c < subs.len() {
                            app.cfg.kw_subs_active = c;
                            app.mark_cfg_dirty();
                        } else {
                            // 定案 1：按「＋」直接新建一顆自訂型子標籤，不彈類型詢問框。
                            let title = next_kw_sub_title(&app.cfg.kw_subs);
                            app.kw_add_sub(false, &title);
                        }
                    }
                    // C2：晶片第二輪幾何互動——雙擊改名、右鍵刪除、拖曳排序。
                    kw_sub_strip_tick(ui, app, &chip_rects, &subs);
                    // 子標籤內容：釘選型＝樹節點，自訂型＝拖入資料夾（暫空）。磚只做選取與落點。
                    let body_r = egui::Rect::from_min_max(
                        Pos2::new(ui.max_rect().min.x + 4.0, ui.max_rect().min.y + crate::ui::KW_TAB_H + 4.0),
                        ui.max_rect().max);
                    let content_r = Rect::from_min_max(body_r.min, Pos2::new(body_r.max.x - 12.0, body_r.max.y));
                    ui.set_clip_rect(content_r);
                    let pinned = app.cfg.kw_subs.get(app.cfg.kw_subs_active).map(|(_, p)| *p).unwrap_or(false);
                    let sub = app.cfg.kw_subs_active;
                    let items: Vec<(String, usize, Option<String>)> = if pinned {
                        // 釘選帶：磚只存樹上節點路徑，名字／張數跟隨關鍵字樹，不另存副本。
                        // pin_ribbon 為釘選路徑列表；列表為空時回退顯示樹頂層（相容舊存檔）。
                        let pinned_paths = &app.cfg.pin_ribbon;
                        let all = crate::ui::kw_items_from_tree(&app.tagtree);
                        if pinned_paths.is_empty() { all } else {
                            all.into_iter()
                                .filter(|(_, _, cat)| cat.as_ref().map(|p| pinned_paths.contains(p)).unwrap_or(false))
                                .collect()
                        }
                    } else {
                        // B1：自訂子標籤的磚＝cfg.kw_tiles 歸在本側的關鍵字；張數取 tagtree 計數；無分類備援。
                        app.cfg.kw_tiles.iter()
                            .filter(|(s, _)| *s == sub)
                            .map(|(_, n)| (n.clone(), app.kw_tile_count(n), None))
                            .collect()
                    };
                    // 單行橫向磁貼：總寬由各磚穩定隨機寬度決定；Ribbon 高度不變。
                    let kw_names: Vec<&str> = items.iter().map(|(n, _, _)| n.as_str()).collect();
                    let kw_total_w = crate::ui::kw_strip_total_width(&kw_names);
                    let kw_view_w = content_r.width();
                    let kw_max_scroll = (kw_total_w - kw_view_w).max(0.0);
                    let kw_overflow = kw_max_scroll > 0.0;
                    app.kw_scroll = app.kw_scroll.clamp(0.0, kw_max_scroll);
                    if kw_overflow {
                        let hover = ui.ctx().input(|i| i.pointer.hover_pos())
                            .map(|q| body_r.contains(q)).unwrap_or(false);
                        if hover {
                            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
                            let dx = ui.ctx().input(|i| i.raw_scroll_delta.x);
                            let d = if dy != 0.0 { dy } else { dx };
                            if d != 0.0 {
                                app.kw_scroll = (app.kw_scroll - d * 24.0).clamp(0.0, kw_max_scroll);
                            }
                        }
                    }
                    let mut sel = app.kw_tile_sel;
                    let (kw_rects_now, kw_clicked) =
                        crate::ui::kw_subtab_render(ui, content_r, pinned, &items, &mut sel, app, app.kw_scroll, 1);
                    app.kw_tile_sel = sel;
                    // B4：磚矩形登記為落點（名稱與矩形照顯示序對齊）；純幾何判定，不依賴 hover。
                    app.kw_rects = items.iter().map(|(n, _, _)| n.clone()).zip(kw_rects_now.clone()).collect();
                    // 容器標籤（樹上有子節點）單擊展開同收藏夾浮層；葉子標籤維持只選中。
                    if let Some(ci) = kw_clicked {
                        if let Some((_, _, Some(path))) = items.get(ci) {
                            let is_cont = app.find_tag_node(path).map(|n| !n.children.is_empty()).unwrap_or(false);
                            if is_cont {
                                app.kw_exp = Some(path.clone());
                                app.kw_exp_layer = None;
                                app.kw_exp_a = kw_rects_now.get(ci).copied().unwrap_or(egui::Rect::NOTHING);
                                app.kw_exp_t = ui.ctx().input(|i| i.time);
                                app.kw_exp_close = None;
                            }
                        }
                    }
                    app.kw_scroll = rib_h_scrollbar(
                        ui, rc, body_r, kw_overflow, kw_view_w, kw_total_w,
                        app.kw_scroll, kw_max_scroll, egui::Id::new("kw_h_scroll"));
                    kw_drop_tick(ui, app, acts, &body_r, pinned);
                    kw_blank_tick(ui, app, &body_r, pinned);
                    // 彈層（子標籤刪除／改名、磚右鍵改名刪除、空白新增）改由 ui/menu.rs 的
                    // draw() 全局繪製，新舊兩版共用，舊版關鍵字分頁同樣能彈這些選單。
                }
                // v1.81：主區三欄「父／子／孫」工作區拿掉了。這一葉只留面板開關。
                rib_g(ui, rc, "關鍵字", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // 三顆都照設定窗的勾選／順序顯示，勾了就真的出現：
                        // 關鍵字面板／關鍵字瀏覽／資訊面板（擱置骨架，可開來與關鍵字面板組合）。
                        // 過去這裡另有一顆寫死的「🗂 三/四欄瀏覽」跟 p_kwb 做同一件事，
                        // 等於點兩顆開同一個瀏覽器，已合併掉；首次引導移到 rib_item 的 p_kwb。
                        for k in rib_keys(app, &KW_RIB_KEYS) { rib_item(ui, app, rc, p, acts, k); }
                    });
                });
            }
            "view" => {
                // 單一「視圖」主標籤：面板劃分為視圖、分組、排序、篩選四區。
                let key = if matches!(app.cfg.view.as_str(), "plain" | "fit" | "grid" | "mason") {
                    app.cfg.view.clone()
                } else {
                    "grid".to_string()
                };
                let mason = key == "mason";
                let plain = key == "plain";
                let cur_group = app.group;
                let mut picked_group: Option<Group> = None;
                let mut picked_gcy: Option<i8> = None;
                let more_g = egui::Id::new(("rib_group_more", key.as_str()));
                let filter_active: [bool; 7] = [
                    !app.filter.colors.is_empty(),
                    app.filter.min_stars > 0,
                    !app.filter.exts.is_empty(),
                    app.filter.size_bucket > 0,
                    app.filter.file_bucket > 0,
                    app.filter.date_range > 0,
                    app.filter.tagged || app.filter.untagged || app.filter.unrated || app.filter.no_color,
                ];

                // 視圖區：四種排法按鈕在前，視圖設定緊接在後；顯示開關只保留目前排法專屬項。
                rib_g(ui, rc, "視圖", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (lab, icon, mode) in [
                            ("普通", "plain", "plain"),
                            ("網格", "grid", "grid"),
                            ("自適應", "fit", "fit"),
                            ("瀑布流", "mason", "mason"),
                        ] {
                            if rib_bigw(ui, rc, icon, lab, app.cfg.view == mode).clicked()
                                && app.cfg.view != mode
                            {
                                app.cfg.view = mode.to_string();
                                app.mark_cfg_dirty();
                                acts.push(Act::Reload);
                            }
                        }
                        let r = rib_bigw(ui, rc, "sliders", "視圖設定", app.view_pop);
                        if r.clicked() {
                            app.view_pop = !app.view_pop;
                            app.view_pop_pos = Pos2::new(r.rect.min.x, r.rect.max.y + 4.0);
                            app.view_pop_guard = app.view_pop;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if plain && rib_chip(ui, rc, "顯示檔名", app.cfg.plain_names).clicked() {
                            app.cfg.plain_names = !app.cfg.plain_names;
                            app.mark_cfg_dirty();
                        }
                        if rib_chip(ui, rc, "縮圖光暈", app.cfg.thumb_glow).clicked() {
                            app.cfg.thumb_glow = !app.cfg.thumb_glow;
                            app.mark_cfg_dirty();
                        }
                    });
                });

                // 分組區：主區只放指定分組；其餘分組收進更多對話框。
                let primary_groups = [Group::None, Group::SizeBucket, Group::Type, Group::Name, Group::Folder, Group::Mtime];
                rib_g(ui, rc, "分組", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (lab, ic, g) in [("無", "delete", Group::None),
                                             ("文件大小", "db", Group::SizeBucket),
                                             ("文件類型", "type", Group::Type),
                                             ("檔名", "rename", Group::Name),
                                             ("資料夾", "folder", Group::Folder),
                                             ("修改日期", "history", Group::Mtime)] {
                            if rib_bigw(ui, rc, ic, lab, cur_group == g).clicked() { acts.push(Act::Group(g)); }
                        }
                        let m = rib_bigw(ui, rc, "sliders", "更多 ▾", false);
                        if m.clicked() { ui.memory_mut(|mem| mem.toggle_popup(more_g)); }
                        egui::popup::popup_below_widget(ui, more_g, &m,
                            egui::popup::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                                let t = ui.ctx().animate_bool_with_time(egui::Id::new(("pop_in", more_g)), true, 0.2);
                                if t < 1.0 { ui.ctx().request_repaint(); }
                                ui.multiply_opacity(t);
                                ui.add_space(6.0 * (1.0 - t));
                                ui.set_min_width(170.0);
                                for (lab, g) in Group::list().iter() {
                                    if primary_groups.contains(g) { continue; }
                                    if ui.selectable_label(cur_group == *g, *lab).clicked() { picked_group = Some(*g); }
                                }
                                ui.separator();
                                if ui.button("向前組合  Alt+Num +").clicked() { picked_gcy = Some(-1); }
                                if ui.button("向後組合  Alt+Num -").clicked() { picked_gcy = Some(1); }
                            });
                    });
                });

                // 排序區：常用排序欄與升降序直接放主區，其餘排序方式收進更多。
                let primary_sorts = [crate::app::Sort::Name, crate::app::Sort::Type, crate::app::Sort::Mtime];
                rib_g(ui, rc, "排序", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (lab, ic, s) in [
                            ("檔名", "rename", crate::app::Sort::Name),
                            ("類型", "type", crate::app::Sort::Type),
                            ("修改日期", "album", crate::app::Sort::Mtime),
                        ] {
                            if rib_bigw(ui, rc, ic, lab, app.sort == s).clicked() {
                                acts.push(Act::Sort(s));
                            }
                        }
                        let dir_lab = if app.cfg.desc { "降序" } else { "升序" };
                        let dir_resp = rib_compact_btn(ui, rc, "align_l", dir_lab, false);
                        if dir_resp.clicked() {
                            app.cfg.desc = !app.cfg.desc;
                            app.mark_cfg_dirty();
                            acts.push(Act::Reload);
                        }
                        let m = rib_bigw(ui, rc, "sliders", "更多 ▾", false);
                        rib_sort_popup(ui, app, acts, egui::Id::new("rib_sort_pop"), m, &primary_sorts);
                    });
                });

                // 篩選區：顏色、文件類型、大小、評分放主區；其餘篩選類型收進更多。
                let more_filter_active = filter_active[3] || filter_active[5] || filter_active[6];
                rib_g(ui, rc, "篩選", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let filters: [(u8, &str, &str); 4] = [
                            (0, "顏色", "kw"),
                            (2, "文件類型", "type"),
                            (4, "大小", "db"),
                            (1, "評分", "star_fill"),
                        ];
                        for (cat, lab, icon) in filters {
                            let r = rib_bigw(ui, rc, icon, lab, filter_active[cat as usize]);
                            rib_filter_popup(ui, app, acts, egui::Id::new(("rib_filter_pop", cat)), r, cat);
                        }
                        let m = rib_bigw(ui, rc, "sliders", "更多 ▾", more_filter_active);
                        rib_filter_more_popup(ui, app, acts, egui::Id::new("rib_filter_more"), m);
                    });
                });

                if let Some(g) = picked_group.take() { acts.push(Act::Group(g)); }
                if let Some(d) = picked_gcy.take() { acts.push(Act::GroupCycle(d)); }
            }
            "collect" => {
                // 圖片模式的採集入口：不能只有工具列一顆小圖標（舊設計等於沒有入口）。
                // 與文件模式同款：來源切換＋真正可打字的網址框＋貼上＋開始。
                rib_g(ui, rc, "來源", |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let any = app.cfg.collect_source == crate::collect::SOURCE_ANY;
                            if ui.selectable_label(!any, "X 帳號").clicked() {
                                app.cfg.collect_source = crate::collect::SOURCE_X;
                                app.mark_cfg_dirty();
                            }
                            if ui.selectable_label(any, "通用網址").clicked() {
                                app.cfg.collect_source = crate::collect::SOURCE_ANY;
                                app.mark_cfg_dirty();
                            }
                        });
                        let hint = if app.cfg.collect_source == crate::collect::SOURCE_ANY {
                            "貼上 gallery-dl 支援的帖子／相簿網址"
                        } else {
                            "貼上 x.com／twitter.com 帳號網址"
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            ui.add_sized([158.0, 22.0],
                                egui::TextEdit::singleline(&mut app.collect_url).hint_text(hint));
                            if ui.button(RichText::new("貼上").size(11.0)).on_hover_text("從系統剪貼簿貼入網址").clicked() {
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    if let Ok(txt) = cb.get_text() {
                                        app.collect_url = txt.trim().to_string();
                                    }
                                }
                            }
                        });
                    });
                });
                rib_g(ui, rc, "採集", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        if rib_bigw(ui, rc, "collect", "完整選項", false).clicked() {
                            acts.push(Act::Dialog(crate::app::Dialog::Collect));
                        }
                        let can_start = !app.collect_busy && !app.collect_url.trim().is_empty();
                        let go = ui.add_enabled(can_start,
                            egui::Button::new(RichText::new("貼網址並開始").size(11.0)))
                            .on_hover_text(if can_start { "用上面輸入的網址開始採集" } else { "先在左邊貼上網址" });
                        if go.clicked() { acts.push(Act::CollectStart); }
                    });
                });
                rib_g(ui, rc, "狀態", |ui| {
                    let s = if app.collect_busy {
                        "採集中…".to_string()
                    } else if !app.collect_status.is_empty() {
                        app.collect_status.clone()
                    } else {
                        "貼上網址即可採集；過濾與落點在「完整選項」".to_string()
                    };
                    ui.label(RichText::new(s).size(11.0).color(p.text));
                });
            }
            _ => {
                // 設定：外觀／資料／工具／所有面板開關（左右各一組）
                rib_g(ui, rc, "外觀", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for k in rib_keys(app, &["thumb", "sliders"]) { rib_item(ui, app, rc, p, acts, k); }
                    });
                });
                rib_g(ui, rc, "資料", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for k in rib_keys(app, &["db", "trash"]) { rib_item(ui, app, rc, p, acts, k); }
                    });
                });
                // 「資訊」「採集」「關鍵字」三顆大按鈕及其分组分割線已移除。
            }
        }
    });
}

/// ribbon 收藏磚：80×80 正方形；不放縮圖、不做長矩形。
const RIB_FAV_TILE_W: f32 = 80.0;
const RIB_FAV_TILE_H: f32 = 80.0;
/// A1：收藏磚插槽間距（橫／縱同向）。
const RIB_FAV_GAP: f32 = 10.0;
/// A2：收藏帶最多可見排數；超出走卡內垂直捲動。
const RIB_FAV_ROWS_MAX: usize = 3;
/// 收藏主列高度：80×80 方磚加上下各 4px 留白；子標籤列另算 28px。
const RIB_FAV_ROW_H: f32 = 88.0;

/// 帶內垂直滾動條：只畫右側細軌與滑塊，滾輪或拖滑塊移動；不另開全量浮層。
/// 單行橫向捲動條：畫在帶底部，thumb 拖曳／點軌道跳轉；回傳新的橫向位移。
fn rib_h_scrollbar(
    ui: &mut Ui,
    rc: &Rib,
    band: Rect,
    overflow: bool,
    view_w: f32,
    total_w: f32,
    scroll: f32,
    max_scroll: f32,
    id: egui::Id,
) -> f32 {
    if !overflow || max_scroll <= 0.0 || total_w <= view_w { return scroll; }
    let track_h = 6.0;
    let m = 3.0;
    let track = Rect::from_min_size(
        Pos2::new(band.min.x + m, band.max.y - track_h - m),
        Vec2::new(band.width() - m * 2.0, track_h));
    let thumb_w = (track.width() * view_w / total_w).clamp(24.0, track.width());
    let frac = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb = Rect::from_min_size(
        Pos2::new(track.min.x + frac * (track.width() - thumb_w), track.min.y),
        Vec2::new(thumb_w, track_h));
    let resp = ui.interact(thumb, id, Sense::click_and_drag());
    let mut next = scroll;
    if resp.dragged() {
        let span = (track.width() - thumb_w).max(1.0);
        next = (scroll + resp.drag_delta().x / span * max_scroll).clamp(0.0, max_scroll);
    }
    // 點軌道（非 thumb）直接跳到對應比例。
    if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos()) {
        if track.contains(q) && !thumb.contains(q)
            && ui.ctx().input(|i| i.pointer.primary_clicked()) {
            let t = ((q.x - track.min.x - thumb_w * 0.5) / (track.width() - thumb_w)).clamp(0.0, 1.0);
            next = t * max_scroll;
        }
    }
    ui.painter().rect_filled(track, 3.0, rc.strip);
    ui.painter().rect_filled(thumb, 3.0, if resp.hovered() { rc.hover } else { rc.weak });
    next
}

fn rib_v_scrollbar(
    ui: &mut Ui,
    rc: &Rib,
    band: Rect,
    overflow: bool,
    visible_rows: usize,
    total_rows: usize,
    scroll: f32,
    max_scroll: f32,
    id: egui::Id,
    open_browse: &mut bool,
) -> f32 {
    if !overflow || max_scroll <= 0.0 || total_rows <= visible_rows { return scroll; }
    let track_w = 6.0;
    let track = Rect::from_min_size(
        Pos2::new(band.max.x - track_w - 3.0, band.min.y + 4.0),
        Vec2::new(track_w, band.height() - 8.0));
    let thumb_h = (track.height() * visible_rows as f32 / total_rows as f32)
        .clamp(20.0, track.height());
    let frac = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb = Rect::from_min_size(
        Pos2::new(track.min.x, track.min.y + frac * (track.height() - thumb_h)),
        Vec2::new(track_w, thumb_h));
    let resp = ui.interact(thumb, id, Sense::click_and_drag());
    let mut next = scroll;
    if resp.dragged() {
        let span = (track.height() - thumb_h).max(1.0);
        next = (scroll + resp.drag_delta().y / span * max_scroll).clamp(0.0, max_scroll);
    }
    // 點（未拖）豎向滾動條＝彈出三／四欄路徑瀏覽器，方便把檔案拖進圖片收藏夾。
    if resp.clicked() { *open_browse = true; }
    // 軌道空白也可點。
    let tread = ui.interact(track, id.with("track"), Sense::click());
    if tread.clicked() { *open_browse = true; }
    ui.painter().rect_filled(track, 3.0, rc.strip);
    ui.painter().rect_filled(thumb, 3.0, if resp.hovered() || tread.hovered() { rc.hover } else { rc.weak });
    next
}

fn rib_fav_row(ui: &mut Ui, app: &mut App, rc: &Rib, p: &Pal, acts: &mut Vec<Act>) {
    let ids = app.cols_top_level_scope();
    // 使用者定案：功能區磚塊禁止自由擺放——一律照序鋪在插槽上，每顆磚位置由索引算出，
    // 不讀也不寫每磚的自由座標（col.pos 只留給舊檔讀入，不再影響版面）。
    let band = ui.max_rect();
    ui.set_clip_rect(band);
    let margin = 4.0_f32;
    let content_w = (band.width() - 12.0).max(RIB_FAV_TILE_W);
    let cols = (((content_w + RIB_FAV_GAP) / (RIB_FAV_TILE_W + RIB_FAV_GAP)).floor() as usize).max(1);
    let total_rows = ids.len().div_ceil(cols).max(1);
    let visible_rows = (((band.height() + RIB_FAV_GAP) / (RIB_FAV_TILE_H + RIB_FAV_GAP)).floor() as usize)
        .clamp(1, RIB_FAV_ROWS_MAX);
    let overflow = total_rows > visible_rows;
    let max_scroll = ((total_rows - visible_rows) as f32) * (RIB_FAV_TILE_H + RIB_FAV_GAP);
    app.fav_scroll = app.fav_scroll.clamp(0.0, max_scroll);
    if overflow {
        let hover = ui.ctx().input(|i| i.pointer.hover_pos())
            .map(|q| band.contains(q)).unwrap_or(false);
        if hover {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                app.fav_scroll = (app.fav_scroll - dy * 24.0).clamp(0.0, max_scroll);
            }
        }
    }
    // 上一幀可見寬現算每排磚數容量，供 plus 格拖放／新建盒容量閘門（不靠橫滾容納新增）。
    let rib_avail_cap = crate::app::home_page_cap(ui.clip_rect().width(), RIB_FAV_TILE_W, RIB_FAV_GAP, 0);
    app.rib_cap = rib_avail_cap;
    let mut bodies: Vec<(u64, Rect)> = Vec::new();
    // 根層配色：已排過的磚色累積成兄弟組，後面的磚取色時要把色相差拉開（規則見 wairo::alloc_top）。
    let mut rib_used: Vec<[u8; 3]> = Vec::new();
    let mut rows_max = 1usize;
    for (k, &id) in ids.iter().enumerate() {
            let row = k / cols;
            if row >= visible_rows { continue; }
            let Some(col) = app.cfg.cols.iter().find(|c| c.id == id) else { continue };
            let (px, py) = (
                margin + (k % cols) as f32 * (RIB_FAV_TILE_W + RIB_FAV_GAP),
                margin + (k / cols) as f32 * (RIB_FAV_TILE_H + RIB_FAV_GAP) - app.fav_scroll,
            );
            let base = Rect::from_min_size(
                Pos2::new(band.min.x + px, band.min.y + py),
                Vec2::new(RIB_FAV_TILE_W, RIB_FAV_TILE_H));
            // 拖曳中的磚跟著指標浮動；原槽留虛線框（tile 內 holding 態畫）。
            let mut draw = base;
            if app.col_drag == Some(id) {
                if let Some(q) = ui.ctx().pointer_latest_pos() {
                    if let Some(off) = app.col_drag_off {
                        draw = Rect::from_min_size(
                            Pos2::new(q.x - off.0, q.y - off.1),
                            Vec2::new(RIB_FAV_TILE_W, RIB_FAV_TILE_H));
                    }
                }
            }
            // v2.1.1 修：算列數看磚底（py+磚高）向上取整，否則 py 剛過一排節距時仍被判成 1 排，
            // 磚就有一截被帶邊界裁掉。
            let rows_of_py = (((py + RIB_FAV_TILE_H) / (RIB_FAV_TILE_H + RIB_FAV_GAP)).ceil() as usize)
                .clamp(1, RIB_FAV_ROWS_MAX);
            rows_max = rows_max.max(rows_of_py);
            let name = col.name.clone();
            let count = col.items.len();
            let photos = app.col_thumb(id);
            let is_container = !col.no_container;
            // 只讀磚的單擊/雙擊決策已改走 ro_brick_decision（構造語義），
            // 不再需要 is_dir() 即時反推的 ro_dir/ro_file。
            let (resp, body) = rib_fav_tile(ui, app, rc, p, id, &name, count, &photos, is_container, &rib_used, draw);
            if let Some(c) = crate::wairo::assigned(&format!("col:{id}")) { rib_used.push(c); }
            let resp = resp.on_hover_text(if is_container {
                "收藏夾：可以拖資料夾進來收著"
            } else {
                "引用：指向這個資料夾；非空資料夾拖進收藏區只會長成只讀磚"
            });
            // 系統拖放（檔案總管→視窗）與內部拖曳共用的收藏落點登記
            // 落點歸屬一律取磚自己的 group，不用「目前工作區」——
            // 跨葉投影時拖到哪一顆就進哪一區，绝不串到別的標籤。
            app.col_rects.push(app.col_target(id, body,
                &app.cfg.cols.iter().find(|c| c.id == id)
                    .map(|c| c.group.clone()).unwrap_or_default()));
            bodies.push((id, base));
            // 全軟件統一：所有收藏磚（容器＋只讀）單擊只選中，雙擊才開啟／展開。
            // 容器雙擊進內容；只讀雙擊在縮圖區開它引用的資料夾。
            // 抬起態放手＝抑制點擊（與主頁網格同一顆 hold_click 標記）。
            let hold_click: Option<f64> = ui.ctx().data(|d| d.get_temp(egui::Id::new(("rib_fav", id)).with("hold_click")));
            let was_hold = hold_click.is_some();
            ui.ctx().data_mut(|d| d.remove_temp::<f64>(egui::Id::new(("rib_fav", id)).with("hold_click")));
            // N：拖曳中／改名框有焦點時，單擊只選中或起手拖曳，不觸發打開／張開。
            // 改名框只擋「正在改名的那一顆」，不能讓它把整個磚列都鎖成只選中
            let edit_block = app.col_drag.is_some()
                || app.col_rename.as_ref().map(|(rid, _)| *rid == id).unwrap_or(false);
            let now_t = ui.ctx().input(|i| i.time);
            if resp.clicked() && !resp.double_clicked() && !was_hold {
                // 單擊＝只選中：不張開容器、不進只讀磚的目標。
                app.col_touch(id);
                app.col_sel = Some(id);
                app.home_exp = None;
                app.pending_drop = None;
            }
            // 雙擊 ribbon 收藏磚：讓下方縮圖區直接顯示內容。
            // 容器：進「裡面的第一個資料夾」（本層優先→子收藏夾→第一張圖所在夾）；
            // 只讀普通資料夾磚：進它引用的那個資料夾本身；
            // 真正空磚（沒有任何路徑引用）才退回原地張開預覽卡。
            if resp.double_clicked() && !edit_block {
                if is_container {
                    // 先找「真正的資料夾」：本層成員優先，找不到再依序鑽進子收藏夾；
                    // 整棵樹都只有檔案引用時，才退回第一個檔案所在資料夾。
                    // seen 防止髒資料造成父子互指時無限迴圈。
                    let mut seen: Vec<u64> = vec![id];
                    let mut queue: Vec<u64> = vec![id];
                    let mut first_dir: Option<std::path::PathBuf> = None;
                    let mut first_file_parent: Option<std::path::PathBuf> = None;
                    while !queue.is_empty() {
                        let cid = queue.remove(0);
                        let ro_items: Vec<String> = app.cfg.cols.iter().find(|c| c.id == cid)
                            .map(|c| c.items.iter().map(|i| i.path.clone()).collect())
                            .unwrap_or_default();
                        match crate::app::ro_brick_decision(false, false, &ro_items) {
                            crate::app::BrickClick::OpenFolder(d) => { first_dir = Some(d); break; }
                            crate::app::BrickClick::OpenFile(f) => {
                                if first_file_parent.is_none() {
                                    first_file_parent = f.parent().map(|p| p.to_path_buf());
                                }
                            }
                            _ => {}
                        }
                        for child in app.col_children(cid) {
                            if !seen.contains(&child) {
                                seen.push(child);
                                queue.push(child);
                            }
                        }
                    }
                    let first_dir = first_dir.or(first_file_parent);
                    if let Some(dir) = first_dir {
                        app.home_exp = None;
                        app.home = false;
                        app.pending_drop = None;
                        app.bm_note_open_keep_tab();
                        acts.push(Act::Open(crate::app::Source::Folder(dir)));
                    } else {
                        // 空容器：沒有成員可進，原地張開預覽卡。
                        app.pending_drop = None;
                        app.drop_open = None;
                        app.drop_layer = None;
                        app.home_exp_a = body;
                        app.home_exp = Some(id);
                        app.home_exp_close = None;
                        app.home_exp_pg = 0;
                        app.home_exp_t = now_t;
                    }
                } else {
                    let ro_items: Vec<String> = app.cfg.cols.iter().find(|c| c.id == id)
                        .map(|c| c.items.iter().map(|i| i.path.clone()).collect())
                        .unwrap_or_default();
                    match crate::app::ro_brick_decision(false, false, &ro_items) {
                        crate::app::BrickClick::OpenFolder(dir) => {
                            // 普通資料夾引用：直接進資料夾本身，不是它的上一層。
                            app.home_exp = None;
                            app.home = false;
                            app.pending_drop = None;
                            app.bm_note_open_keep_tab();
                            acts.push(Act::Open(crate::app::Source::Folder(dir)));
                        }
                        crate::app::BrickClick::OpenFile(f) => {
                            app.home_exp = None;
                            app.home = false;
                            app.pending_drop = None;
                            app.bm_note_open_keep_tab();
                            if let Some(par) = f.parent() {
                                acts.push(Act::Open(crate::app::Source::Folder(par.to_path_buf())));
                            }
                        }
                        _ => {
                            // 沒有路徑引用的空磚：原地張開預覽卡。
                            app.pending_drop = None;
                            app.drop_open = None;
                            app.drop_layer = None;
                            app.home_exp_a = body;
                            app.home_exp = Some(id);
                            app.home_exp_close = None;
                            app.home_exp_pg = 0;
                            app.home_exp_t = now_t;
                        }
                    }
                }
            }
            // 右鍵：彈出收藏夾基本操作選單（開啟／重新命名／換磚色／移到收藏夾／
            // 釘選／刪除）；盒子／分組只有主頁支援，ribbon 這條入口不顯示「歸入組別」。
            if resp.secondary_clicked() && !app.gest_consumed {
                app.home_exp = None;
                app.col_sel = Some(id);
                let q = ui.ctx().input(|k| k.pointer.interact_pos().or_else(|| k.pointer.latest_pos()))
                    .unwrap_or(body.left_bottom());
                app.col_menu = Some((id, q + Vec2::new(0.0, 4.0)));
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("col_menu_from_ribbon"), true));
            }
            // D：拖檔案／資料夾進白卡磚放開 → 加入該夾。
            //    F-47：資料夾本身就是收藏對象（一夾＝一條），單張照片走關鍵字；兩種都要接得住。
            let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
                .filter(|v| !v.is_empty())
                .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
            if let Some(fs) = drop_paths {
                // 拖曳中來源元件抓著指標，resp.hovered() 會是 false → 放手沒反應。
                // 改用「放開座標是否落在磚矩形內」判定（純幾何，跟抓著誰無關）；
                // 放手幀指標被清空時退回跨幀記憶的最後命中磚（對齊主頁網格寫法）。
                let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
                let hover_hit = q.map(|q| body.contains(q)).unwrap_or(false);
                if hover_hit { app.col_last_hit = Some(id); }
                let hit = hover_hit || app.col_last_hit == Some(id);
                if ui.ctx().input(|i| i.pointer.any_released()) && hit {
                    app.col_last_hit = None;
                    let (dirs, files) = crate::app::split_drop_dirs(&fs);
                    // 非空夾一律長成只讀引用磚，不進任何容器、也不把落點就地轉成容器。
                    let (ro_dirs, plain_dirs): (Vec<_>, Vec<_>) = dirs.into_iter()
                        .partition(|d| crate::app::dropped_dir_is_readonly(d));
                    let ws = app.ws_key();
                    for d in &ro_dirs {
                        fav_drop_folder(app, d, &ws);
                    }
                    if !plain_dirs.is_empty() {
                        let shell = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.no_container).unwrap_or(false);
                        if shell {
                            if let Some(c) = app.cfg.cols.iter_mut().find(|c| c.id == id) { c.no_container = false; }
                        }
                        let k = app.col_add(id, &plain_dirs);
                        app.col_touch(id);
                        app.col_drop_bounce = Some(crate::app::ColDropBounce {
                            id, t0: ui.ctx().input(|i| i.time),
                        });
                        app.toast = Some((format!("已放入「{}」· {} 個資料夾", name, k), 0.0));
                    }
                    if !files.is_empty() {
                        app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                    }
                    app.drag_files = None;
                    app.drag_dir = None;
                }
            }
    }
    // 落點記憶保鮮：起拖幀先重置舊記憶；指標不在任何磚上時清掉，避免下一輪憑舊記憶誤收進舊磚。
    if ui.ctx().input(|i| i.pointer.primary_pressed()) { app.col_last_hit = None; }
    if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
        if !bodies.iter().any(|(_, r)| r.expand(4.0).contains(q)) { app.col_last_hit = None; }
    }
    let mut browse_click = false;
    app.fav_scroll = rib_v_scrollbar(
        ui, rc, band, overflow, visible_rows, total_rows,
        app.fav_scroll, max_scroll, egui::Id::new("fav_v_scroll"), &mut browse_click);
    if browse_click { app.path_browse.open_path(); }
    // 定案 7：收藏磚本身的拖曳狀態機（邊緣換頁／抬起還原）。
    rib_fav_drag_tick(ui, app, p, band, &bodies);
    // 收藏帶空白處右鍵：只開「新建文件夾」；落在磚上的右鍵仍由該磚處理。
    if ui.ctx().input(|i| i.pointer.secondary_clicked()) && !app.gest_consumed {
        if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
            if band.contains(q) && !bodies.iter().any(|(_, r)| r.expand(2.0).contains(q)) {
                app.col_menu = None;
                app.home_bg_menu = None;
                app.rib_bg_menu = Some(q);
            }
        }
    }
    // 外部拖進來的檔案／資料夾：落在收藏帶空白就在此長磚。
    // 這段必須在 rib_fav_drag_tick 之外——後者一開始就因 app.col_drag 為 None 回去了，
    // 從縮圖區拖資料夾過來永遠走不到，這正是「拖進 ribbon 收藏區失敗」的根因。
    fav_blank_drop(ui, app, band, &bodies, acts);
}

/// 定案 7：ribbon 收藏磚自由定位拖曳狀態機。只吃從本列起拖的磚（temp 旗標）；
/// 放手寫回 `col.pos`（相對收藏帶原點）；純幾何落點，跨幀記憶僅用於拖曳旗標。
fn rib_fav_drag_tick(ui: &mut Ui, app: &mut App, _p: &Pal, band: Rect, bodies: &[(u64, Rect)]) {
    let flag = egui::Id::new("rib_fav_drag");
    let started_here = ui.ctx().data(|d| d.get_temp::<bool>(flag)).unwrap_or(false);
    // 短按兜底：放手幀不論有沒有進拖曳都清 `col_hold`，避免殘留舊 origin 擋下一顆磚起手。
    if ui.ctx().input(|i| i.pointer.any_released()) {
        app.col_hold = None;
    }
    let Some(_dg) = app.col_drag else {
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(flag));
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("rib_fav_paged")));
        return;
    };
    if !started_here { return; }
    let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let released = ui.ctx().input(|i| i.pointer.any_released());
    // A6：一場拖曳最多切一頁——已換過頁的旗標鎖定；放手幀不再跑邊緣判定。
    let paged = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("rib_fav_paged"))).unwrap_or(false);
    // A4：左右邊緣 24px 停留滿 0.5 秒 → 切上／下一張收藏葉（工作區），切換後拖曳繼續。
    if let Some(q) = q {
        if !paged && !released { fav_edge_paging(ui, app, band, q); }
    }
    // A3：不再畫「指標落點插入線」——功能區磚塊禁止自由擺放，拖曳中只是舉起，放手回原位。
    // 放手：只讀引用磚落到收藏夾容器上＝吸收進去；其餘磚不寫位置，回到自己的插槽。
    if released {
        if let Some(dg) = app.col_drag.take() {
            let release_q = q;
            if let Some(q) = release_q {
                let tgt = bodies.iter()
                    .find(|(id, r)| *id != dg && r.expand(4.0).contains(q))
                    .map(|(id, _)| *id);
                if let Some(t) = tgt {
                    let src_readonly = app.cfg.cols.iter().find(|c| c.id == dg).map(|c| c.no_container).unwrap_or(false);
                    let dst_container = app.cfg.cols.iter().find(|c| c.id == t).map(|c| !c.no_container).unwrap_or(false);
                    if src_readonly && dst_container {
                        let dst_name = app.cfg.cols.iter().find(|c| c.id == t).map(|c| c.name.clone()).unwrap_or_default();
                        let added = app.col_absorb_readonly(dg, t);
                        if added > 0 {
                            app.col_drop_bounce = Some(crate::app::ColDropBounce {
                                id: t, t0: ui.ctx().input(|i| i.time),
                            });
                            app.toast = Some((format!("已放入收藏夾「{}」", crate::opencc::to_traditional(&dst_name)), 0.0));
                        }
                    }
                }
            }
        }
        app.col_drag_off = None;
        app.col_hold = None;
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(flag));
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(egui::Id::new("rib_fav_paged")));
    }
}

/// Ribbon 收藏帶：空夾長成容器磚；非空夾只長成只讀引用磚
/// （記住資料夾路徑、雙擊磚才進去；不搬檔、不收成員、永不轉成容器）。
fn fav_drop_folder(app: &mut App, d: &std::path::PathBuf, group: &str) {
    let name = crate::app::dropped_dir_name(d);
    let read_only = crate::app::dropped_dir_is_readonly(d);
    app.col_from_dropped_dir(d, group);
    app.toast = Some((if read_only {
        format!("已建立只讀引用「{}」（雙擊磚進該資料夾）", name)
    } else {
        format!("已建立收藏夾「{}」（空資料夾，可以拖資料夾進來）", name)
    }, 0.0));
}

/// 空白落點新建收藏磚（只記引用、不搬檔；不收進任何既有收藏夾）。
/// 磚塊禁止自由擺放：新磚一律接在序尾，不記指標座標。
fn fav_blank_drop(ui: &mut Ui, app: &mut App, band: Rect, bodies: &[(u64, Rect)], _acts: &mut Vec<Act>) {
    let dir = app.drag_dir.clone();
    let files = app.drag_files.clone().filter(|v| !v.is_empty());
    if dir.is_none() && files.is_none() { return; }
    if !ui.ctx().input(|i| i.pointer.any_released()) { return; }
    let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    // 放開幀座標可能被 egui 清掉：有跨幀記憶就當命中空白（與 flush_drop 同一套兜底）。
    let in_band = q.map(|q| band.expand(2.0).contains(q)).unwrap_or(false) || app.col_last_blank;
    if !in_band { return; }
    if let Some(q) = q {
        if bodies.iter().any(|(_, r)| r.expand(4.0).contains(q)) { return; }
    }
    let ws = app.ws_key();
    // 來源互斥：樹上資料夾拖曳會同時設 drag_dir／drag_files，dir 命中就只長容器磚，不再吃 files 分支。
    if let Some(d) = dir {
        fav_drop_folder(app, &d, &ws);
        app.drag_dir = None;
        app.drag_files = None;
        return;
    }
    if let Some(fs) = files {
        let (dirs, others) = crate::app::split_drop_dirs(&fs);
        for d in &dirs {
            fav_drop_folder(app, d, &ws);
        }
        if !others.is_empty() {
            app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
        }
        app.drag_files = None;
    }
}

/// A4：邊緣停留換頁。收藏葉順序＝頂層工作區 ct{i}（照頁籤列次序）在後，「收藏」墊底。
fn fav_ws_tabs(app: &App) -> Vec<String> {
    let mut v: Vec<String> = (0..app.cfg.custom_tabs.len())
        .filter(|j| app.cfg.custom_sub.get(*j).copied() == Some(crate::app::FAV_PARENT))
        .map(|j| format!("ct{j}")).collect();
    v.push("fav".to_string());
    v
}

fn fav_edge_paging(ui: &mut Ui, app: &mut App, band: Rect, q: Pos2) {
    let side: Option<u8> = if q.x - band.min.x <= 24.0 { Some(0) }
        else if band.max.x - q.x <= 24.0 { Some(1) } else { None };
    let now = ui.ctx().input(|i| i.time);
    let id = egui::Id::new("rib_fav_edge");
    match side {
        None => { ui.ctx().data_mut(|d| d.remove_temp::<(u8, f64)>(id)); }
        Some(s) => {
            let prev: Option<(u8, f64)> = ui.ctx().data(|d| d.get_temp(id));
            let enter = match prev { Some((ps, t)) if ps == s => t, _ => now };
            ui.ctx().data_mut(|d| d.insert_temp(id, (s, enter)));
            if now - enter >= 0.5 {
                let tabs = fav_ws_tabs(app);
                let cur = app.cfg.ribbon.clone();
                if let Some(ci) = tabs.iter().position(|k| *k == cur) {
                    let ni = if s == 0 { ci.wrapping_sub(1) } else { ci + 1 };
                    if ni < tabs.len() {
                        app.bm_switch_tab(&tabs[ni]);
                        // A6：本場拖曳已換頁，鎖定到放手為止，不准再切第二頁。
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("rib_fav_paged"), true));
                    }
                }
                ui.ctx().data_mut(|d| d.remove_temp::<(u8, f64)>(id));
            }
        }
    }
}

/// 單顆 ribbon 收藏按鈕：64×56 固定。底＝傳統色原色平塊；文字依對比選淺／墨色。
fn rib_fav_tile(ui: &mut Ui, app: &mut App, _rc: &Rib, _p: &Pal, id: u64,
    name: &str, _count: usize, _photos: &[std::path::PathBuf], is_container: bool,
    siblings: &[[u8; 3]], rect: Rect) -> (Response, Rect) {
    let r = rect;
    let resp = ui.interact(r, egui::Id::new(("rib_fav", id)), Sense::click_and_drag());
    let pressed = resp.is_pointer_button_down_on();
    let tid = egui::Id::new(("rib_fav", id));
    // 拖曳中＝檔案或資料夾（資料夾也算會落點的拖曳來源）
    let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false)
        || app.drag_dir.is_some();
    let pointer = ui.ctx().pointer_interact_pos();
    // 落點以基礎槽位判定；全畫面同時只一顆 contain。
    let drag_on = dragging && pointer.map(|q| r.contains(q)).unwrap_or(false);
    // 落點目標 spring 1.12，back_out 320ms（與主頁網格同曲線）。
    let zoom = ui.ctx().animate_bool_with_time_and_easing(tid.with("dz"), drag_on, 0.32, egui::emath::easing::back_out);
    let hv = ui.ctx().animate_bool_with_time(tid.with("hv"), resp.hovered() && !pressed && !drag_on, 0.16);
    let pv = ui.ctx().animate_bool_with_time_and_easing(tid.with("pv"), pressed, 0.09, egui::emath::easing::cubic_out);
    let ent = ui.ctx().animate_bool_with_time(tid.with("ent"), true, 0.16);
    // 按住即記錄（與主頁網格同一套 col_hold；桌面無長按等待）；位移 >6px 立刻接拖曳。
    let now_t = ui.ctx().input(|i| i.time);
    if resp.is_pointer_button_down_on() && app.col_drag.is_none() && app.col_hold.is_none() {
        if let Some(q) = ui.ctx().pointer_latest_pos() {
            app.col_hold = Some(crate::app::ColHold { id, origin: q, rect: r });
        }
    }
    let mut holding = false;
    if let Some(h) = app.col_hold.as_ref() {
        if h.id == id {
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                if (q - h.origin).length() >= 6.0 {
                    app.col_drag = Some(id);
                    // A 段：標記這場拖曳起自 ribbon 收藏磚列，供 rib_fav_drag_tick 認領換序。
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("rib_fav_drag"), true));
                    app.home_merge = None;
                    app.col_drag_off = Some((q.x - h.rect.min.x, q.y - h.rect.min.y));
                    app.col_hold = None;
                } else if ui.ctx().input(|i| i.pointer.primary_down()) {
                    // 抑制標記只在「仍按住」時寫；放開那一幀不再寫，
                    // 否則 was_hold 會把普通單擊吞掉（收藏夾容器點不開）。
                    holding = true;
                    ui.ctx().data_mut(|d| d.insert_temp(tid.with("hold_click"), now_t));
                }
            }
        }
    }
    // 抬起進度：1.0→1.08，200ms cubic_out（與主頁網格同參數）。
    let hold_k = ui.ctx().animate_bool_with_time_and_easing(tid.with("hold"), holding, 0.20, egui::emath::easing::cubic_out);
    let lift = -2.0 * hv;
    let mut body = r.translate(Vec2::new(0.0, lift));
    if pv > 0.0 {
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * (1.0 - 0.06 * pv));
    }
    let openk = ui.ctx().animate_bool_with_time_and_easing(tid.with("open"), app.home_exp == Some(id), 0.30, egui::emath::easing::cubic_out);
    if openk > 0.0 {
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * (1.0 + 0.10 * openk));
    }
    if hold_k > 0.0 {
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * (1.0 + 0.08 * hold_k));
    }
    if zoom > 0.0 {
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * (1.0 + 0.12 * zoom));
    }
    // 放手落在目標上：0.9→1.0 彈跳 180ms，back_out；跑完自清。
    let bounce_e = app.col_drop_bounce
        .filter(|b| b.id == id)
        .map(|b| ((now_t - b.t0) / 0.180_f64).clamp(0.0, 1.0) as f32);
    if let Some(e) = bounce_e {
        if e >= 1.0 { app.col_drop_bounce = None; }
        let s = 0.9 + 0.10 * egui::emath::easing::back_out(e);
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * s);
    }
    if ent < 1.0 {
        let c = body.center();
        body = Rect::from_center_size(c, body.size() * (0.82 + 0.18 * ent));
    }
    let mut painter = ui.painter().clone();
    if openk > 0.0 { painter.set_opacity(1.0 - 0.85 * openk); }
    let painter = &painter;
    // 按住抬起：原槽留 1px 絹鼠虛線框（與主頁網格同一顏色 F60_LINE）。
    if holding {
        if let Some(h) = app.col_hold.as_ref() {
            dash_rect(painter, h.rect, crate::theme::F60_LINE);
        }
    }
    if hv > 0.0 || app.col_sel == Some(id) || hold_k > 0.0 {
        painter.rect_filled(body.translate(Vec2::new(0.0, 3.0)).expand(1.0), 6.0,
            Color32::from_black_alpha(18));
    }
    if hold_k > 0.0 {
        // 抬起態陰影加深（與主頁網格同層級）。
        crate::theme::css_box_shadow(&painter, body, 8.0, 12.0, 12.0, 0.30);
    }
    if drag_on {
        crate::theme::css_box_shadow(&painter, body, 10.0, 14.0, 14.0, 0.34);
    }
    // 使用者定案：磚面只准純色＋資料夾字形，不准嵌任何照片縮圖。
    // 磚面取日本傳統色板原色：頂層隨機、子容器繼承父色系；不依封面主色派生。
    let col_meta = app.cfg.cols.iter().find(|c| c.id == id);
    let parent_rgb = col_meta.and_then(|c| c.parent).and_then(|pid| {
        crate::wairo::assigned(&format!("col:{pid}"))
    });
    let rgb = crate::wairo::alloc_color(&format!("col:{id}"), parent_rgb, siblings);
    let _block = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    // 舊 Office 資料夾外形（蓋片／折角／黑描邊）已全面淘汰：
    // 磚面不畫底色方框，圖標一律山巒卡；容器圓角、普通資料夾直角。
    let body_rnd = crate::ui::ficon_rnd(body, is_container);
    // 山巒卡圖標：容器三張扇開、非容器單張直角卡；全部和色表原色、層級配色。
    let icon_r = crate::ui::ficon_scene(painter, body, rgb, is_container);
    // 安卓水波（按下的瞬間從指尖擴散）
    touch_ripple(ui, tid, body, pressed, 6.0);
    // 主頁深紫牆：名字落在牆上（無底色方框），統一走白字保證對比。
    let txt = crate::theme::F60_WHITE;
    let name_s = fit_text(&crate::opencc::to_traditional(name), 12.0, body.width() - 12.0);
    let label_y = icon_r.max.y + (body.max.y - icon_r.max.y) * 0.52;
    painter.text(Pos2::new(body.center().x, label_y), Align2::CENTER_CENTER,
        name_s, FontId::proportional(12.0), txt);
    if drag_on {
        painter.rect_stroke(body.expand(2.0), body_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
    }
    if app.col_sel == Some(id) {
        painter.rect_stroke(body.expand(1.0), body_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
    }
    (resp, body)
}

/// B 段：自訂關鍵字磚拖放落點。純幾何命中＋跨幀記憶（鐵律 14）；只認內部拖曳的
/// 照片（`drag_files`）與資料夾（`drag_dir`）。外部總管拖放（raw.dropped_files）
/// 由 scan.rs 既有路徑處理，尚未接 kw 落點，列待接線。
fn kw_drop_tick(ui: &mut Ui, app: &mut App, acts: &mut Vec<Act>, body: &Rect, pinned: bool) {
    let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let hit = q.and_then(|q| app.kw_rects.iter()
        .find(|(_, r)| r.expand(4.0).contains(q))
        .map(|(n, _)| n.clone()));
    if let Some(h) = &hit { app.kw_last_hit = Some(h.clone()); }
    if !ui.ctx().input(|i| i.pointer.any_released()) { return; }
    let dir = app.drag_dir.clone();
    let files = app.drag_files.clone().filter(|v| !v.is_empty());
    if dir.is_none() && files.is_none() { app.kw_last_hit = None; return; }
    // 釘選型區不接自訂磚落地：清拖曳、不收。
    if pinned {
        app.drag_dir = None; app.drag_files = None; app.kw_last_hit = None;
        return;
    }
    let inside = q.map(|q| body.contains(q)).unwrap_or(false);
    let sub = app.cfg.kw_subs_active;
    // B1：資料夾進自訂區（磚上或空白帶內）→ 以資料夾名立刻長一顆磚（同名不重複）。
    if let Some(d) = dir {
        if inside {
            match app.kw_from_dir(sub, &d) {
                Ok(name) => app.toast = Some((format!("已建立關鍵字磚「{}」", name), 0.0)),
                Err(_) => app.toast = Some(("無法建立關鍵字磚：資料夾名稱無效。".into(), 0.0)),
            }
        }
        app.drag_dir = None;
    }
    // B2：照片落到磚上 → 貼上該關鍵字；TagBatch 寫入檔案 metadata 並登詞彙，重開仍在。
    if let Some(fs) = files {
        let target = hit.or_else(|| app.kw_last_hit.clone());
        if let Some(tag) = target {
            let tuples = fs.iter().cloned().map(|p| (tag.clone(), p, true)).collect();
            acts.push(Act::TagBatch(tuples));
            app.toast = Some((format!("已貼上關鍵字「{}」· {} 張", tag, fs.len()), 0.0));
        }
        app.drag_files = None;
    }
    app.kw_last_hit = None;
}

/// 定案 3②：自訂磚區空白處、或零張的空磚右鍵 → 開「新增關鍵字」選單（有內容磚上的右鍵不進這裡）。
fn kw_blank_tick(ui: &mut Ui, app: &mut App, body: &Rect, pinned: bool) {
    if pinned { app.kw_blank_menu = None; return; }
    let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let Some(q) = q else { return };
    let hit_empty = app.kw_rects.iter()
        .find(|(_, r)| r.contains(q))
        .map(|(n, _)| app.kw_tile_count(n) == 0)
        .unwrap_or(false);
    let over_tile = app.kw_rects.iter().any(|(_, r)| r.contains(q));
    let secondary = ui.ctx().input(|i| i.pointer.button_released(egui::PointerButton::Secondary));
    if secondary && body.contains(q) && (!over_tile || hit_empty) {
        app.kw_blank_menu = Some(q);
    }
}

/// C2：子標籤晶片第二輪幾何互動：雙擊改名、右鍵開刪除選單、拖曳排序（純滑鼠）。
pub(crate) fn kw_sub_strip_tick(ui: &mut Ui, app: &mut App, rects: &[Rect], subs: &[crate::ui::KwSubTab]) {
    let press_id = egui::Id::new("kwsub_press");
    // 兜底：指標已放開就清拖曳態（切葉後本 tick 不渲染，全域段在頂條另兜一次）。
    if app.kw_sub_drag.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
        app.kw_sub_drag = None;
    }
    for (i, r) in rects.iter().enumerate() {
        if i >= subs.len() { continue; }
        let resp = ui.interact(*r, egui::Id::new(("kwsub_inter", i)), Sense::click_and_drag());
        // 切換子標籤：這圈 interact 疊在晶片上，會吃掉 strip 自己的 clicked，
        // 所以在這裡補切換；拖曳過（位移 >6px）不算點擊。
        if resp.clicked() && app.cfg.kw_subs_active != i {
            app.cfg.kw_subs_active = i;
            app.mark_cfg_dirty();
        }
        if resp.double_clicked() {
            app.kw_rename = Some((i, subs[i].title.clone()));
        }
        if resp.clicked_by(egui::PointerButton::Secondary) {
            let pos = resp.interact_pointer_pos().unwrap_or(r.center());
            app.kw_sub_menu = Some((i, pos));
        }
        if resp.is_pointer_button_down_on() {
            let o = resp.interact_pointer_pos().unwrap_or(r.center());
            ui.ctx().data_mut(|d| d.insert_temp(press_id, (i, o)));
        }
    }
    let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let released = ui.ctx().input(|i| i.pointer.any_released());
    // 拖曳起手：過 6px 門檻才認定排序拖曳；沒拖起來就清掉起手記憶。
    if app.kw_sub_drag.is_none() {
        if let Some((pi, origin)) = ui.ctx().data(|d| d.get_temp::<(usize, Pos2)>(press_id)) {
            if let Some(q) = q {
                if (q - origin).length() >= 6.0 { app.kw_sub_drag = Some(pi); }
            }
        }
        if released { ui.ctx().data_mut(|d| d.remove_temp::<(usize, Pos2)>(press_id)); }
    }
    // 排序落點：指標壓到哪顆右側就插到哪；放開落槽。
    if let Some(dg) = app.kw_sub_drag {
        let mut target = dg;
        if let Some(q) = q {
            for (i, r) in rects.iter().enumerate() {
                if i == dg { continue; }
                if r.center().x > q.x { target = i; break; }
                target = i;
            }
        }
        if released {
            app.kw_sub_reorder(dg, target);
            app.kw_sub_drag = None;
            ui.ctx().data_mut(|d| d.remove_temp::<(usize, Pos2)>(press_id));
        }
    }
}

/// C2：右鍵刪除選單、就地改名彈層。
/// 關鍵字磚右鍵選單（新舊共用資料）：重新命名／刪除。
/// pinned 磚對應關鍵字樹節點（走 TagRename／取消釘選），自訂磚對應 cfg.kw_tiles。
pub(crate) fn kw_tile_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let ctx = ctx.clone();
    let kctx: Option<(String, bool, String, f32, f32)> = ctx.data(|d| d.get_temp(egui::Id::new("kwtile_ctx")));
    let opened: f64 = ctx.data(|d| d.get_temp(egui::Id::new("kwtile_ctx_t"))).unwrap_or(0.0);
    // 正在改名的磚：就地 TextEdit（共用 input 暫態，不寫新 App 欄位）。
    let kren: Option<(String, bool, String, String)> = ctx.data(|d| d.get_temp(egui::Id::new("kwtile_ren")));
    if let Some((name, pinned, path, mut buf)) = kren {
        // Windows 式原地改名：貼觸發位置，不再置中＋全屏遮罩；位置鎖＋焦點保護。
        let r = crate::ui::pinned_edit_rect(&ctx, "kwtile_ren", 320.0, 92.0);
        let focus_ready = crate::ui::edit_focus_ready(&ctx, "kwtile_ren");
        let mut commit = false; let mut cancel = false;
        egui::Area::new(egui::Id::new("kwtile_ren_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(&ctx, |u| {
                egui::Frame::none().fill(p.card2).rounding(6.0)
                    .shadow(crate::theme::no_shadow())
                    .inner_margin(8.0).show(u, |u| {
                        u.set_width(304.0);
                        u.label(RichText::new(format!("重新命名「{}」", name)).size(11.0).color(p.weak));
                        let te = u.add(egui::TextEdit::singleline(&mut buf).desired_width(288.0)
                            .font(FontId::proportional(13.0)).id_salt("kwtile_ren_te"));
                        te.request_focus();
                        if focus_ready && ctx.input(|k| k.key_pressed(egui::Key::Enter)) { commit = true; }
                        if ctx.input(|k| k.key_pressed(egui::Key::Escape)) { cancel = true; }
                        if focus_ready && te.lost_focus() && !commit && !cancel { commit = true; }
                        if u.button("取消").clicked() { cancel = true; }
                    });
            });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("kwtile_ren"),
            (name.clone(), pinned, path.clone(), buf.clone())));
        if commit || cancel {
            if commit {
                let nn = buf.trim().to_string();
                if !nn.is_empty() && nn != name {
                    if pinned {
                        if !path.is_empty() { acts.push(Act::TagRename(path.clone(), nn.clone())); }
                    } else {
                        let sub = app.cfg.kw_subs_active;
                        for (s, n) in app.cfg.kw_tiles.iter_mut() {
                            if *s == sub && *n == name { *n = nn.clone(); }
                        }
                        app.mark_cfg_dirty();
                    }
                }
            }
            ctx.data_mut(|d| {
                d.remove_temp::<(String, bool, String, String)>(egui::Id::new("kwtile_ren"));
                d.remove_temp::<bool>(egui::Id::new("kwtile_ren_focus"));
            });
        }
        return;
    }
    let Some((name, pinned, path, x, y)) = kctx else { return; };
    let mut act: u8 = 0; // 1=改名 2=刪除
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(150.0, 58.0));
    let shown = egui::Area::new(egui::Id::new("kwtile_ctx_area")).order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, y)).show(&ctx, |u| {
            egui::Frame::none().fill(p.card2).rounding(8.0)
                .shadow(crate::theme::no_shadow())
                .inner_margin(4.0).show(u, |u| {
                    u.set_width(142.0);
                    if w11_row(u, p, Some("rename"), "重新命名", "", false, true) { act = 1; }
                    if w11_row_danger(u, p, Some("delete"), "刪除", "", true) { act = 2; }
                });
        });
    let mrect = shown.response.rect.expand(4.0);
    let now = ctx.input(|i| i.time);
    let clicked_out = ctx.input(|i| i.pointer.any_click()
        && i.pointer.interact_pos().map(|q| !mrect.contains(q)).unwrap_or(false));
    let close = act != 0 || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        || (clicked_out && now - opened > 0.25);
    if close {
        ctx.data_mut(|d| {
            d.remove_temp::<(String, bool, String, f32, f32)>(egui::Id::new("kwtile_ctx"));
            d.remove_temp::<f64>(egui::Id::new("kwtile_ctx_t"));
        });
    }
    if act == 1 {
        ctx.data_mut(|d| {
            // 編輯緩衝要帶著原名開啟，不能給空字串——否則右鍵「重新命名」
            // 彈出來的是空框，看起來像改名失效。
            d.insert_temp(egui::Id::new("kwtile_ren"), (name.clone(), pinned, path, name.clone()));
            d.remove_temp::<bool>(egui::Id::new("kwtile_ren_focus"));
        });
    } else if act == 2 {
        if pinned {
            if !path.is_empty() { app.toggle_pin("ribbon", &path); app.mark_cfg_dirty(); }
        } else {
            let sub = app.cfg.kw_subs_active;
            app.cfg.kw_tiles.retain(|(s, n)| !(*s == sub && *n == name));
            app.mark_cfg_dirty();
        }
    }
    let _ = r;
}

pub(crate) fn kw_sub_popups(ctx: &egui::Context, app: &mut App, rc: &Rib, p: &Pal) {
    let ctx = ctx.clone();
    // C2：右鍵選單＝刪除本子標籤（底下關鍵字磚一併移除）。
    if let Some((i, pos)) = app.kw_sub_menu {
        let menu_id = egui::Id::new("kw_sub_menu");
        let r = Rect::from_min_size(pos, Vec2::new(120.0, 26.0));
        let area = egui::Area::new(menu_id).order(egui::Order::Tooltip).fixed_pos(pos)
            .show(&ctx, |ui| {
                ui.painter().rect_filled(r, 6.0, rc.body);
                ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "刪除",
                    FontId::proportional(12.0), rc.ink);
                let resp = ui.interact(r, egui::Id::new("kw_sub_del"), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 6.0, rc.hover); }
                if resp.clicked() {
                    app.kw_sub_delete(i);
                    app.kw_sub_menu = None;
                }
            });
        let menu_rect = area.response.rect;
        let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        if ctx.input(|i| i.pointer.any_released()) && q.map(|q| !menu_rect.contains(q)).unwrap_or(false) {
            app.kw_sub_menu = None;
        }
    }
    // 定案 3②：自訂磚區空白右鍵選單 →「新增關鍵字」開輸入框。
    if let Some(pos) = app.kw_blank_menu {
        let menu_id = egui::Id::new("kw_blank_menu");
        let r = Rect::from_min_size(pos, Vec2::new(140.0, 26.0));
        let area = egui::Area::new(menu_id).order(egui::Order::Tooltip).fixed_pos(pos)
            .show(&ctx, |ui| {
                ui.painter().rect_filled(r, 6.0, rc.body);
                ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "新增關鍵字",
                    FontId::proportional(12.0), rc.ink);
                let resp = ui.interact(r, egui::Id::new("kw_blank_add"), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 6.0, rc.hover); }
                if resp.clicked() {
                    app.kw_tile_new = Some(String::new());
                    app.kw_blank_menu = None;
                }
            });
        let menu_rect = area.response.rect;
        let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        if ctx.input(|i| i.pointer.any_released()) && q.map(|q| !menu_rect.contains(q)).unwrap_or(false) {
            app.kw_blank_menu = None;
        }
    }
    // C2：雙擊名稱 Windows 式原地改名（✓ 確認；無遮罩）。
    if let Some((i, buf0)) = app.kw_rename.clone() {
        let r = crate::ui::pinned_edit_rect(&ctx, "kw_rename", 300.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(&ctx, "kw_rename");
        let mut buf = buf0;
        let mut commit = false;
        let cancel = false;
        egui::Area::new(egui::Id::new("kw_rename_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(&ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0),
                    Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("kwrn_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                let focus_id = egui::Id::new("kwrn_focus");
                if focus_ready && ctx.data(|d| d.get_temp::<bool>(focus_id).unwrap_or(true)) {
                    ctx.data_mut(|d| d.insert_temp(focus_id, false));
                }
                let ok = ui.interact(ok_r, egui::Id::new("kwrn_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓",
                    FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                if focus_ready && resp.lost_focus() { commit = true; }
            });
        app.kw_rename = Some((i, buf.clone()));
        if commit {
            app.kw_sub_rename(i, &buf);
            app.kw_rename = None;
        } else if cancel {
            app.kw_rename = None;
        }
    }
    // 定案 3：「新增關鍵字」Windows 式原地輸入框；✓ 確認，無遮罩。只長 Ribbon 自訂方塊，不進樹、不動照片。
    if let Some(buf0) = app.kw_tile_new.clone() {
        let r = crate::ui::pinned_edit_rect(&ctx, "kw_tile_new", 300.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(&ctx, "kw_tile_new");
        let mut buf = buf0;
        let mut commit = false;
        let cancel = false;
        egui::Area::new(egui::Id::new("kw_tilenew_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(&ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                    "新增關鍵字", FontId::proportional(11.0), rc.weak);
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0),
                    Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("kwtn_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                let focus_id = egui::Id::new("kwtn_focus");
                if focus_ready && ctx.data(|d| d.get_temp::<bool>(focus_id).unwrap_or(true)) {
                    ctx.data_mut(|d| d.insert_temp(focus_id, false));
                }
                let ok = ui.interact(ok_r, egui::Id::new("kwtn_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓",
                    FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                if focus_ready && resp.lost_focus() { commit = true; }
            });
        app.kw_tile_new = Some(buf.clone());
        if commit {
            let sub = app.cfg.kw_subs_active;
            if app.kw_add_tile(sub, &buf) {
                app.toast = Some((format!("已新增關鍵字「{}」", buf.trim()), 0.0));
            }
            app.kw_tile_new = None;
        } else if cancel {
            app.kw_tile_new = None;
        }
    }
}

#[cfg(test)]
mod gest_tri_tests {
    use super::*;

    fn pt(x: f32, y: f32) -> egui::Pos2 { egui::pos2(x, y) }

    /// 沿多邊形頂點逐段線性插值，加密邊上取樣點（RDP 需要足夠密的軌跡）。
    fn poly(pts: &[egui::Pos2]) -> Vec<egui::Pos2> {
        let mut out = Vec::new();
        for w in pts.windows(2) {
            let a = w[0]; let b = w[1];
            let n = ((b - a).length() / 8.0).ceil().max(1.0) as usize;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                out.push(pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
        }
        out
    }

    #[test]
    fn tri_cw_detected() {
        // 順時針閉合正三角 → 主頁手勢。
        let t = poly(&[pt(100.0, 150.0), pt(150.0, 63.4), pt(200.0, 150.0), pt(100.0, 150.0)]);
        assert_eq!(gest_classify(&t), Some(4));
    }

    #[test]
    fn tri_ccw_detected() {
        // 逆時針閉合正三角 → 主頁手勢。
        let t = poly(&[pt(100.0, 150.0), pt(200.0, 150.0), pt(150.0, 63.4), pt(100.0, 150.0)]);
        assert_eq!(gest_classify(&t), Some(4));
    }

    #[test]
    fn tri_slightly_skewed_still_hits() {
        // 稍微歪斜但邊長比與內角仍在門檻內 → 認可。
        let t = poly(&[pt(100.0, 150.0), pt(210.0, 140.0), pt(150.0, 70.0), pt(100.0, 150.0)]);
        assert_eq!(gest_classify(&t), Some(4));
    }

    #[test]
    fn tri_long_skinny_misses() {
        // 長條扁平三角：邊長比過大／內角過小 → 不中。
        let t = poly(&[pt(100.0, 150.0), pt(300.0, 150.0), pt(160.0, 158.0), pt(100.0, 150.0)]);
        assert_eq!(gest_classify(&t), None);
    }

    #[test]
    fn tri_back_and_forth_misses() {
        // 來回折線（a→b→a→c→a），不是三角 → 不中。
        let t = poly(&[pt(100.0, 150.0), pt(200.0, 150.0), pt(100.0, 150.0),
            pt(150.0, 63.4), pt(100.0, 150.0)]);
        assert_eq!(gest_classify(&t), None);
    }

    #[test]
    fn straight_line_misses() {
        // 直線來回，無面積 → 不中。
        let mut t = Vec::new();
        for i in 0..20 { t.push(pt(10.0 * i as f32, 50.0)); }
        for i in (0..20).rev() { t.push(pt(10.0 * i as f32, 50.0)); }
        assert_eq!(gest_classify(&t), None);
    }

    #[test]
    fn l_shape_misses() {
        // L 形直角開放軌跡，未閉合 → 不中。
        let t = poly(&[pt(100.0, 150.0), pt(200.0, 150.0), pt(200.0, 70.0)]);
        assert_eq!(gest_classify(&t), None);
    }

    #[test]
    fn open_path_misses() {
        // 三角軌跡但半個沒閉合（末點未回起點）→ 不中。
        let t = poly(&[pt(100.0, 150.0), pt(200.0, 150.0), pt(150.0, 63.4)]);
        assert_eq!(gest_classify(&t), None);
    }

    #[test]
    fn kw_sub_plus_skips_existing_names() {
        let subs = vec![("標籤1".to_string(), false), ("標籤3".to_string(), false)];
        assert_eq!(next_kw_sub_title(&subs), "標籤2");
        let all = vec![("標籤1".to_string(), false), ("標籤2".to_string(), false)];
        assert_eq!(next_kw_sub_title(&all), "標籤3");
    }

    #[test]
    fn doc_fav_tab_names_start_at_one_and_fill_holes() {
        let empty: Vec<String> = vec![];
        assert_eq!(next_doc_fav_tab_name(&empty), "收藏 1");
        let holes: Vec<String> = ["收藏 1".into(), "收藏 3".into()].to_vec();
        assert_eq!(next_doc_fav_tab_name(&holes), "收藏 2");
    }

    #[test]
    fn ribbon_keys_follow_toolbar_order_and_visibility() {
        let items: Vec<String> = ["trash", "p_kwb", "thumb", "star", "p_kw"]
            .iter().map(|s| s.to_string()).collect();
        assert_eq!(rib_keys_from(&items, &["thumb", "sliders", "trash"]), vec!["trash", "thumb"]);
        assert_eq!(rib_keys_from(&items, &["p_kwb", "p_kw"]), vec!["p_kwb", "p_kw"]);
    }

    #[test]
    fn kw_ribbon_has_three_real_entries_no_dead_keys() {
        // 關鍵字葉三顆：面板／瀏覽／資訊（擱置骨架），設定窗勾了就有繪製落點。
        assert_eq!(KW_RIB_KEYS, ["p_kw", "p_kwb", "p_info"]);
        for k in ["p_kw", "p_kwb", "p_info"] {
            assert!(KW_RIB_KEYS.contains(&k));
            // 每顆都要有真實動作分支，不能再出现「點了只開同一面板」的假按鈕。
            assert!(!rib_label(k).is_empty() && rib_label(k) != "按鈕");
        }
        // 死鍵不得回流：假選單 p_kt 與沒有落點的 p_ktree 都要從葉裡消失。
        for dead in ["p_kt", "p_ktree"] {
            assert!(!KW_RIB_KEYS.contains(&dead));
        }
    }
}
