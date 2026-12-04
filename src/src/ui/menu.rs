// 設置頁／對話框／右鍵菜單（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）


pub fn fmt_size(n: u64) -> String {
    if n > 1_048_576 { format!("{:.1} MB", n as f64 / 1_048_576.0) } else { format!("{:.0} KB", n as f64 / 1024.0) }
}

// ---------------- viewer ----------------
fn viewer_panel(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.viewer.open { return; }
    let h = app.cfg.viewer_h;
    egui::TopBottomPanel::bottom("viewer")
        .exact_height(h)
        .frame(egui::Frame::none().fill(p.dark_area))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().rect_filled(rect, 0.0, p.dark_area);
            ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), 1.0)), 0.0, crate::theme::frame_line(p));

            // toolbar
            let tb = Rect::from_min_size(Pos2::new(rect.min.x, rect.min.y + 1.0), Vec2::new(rect.width(), 32.0));
            ui.painter().rect_filled(tb, 0.0, p.panel);
            let focus_name = app.focus.as_ref().and_then(|f| f.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            ui.painter().text(tb.min + Vec2::new(12.0, 16.0), Align2::LEFT_CENTER, fit_text(&focus_name, 12.0, 260.0), FontId::proportional(12.0), p.text);

            let mut bx = tb.max.x - 12.0;
            let mut btn = |ui: &mut Ui, bx: &mut f32, text: &str| -> bool {
                let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), p.text);
                let w = galley.size().x + 18.0;
                let r = Rect::from_min_size(Pos2::new(*bx - w, tb.center().y - 11.0), Vec2::new(w, 22.0));
                *bx -= w + 6.0;
                let resp = ui.interact(r, egui::Id::new(("vb", text)), Sense::click());
                let bg = if resp.hovered() { p.hover } else { p.card };
                ui.painter().rect_filled(r, 4.0, bg);
                ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), p.text);
                resp.clicked()
            };
            if btn(ui, &mut bx, "關閉") { acts.push(Act::ToggleViewer); }
            if btn(ui, &mut bx, "標記") { acts.push(Act::SetFlag(Flag::Pick)); }
            if btn(ui, &mut bx, "適合") { acts.push(Act::Fit); }
            if btn(ui, &mut bx, if app.viewer.overlay { "隱藏資訊" } else { "顯示資訊" }) { app.viewer.overlay = !app.viewer.overlay; app.cfg.overlay = app.viewer.overlay; app.mark_cfg_dirty(); }
            if btn(ui, &mut bx, "1:1") { acts.push(Act::SetZoom(1.0)); }
            let _ = &mut btn;

            // filmstrip
            let strip_h = 74.0;
            let strip = Rect::from_min_size(Pos2::new(rect.min.x, rect.max.y - strip_h), Vec2::new(rect.width(), strip_h));
            ui.painter().rect_filled(strip, 0.0, p.panel);
            ui.painter().rect_filled(Rect::from_min_size(strip.min, Vec2::new(strip.width(), 1.0)), 0.0, crate::theme::frame_line(p));
            let list = app.tab().filtered.clone();
            scroll_box(ui, Axis::H, "filmstrip", ScrollOpts { auto_shrink: [false, false], ..Default::default() }, |ui| {
                ui.set_min_height(strip_h);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    for idx in &list {
                        let it = app.tab().items[*idx].clone();
                        let path = it.path.clone();
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(58.0, 58.0), Sense::click());
                        let sel = app.focus.as_ref() == Some(&path);
                        ui.painter().rect_filled(r, 3.0, Color32::WHITE);
                        if let Some(t) = app.thumbs.get(&path) {
                            let s = t.tex.size_vec2();
                            let sc = ((r.width() - 4.0) / s.x).min((r.height() - 4.0) / s.y);
                            ui.painter().image(t.tex.id(), Rect::from_center_size(r.center(), s * sc), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else {
                            app.want_thumb(&path, &it.ext, 96, 1);
                        }
                        if sel { ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0_f32, p.accent)); }
                        if resp.clicked() { acts.push(Act::SetFocus(path.clone())); }
                    }
                    ui.add_space(8.0);
                });
            });

            // image area
            let area = Rect::from_min_max(Pos2::new(rect.min.x, tb.max.y), Pos2::new(rect.max.x, strip.min.y));
            ui.painter().rect_filled(area, 0.0, if app.theme_light { Color32::from_rgb(0xE8, 0xE9, 0xEB) } else { Color32::from_rgb(0x15, 0x17, 0x19) });
            let Some(tex) = &app.viewer.tex else {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, "選取影像", FontId::proportional(13.0), p.weak);
                return;
            };
            let size = tex.size_vec2();
            let fit = ((area.width() - 24.0) / size.x).min((area.height() - 24.0) / size.y);
            let target = if app.viewer.target <= 0.0 { fit } else { app.viewer.target };
            app.viewer.zoom += (target - app.viewer.zoom) * 0.2;
            if (target - app.viewer.zoom).abs() > 0.0005 { ui.ctx().request_repaint(); }
            let scale = app.viewer.zoom.max(0.02);
            let disp = size * scale;
            let center = area.center() + app.viewer.pan;
            let img_rect = Rect::from_center_size(center, disp);
            let resp = ui.interact(area, egui::Id::new("viewer_area"), Sense::click_and_drag());
            ui.painter().image(tex.id(), img_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            // shadow frame
            ui.painter().rect_stroke(img_rect, 0.0, Stroke::new(1.0_f32, Color32::from_black_alpha(20)));

            if resp.dragged() {
                let d = ui.input(|i| i.pointer.delta());
                if app.viewer.target <= 0.0 { app.viewer.target = app.viewer.zoom; }
                app.viewer.pan += d;
                app.viewer.target_pan = app.viewer.pan;
            }
            if resp.hovered() {
                let scroll = ui.input(|i| i.raw_scroll_delta.y);
                if scroll.abs() > 0.1 {
                    let z = (app.viewer.zoom * (1.0 + scroll * 0.0015)).clamp(0.05, 12.0);
                    app.viewer.target = z;
                    app.viewer.zoom = z;
                }
            }
            if resp.double_clicked() {
                if app.viewer.target <= 0.0 { acts.push(Act::SetZoom(1.0)); } else { acts.push(Act::Fit); }
            }
            // 放大鏡（中鍵）
            let middle = ui.input(|i| i.pointer.middle_down());
            if middle {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    if area.contains(pos) {
                        let loupe = Rect::from_center_size(pos, Vec2::splat(150.0));
                        let uv_pos = Pos2::new(
                            ((pos.x - img_rect.min.x) / img_rect.width()).clamp(0.0, 1.0),
                            ((pos.y - img_rect.min.y) / img_rect.height()).clamp(0.0, 1.0),
                        );
                        let half = (75.0 / 3.0) / img_rect.width();
                        let uv = Rect::from_min_max(
                            Pos2::new((uv_pos.x - half).max(0.0), (uv_pos.y - half).max(0.0)),
                            Pos2::new((uv_pos.x + half).min(1.0), (uv_pos.y + half).min(1.0)),
                        );
                        ui.painter().rect_filled(loupe.expand(3.0), 4.0, Color32::from_black_alpha(60));
                        ui.painter().image(tex.id(), loupe, uv, Color32::WHITE);
                        ui.painter().rect_stroke(loupe, 4.0, Stroke::new(2.0_f32, Color32::WHITE));
                    }
                }
            }
            if app.viewer.overlay {
                let fp = app.focus.clone().or_else(|| app.sel.iter().next().cloned());
                if let Some(fp) = fp {
                    let cpal = app.thumbs.get(&fp).map(|t| t.pal.clone()).unwrap_or_default();
                    if !cpal.is_empty() {
                        let pw = (area.width() * 0.46).clamp(190.0, 330.0).min((area.width() - 24.0).max(120.0));
                        let ph = 50.0;
                        let pr = Rect::from_min_size(
                            Pos2::new(area.max.x - pw - 12.0, area.max.y - ph - 12.0), Vec2::new(pw, ph));
                        ui.painter().rect_filled(pr, 5.0, Color32::from_black_alpha(150));
                        let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(pr.shrink(6.0)).layout(egui::Layout::top_down(egui::Align::Min)));
                        dual_palette(&mut sub, app, p, &cpal, 13.0);
                    }
                }
            }
            // 資訊條
            if app.viewer.overlay {
                let focus = app.focus.clone().and_then(|f| app.item_by_path(&f));
                if let Some(it) = focus {
                    let m = it.meta.clone().unwrap_or_default();
                    let lines = vec![
                        it.name.clone(),
                        format!("{} × {} ・ {} ・ {}", it.width(), it.height(), fmt_size(it.size), m.taken.map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()),
                        format!("{}  {}  {}  ISO {}", m.camera, m.aperture, m.shutter, m.iso.map(|i| i.to_string()).unwrap_or_default()),
                        m.keywords.iter().map(|k| k.rsplit('|').next().unwrap_or(k)).collect::<Vec<_>>().join("・"),
                    ];
                    let mut w = 0.0f32;
                    for l in &lines { w = w.max(ui.painter().layout_no_wrap(l.clone(), FontId::proportional(11.0), Color32::WHITE).size().x); }
                    let box_rect = Rect::from_min_size(Pos2::new(area.min.x + 12.0, area.max.y - 12.0 - (lines.len() as f32 * 14.0 + 10.0)), Vec2::new(w + 20.0, lines.len() as f32 * 14.0 + 10.0));
                    ui.painter().rect_filled(box_rect, 5.0, Color32::from_black_alpha(150));
                    for (i, l) in lines.iter().enumerate() {
                        ui.painter().text(box_rect.min + Vec2::new(10.0, 5.0 + i as f32 * 14.0), Align2::LEFT_TOP, l.clone(), FontId::proportional(11.0), Color32::from_rgb(0xF0, 0xF0, 0xF0));
                    }
                }
            }
        });
}

// ---------------- v16：Pulse 風格的設定葉積木 ----------------
/// 設定葉的分區標題（借 LightCraft 的 section header 語言：一整條可點擊高度的列、
/// 左側細標記、標題後面接一條延伸到底的細線，而不是一行大字浮在內容上）。
fn set_section(ui: &mut Ui, p: &Pal, t: &str) {
    ui.add_space(16.0);
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, p.hover);
    }
    let y = r.center().y;
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(r.min.x + 3.0, y - 5.5), Vec2::new(3.0, 11.0)), 1.5,
        p.accent.gamma_multiply(0.82));
    let g = ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(13.0), p.text);
    let tw = g.size().x;
    ui.painter().galley(Pos2::new(r.min.x + 13.0, y - g.size().y * 0.5), g, p.text);
    let line_x = r.min.x + 13.0 + tw + 10.0;
    if line_x < r.max.x - 6.0 {
        ui.painter().line_segment([Pos2::new(line_x, y), Pos2::new(r.max.x - 6.0, y)],
                                  Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    }
    ui.add_space(8.0);
}

/// 分區裡的一組設定。LightCraft 的設定葉沒有「一張張卡片」，
/// 是分區標題下面直接把一列列排下來、列與列之間一條 1px 細線；
/// 這裡就照那樣：不填底色、不描框，只留左右 2px 呼吸。
fn set_card(ui: &mut Ui, _p: &Pal, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    egui::Frame::none()
        .inner_margin(egui::Margin { left: 2.0, right: 2.0, top: 2.0, bottom: 2.0 })
        .show(ui, |ui| {
            ui.set_width((w - 4.0).max(160.0));
            add(ui);
        });
}

/// 一列：左邊標題＋灰色說明，右邊控制項（靠右對齊）

/// 設定視窗的固定尺寸：照「選項」截圖的左側分類樹＋右側具體功能＋底部按鈕列，
/// 基準 880×600；小螢幕只收進可用範圍，不跟內容長高、不提供拉伸。
const SET_W: f32 = 880.0;
const SET_H: f32 = 600.0;

/// 左側「分類 → 葉」兩級：一級只是分組（點了折疊／展開），二級才是葉。
fn set_nav_groups() -> [(&'static str, &'static [(&'static str, u8)]); 7] {
    [
        // 是同一份 cfg.roots，「含子夾」也跟「掃描與監看 → 掃描範圍」重複（功能重複）。
        ("常規", &[("啟動與視窗", 2), ("介面", 12)]),
        // 主頁外觀：壁紙、疊印、動畫特效、盒子四樣本是同一張主葉的事，收進同一羣組。
        // 盒子＝主頁上歸類收藏磚的盒子（box_*／Col.group），不是文件模式的「分裝箱」。
        ("主頁", &[("壁紙", 14), ("疊印", 15), ("動畫特效", 13), ("盒子", 17), ("磚塊", 18), ("翻葉", 19), ("主葉內容", 20)]),
        ("檔案清單", &[("縮圖外觀", 5), ("檢視與排列", 11), ("資料夾樹", 3)]),
        ("預覽與檢視", &[("面板", 7)]),
        ("檔案管理", &[("檔案管理", 4), ("掃描與監看", 9)]),
        ("縮圖庫", &[("縮圖庫", 6)]),
        ("工具列", &[("工具列", 8)]),
    ]
}

fn set_page_name(pg: u8) -> &'static str {
    match pg {
        2 => "啟動與視窗",
        3 => "資料夾樹",
        4 => "檔案管理",
        5 => "縮圖外觀",
        6 => "縮圖庫",
        7 => "面板",
        8 => "工具列",
        9 => "掃描與監看",
        11 => "檢視與排列",
        12 => "介面",
        13 => "過渡動畫",
        14 => "壁紙",
        15 => "疊印",
        16 => "動畫特效",
        17 => "盒子",
        18 => "磚塊",
        19 => "翻葉",
        20 => "主葉內容",
        _ => "設定",
    }
}

/// 換葉動畫：記住「上一次畫的是哪一葉、什麼時候換的」，回傳（進度 0..1, 方向 ±1）
fn set_page_anim(ctx: &egui::Context, page: u8, _kind: &str) -> (f32, f32) {
    let id = egui::Id::new("set_page_anim_v305");
    let now = ctx.input(|i| i.time);
    let prev: Option<(u8, f64, f32)> = ctx.data(|d| d.get_temp(id));
    let (t0, dir) = match prev {
        Some((pg, t, dr)) if pg == page => (t, dr),
        Some((pg, _, _)) => {
            // 換葉：從現在起算 160ms 滑入
            let dr = if page >= pg { 1.0 } else { -1.0 };
            (now, dr)
        }
        None => {
            // 第一次打開設定視窗不播滑入動畫：直接到位。
            // （以前從 0 開始播，若重繪被節流，內容會整片停在小偏移處＝「文字靠後」）
            (now - 0.2, 1.0)
        }
    };
    let k = (((now - t0) / 0.16) as f32).clamp(0.0, 1.0);
    // egui 的 temp 資料只活兩幀：這裡每一幀都要重寫。
    // 以前只有「換葉那一幀」寫，動畫期間的幀都不寫 → 下一幀 prev=None → t0 歸零、
    // k 永遠到不了 1，slide 就永遠停在 110px 位移（設定葉文字整片靠後）。
    ctx.data_mut(|d| d.insert_temp(id, (page, t0, dir)));
    if k < 1.0 { ctx.request_repaint(); }
    (k, dir)
}

/// 重新播放一次換葉動畫（在設定裡改動畫種類時用）
fn set_page_anim_restart(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("set_page_anim_v305"), (0u8, 0.0f64, 1.0f32)));
}

/// 左側分類樹（照使用者給的「選項」截圖：白底細框、一級前是 ＋／－ 方塊、
/// 二級縮排 14 並帶一條細導引線、整棵樹自己捲動）
fn set_nav_tree(ui: &mut egui::Ui, app: &mut App, p: &Pal, h: f32) {
    let w = 170.0;
    let id = egui::Id::new("set_nav_open_v305");
    // v1.179：組數會隨設定頁增加（目前 7 組），不能再用定長 [bool; 6]，
    // 否則 gi == 6 就是「len is 6 but the index is 6」panic（使用者回報的閃退）。
    let groups = set_nav_groups();
    let n_grp = groups.len();
    let mut open: Vec<bool> = ui.ctx().data(|d| d.get_temp::<Vec<bool>>(id).unwrap_or_default());
    open.resize(n_grp, true);
    egui::Frame::none()
        .fill(p.card)
        .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
        .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin { left: 3.0, right: 3.0, top: 4.0, bottom: 4.0 })
        .show(ui, |ui| {
            ui.set_width(w);
            ui.set_height(h - 8.0);
            scroll_box(ui, Axis::V, "set_nav_scroll", ScrollOpts { max_h: Some(h - 12.0), auto_shrink: [false, false], ..Default::default() }, |ui| {
                    ui.set_width(w - 4.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    // 外層是 horizontal_top，這裡一定要自己指定「由上而下」，
                    // 不然整棵樹會橫著排、把視窗撐成一大條
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    for (gi, (glab, items)) in groups.iter().enumerate() {
                        if gi >= open.len() { continue; }
                        let (gr, resp) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(gr, 3.0, p.hover); }
                        // ＋／－ 方塊（照截圖那個小方框，不用三角形）
                        let bx = Rect::from_center_size(Pos2::new(gr.min.x + 12.5, gr.center().y), Vec2::splat(11.0));
                        ui.painter().rect_stroke(bx, 1.5, Stroke::new(1.0_f32, p.weak));
                        let col = if resp.hovered() { p.text } else { p.weak };
                        ui.painter().line_segment([Pos2::new(bx.center().x - 3.0, bx.center().y), Pos2::new(bx.center().x + 3.0, bx.center().y)], Stroke::new(1.0_f32, col));
                        if !open.get(gi).copied().unwrap_or(true) {
                            ui.painter().line_segment([Pos2::new(bx.center().x, bx.center().y - 3.0), Pos2::new(bx.center().x, bx.center().y + 3.0)], Stroke::new(1.0_f32, col));
                        }
                        ui.painter().text(Pos2::new(gr.min.x + 23.0, gr.center().y), Align2::LEFT_CENTER,
                            glab, FontId::proportional(12.0), if resp.hovered() { p.accent } else { p.text });
                        if resp.clicked() {
                            open[gi] = !open.get(gi).copied().unwrap_or(true);
                            ui.ctx().data_mut(|d| d.insert_temp(id, open.clone()));
                        }
                        if !open.get(gi).copied().unwrap_or(true) { continue; }
                        // 子葉（縮排 22，左邊一條細導引線連回方塊）
                        let first = ui.cursor().min;
                        for (lab, pg) in items.iter() {
                            let (r, cresp) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                            let on = app.set_page == *pg;
                            if on { ui.painter().rect_filled(r, 3.0, p.accent_soft); }
                            else if cresp.hovered() { ui.painter().rect_filled(r, 3.0, p.hover); }
                            ui.painter().text(Pos2::new(r.min.x + 30.0, r.center().y), Align2::LEFT_CENTER,
                                lab, FontId::proportional(12.0), if on { p.accent } else { p.text });
                            if cresp.clicked() { app.set_page = *pg; }
                        }
                        if !items.is_empty() {
                            let bot_y = ui.cursor().min.y - 3.0;
                            ui.painter().line_segment(
                                [Pos2::new(first.x + 12.5, first.y), Pos2::new(first.x + 12.5, bot_y)],
                                Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                        }
                        ui.add_space(2.0);
                    }
                    });
                });
        });
}

/// 「重設為預設值」：只還原顯示／外觀欄位，資料面的東西（資料夾、關鍵字、收藏、歷史）一律不動
fn reset_cfg_display(app: &mut App) {
    let old = app.cfg.clone();
    let mut d = crate::app::Config::default();
    d.roots = old.roots;
    d.tags = old.tags;
    d.aliases = old.aliases;
    d.author = old.author;
    d.copyright = old.copyright;
    d.history = old.history;
    d.start_dir = old.start_dir;
    d.tag_icons = old.tag_icons;
    d.tag_keys = old.tag_keys;
    d.collections_local = old.collections_local;
    d.collections_removable = old.collections_removable;
    d.collections_network = old.collections_network;
    d.collections_migrated = old.collections_migrated;
    d.ignore_dirs = old.ignore_dirs;
    d.tag_shortcut = old.tag_shortcut;
    app.cfg = d;
    app.mark_cfg_dirty();
}



/// 一列：左邊標題＋灰色說明，右邊控制項（靠右對齊）


fn set_row(ui: &mut Ui, p: &Pal, title: &str, desc: &str, ctrl_w: f32, ctrl: impl FnOnce(&mut Ui)) {
    let row_w = ui.available_width();
    // 設定窗改成 既有設計 那種固定窄窗（左樹 176 + 右葉約 440）之後，
    // 原本給 520 的控制區會把標題擠爆，這裡統一夾到可用寬度。
    let ctrl_w = ctrl_w.min((row_w - 260.0).max(120.0));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let lw = (row_w - ctrl_w - 24.0).max(240.0);
        ui.allocate_ui_with_layout(Vec2::new(lw, 40.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.label(RichText::new(title).size(13.0).color(p.text));
            ui.label(RichText::new(desc).size(10.0).color(p.weak));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.allocate_ui_with_layout(Vec2::new(ctrl_w, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| ctrl(ui));
        });
    });
    ui.add_space(10.0);
    let r = ui.min_rect();
    let y = ui.cursor().top() - 5.0;
    ui.painter().hline(r.min.x..=r.max.x, y, Stroke::new(1.0_f32, crate::theme::mix(crate::theme::frame_line(p), p.panel, 0.5)));
}

/// 開關（照使用者的參考圖）：關＝淡灰軌道＋灰圓鈕靠左；開＝主題色軌道＋白圓鈕靠右
fn toggle(ui: &mut Ui, on: bool, p: &Pal) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
    let r = Rect::from_center_size(rect.center(), Vec2::new(36.0, 20.0));
    let track = if on { p.accent } else { crate::theme::mix(crate::theme::frame_line(p), p.panel, 0.55) };
    ui.painter().rect_filled(r, 10.0, track);
    if !on {
        ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, crate::theme::mix(crate::theme::frame_line(p), p.panel, 0.25)));
    }
    let kr = 8.0;
    let cx = if on { r.max.x - kr - 2.0 } else { r.min.x + kr + 2.0 };
    let knob = if on { Color32::WHITE } else { crate::theme::darken(p.weak, 8) };
    ui.painter().circle_filled(Pos2::new(cx, r.center().y), kr, knob);
    resp
}





// ---------------- dialogs ----------------
/// 普通對話框的邊距／標題列高度
const DLG_PAD: f32 = 10.0;
const DLG_HEAD: f32 = 28.0;

/// 普通對話框：淺色圓角外框＋Vista 玻璃標題列（跟主視窗同一套）
/// body 先排版，再用量到的寬度回頭把標題列畫上去，這樣自動尺寸的對話框也能貼滿。

/// 既有設計的對話框標題列：單一炭灰、上緣亮線、下緣暗線（凹凸感），不用漸層也不上色
fn acd_caption(pnt: &egui::Painter, r: Rect, round: f32, p: &Pal) {
    // v30.249：舊版在標題列下緣壓一條 alpha 150 的黑線冒充分隔，Fluent 只要一條 1px 細線。
    pnt.rect_filled(r, round, p.bg2);
    pnt.hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
}

fn dlg_show(ctx: &egui::Context, id: &str, title: &str, p: &Pal, body: impl FnOnce(&mut Ui)) {
    dlg_show_at(ctx, id, title, p, None, body);
}

/// 同一套對話框，可指定出現位置；不指定就落在畫面上半中央。
/// 舊版交給 egui 自己排，位置會被記憶到左上角壓住工具列；現在統一固定安全位置。
fn dlg_show_at(ctx: &egui::Context, id: &str, title: &str, p: &Pal,
               at: Option<Pos2>, body: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::none()
        .fill(p.panel2)
        .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
        .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin { left: DLG_PAD, right: DLG_PAD, top: 0.0, bottom: DLG_PAD })
        .shadow(crate::theme::pulse_frame_shadow());
    let scr = ctx.screen_rect();
    // 彈窗絶不被 egui 記到頂欄：統一固定在畫面中上，避免「只剩一條標題欄、擋住菜單、
    // 內文區整片消失」。current_pos 仍可拖，但每次打開都回到安全位置。
    let q = at.unwrap_or_else(|| {
        let px = if scr.width() > 780.0 { scr.min.x + (scr.width() - 720.0) * 0.5 } else { scr.min.x + 16.0 };
        let py = if scr.height() > 520.0 { scr.min.y + (scr.height() - 420.0) * 0.28 } else { scr.min.y + 36.0 };
        Pos2::new(px, py)
    });
    let mut win = egui::Window::new(id).collapsible(false).resizable(false).title_bar(false).frame(frame)
        // min_size 防止 egui 記住上次「只剩標題列」的坍縮尺寸：任何對話框至少留內文區。
        .min_size(Vec2::new(360.0, 200.0))
        .default_size(Vec2::new(720.0, 420.0))
        .current_pos(q)
        // 對話框一律夾在畫面內：內容量大的（批次改名、關鍵字工具）不會再被推出螢幕外。
        .constrain_to(scr.shrink(8.0));
    win.show(ctx, |ui| {
            let top = ui.min_rect().min;
            ui.add_space(DLG_HEAD + 6.0);
            body(ui);
            let right = (ui.min_rect().max.x + DLG_PAD).max(top.x + 200.0);
            let wr = Rect::from_min_max(Pos2::new(top.x - DLG_PAD, top.y),
                                        Pos2::new(right, top.y + DLG_HEAD));
            let pnt = ui.painter().with_clip_rect(wr.expand(2.0));
            if crate::theme::retro(p) {
                crate::theme::glass_caption(&pnt, wr, 9.0);
            } else {
                acd_caption(&pnt, wr, 9.0, p);
            }
            let ink = if crate::theme::retro(p) { Color32::from_rgb(0x1B, 0x2C, 0x3D) } else { p.text };
            pnt.text(Pos2::new(wr.min.x + 12.0, wr.center().y), Align2::LEFT_CENTER,
                     crate::opencc::to_traditional(title), FontId::proportional(13.0), ink);
            // 對話框的關閉鈕放在標題列右端（以前只有內文的按鈕，標題欄上空空的）
            let xr = Rect::from_min_size(Pos2::new(wr.max.x - 31.0, wr.center().y - 10.0), Vec2::new(22.0, 20.0));
            let xresp = ui.interact(xr, egui::Id::new(("dlg_x", id)), Sense::click());
            let hot = xresp.hovered();
            if hot { pnt.rect_filled(xr, 3.0, Color32::from_rgb(0xC4, 0x2B, 0x1C)); }
            let xcol = if hot { Color32::WHITE } else { ink };
            let xc = xr.center();
            pnt.line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(crate::theme::BORDER_W, xcol));
            pnt.line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(crate::theme::BORDER_W, xcol));
            if xresp.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("dlg_close_all"), true));
                ui.ctx().request_repaint();
            }
            xresp.on_hover_text("關閉（Esc 也可以）");
        });
}


/// SystemTime → 在地時間字串（UTC+8），資料夾選擇對話框的「修改日期」欄。
/// v30.25：資料夾選擇對話框（digiKam「選擇包含相簿集合的資料夾」）。
/// 點「新增相簿」不再展開一列名稱＋路徑輸入框，而是真的彈出可瀏覽的視窗：
/// 查詢／上一層／本機、資料夾清單（名稱・類型・修改日期）、目錄與名稱輸入、選擇／取消。
/// v30.232：Windows 檔案總管式「就地改名」編輯框。
/// 位置貼在那一格縮圖的檔名帶（沒有檔名帶的檢視就貼在格子下緣內側），
/// 只編輯主檔名，右邊的「.jpg」是固定灰字、不可改（跟 Explorer 隱藏副檔名同一個口徑）。
/// v30.240：Ctrl+T 標籤快欄——輸入框下面直接列建議（既有標籤，含層級路徑），
/// Enter 套用第一條（或把打的名字當新標籤建立），↑↓ 換建議，Esc 關閉。
/// 三／四欄瀏覽器（圖片模式）：路徑模式拖出→圖片收藏夾；關鍵字模式拖出→關鍵字磚；
/// 地址欄導航模式：點路徑→跳轉。
fn image_browse_window(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.path_browse.open { return; }
    let drives = app.drive_list.clone();
    let tagtree = app.tagtree.clone();
    let dragged = crate::pathbrowse::show(ctx, &mut app.path_browse, p, &drives, &tagtree);
    // 多欄的「資料夾行」是精確落點，整欄目前目錄是兜底；拖到哪一行就進那一層。
    for (dir, r) in app.path_browse.drop_dirs.iter() {
        app.addr_rects.push((dir.clone(), *r));
    }
    // 導航模式：點中路徑項＝跳過去。
    if let Some(target) = app.path_browse.nav_target.take() {
        acts.push(Act::AddressGo(target));
        return;
    }
    if !dragged { return; }
    // 主頁「疊印旁」按鈕喚出的多欄瀏覽器：拖出＝建立主頁收藏（每個資料夾一顆釘選磚）。
    // 與 ribbon／地址欄入口刻意分開——那些入口拖出是加進當前收藏夾，這裡是新建主頁收藏。
    if app.path_browse.from_home && app.path_browse.kind == crate::pathbrowse::PathBrowseKind::Path {
        let paths: Vec<std::path::PathBuf> = std::mem::take(&mut app.path_browse.drag.paths)
            .into_iter().map(std::path::PathBuf::from).collect();
        if paths.is_empty() { return; }
        let (dirs, _files) = crate::app::split_drop_dirs(&paths);
        let mut n = 0;
        for d in &dirs { app.col_from_dropped_dir(d, &app.ws_key()); n += 1; }
        app.toast = Some((if n > 0 {
            format!("已建立 {} 個主葉收藏（資料夾留在原處）", n)
        } else {
            crate::app::DROP_ONLY_DIRS_MSG.to_string()
        }, ctx.input(|i| i.time)));
        return;
    }
    if app.path_browse.kind == crate::pathbrowse::PathBrowseKind::Path {
        let paths: Vec<std::path::PathBuf> = std::mem::take(&mut app.path_browse.drag.paths)
            .into_iter().map(std::path::PathBuf::from).collect();
        if paths.is_empty() { return; }
        let gid = app.col_sel.unwrap_or_else(|| app.col_default_id());
        let n = app.col_add(gid, &paths);
        app.toast = Some((format!("已收藏 {} 項到圖片收藏夾", n), ctx.input(|i| i.time)));
    } else {
        let kws = std::mem::take(&mut app.path_browse.drag.keywords);
        let mut n = 0;
        for kw in &kws {
            let name = kw.rsplit('/').next().unwrap_or(kw).to_string();
            if app.kw_add_tile(app.cfg.kw_subs_active, &name) { n += 1; }
        }
        app.toast = Some((format!("已加入關鍵字磚 {} 項", n), ctx.input(|i| i.time)));
    }
}

fn tagbar_overlay(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.tagbar_open { return; }
    let q = app.tagbar_text.trim().to_lowercase();
    let mut sugg: Vec<(String, i64)> = app.counts.iter()
        .filter(|(k, _)| q.is_empty() || k.to_lowercase().contains(&q))
        .map(|(k, v)| (k.clone(), *v as i64)).collect();
    sugg.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    sugg.truncate(7);
    let mut text = app.tagbar_text.clone();
    let mut sel = app.tagbar_sel.min(sugg.len().saturating_sub(1));
    let mut apply: Option<String> = None;
    let mut close = false;
    let screen = ctx.screen_rect();
    let w = 420.0f32;
    let pos = Pos2::new(((screen.center().x - w * 0.5).max(8.0)).min(screen.max.x - w - 8.0), 118.0);
    egui::Area::new(egui::Id::new("tag_bar")).order(egui::Order::Foreground).fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::none().fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, p.accent))
                .rounding(egui::Rounding::same(6.0))
                .shadow(crate::theme::pulse_frame_shadow())
                .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.label(RichText::new("關鍵字快欄｜輸入名字：Enter 套用／新建，Esc 關閉").size(10.0).color(p.weak));
                    let te = ui.add(egui::TextEdit::singleline(&mut text)
                        .hint_text("搜尋或建立關鍵字（a/b 為層級）").desired_width(w - 20.0)
                        .font(FontId::proportional(13.0)));
                    if app.tagbar_focus { te.request_focus(); app.tagbar_focus = false; }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !sugg.is_empty() {
                        sel = (sel + 1).min(sugg.len() - 1);
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        sel = sel.saturating_sub(1);
                    } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some((t, _)) = sugg.get(sel) { apply = Some(t.clone()); }
                        else if !text.trim().is_empty() { apply = Some(text.clone()); }
                    }
                    for (i, (t, n)) in sugg.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(w - 20.0, 22.0), Sense::click());
                        if i == sel { ui.painter().rect_filled(r, 3.0, p.hover); }
                        ui.painter().text(Pos2::new(r.min.x + 6.0, r.center().y), Align2::LEFT_CENTER,
                            fit_text(t, 11.5, r.width() - 60.0), FontId::proportional(11.5), p.text);
                        ui.painter().text(Pos2::new(r.max.x - 6.0, r.center().y), Align2::RIGHT_CENTER,
                            format!("{}", n), FontId::proportional(10.0), p.weak);
                        if resp.clicked() { apply = Some(t.clone()); }
                    }
                    if sugg.is_empty() && !text.trim().is_empty() {
                        ui.label(RichText::new(format!("沒有既有關鍵字符合；Enter 會新建「{}」", text.trim())).size(10.5).color(p.weak));
                    }
                });
        });
    app.tagbar_text = text;
    app.tagbar_sel = sel;
    if let Some(t) = apply {
        app.tagbar_ate = ctx.input(|i| i.time);
        app.tagbar_open = false;
        app.tagbar_focus = false;
        app.tagbar_text.clear();
        app.tagbar_sel = 0;
        acts.push(Act::TagBarApply(t));
    } else if close {
        app.tagbar_ate = ctx.input(|i| i.time);
        app.tagbar_open = false;
        app.tagbar_text.clear();
        app.tagbar_sel = 0;
    }
}

fn rename_overlay(ctx: &egui::Context, app: &mut App, _p: &Pal, acts: &mut Vec<Act>) {
    let Some((path, ext, fresh)) = app.rename_edit.as_ref()
        .map(|r| (r.path.clone(), r.ext.clone(), r.fresh)) else { return };
    let mut stem = app.rename_edit.as_ref().map(|r| r.stem.clone()).unwrap_or_default();
    let cell = app.thumb_rects.iter().find(|(pth, _)| pth == &path).map(|(_, r)| *r);
    let screen = ctx.screen_rect();
    let cell = cell.unwrap_or_else(|| Rect::from_min_size(
        Pos2::new(screen.center().x - 110.0, screen.center().y), Vec2::new(220.0, 22.0)));
    let w = (cell.width() - 12.0).clamp(120.0, 320.0);
    let pos = Pos2::new(cell.min.x + 5.0, (cell.max.y - 23.0).max(cell.min.y + 4.0));
    let mut editor = Rect::NOTHING;
    egui::Area::new(egui::Id::new("rename_inline"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(Color32::from_rgb(0xFD, 0xFD, 0xFD))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x2C, 0x7C, 0xD6)))
                .rounding(egui::Rounding::same(2.0))
                .inner_margin(egui::Margin::symmetric(3.0, 1.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 1.0;
                        let resp = ui.add(egui::TextEdit::singleline(&mut stem)
                            .desired_width(w)
                            .font(egui::FontId::proportional(11.5))
                            .margin(egui::Margin::symmetric(2.0, 2.0))
                            .frame(false));
                        if fresh {
                            resp.request_focus();
                            // Explorer 的行為：一按 F2，主檔名整段反白，直接打字就換掉
                            let n = stem.chars().count();
                            if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                                st.store(ctx, resp.id);
                            }
                        }
                        editor = resp.rect;
                        if !ext.is_empty() {
                            ui.label(egui::RichText::new(format!(".{}", ext)).size(11.5)
                                .color(Color32::from_rgb(0x6A, 0x6A, 0x6A)));
                        }
                    });
                });
        });
    if let Some(r) = app.rename_edit.as_mut() {
        r.stem = stem;
        if fresh { r.fresh = false; }
    }
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let clicked_out = ctx.input(|i| {
        i.pointer.any_click()
            && i.pointer.interact_pos().map(|q| !editor.is_positive() || !editor.contains(q)).unwrap_or(false)
    });
    if esc { acts.push(Act::RenameCancel); }
    else if enter || (clicked_out && !fresh) { acts.push(Act::RenameCommit); }
}

/// 採集選項共用下拉：labels 與 vals 成對；圖片／文件兩模式同檔位同用法。
fn collect_combo_u8(ui: &mut egui::Ui, p: &Pal, id: &str, label: &str, cur: u8,
                    labels: &[&str], vals: &[u8]) -> u8 {
    let mut v = cur;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(p.text));
        egui::ComboBox::from_id_salt(id)
            .selected_text(labels[vals.iter().position(|x| *x == cur).unwrap_or(0)])
            .width(110.0).show_ui(ui, |ui| {
                for (l, x) in labels.iter().zip(vals.iter()) {
                    if ui.selectable_label(cur == *x, *l).clicked() { v = *x; }
                }
            });
    });
    v
}

fn dialogs(ctx: &egui::Context, app: &mut App, _p: &Pal, acts: &mut Vec<Act>) {
    // 對話框一律用「不透明」的調色盤：面板半透明時字會透出底下的照片，看不清楚
    let pd = crate::palette::palette_at(0).pal; // 介面配色已移除：固定出廠亮色
    let p = &pd;
    let d = app.dialog.clone();
    if matches!(d, crate::app::Dialog::None) { return; }
    // 字形替換表：主程序自有視窗（從 TypeSwap 搬來），最後套用、優先於 OpenCC。
    // 放在 match 之前處理，避免與 &mut app.dialog 的匹配借用打架。
    if matches!(d, crate::app::Dialog::GlyphSub) {
        glyph_sub_window(ctx, app, p, acts);
        return;
    }
    let mut commit = false;
    let mut close = false;

    match &mut app.dialog {
        crate::app::Dialog::BatchRename => {
            let names: Vec<String> = app.selected_paths().iter()
                .filter_map(|q| q.file_name().map(|s| s.to_string_lossy().to_string())).collect();
            let mut go = false;
            let mut cancel = false;
            let acd = &mut app.rn_acd;
            let seq0 = names.first().map(|f| acd.seq_start(f)).unwrap_or(1);
            dlg_show(ctx, "重新命名", "批次重新命名", p, |ui| {
                // 852 是 980 寬主視窗下的排版值；視窗更窄時按可用寬度縮，避免橫向溢出。
                let bw = 852.0_f32.min((ctx.screen_rect().width() - 120.0).max(680.0));
                ui.set_width(bw);
                ui.horizontal_top(|ui| {
                    // 左：六個操作（勾選框＋選葉）
                    ui.vertical(|ui| {
                        ui.set_width(196.0);
                        ui.label(RichText::new("重新命名作業：").size(11.0).color(p.weak));
                        ui.add_space(3.0);
                        for i in 0..6 {
                            let sel = acd.sel == i;
                            let mut on = acd.on[i];
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut on, "").changed() { acd.on[i] = on; }
                                let b = egui::Button::new(RichText::new(crate::acd::OP_NAMES[i]).size(12.0)
                                    .color(if on { p.text } else { p.weak }))
                                    .fill(if sel { p.accent_soft } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(150.0, 22.0));
                                if ui.add(b).clicked() { acd.sel = i; }
                            });
                        }
                    });
                    ui.add_space(10.0);
                    // 中：該葉設定（依既有設計 的欄位）
                    ui.vertical(|ui| {
                        ui.set_width(392.0);
                        let sel_i = acd.sel.min(crate::acd::OP_NAMES.len() - 1); // v1.179：髒索引兜底
                        ui.label(RichText::new(format!("{} 設定：", crate::acd::OP_NAMES.get(sel_i).copied().unwrap_or("範本"))).size(11.0).color(p.weak));
                        ui.add_space(4.0);
                        match acd.sel {
                            0 => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("範本").size(12.0).color(p.text));
                                    ui.add_sized([236.0, 22.0], egui::TextEdit::singleline(&mut acd.template).font(egui::TextStyle::Monospace));
                                });
                                ui.add_space(3.0);
                                ui.label(RichText::new("＊＝原檔名　＃＝序號（### 表示三位補零）").size(11.0).color(p.weak));
                                ui.add_space(6.0);
                                ui.checkbox(&mut acd.digit_seq, RichText::new("序號依原檔名數字遞增").size(12.0));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut acd.start_fixed, RichText::new("從指定號碼開始").size(12.0));
                                    if acd.start_fixed {
                                        ui.add(egui::DragValue::new(&mut acd.start_val).range(1..=999999));
                                    }
                                });
                            }
                            1 => {
                                for (lab, v) in [("尋找", &mut acd.find), ("取代為", &mut acd.repl)] {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(lab).size(12.0).color(p.text));
                                        ui.add_sized([246.0, 22.0], egui::TextEdit::singleline(v));
                                    });
                                    ui.add_space(3.0);
                                }
                                ui.checkbox(&mut acd.find_case, RichText::new("區分大小寫").size(12.0));
                                ui.checkbox(&mut acd.find_ext, RichText::new("包括副檔名").size(12.0));
                            }
                            2 => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("主檔名").size(12.0).color(p.text));
                                    egui::ComboBox::from_id_salt("rn_case_n").selected_text(["小寫", "大寫", "字首大寫", "不變更"][acd.case_name as usize])
                                        .width(120.0).show_ui(ui, |ui| {
                                            for (k, l) in ["小寫", "大寫", "字首大寫", "不變更"].iter().enumerate() {
                                                if ui.selectable_label(acd.case_name as usize == k, *l).clicked() { acd.case_name = k as u8; }
                                            }
                                        });
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("副檔名").size(12.0).color(p.text));
                                    egui::ComboBox::from_id_salt("rn_case_e").selected_text(["小寫", "大寫", "字首大寫", "不變更"][acd.case_ext as usize])
                                        .width(120.0).show_ui(ui, |ui| {
                                            for (k, l) in ["小寫", "大寫", "字首大寫", "不變更"].iter().enumerate() {
                                                if ui.selectable_label(acd.case_ext as usize == k, *l).clicked() { acd.case_ext = k as u8; }
                                            }
                                        });
                                });
                            }
                            3 => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("插入文字").size(12.0).color(p.text));
                                    ui.add_sized([200.0, 22.0], egui::TextEdit::singleline(&mut acd.insert));
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("位置").size(12.0).color(p.text));
                                    egui::ComboBox::from_id_salt("rn_ins").selected_text(["前綴", "後綴", "指定位置", "在文字之後", "在文字之前"][acd.ins_pos as usize])
                                        .width(120.0).show_ui(ui, |ui| {
                                            for (k, l) in ["前綴", "後綴", "指定位置", "在文字之後", "在文字之前"].iter().enumerate() {
                                                if ui.selectable_label(acd.ins_pos as usize == k, *l).clicked() { acd.ins_pos = k as u8; }
                                            }
                                        });
                                    if acd.ins_pos == 2 { ui.add(egui::DragValue::new(&mut acd.ins_idx).range(1..=99)); }
                                });
                                ui.add_space(4.0);
                                ui.checkbox(&mut acd.ins_ext, RichText::new("包括副檔名").size(12.0));
                                ui.checkbox(&mut acd.ins_rtl, RichText::new("由右至左計算位置").size(12.0));
                            }
                            4 => {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("從第").size(12.0).color(p.text));
                                    ui.add(egui::DragValue::new(&mut acd.rm_pos).range(1..=99));
                                    ui.label(RichText::new("個字起移除").size(12.0).color(p.text));
                                    ui.add(egui::DragValue::new(&mut acd.rm_count).range(0..=99));
                                    ui.label(RichText::new("個字").size(12.0).color(p.text));
                                });
                                ui.add_space(4.0);
                                ui.checkbox(&mut acd.rm_to_end, RichText::new("移除到結尾").size(12.0));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("空白").size(12.0).color(p.text));
                                    egui::ComboBox::from_id_salt("rn_rm_ws").selected_text(["全部移除", "移除後置空白", "移除連續空白", "取代為"][acd.rm_space as usize])
                                        .width(130.0).show_ui(ui, |ui| {
                                            for (k, l) in ["全部移除", "移除後置空白", "移除連續空白", "取代為"].iter().enumerate() {
                                                if ui.selectable_label(acd.rm_space as usize == k, *l).clicked() { acd.rm_space = k as u8; }
                                            }
                                        });
                                    if acd.rm_space == 3 { ui.add_sized([80.0, 20.0], egui::TextEdit::singleline(&mut acd.rm_space_with)); }
                                });
                            }
                            _ => {
                                ui.checkbox(&mut acd.time_back, RichText::new("往前調整").size(12.0));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("秒數").size(12.0).color(p.text));
                                    ui.add(egui::DragValue::new(&mut acd.time_secs).range(0..=86400));
                                });
                                ui.add_space(4.0);
                                ui.label(RichText::new("修改時間會直接寫回檔案（EXIF 的拍攝時間）").size(11.0).color(p.weak));
                            }
                        }
                    });
                    ui.add_space(10.0);
                    // 右：即時預覽
                    ui.vertical(|ui| {
                        ui.set_width(236.0);
                        ui.label(RichText::new("新名稱預覽：").size(11.0).color(p.weak));
                        ui.add_space(2.0);
                        scroll_box(ui, Axis::V, "rn_prev", ScrollOpts { max_h: Some(236.0), auto_shrink: [false, false], ..Default::default() }, |ui| {
                            ui.set_width(230.0);
                            for (i, n) in names.iter().take(40).enumerate() {
                                let nn = acd.new_name(n, seq0 + i as u32);
                                let same = nn == *n;
                                ui.label(RichText::new(nn).size(12.0).color(if same { p.weak } else { p.text }));
                            }
                            if names.is_empty() { ui.label(RichText::new("（沒有選取影像）").size(11.0).color(p.weak)); }
                        });
                    });
                });
                // 進階（依既有設計 的「進階(C)…」）：重複名稱時的行為
                if acd.adv_open {
                    ui.add_space(6.0);
                    egui::Frame::none().fill(p.hover).rounding(crate::theme::R_CONTROL)
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0)).show(ui, |ui| {
                        ui.set_width(828.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("重複名稱時：").size(12.0).color(p.text));
                            ui.radio_value(&mut acd.dup_mode, 2u8, "自動加 _2、_3");
                            ui.radio_value(&mut acd.dup_mode, 1u8, "跳過該張");
                            ui.label(RichText::new("同一個資料夾裡已經有同名檔案時的行為").size(11.0).color(p.weak));
                        });
                    });
                }
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("重設").min_size(Vec2::new(64.0, 26.0))).clicked() {
                        *acd = crate::acd::Acd::default();
                    }
                    if ui.add(egui::Button::new("進階 (C)…").min_size(Vec2::new(88.0, 26.0)))
                        .on_hover_text("重複名稱時要跳過還是自動加序號").clicked() {
                        acd.adv_open = !acd.adv_open;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new("取消 (C)").min_size(Vec2::new(72.0, 26.0))).clicked() { cancel = true; }
                        if ui.add(egui::Button::new("重新命名 (R)").min_size(Vec2::new(84.0, 26.0))).on_hover_text("套用這些規則，真的改名").clicked() { go = true; }
                    });
                });
            });
            if go { acts.push(Act::BatchRenameApply); }
            if go || cancel { app.dialog = crate::app::Dialog::None; }
        }
        crate::app::Dialog::NewTagDef { path } => {
            dlg_show(ctx, "newtagdef", "新增關鍵字", p, |ui| {
                ui.label(RichText::new("完整關鍵字路徑（父|子），已帶好父層").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(path).desired_width(280.0).hint_text("季節|冬"));
                ui.horizontal(|ui| {
                    if ui.button("建立").clicked() { commit = true; }
                    if ui.button("取消").clicked() { close = true; }
                });
            });
        }
        crate::app::Dialog::RenameTagDef { from, text } => {
            dlg_show(ctx, "renametagdef", "重新命名關鍵字", p, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new("完整關鍵字路徑（父|子）；整支子孫跟著改名").size(11.0).color(p.weak));
                let r = ui.add(egui::TextEdit::singleline(text).desired_width(340.0));
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) { r.surrender_focus(); commit = true; }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("確定").clicked() { commit = true; }
                    if ui.button("取消").clicked() { close = true; }
                });
            });
            let _ = from;
        }
        crate::app::Dialog::TagProps { path, synonyms, shortcut, person } => {
            dlg_show(ctx, "tagprops", "關鍵字屬性", p, |ui| {
                ui.set_width(390.0);
                ui.label(RichText::new(path.as_str()).size(12.0).color(p.accent));
                ui.add_space(4.0);
                ui.label(RichText::new("同義詞（逗號分隔；滑鼠懸停會顯示，可做為備註）").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(synonyms).desired_width(370.0).hint_text("街頭, 街拍, 路人"));
                ui.add_space(5.0);
                ui.label(RichText::new("快捷鍵（選取照片後按一下＝套用／移除；如 ctrl+shift+a）").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(shortcut).desired_width(370.0).hint_text("留空＝不設"));
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let mut v = *person;
                    if toggle(ui, v, p).clicked() { v = !v; }
                    if v != *person { *person = v; }
                    ui.label(RichText::new("人物詞（把這個詞標成「指人」，樹裡換頭像圖標）").size(11.0).color(p.weak));
                });
                ui.add_space(8.0);
                ui.label(RichText::new("只寫入軟體設定，不改照片任何位元組。").size(10.0).color(p.weak));
                ui.horizontal(|ui| {
                    if ui.button("儲存").clicked() { commit = true; }
                    if ui.button("取消").clicked() { close = true; }
                });
            });
        }
        crate::app::Dialog::AlbumRename { path, text } => {
            dlg_show(ctx, "重新命名相簿", "重新命名…", p, |ui| {
                ui.set_width(340.0);
                ui.spacing_mut().slider_width = 190.0;
                ui.label(RichText::new("輸入新的資料夾名稱：").size(12.0).color(p.weak));
                let r = ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) { r.surrender_focus(); commit = true; }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("確定").clicked() { commit = true; }
                    if ui.button("取消").clicked() { close = true; }
                });
            });
            let _ = path;
        }
        crate::app::Dialog::Confirm { msg, action } => {
            dlg_show(ctx, "confirm", "請確認", p, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(msg.clone()).size(12.0).color(p.text));
                ui.add_space(8.0);
                // Esc 等同取消；純鼠標兩鈕亦可操作。
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
                ui.horizontal(|ui| {
                    let ok_label = match action {
                        crate::app::ConfirmAct::Trash => "移至回收筒",
                        crate::app::ConfirmAct::TrashPermanent => "永久刪除",
                        _ => "確定",
                    };
                    if ui.button(ok_label).clicked() { commit = true; }
                    if ui.button("取消").clicked() { close = true; }
                });
            });
        }
        crate::app::Dialog::Cull => {
            dlg_show(ctx, "cull", "選片", p, |ui| {
                ui.set_width(760.0);
                let groups = app.cull_shots.iter().map(|s| s.group).max().unwrap_or(0);
                let head = if app.cull_busy {
                    app.cull_progress.clone()
                } else if app.cull_shots.is_empty() {
                    "尚未分析。按「開始分析」掃描目前資料夾的畫質、雜訊與相似連拍。".to_string()
                } else {
                    format!("{} 張照片・相似組 {} 組・建議保留 {} 張、移除 {} 張",
                        app.cull_shots.len(), groups,
                        app.cull_shots.iter().filter(|s| s.verdict == crate::cull::KEEP).count(),
                        app.cull_shots.iter().filter(|s| s.verdict == crate::cull::REMOVE).count())
                };
                ui.label(RichText::new(head).size(11.0).color(p.weak));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let scan = ui.add_enabled(!app.cull_busy, egui::Button::new(RichText::new("開始分析").size(12.0))
                        .min_size(Vec2::new(78.0, 24.0)));
                    if scan.clicked() { acts.push(Act::CullScan); }
                    let has = !app.cull_shots.is_empty();
                    if ui.add_enabled(has, egui::Button::new(RichText::new("一鍵採納").size(12.0)).min_size(Vec2::new(78.0, 24.0))).clicked() {
                        acts.push(Act::CullAdopt);
                    }
                    if ui.add_enabled(has, egui::Button::new(RichText::new("只留每組最佳").size(12.0)).min_size(Vec2::new(100.0, 24.0))).clicked() {
                        acts.push(Act::CullOnlyBest);
                    }
                    if ui.add_enabled(has, egui::Button::new(RichText::new("清除標記").size(12.0)).min_size(Vec2::new(78.0, 24.0))).clicked() {
                        acts.push(Act::CullClear);
                    }
                    let mut sync = app.cull_sync;
                    if ui.checkbox(&mut sync, RichText::new("連拍同步").size(11.0)).changed() { app.cull_sync = sync; }
                    ui.label(RichText::new("只寫保留／移除旗標，不動檔案；點一列可切換建議").size(10.0).color(p.weak));
                });
                ui.add_space(4.0);
                ui.separator();
                if app.cull_shots.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new("分析完會列出每張的評分與建議，並把相似連拍歸成同一組。").size(11.0).color(p.weak));
                    return;
                }
                scroll_box(ui, Axis::V, "cull", ScrollOpts { max_h: Some(400.0), ..Default::default() }, |ui| {
                    let rows: Vec<(usize, String, f32, u8, String, usize, bool, bool)> = app.cull_shots.iter().enumerate()
                        .map(|(i, s)| (i,
                            s.path.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(),
                            s.score, s.verdict, s.reason.clone(), s.group, s.best, s.exact))
                        .collect();
                    let mut last_group = 0usize;
                    for (i, name, score, verdict, reason, group, best, exact) in rows {
                        if group != last_group && group > 0 {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("相似組 {}（{}）", group, if best { "本組最佳" } else { "組員" })).size(10.0).color(p.weak));
                        }
                        last_group = group;
                        let (tag, col) = match verdict {
                            crate::cull::KEEP => ("保留", Color32::from_rgb(0x2E, 0x9E, 0x5B)),
                            crate::cull::REMOVE => ("移除", Color32::from_rgb(0xC4, 0x2B, 0x1C)),
                            _ => ("再看", Color32::from_rgb(0xC8, 0x8A, 0x1A)),
                        };
                        let rr = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click()).0;
                        let resp = ui.interact(rr, egui::Id::new(("cull_row", i)), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(rr, 3.0, p.hover); }
                        let pnt = ui.painter();
                        pnt.rect_filled(Rect::from_min_size(Pos2::new(rr.min.x + 2.0, rr.center().y - 2.0), Vec2::new(4.0, 4.0)), 0.0, col);
                        pnt.text(Pos2::new(rr.min.x + 14.0, rr.center().y), Align2::LEFT_CENTER, &name,
                                 FontId::proportional(11.0), p.text);
                        pnt.text(Pos2::new(rr.min.x + 300.0, rr.center().y), Align2::LEFT_CENTER, format!("{:.0}", score),
                                 FontId::proportional(11.0), p.weak);
                        pnt.text(Pos2::new(rr.min.x + 350.0, rr.center().y), Align2::LEFT_CENTER, tag,
                                 FontId::proportional(11.0), col);
                        let tail = if exact && !reason.is_empty() { format!("{}・完全重複", reason) } else { reason.clone() };
                        pnt.text(Pos2::new(rr.min.x + 396.0, rr.center().y), Align2::LEFT_CENTER, tail,
                                 FontId::proportional(10.0), p.weak);
                        if resp.clicked() { acts.push(Act::CullToggle(i)); }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| { if ui.button("關閉").clicked() { acts.push(Act::CloseDialog); } });
            });
        }
        crate::app::Dialog::Collect => {
            dlg_show(ctx, "collect", "採集網圖", p, |ui| {
                ui.set_width(640.0);
                // 來源：與文件模式同一套 X 帳號／通用網址。
                ui.horizontal_top(|ui| {
                    let any = app.cfg.collect_source == crate::collect::SOURCE_ANY;
                    ui.label(RichText::new("來源").size(11.0).color(p.text));
                    egui::ComboBox::from_id_salt("col_source")
                        .selected_text(if any { "通用網址" } else { "X 帳號" })
                        .width(110.0).show_ui(ui, |ui| {
                            if ui.selectable_label(!any, "X 帳號").clicked() {
                                app.cfg.collect_source = crate::collect::SOURCE_X; app.mark_cfg_dirty();
                            }
                            if ui.selectable_label(any, "通用網址").clicked() {
                                app.cfg.collect_source = crate::collect::SOURCE_ANY; app.mark_cfg_dirty();
                            }
                        });
                });
                // 輸入框 ＋ 粘貼並開始
                ui.horizontal_top(|ui| {
                    let any = app.cfg.collect_source == crate::collect::SOURCE_ANY;
                    ui.add_sized([420.0, 26.0], egui::TextEdit::singleline(&mut app.collect_url)
                        .hint_text(if any { "貼上 gallery-dl 支援的網址（http／https）" }
                                   else { "貼上 X 帳號／群組／貼文網址（含回覆）" }));
                    let go = ui.add_enabled(!app.collect_busy, egui::Button::new(RichText::new("粘貼並開始").size(12.0))
                        .min_size(Vec2::new(110.0, 26.0)));
                    if go.clicked() { acts.push(Act::CollectStart); }
                });
                // 開始前選好收入的收藏夾：抓完直接入庫
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("收入收藏夾").size(11.0).color(p.text));
                    let cols: Vec<(u64, String)> = app.cfg.cols.iter().map(|c| (c.id, c.name.clone())).collect();
                    let sel = cols.iter().find(|(id, _)| *id == app.cfg.collect_last_col)
                        .map(|(_, n)| n.clone())
                        .or_else(|| cols.first().map(|(_, n)| n.clone()))
                        .unwrap_or_else(|| "選擇收藏夾".into());
                    egui::ComboBox::from_id_salt("col_target").selected_text(sel)
                        .width(200.0).show_ui(ui, |ui| {
                            for (id, name) in cols {
                                if ui.selectable_label(app.cfg.collect_last_col == id, name).clicked() {
                                    app.cfg.collect_last_col = id;
                                    app.mark_cfg_dirty();
                                }
                            }
                        });
                });
                if app.cfg.cols.is_empty() {
                    ui.label(RichText::new("目前沒有收藏夾，請先建立一個").size(10.0).color(p.weak));
                }
                // 選項 ▾（摺疊開關，純滑鼠）
                let tri = if app.collect_expand { "選項 ▴" } else { "選項 ▾" };
                if ui.button(RichText::new(tri).size(11.0).color(p.weak)).clicked() {
                    app.collect_expand = !app.collect_expand;
                }
                if app.collect_expand {
                    ui.indent("collect_opts", |ui| {
                        // ① 最多張數：200／500／1000／全部，預設全部（新方案）。
                        let n = collect_combo_u8(ui, p, "col_limit", "最多張數", app.cfg.collect_limit,
                            &["200", "500", "1000", "全部"], &[0, 1, 3, 2]);
                        if n != app.cfg.collect_limit { app.cfg.collect_limit = n; app.mark_cfg_dirty(); }
                        // ② 最小尺寸：短邊像素；面積 ≥1.5 MP 兜底；多一檔「不過濾」。
                        let n = collect_combo_u8(ui, p, "col_min", "最小尺寸", app.cfg.collect_min_side,
                            &["512", "720", "1080", "不過濾"], &[0, 1, 2, 3]);
                        if n != app.cfg.collect_min_side { app.cfg.collect_min_side = n; app.mark_cfg_dirty(); }
                        // ③ 請求間隔（與文件模式同一檔位）。
                        let n = collect_combo_u8(ui, p, "col_sleep", "請求間隔", app.cfg.collect_sleep,
                            &["0 秒", "2 秒", "4 秒", "8 秒"], &[0, 2, 4, 8]);
                        if n != app.cfg.collect_sleep { app.cfg.collect_sleep = n; app.mark_cfg_dirty(); }
                        // ④ 抓取範圍：0＝不加 --range 抓完整時間線（新方案預設）。
                        let n = collect_combo_u8(ui, p, "col_pages", "抓取範圍", app.cfg.collect_pages.min(20) as u8,
                            &["全部", "1", "3", "5", "10", "20"], &[0, 1, 3, 5, 10, 20]);
                        if n as u16 != app.cfg.collect_pages { app.cfg.collect_pages = n as u16; app.mark_cfg_dirty(); }
                        // ⑤ 中轉資料夾（與文件模式同一講法）。
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("中轉資料夾").size(11.0).color(p.text));
                            let mut t = app.cfg.collect_dir.clone();
                            let te = egui::TextEdit::singleline(&mut t)
                                .hint_text("空白＝使用者目錄 jhenhuajing/collect").desired_width(380.0);
                            if ui.add(te).changed() { app.cfg.collect_dir = t; app.mark_cfg_dirty(); }
                        });
                        // ⑥ 其餘開關全部與文件模式一致；下載本身固定原圖／原視頻，不給降畫質開關。
                        ui.horizontal_wrapped(|ui| {
                            let mut toggles: Vec<(&str, bool)> = vec![
                                ("視頻", app.cfg.collect_keep_long),
                                ("GIF", app.cfg.collect_allow_gif),
                                ("中繼資料", app.cfg.collect_write_meta),
                                ("按來源改名", app.cfg.collect_rename),
                                ("轉推", app.cfg.collect_keep_retweets),
                                ("回覆貼文", app.cfg.collect_include_replies),
                                ("群組時間線", app.cfg.collect_include_communities),
                                ("整串回覆", app.cfg.collect_include_conversations),
                            ];
                            for (label, mut value) in toggles.drain(..) {
                                if ui.toggle_value(&mut value, label).changed() {
                                    match label {
                                        "視頻" => app.cfg.collect_keep_long = value,
                                        "GIF" => app.cfg.collect_allow_gif = value,
                                        "中繼資料" => app.cfg.collect_write_meta = value,
                                        "按來源改名" => app.cfg.collect_rename = value,
                                        "回覆貼文" => app.cfg.collect_include_replies = value,
                                        "群組時間線" => app.cfg.collect_include_communities = value,
                                        "整串回覆" => app.cfg.collect_include_conversations = value,
                                        _ => app.cfg.collect_keep_retweets = value,
                                    }
                                    app.mark_cfg_dirty();
                                }
                            }
                        });
                        ui.label(RichText::new("回覆貼文＝你在別的帖下回的圖；群組時間線＝已加入社群裡的圖；整串回覆＝貼文下面別人回的圖")
                            .size(10.0).color(p.weak));
                    });
                }
                ui.add_space(6.0);
                // 進度條：背景已落盤檔數 ÷ 張數上限；上限＝全部時走往返動畫表示「仍在跑」。
                if app.collect_busy {
                    let frac = match crate::collect::limit_count(app.cfg.collect_limit) {
                        Some(n) if n > 0 => (app.collect_filter.kept as f32 / n as f32).min(1.0),
                        _ => (app.tick as f32 * 0.04).sin().abs(),
                    };
                    ui.add(egui::ProgressBar::new(frac).desired_width(620.0));
                }
                // 三數結果行：候選 · 保留 · 跳過
                let f = &app.collect_filter;
                ui.label(RichText::new(format!("候選 {} · 保留 {} · 跳過 {}", f.candidates, f.kept, f.skipped()))
                    .size(11.0).color(p.text));
                if f.pages > 0 {
                    ui.label(RichText::new(format!("已翻 {} 葉，保留 {} 張", f.pages, f.kept)).size(10.0).color(p.weak));
                }
                if !app.collect_status.is_empty() {
                    ui.label(RichText::new(&app.collect_status).size(11.0).color(Color32::from_rgb(0xC4, 0x2B, 0x1C)));
                }
                // 429 限流：給一顆重試鈕，不必關窗重貼網址。
                if app.collect_status.starts_with("429") && !app.collect_busy {
                    if ui.button(RichText::new("重試").size(11.0)).clicked() { acts.push(Act::CollectStart); }
                }
                // 換夾子（跑完可整批搬到別的收藏夾，純滑鼠）
                if !app.collect_staged.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("換夾子").size(11.0).color(p.text));
                        let cols: Vec<(u64, String)> = app.cfg.cols.iter().map(|c| (c.id, c.name.clone())).collect();
                        egui::ComboBox::from_id_salt("col_move").selected_text("選擇收藏夾")
                            .width(200.0).show_ui(ui, |ui| {
                                for (id, name) in cols {
                                    if ui.selectable_label(false, name).clicked() {
                                        acts.push(Act::CollectMoveTo(id));
                                    }
                                }
                            });
                    });
                }
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("僅抓公開帳號，版權歸原作者").size(10.0).color(p.weak));
                ui.add_space(4.0);
                ui.horizontal(|ui| { if ui.button("關閉").clicked() { acts.push(Act::CloseDialog); } });
            });
        }
        crate::app::Dialog::DocCollect => {
            dlg_show(ctx, "doc_collect", "採集（文件模式）", p, |ui| {
                ui.set_width(700.0);
                // 來源：X 帳號（向後相容）／gallery-dl 通用網址。
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("來源").size(11.0).color(p.text));
                    egui::ComboBox::from_id_salt("dc_source").selected_text(
                        if app.cfg.doc_collect_source == crate::collect::SOURCE_ANY { "通用網址" } else { "X 帳號" })
                        .width(110.0).show_ui(ui, |ui| {
                            if ui.selectable_label(app.cfg.doc_collect_source == crate::collect::SOURCE_X, "X 帳號").clicked() {
                                app.cfg.doc_collect_source = crate::collect::SOURCE_X; app.mark_cfg_dirty();
                            }
                            if ui.selectable_label(app.cfg.doc_collect_source == crate::collect::SOURCE_ANY, "通用網址").clicked() {
                                app.cfg.doc_collect_source = crate::collect::SOURCE_ANY; app.mark_cfg_dirty();
                            }
                        });
                    ui.add_sized([330.0, 26.0], egui::TextEdit::singleline(&mut app.doc_collect_url)
                        .hint_text(if app.cfg.doc_collect_source == crate::collect::SOURCE_ANY {
                            "貼上 gallery-dl 支援的帖子／相簿／使用者網址"
                        } else {
                            "貼上 X 帳號／群組／貼文網址（含回覆）"
                        }));
                    let go = ui.add_enabled(!app.doc_collect_busy,
                        egui::Button::new(RichText::new("下載").size(12.0)).min_size(Vec2::new(70.0, 26.0)));
                    if go.clicked() { acts.push(Act::DocCollectStart); }
                });
                // 落點：三份文件收藏互不相通；0＝只下載。
                let owner = crate::docbook::doc_fav_owner(&app.doc.doc_ribbon_tab);
                let targets: Vec<(u8, u64, String)> = {
                    let mut v = vec![(0u8, 0u64, "只下載，不加入收藏".to_string())];
                    v.extend(app.cfg.doc_groups.iter().filter(|g| g.owner == owner)
                        .map(|g| (1u8, g.id, format!("Ribbon・{}", g.name))));
                    v.extend(app.cfg.doc_home_favs.iter()
                        .map(|g| (2u8, g.id, format!("主葉・{}", g.name))));
                    v.extend(app.cfg.doc_addr_favs.iter()
                        .map(|g| (3u8, g.id, format!("菜單・{}", g.name))));
                    v
                };
                let cur = targets.iter().find(|(k, id, _)| *k == app.cfg.doc_collect_target_kind && *id == app.cfg.doc_collect_target_id)
                    .map(|(_, _, n)| n.clone()).unwrap_or_else(|| targets[0].2.clone());
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("收入").size(11.0).color(p.text));
                    egui::ComboBox::from_id_salt("dc_target").selected_text(cur).width(300.0).show_ui(ui, |ui| {
                        for (k, id, name) in &targets {
                            if ui.selectable_label(app.cfg.doc_collect_target_kind == *k
                                && app.cfg.doc_collect_target_id == *id, name).clicked() {
                                app.cfg.doc_collect_target_kind = *k;
                                app.cfg.doc_collect_target_id = *id;
                                app.mark_cfg_dirty();
                            }
                        }
                    });
                });
                let tri = if app.doc_collect_expand { "選項 ▴" } else { "選項 ▾" };
                if ui.button(RichText::new(tri).size(11.0).color(p.weak)).clicked() {
                    app.doc_collect_expand = !app.doc_collect_expand;
                }
                if app.doc_collect_expand {
                    ui.indent("dc_opts", |ui| {
                        // 共用同一顆下拉：與圖片模式同檔位，避免兩邊又長出不同選項。
                        let n = collect_combo_u8(ui, p, "dc_limit", "最多張數", app.cfg.doc_collect_limit,
                            &["200", "500", "1000", "全部"], &[0, 1, 3, 2]);
                        if n != app.cfg.doc_collect_limit { app.cfg.doc_collect_limit = n; app.mark_cfg_dirty(); }
                        let n = collect_combo_u8(ui, p, "dc_min", "最小尺寸", app.cfg.doc_collect_min_side,
                            &["512", "720", "1080", "不過濾"], &[0, 1, 2, 3]);
                        if n != app.cfg.doc_collect_min_side { app.cfg.doc_collect_min_side = n; app.mark_cfg_dirty(); }
                        let n = collect_combo_u8(ui, p, "dc_sleep", "請求間隔", app.cfg.doc_collect_sleep,
                            &["0 秒", "2 秒", "4 秒", "8 秒"], &[0, 2, 4, 8]);
                        if n != app.cfg.doc_collect_sleep { app.cfg.doc_collect_sleep = n; app.mark_cfg_dirty(); }
                        // 0＝不加 --range 抓完整時間線（新方案預設）。
                        let n = collect_combo_u8(ui, p, "dc_pages", "抓取範圍", app.cfg.doc_collect_pages.min(20) as u8,
                            &["全部", "1", "3", "5", "10", "20"], &[0, 1, 3, 5, 10, 20]);
                        if n as u16 != app.cfg.doc_collect_pages { app.cfg.doc_collect_pages = n as u16; app.mark_cfg_dirty(); }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("中轉資料夾").size(11.0).color(p.text));
                            let mut t = app.cfg.doc_collect_dir.clone();
                            let te = egui::TextEdit::singleline(&mut t).hint_text("空白＝使用者目錄 jhenhuajing/collect/doc").desired_width(380.0);
                            if ui.add(te).changed() { app.cfg.doc_collect_dir = t; app.mark_cfg_dirty(); }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let mut toggles: Vec<(&str, bool, &str)> = vec![
                                ("視頻", app.cfg.doc_collect_keep_long, "dc_v"),
                                ("GIF", app.cfg.doc_collect_allow_gif, "dc_g"),
                                ("中繼資料", app.cfg.doc_collect_write_meta, "dc_m"),
                                ("按來源改名", app.cfg.doc_collect_rename, "dc_r"),
                                ("轉推", app.cfg.doc_collect_keep_retweets, "dc_rt"),
                                ("回覆貼文", app.cfg.doc_collect_include_replies, "dc_rep"),
                                ("群組時間線", app.cfg.doc_collect_include_communities, "dc_com"),
                                ("整串回覆", app.cfg.doc_collect_include_conversations, "dc_conv"),
                            ];
                            for (label, mut value, _id) in toggles.drain(..) {
                                if ui.toggle_value(&mut value, label).changed() {
                                    match label {
                                        "視頻" => app.cfg.doc_collect_keep_long = value,
                                        "GIF" => app.cfg.doc_collect_allow_gif = value,
                                        "中繼資料" => app.cfg.doc_collect_write_meta = value,
                                        "按來源改名" => app.cfg.doc_collect_rename = value,
                                        "回覆貼文" => app.cfg.doc_collect_include_replies = value,
                                        "群組時間線" => app.cfg.doc_collect_include_communities = value,
                                        "整串回覆" => app.cfg.doc_collect_include_conversations = value,
                                        _ => app.cfg.doc_collect_keep_retweets = value,
                                    }
                                    app.mark_cfg_dirty();
                                }
                            }
                        });
                    });
                }
                if app.doc_collect_busy {
                    let frac = match crate::collect::limit_count(app.cfg.doc_collect_limit) {
                        Some(n) if n > 0 => (app.doc_collect_filter.kept as f32 / n as f32).min(1.0),
                        _ => (app.tick as f32 * 0.04).sin().abs(),
                    };
                    ui.add(egui::ProgressBar::new(frac).desired_width(620.0));
                }
                let f = &app.doc_collect_filter;
                ui.label(RichText::new(format!("候選 {} · 保留 {} · 跳過 {}", f.candidates, f.kept, f.skipped()))
                    .size(11.0).color(p.text));
                if !app.doc_collect_status.is_empty() {
                    ui.label(RichText::new(&app.doc_collect_status).size(11.0).color(Color32::from_rgb(0xC4, 0x2B, 0x1C)));
                }
                if app.doc_collect_status.starts_with("429") && !app.doc_collect_busy {
                    if ui.button(RichText::new("重試").size(11.0)).clicked() { acts.push(Act::DocCollectStart); }
                }
                if !app.doc_collect_staged.is_empty() {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new("這批改投").size(11.0).color(p.text));
                        egui::ComboBox::from_id_salt("dc_move").selected_text("選擇新落點").width(240.0).show_ui(ui, |ui| {
                            for (k, id, name) in &targets {
                                if ui.selectable_label(false, name).clicked() {
                                    acts.push(Act::DocCollectMoveTo(*k, *id));
                                }
                            }
                        });
                    });
                }
                ui.separator();
                ui.label(RichText::new("只下載新檔；原有檔案、名字與資料夾一個字都不動。內容版權歸原作者。")
                    .size(10.0).color(p.weak));
                ui.horizontal(|ui| { if ui.button("關閉").clicked() { acts.push(Act::CloseDialog); } });
            });
        }
        crate::app::Dialog::Settings => {
            // 一律先留一份設定快照，「取消」才有東西可還原。
            if app.set_bak.is_none() { app.set_bak = Some(app.cfg.clone()); }
            // 設定窗的尺寸按「螢幕可用區域」算：大螢幕維持 880×600，
            // 小螢幕（1366×768／1280×720）縮到放得下，內容區寬度也跟著算，
            // 不再出現「視窗比螢幕高」或「右欄被切一半」的異常尺寸。
            let scr0 = ctx.screen_rect();
            let set_w = SET_W.min((scr0.width() - 56.0).max(600.0));
            let set_h = SET_H.min((scr0.height() - 80.0).max(420.0));
            egui::Window::new("設定").collapsible(false).resizable(false).title_bar(false)
                .current_pos(Pos2::new((scr0.width() - set_w) * 0.5, (scr0.height() - set_h) * 0.5))
                .default_width(set_w).fixed_size(Vec2::new(set_w, set_h))
                .constrain_to(scr0.shrink(6.0))
                .frame(egui::Frame::none()
                    // 照 Pulse BuildDialogAcrylicPlate：對話框也吃選單壓克力
                    .fill(crate::theme::popup_fill(p.panel))
                    .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
                    .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                    .inner_margin(egui::Margin { left: 14.0, right: 14.0, top: 0.0, bottom: 14.0 })
                    .shadow(crate::theme::pulse_frame_shadow()))
                .show(ctx, |ui| {
                    // Vista 玻璃標題列（跟主視窗同一套；貼在對話框最上緣）
                    {
                        let wr = ui.max_rect().expand2(egui::vec2(14.0, 0.0));
                        let hb = Rect::from_min_size(wr.min, Vec2::new(wr.width(), 34.0));
                        let pnt = ui.painter().with_clip_rect(wr.expand(2.0));
                        if crate::theme::retro(p) {
                            // Win98 標題列：一片 #C0C0C0，底下 1px 深灰分隔，沒有漸層與白色高光
                            pnt.rect_filled(hb, 0.0, p.panel);
                            pnt.line_segment([Pos2::new(hb.min.x, hb.max.y), Pos2::new(hb.max.x, hb.max.y)],
                                             Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                        } else {
                            acd_caption(&pnt, hb, 11.0, p);
                        }
                        let ink = p.text;
                        pnt.text(Pos2::new(hb.min.x + 15.0, hb.center().y), Align2::LEFT_CENTER,
                                 "設定", FontId::proportional(14.0), ink);
                        let xr = Rect::from_min_size(Pos2::new(hb.max.x - 31.0, hb.center().y - 10.0), Vec2::new(22.0, 20.0));
                        let xresp = ui.interact(xr, egui::Id::new("set_close_x"), Sense::click());
                        if xresp.hovered() { pnt.rect_filled(xr, 3.0, Color32::from_rgb(0xC4, 0x2B, 0x1C)); }
                        let xcol = if xresp.hovered() { Color32::WHITE } else { ink };
                        let xc = xr.center();
                        pnt.line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(crate::theme::BORDER_W, xcol));
                        pnt.line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(crate::theme::BORDER_W, xcol));
                        if xresp.clicked() { close = true; }
                        xresp.on_hover_text("關閉設定（Esc 也可以）");
                    }
                    // 標題列已經寫了「設定」，這裡不再重複一次大字；
                    // 關閉鈕也從內文搬到標題列右端（跟一般視窗一樣，關閉要在標題欄上）。
                    ui.add_space(38.0);
                    // 葉號必須是左邊樹上真的有的那一葉：舊設定（或 JHENHUAJING_SET_PAGE）
                    // 若留著一個已經被拿掉的葉號，右邊會整片空白，所以這裡夾回第 1 葉。
                    let page = if set_nav_groups().iter().any(|(_, items)| items.iter().any(|(_, pg)| *pg == app.set_page)) {
                        app.set_page
                    } else {
                        app.set_page = 2;
                        1
                    };
                    let body_h = (set_h - 34.0 - 62.0).max(300.0);
                    let cw = (set_w - 170.0 - 36.0).max(380.0);
                    // 依既有設計「選項」的版式：左邊一級分類（可折疊）＋二級葉面，右邊只有「這一葉」，
                    // 視窗本身固定 780×560 左右，不再是一整片 1060×900 的大面板。
                    ui.horizontal_top(|ui| {
                        set_nav_tree(ui, app, p, body_h);
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.set_width(cw);
                            ui.label(RichText::new(set_page_name(page)).size(15.5).strong().color(p.text));
                            ui.label(RichText::new("選項會立即生效；按「取消」可整份還原到開窗前。")
                                .size(10.0).color(p.weak));
                            ui.add_space(3.0);
                            let (r0, _) = ui.allocate_exact_size(Vec2::new(cw, 1.0), Sense::hover());
                            ui.painter().rect_filled(r0, 0.0, crate::theme::frame_line(p));
                            ui.add_space(4.0);
                            // 先算好動畫進度（換葉那一幀起算 160ms）
                            let (anim_k, anim_dir) = set_page_anim(ui.ctx(), page, "");
                            let anim_kind = app.cfg.set_anim.clone();
                            // 這一整段葉面內容包成一個閉包，換葉動畫才有東西可以「推／淡」
                            let mut body = |ui: &mut egui::Ui| {
                            scroll_box(ui, Axis::V, "set_scroll", ScrollOpts { max_h: Some(body_h - 32.0), auto_shrink: [false, false], ..Default::default() }, |ui| {
                            ui.set_width(cw - 10.0);
                            if page == 2 {
set_section(ui, p, "管理模式");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "記住上次工作階段的結果", "開程式時回到上次停留的資料夾", 300.0, |ui| {
                                    let mut v = app.cfg.remember_dir;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.remember_dir { app.cfg.remember_dir = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "主資料夾", "沒有記住上次時，啟動就開這個資料夾", 320.0, |ui| {
                                    let mut t = app.cfg.start_dir.clone();
                                    let te = egui::TextEdit::singleline(&mut t).hint_text("例如 D:\\圖片")
                                        .desired_width(230.0).font(FontId::proportional(11.0));
                                    if ui.add(te).changed() { app.cfg.start_dir = t; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "開始資料夾不存在時顯示警告", "主資料夾被刪掉／拔掉隨身碟時提醒一下", 300.0, |ui| {
                                    let mut v = app.cfg.warn_missing_start;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.warn_missing_start { app.cfg.warn_missing_start = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "結束時清除路徑記錄", "關程式時把 ← → 的瀏覽記錄清空", 300.0, |ui| {
                                    let mut v = app.cfg.clear_hist_exit;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.clear_hist_exit { app.cfg.clear_hist_exit = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "使用加號展開資料夾樹狀目錄", "樹上的展開鈕畫成 ＋／－，而不是箭頭", 300.0, |ui| {
                                    let mut v = app.cfg.tree_plus;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_plus { app.cfg.tree_plus = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "正在掃描目標位置", "目前加入監控的資料夾（唯讀，這裡不能改）", 320.0, |ui| {
                                    let p0 = app.cfg.roots.first().map(|r| r.display().to_string()).unwrap_or_default();
                                    ui.add_sized([260.0, 18.0], egui::Label::new(RichText::new(p0).size(11.0).color(p.weak)));
                                });
                            });

                            // ---- 資料夾（依既有設計「工具 → 選項 → 資料夾」）----

                            }

                            if page == 3 {
set_section(ui, p, "資料夾樹／展開·折疊");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "　└ 除非在其他關鍵字葉中打開", "那個分支還開在別的關鍵字葉裡就保留", 300.0, |ui| {
                                    let mut v = app.cfg.tree_collapse_unsel_other;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_collapse_unsel_other { app.cfg.tree_collapse_unsel_other = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "雙擊展開按鈕時同時展開／折疊所有子分支", "雙擊三角形＝整棵子樹一起開／收", 320.0, |ui| {
                                    let mut v = app.cfg.tree_dbl_expand_all;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_dbl_expand_all { app.cfg.tree_dbl_expand_all = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "展開分支時防止滾動", "展開時畫面不跟著跳（樹很長時很有用）", 300.0, |ui| {
                                    let mut v = app.cfg.tree_no_scroll;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_no_scroll { app.cfg.tree_no_scroll = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "拖動到資料夾樹時展開分支", "拖著檔案／資料夾經過哪一列就展開它", 300.0, |ui| {
                                    let mut v = app.cfg.tree_drag_expand;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_drag_expand { app.cfg.tree_drag_expand = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "拖動完成後自動折疊（彈簧式加載）", "剛才為了拖放展開的分支，放手後自己收回去", 320.0, |ui| {
                                    let mut v = app.cfg.tree_drag_collapse;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_drag_collapse { app.cfg.tree_drag_collapse = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "右鍵「關鍵字」自動飛出", "關閉後不再因選圖自動彈出；點一下「關鍵字」才展開", 330.0, |ui| {
                                    let mut v = app.cfg.ctx_kw_fly_auto;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.ctx_kw_fly_auto { app.cfg.ctx_kw_fly_auto = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "展開延遲", "拖到一列上停多久才展開（毫秒）", 300.0, |ui| {
                                    let mut t = format!("{}", app.cfg.tree_expand_delay);
                                    let te = egui::TextEdit::singleline(&mut t).desired_width(64.0)
                                        .font(FontId::proportional(12.0));
                                    if ui.add(te).changed() {
                                        if let Ok(v) = t.trim().parse::<u32>() { app.cfg.tree_expand_delay = v.min(5000); app.mark_cfg_dirty(); }
                                    }
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("毫秒").size(11.0).color(p.weak));
                                });
                                // 照片牆的「就地展開資料夾」整套開關：邏輯一直在 state.rs::expand_toggle／
                                // expand_is_open，但先前設定窗一顆都沒有，只能靠工具列那顆鈕摸到其中一項。
                                set_row(ui, p, "允許就地展開", "照片牆上把子資料夾攤成一格格（工具列那顆資料夾鈕也是切它）", 300.0, |ui| {
                                    let mut v = app.cfg.expand_folders;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.expand_folders { app.cfg.expand_folders = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "自動展開子資料夾", "目前資料夾下的每個子夾直接就地展開，不用一顆顆點", 300.0, |ui| {
                                    let mut v = app.cfg.expand_auto;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.expand_auto { app.cfg.expand_auto = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "Alt＋單擊展開更深一層", "按住 Alt 點展開鈕，連子資料夾的下一層一起攤開", 300.0, |ui| {
                                    let mut v = app.cfg.expand_alt_deep;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.expand_alt_deep { app.cfg.expand_alt_deep = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "摺疊時清除選取", "收起資料夾時，連它裡面選到的照片一起取消選取", 300.0, |ui| {
                                    let mut v = app.cfg.expand_clear_sel;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.expand_clear_sel { app.cfg.expand_clear_sel = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "摺疊時連子夾一起收", "收起資料夾時，它下面已經展開的子夾也一起收回去", 300.0, |ui| {
                                    let mut v = app.cfg.expand_fold_kids;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.expand_fold_kids { app.cfg.expand_fold_kids = v; app.mark_cfg_dirty(); }
                                });
                                // ---- 目錄樹和列表（照 XYplorer「目錄樹和列表」整葉合併進來）----
                                let (sr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
                                ui.painter().text(Pos2::new(sr.min.x + 2.0, sr.center().y), Align2::LEFT_CENTER,
                                    "目錄樹和列表（XYplorer）", FontId::proportional(11.0), p.weak);
                                set_row(ui, p, "檢查資料夾有沒有子資料夾", "沒有的話就不畫展開三角（要 read_dir 一次）", 330.0, |ui| {
                                    let mut v = app.cfg.tree_check_kids;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_check_kids { app.cfg.tree_check_kids = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "記住資料夾樹的狀態", "關掉程式再開，展開過的分支還在", 330.0, |ui| {
                                    let mut v = app.cfg.tree_remember_state;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_remember_state { app.cfg.tree_remember_state = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "顯示本地化的資料夾名稱", "Desktop → 桌面、Downloads → 下載", 330.0, |ui| {
                                    let mut v = app.cfg.tree_local_names;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_local_names { app.cfg.tree_local_names = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "選中的資料夾滾動到頂部", "換資料夾時樹捲到最上面那列（否則置中）", 330.0, |ui| {
                                    let mut v = app.cfg.tree_scroll_top;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.tree_scroll_top { app.cfg.tree_scroll_top = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "列表：載入後自動選第一項", "進到資料夾就先把第一張選起來", 330.0, |ui| {
                                    let mut v = app.cfg.list_sel_first;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.list_sel_first { app.cfg.list_sel_first = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "列表：刪除後選下一個項目", "刪掉這張，選取自動往下走一張", 330.0, |ui| {
                                    let mut v = app.cfg.list_sel_next;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.list_sel_next { app.cfg.list_sel_next = v; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "列表：顯示項目數", "內容列上顯示「N 張」", 330.0, |ui| {
                                    let mut v = app.cfg.list_show_count;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.list_show_count { app.cfg.list_show_count = v; app.mark_cfg_dirty(); }
                                });
                            });

                            // ---- 檔案管理（依既有設計「工具 → 選項 → 檔案管理」）----
                            
                            }

                            if page == 4 {
set_section(ui, p, "檔案管理");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "覆寫重複的檔案", "複製／搬移遇到同名檔怎麼辦", 300.0, |ui| {
                                    let cur = app.cfg.overwrite_mode.clone();
                                    let mut want: Option<String> = None;
                                    for (k, l) in [("ask", "詢問"), ("rename", "重新命名"), ("replace", "取代"), ("ignore", "忽略")] {
                                        if chip(ui, l, cur == k, p).clicked() { want = Some(k.to_string()); }
                                    }
                                    if let Some(w) = want { app.cfg.overwrite_mode = w; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "重新命名的分隔字元", "重新命名時加在檔名後面，例如「_1」", 300.0, |ui| {
                                    let mut t = app.cfg.overwrite_sep.clone();
                                    let te = egui::TextEdit::singleline(&mut t).desired_width(60.0)
                                        .font(FontId::proportional(12.0));
                                    if ui.add(te).changed() { app.cfg.overwrite_sep = t; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "使用資源回收筒", "刪除走程式自己的資源回收筒，可以再撿回來", 300.0, |ui| {
                                    let mut v = app.cfg.use_recycle_bin;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.use_recycle_bin { app.cfg.use_recycle_bin = v; app.mark_cfg_dirty(); }
                                });
                                // 側欄「待分類」的範圍：邏輯在 scan.rs::open_untagged，但先前沒有開關。
                                set_row(ui, p, "待分類只列目前資料夾", "開＝只看這一夾沒標關鍵字的照片；關＝全資料庫一起找", 300.0, |ui| {
                                    let mut v = app.cfg.untagged_cur_dir;
                                    if toggle(ui, v, p).clicked() { v = !v; }
                                    if v != app.cfg.untagged_cur_dir { app.cfg.untagged_cur_dir = v; app.mark_cfg_dirty(); }
                                });
                                // LightCraft「新關鍵字自動放到這個父關鍵字下」：typed_keyword 一直在讀。
                                set_row(ui, p, "新關鍵字預設父", "貼關鍵字路徑（例：地點）；空白＝放最上層。已有的關鍵字不受影響", 300.0, |ui| {
                                    let mut t = app.cfg.tag_default_parent.clone().unwrap_or_default();
                                    let te = egui::TextEdit::singleline(&mut t).desired_width(220.0)
                                        .hint_text("不設，放最上層").font(FontId::proportional(12.0));
                                    if ui.add(te).changed() {
                                        app.cfg.tag_default_parent = if t.trim().is_empty() { None } else { Some(t.trim().to_string()) };
                                        app.mark_cfg_dirty();
                                    }
                                });
                            });

                            // 網圖採集器：落地資料夾與 gallery-dl 覆寫路径一直有解析函式（collect.rs），
                            // 但採集對話框只給「最多張數／最小尺寸／視頻」，這兩條路径先前只能在設定檔手改。
                            set_section(ui, p, "網圖採集");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "落地資料夾", "採集下來的圖放哪；空白＝使用者目錄下的預設資料夾", 300.0, |ui| {
                                    let mut t = app.cfg.collect_dir.clone();
                                    let te = egui::TextEdit::singleline(&mut t).desired_width(220.0)
                                        .hint_text("用預設").font(FontId::proportional(12.0));
                                    if ui.add(te).changed() { app.cfg.collect_dir = t; app.mark_cfg_dirty(); }
                                });
                                set_row(ui, p, "gallery-dl 程式", "覆寫內附工具；空白＝用隨包附帶那份", 300.0, |ui| {
                                    let mut t = app.cfg.gallery_dl_path.clone();
                                    let te = egui::TextEdit::singleline(&mut t).desired_width(220.0)
                                        .hint_text("用內附").font(FontId::proportional(12.0));
                                    if ui.add(te).changed() { app.cfg.gallery_dl_path = t; app.mark_cfg_dirty(); }
                                });
                            });

                            // ---- 縮圖與記憶體 ----
                            
                            }

                            if page == 5 {
set_section(ui, p, "縮圖與記憶體");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "縮圖大小", "照片牆每格的大小", 300.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.thumb_size, 96.0..=320.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                set_row(ui, p, "影片拼接", "影片縮圖拼幾格；懸停預覽固定顯示全部關鍵幀", 240.0, |ui| {
                                    for (lab, n) in [("2 格", 2u8), ("4 格", 4), ("6 格", 6), ("9 格", 9)] {
                                        if chip(ui, lab, app.cfg.vid_thumb_cells == n, p).clicked() {
                                            app.cfg.vid_thumb_cells = n;
                                            app.thumbs.clear(); // 換檔位要重抽影片縮圖
                                            app.mark_cfg_dirty();
                                        }
                                    }
                                });
                                set_row(ui, p, "檢視器高度", "底部快速檢視面板的高度", 300.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.viewer_h, 220.0..=600.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                            if app.cfg.view != "plain" {
                                set_row(ui, p, "縮圖圓角", "照 Picrand：0～30 px，四種縮圖形式一起套", 320.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.thumb_radius, 0.0..=30.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                set_row(ui, p, "縮圖間距", "圖片牆／瀑布流的格與格之間（4～40 px）", 320.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.thumb_gap, 4.0..=40.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                set_row(ui, p, "自適應間距", "只給「自適應」視圖用（4～60 px），不跟瀑布流共用", 320.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.fit_gap, 0.0..=48.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                set_row(ui, p, "縮圖陰影", "Picrand 的三段式：無／輕微／重", 260.0, |ui| {
                                    for (lab, key) in [("無", "none"), ("輕微", "light"), ("立體", "heavy")] {
                                        if chip(ui, lab, app.cfg.thumb_shadow == key, p).clicked() {
                                            app.cfg.thumb_shadow = key.to_string(); app.mark_cfg_dirty();
                                        }
                                    }
                                });
                                set_row(ui, p, "選中發光", "選到的縮圖外圍加一圈強調色光暈", 260.0, |ui| {
                                    if toggle(ui, app.cfg.thumb_glow, p).clicked() {
                                        app.cfg.thumb_glow = !app.cfg.thumb_glow; app.mark_cfg_dirty();
                                    }
                                });
                            }
                                set_row(ui, p, "縮圖紋理", format!("目前 {} 張（上限 300；換資料夾整批釋放）", app.thumbs.len()).as_str(), 220.0, |ui| {
                                    if small_btn(ui, "立即釋放", p).clicked() { app.thumbs.clear(); }
                                });
                            });
                            // 最近色名要用哪一池參照色：thumb.rs 的配色條一直在讀 color_ref，
                            // 但先前只能改設定檔，介面上沒有得選。
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "最近色參照色池", "配色條左側「參照色」取自哪一池；右側仍是照片自己的主色", 300.0, |ui| {
                                    for (lab, key) in [("中日傳統色", "traditional"), ("商用色票", "pantone"), ("全部", "all")] {
                                        if chip(ui, lab, app.cfg.color_ref == key, p).clicked() {
                                            app.cfg.color_ref = key.to_string(); app.mark_cfg_dirty();
                                        }
                                    }
                                });
                            });

                            }

                            // ---- 縮圖庫：每個圖片資料夾內一份（v1.78.0）----
                            // 使用者定調：資料庫只存縮圖、分散到各圖片資料夾。
                            // 所以這一葉不再有集中的 catalog.db，只看／管「目前這個資料夾」的庫。


                            if page == 6 {
set_section(ui, p, "縮圖庫（跟隨資料夾）");
                            set_card(ui, p, |ui| {
                                let dir = app.current_image_folder();
                                let info = dir.as_ref().map(|d| crate::thumbdb::info(d));
                                let where_s = match (&dir, &info) {
                                    (Some(d), Some(i)) => {
                                        let rel = i.path.strip_prefix(d).map(|r| r.to_string_lossy().to_string())
                                            .unwrap_or_else(|_| i.path.to_string_lossy().to_string());
                                        format!("{}／{}", d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), rel)
                                    }
                                    _ => "（這個檢視沒有對應的資料夾）".into(),
                                };
                                let stat_s = match &info {
                                    Some(i) if i.bytes > 0 => format!("{} 張縮圖 · {}", i.rows, fmt_size(i.bytes)),
                                    Some(_) => "尚未建立（這個資料夾還沒產生縮圖，或不足 5 張）".to_string(),
                                    None => "—".to_string(),
                                };
                                set_row(ui, p, "庫存狀態", "目前資料夾的縮圖；換到別的資料夾就是那一份", 320.0, |ui| {
                                    ui.add_sized([240.0, 18.0], egui::Label::new(RichText::new(stat_s).size(11.0).color(p.text)));
                                });
                                set_row(ui, p, "庫檔位置", where_s.as_str(), 320.0, |ui| {
                                    if small_btn(ui, "開啟資料夾", p).clicked() { acts.push(Act::DbOpenDbFolder); }
                                });
                                set_row(ui, p, "庫裡只放什麼", "縮圖 PNG（檔名＋修改時間＋邊長當鍵）。評分、關鍵字、珍藏一律以照片的 XMP 為準", 320.0, |ui| {
                                    ui.add_sized([250.0, 18.0], egui::Label::new(RichText::new("不再另存集中式目錄庫").size(11.0).color(p.weak)));
                                });
                                set_row(ui, p, "清理失效縮圖", "把磁碟上已經不存在的檔案的縮圖列刪掉（刪檔／改名／搬走之後）", 260.0, |ui| {
                                    if small_btn(ui, "立即清理", p).clicked() { acts.push(Act::DbPrune); }
                                });
                                set_row(ui, p, "壓縮", "刪過列之後 VACUUM 一次，庫檔才會真的變小", 260.0, |ui| {
                                    if small_btn(ui, "壓縮", p).clicked() { acts.push(Act::DbVacuum); }
                                });
                                set_row(ui, p, "清空這個資料夾", "丟掉本夾全部縮圖，下次開啟重新解碼；照片本身完全不動", 260.0, |ui| {
                                    if small_btn(ui, "清空", p).clicked() { acts.push(Act::DbClear); }
                                });
                                set_row(ui, p, "全部相簿一次做", "背景掃所有相簿集合裡的縮圖庫：刪死資料＋壓縮，跑完右下角回報", 260.0, |ui| {
                                    if small_btn(ui, "全部清理", p).clicked() { acts.push(Act::DbOptAll); }
                                });
                                set_row(ui, p, "關閉時", "每個圖片資料夾裡的 .chengming 子夾（Windows 會標成隱藏）；刪掉 thumbs.db 會自動重建", 320.0, |ui| {
                                    ui.add_sized([250.0, 18.0], egui::Label::new(RichText::new("只有縮圖，沒有目錄").size(11.0).color(p.weak)));
                                });
                            });
                            }

                            // ---- 瀏覽過渡動畫（照 Directory Opus 13「使用者介面 → 過渡動畫」）----

                            if page == 13 {
set_section(ui, p, "過渡動畫");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "啟用過渡動畫", "換資料夾／回上一層時，檔案顯示區做一次轉場（53 種照 DeckCraft／PowerPoint）", 260.0, |ui| {
                                    if toggle(ui, app.cfg.anim_on, p).clicked() {
                                        app.cfg.anim_on = !app.cfg.anim_on; app.mark_cfg_dirty();
                                    }
                                });
                                // 轉場種類：53 種照 DeckCraft（＝PowerPoint 全套），外加各自的「效果選項」
                                // 左邊固定標題欄（標題＋說明兩行），右邊三顆下拉各自固定在一個欄位，
                                // 五個動作全部共用同一組 x 座標，不再一列一列往右錯開。
                                let anim_row = |ui: &mut Ui, app: &mut App, label: &str, tip: &str, key: &str| {
                                    let cur = match key {
                                        "in" => app.cfg.anim_in.clone(),
                                        "up" => app.cfg.anim_up.clone(),
                                        "back" => app.cfg.anim_back.clone(),
                                        "fwd" => app.cfg.anim_fwd.clone(),
                                        _ => app.cfg.anim_other.clone(),
                                    };
                                    let (kind, opt) = crate::tranx::parse_spec(&cur);
                                    let w = ui.available_width();
                                    let (row, _) = ui.allocate_exact_size(egui::Vec2::new(w, 56.0), Sense::hover());
                                    // 標題＋說明各佔一行，不再和下拉搶同一行；下拉一律排在下方，
                                    // 三顆等寬分掉整條可用寬度——面板是固定寬，內容絕不把它撐大。
                                    ui.painter().text(egui::Pos2::new(row.min.x + 12.0, row.min.y + 13.0), egui::Align2::LEFT_CENTER,
                                        label, egui::FontId::proportional(13.0), p.text);
                                    ui.painter().text(egui::Pos2::new(row.min.x + 12.0, row.min.y + 28.0), egui::Align2::LEFT_CENTER,
                                        tip, egui::FontId::proportional(11.0), p.weak);
                                    let inner = w - 24.0;
                                    let gap = 8.0;
                                    let cw_col = ((inner - gap * 2.0) / 3.0).max(60.0);
                                    let cy = row.min.y + 38.0;
                                    let rects: Vec<egui::Rect> = (0..3)
                                        .map(|i| egui::Rect::from_min_size(
                                            egui::Pos2::new(row.min.x + 12.0 + (cw_col + gap) * i as f32, cy),
                                            egui::Vec2::new(cw_col, 24.0)))
                                        .collect();

                                    let cur_cat = crate::tranx::KINDS.iter()
                                        .find(|k| k.0 == kind).map(|k| k.2).unwrap_or("基本");
                                    let mut nk = kind.clone();
                                    let mut ncat = cur_cat.to_string();
                                    // 第一欄：分類
                                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rects[0]), |ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        egui::ComboBox::from_id_salt(format!("anim_cat_{key}"))
                                            .selected_text(egui::RichText::new(ncat.clone()).size(12.0))
                                            .width(rects[0].width())
                                            .show_ui(ui, |ui| {
                                                ui.set_max_width(rects[0].width());
                                                for cat in ["基本", "絢麗", "動態內容"] {
                                                    ui.selectable_value(&mut ncat, cat.to_string(), egui::RichText::new(cat).size(12.0));
                                                }
                                            });
                                    });
                                    if ncat != cur_cat {
                                        if let Some(k) = crate::tranx::KINDS.iter().find(|k| k.2 == ncat) {
                                            nk = k.0.to_string();
                                        }
                                    }
                                    // 第二欄：這個分類底下的轉場
                                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rects[1]), |ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        let zh = crate::tranx::KINDS.iter()
                                            .find(|k| k.0 == nk).map(|k| k.1.to_string())
                                            .unwrap_or_else(|| "無".into());
                                        let in_cat: Vec<_> = crate::tranx::KINDS.iter()
                                            .filter(|k| k.2 == crate::tranx::KINDS.iter()
                                                .find(|q| q.0 == nk).map(|q| q.2).unwrap_or("基本")).collect();
                                        egui::ComboBox::from_id_salt(format!("anim_kind_{key}"))
                                            .selected_text(egui::RichText::new(zh).size(12.0))
                                            .width(rects[1].width())
                                            .show_ui(ui, |ui| {
                                                ui.set_max_width(rects[1].width());
                                                for k in &in_cat {
                                                    ui.selectable_value(&mut nk, k.0.to_string(), egui::RichText::new(k.1).size(12.0));
                                                }
                                            });
                                    });
                                    // 第三欄：效果選項（這個轉場沒有選項就不畫，但欄位位置照樣保留）
                                    let opts = crate::tranx::KINDS
                                        .iter()
                                        .find(|k| k.0 == nk)
                                        .map(|k| k.4)
                                        .unwrap_or(&[]);
                                    let mut no = if opts.contains(&opt.as_str()) { opt.clone() } else { opts.first().copied().unwrap_or("").to_string() };
                                    if !opts.is_empty() {
                                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rects[2]), |ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            egui::ComboBox::from_id_salt(format!("anim_opt_{key}"))
                                                .selected_text(egui::RichText::new(crate::tranx::option_label(&nk, &no)).size(12.0))
                                                .width(rects[2].width())
                                                .show_ui(ui, |ui| {
                                                    ui.set_max_width(rects[2].width());
                                                    for o in opts {
                                                        ui.selectable_value(&mut no, o.to_string(), egui::RichText::new(crate::tranx::option_label(&nk, o)).size(12.0));
                                                    }
                                                });
                                        });
                                    }
                                    if nk != kind || no != opt {
                                        let spec = if no.is_empty() { nk.clone() } else { format!("{}:{}", nk, no) };
                                        match key {
                                            "in" => app.cfg.anim_in = spec,
                                            "up" => app.cfg.anim_up = spec,
                                            "back" => app.cfg.anim_back = spec,
                                            "fwd" => app.cfg.anim_fwd = spec,
                                            _ => app.cfg.anim_other = spec,
                                        }
                                        app.mark_cfg_dirty();
                                    }
                                };
                                anim_row(ui, app, "進入資料夾", "雙擊資料夾進到下一層時", "in");
                                { let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
                                    ui.painter().hline(r.x_range().shrink(6.0), r.center().y, Stroke::new(1.0_f32, crate::theme::frame_line(p))); }
                                anim_row(ui, app, "離開資料夾（回上一層）", "按「上一層／返回」回到上層時", "up");
                                { let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
                                    ui.painter().hline(r.x_range().shrink(6.0), r.center().y, Stroke::new(1.0_f32, crate::theme::frame_line(p))); }
                                anim_row(ui, app, "上一葉（瀏覽記錄往回走）", "瀏覽記錄往回走時", "back");
                                { let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
                                    ui.painter().hline(r.x_range().shrink(6.0), r.center().y, Stroke::new(1.0_f32, crate::theme::frame_line(p))); }
                                anim_row(ui, app, "下一葉（瀏覽記錄往前走）", "瀏覽記錄往前走時", "fwd");
                                { let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
                                    ui.painter().hline(r.x_range().shrink(6.0), r.center().y, Stroke::new(1.0_f32, crate::theme::frame_line(p))); }
                                anim_row(ui, app, "其他切換", "換磁碟、跳收藏、開分葉等其他情形", "other");
                                // 所以除了五個時機的轉場，播放速度、預覽、一鍵套用也放同一葉。
                                set_row(ui, p, "播放速度", "1.0× 為原本時長；越大越快（只影響過渡動畫本身）", 460.0, |ui| {
                                    ui.scope(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let mut sp = app.cfg.anim_speed;
                                        if ui.add(egui::Slider::new(&mut sp, 0.5..=3.0).fixed_decimals(1).suffix("×")).changed() {
                                            app.cfg.anim_speed = sp;
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                });
                                set_row(ui, p, "套用到全部時機", "把「進入資料夾」目前用的轉場複製到其餘四個時機", 460.0, |ui| {
                                    if ui.add(egui::Button::new(RichText::new("全部套用").size(11.0)).min_size(Vec2::new(80.0, 22.0))).clicked() {
                                        let s0 = app.cfg.anim_in.clone();
                                        app.cfg.anim_up = s0.clone();
                                        app.cfg.anim_back = s0.clone();
                                        app.cfg.anim_fwd = s0.clone();
                                        app.cfg.anim_other = s0;
                                        app.mark_cfg_dirty();
                                        app.toast = Some(("已把「進入資料夾」的轉場套用到全部時機".into(), 0.0));
                                    }
                                });
                                set_row(ui, p, "預覽", "當場播一次「進入資料夾」目前的轉場（畫面會截一張再轉）", 460.0, |ui| {
                                    if ui.add(egui::Button::new(RichText::new("預覽轉場").size(11.0)).min_size(Vec2::new(80.0, 22.0))).clicked() {
                                        let spec = app.cfg.anim_in.clone();
                                        app.begin_transition(ui.ctx(), &spec);
                                    }
                                });
                            });

                            // 這個原本在「介面」葉，使用者要求搬進「過渡動畫」葉：
                            // 它是設定面板自己換葉的動畫（跟圖片瀏覽的轉場是兩套），但同屬「過渡動畫」。
                            set_section(ui, p, "設定面板自身");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "首選項葉面切換", "左邊分類樹換葉時的過渡動畫（只影響這個設定窗，不影響圖片瀏覽）", 250.0, |ui| {
                                    for (lab, val) in [("無", "none"), ("交叉淡出", "fade"), ("滑動", "slide"), ("翻轉", "flip")] {
                                        if chip(ui, lab, app.cfg.set_anim == val, p).clicked() {
                                            app.cfg.set_anim = val.to_string();
                                            set_page_anim_restart(ui.ctx());
                                            app.mark_cfg_dirty();
                                        }
                                    }
                                });
                            });

                            }

                            // ---- 主頁羣組：壁紙／疊印／動畫特效／盒子 ----
                            // 這四樣本來散在主葉右下「疊印」浮層、右鍵「主葉設置」浮層與
                            // 「介面」葉；現在統一收進設定窗，浮層只留作常用快捷入口。
                            if page == 14 {
                                let now = ui.ctx().input(|i| i.time);
                                set_section(ui, p, "來源");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "Bing 每日壁紙", "開＝用 Bing 每日圖（隨機 5 張）；關＝用下面的自訂照片", 300.0, |ui| {
                                        if toggle(ui, app.cfg.bing_wall_on, p).clicked() {
                                            app.cfg.bing_wall_on = !app.cfg.bing_wall_on; app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "換一批", "背景抓一批新的 Bing 壁紙（隨機 5 張、去重；同一張不重下）", 300.0, |ui| {
                                        let lab = if app.bing_running { "下載中…" } else { "換一批 5 張" };
                                        if small_btn(ui, lab, p).clicked() { app.bing_wall_request(now); }
                                    });
                                    set_row(ui, p, "留用這張", "把目前這張收進留用清單（最多 40 張，不影響 5 槽輪播）", 300.0, |ui| {
                                        if small_btn(ui, "留用", p).clicked() { app.bing_wall_keep(); }
                                    });
                                });

                                set_section(ui, p, "5 槽輪播");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "目前用第幾張", "點一下就立刻換到那一張；Bing 開著才有效", 300.0, |ui| {
                                        for i in 0..crate::bingwall::BING_SLOTS {
                                            let has = app.cfg.bing_wall_paths.get(i).map_or(false, |x| !x.is_empty());
                                            let lab = format!("{}", i + 1);
                                            if chip(ui, &lab, has && i as u8 == app.cfg.bing_wall_active, p).clicked() && has {
                                                app.cfg.bing_wall_active = i as u8;
                                                app.bing_slide_t = now;
                                                app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                    set_row(ui, p, "自動輪播", "開＝每隔一段時間換下一張；旁邊顯示倒數", 300.0, |ui| {
                                        if toggle(ui, app.cfg.wall_slide, p).clicked() {
                                            app.cfg.wall_slide = !app.cfg.wall_slide;
                                            app.bing_slide_t = now; app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "輪播間隔", "10 秒～1 小時六檔，循環切換", 300.0, |ui| {
                                        const STEPS: [(u32, &str); 6] = [(10,"10秒"),(20,"20秒"),(60,"1分"),(300,"5分"),(900,"15分"),(3600,"1時")];
                                        let cur = STEPS.iter().position(|(s, _)| *s == app.cfg.wall_slide_secs).unwrap_or(1);
                                        if small_btn(ui, STEPS[cur].1, p).clicked() {
                                            app.cfg.wall_slide_secs = STEPS[(cur + 1) % STEPS.len()].0;
                                            app.bing_slide_t = now; app.mark_cfg_dirty();
                                        }
                                        let cd = app.bing_wall_countdown(now);
                                        ui.label(RichText::new(if cd > 0 { format!("下次 {} 秒", cd) } else { "已暫停".into() }).size(10.0).color(p.weak));
                                    });
                                    set_row(ui, p, "上一張／下一張", "手動退一張或進一張（回退不重複）", 300.0, |ui| {
                                        if small_btn(ui, "上一張", p).clicked() { app.bing_wall_step(-1); }
                                        if small_btn(ui, "下一張", p).clicked() { app.bing_wall_step(1); }
                                    });
                                });

                                set_section(ui, p, "切換特效");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "特效", "換壁紙時的轉場；點了立刻生效", 300.0, |ui| {
                                        for (id, lab) in [("crossfade","淡入"),("focus","聚焦"),("drift","漂移"),("parallax","視差")] {
                                            if chip(ui, lab, app.cfg.wall_fx == id, p).clicked() {
                                                app.cfg.wall_fx = id.to_string(); app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                });

                                set_section(ui, p, "自訂照片");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "照片路徑", "貼上圖片路徑；關掉 Bing 後就用這張", 300.0, |ui| {
                                        let mut t = app.cfg.fav_wall_path.clone();
                                        let te = egui::TextEdit::singleline(&mut t).desired_width(210.0)
                                            .hint_text("未設定").font(FontId::proportional(12.0));
                                        if ui.add(te).changed() { app.cfg.fav_wall_path = t; app.mark_cfg_dirty(); }
                                    });
                                    set_row(ui, p, "背景模糊", "自訂照片的模糊半徑（0～20，越大越糊）", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.fav_wall_blur, 0.0..=20.0).fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
                                    });
                                    set_row(ui, p, "背景暗化", "自訂照片壓暗多少（0～45；亮圖會自動再多壓一點）", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.fav_wall_dim, 0.0..=45.0).fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
                                    });
                                    set_row(ui, p, "這一葉專用圖", "只給目前主葉葉用；空白＝跟著全域。逐葉覆蓋優先於 Bing", 300.0, |ui| {
                                        let k = crate::app::App::wall_page_key(app.home_page);
                                        let mut t = app.cfg.wall_by_page.get(&k).cloned().unwrap_or_default();
                                        let te = egui::TextEdit::singleline(&mut t).desired_width(180.0)
                                            .hint_text("跟全域").font(FontId::proportional(12.0));
                                        if ui.add(te).changed() { app.wall_page_set(app.home_page, Some(t)); }
                                        if small_btn(ui, "清除", p).clicked() { app.wall_page_set(app.home_page, None); }
                                    });
                                });
                                set_section(ui, p, "真·抓屏毛玻璃");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "毛玻璃開關", "開＝盒子／格子框底下像素即時抓屏模糊（壁紙輪播、特效都跟著動）；關＝一般半透明", 300.0, |ui| {
                                        if toggle(ui, app.cfg.glass_on, p).clicked() {
                                            app.cfg.glass_on = !app.cfg.glass_on; app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "模糊半徑", "抓屏後的高斯半徑 1～24，越大越糊", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.glass_radius, 1.0..=24.0).fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
                                    });
                                    set_row(ui, p, "色調強度", "模糊之上的盒子色調薄層 0～0.6，越大越遮背景", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.glass_tint, 0.0..=0.6).fixed_decimals(2)).changed() { app.mark_cfg_dirty(); }
                                    });
                                });
                            }

                            if page == 15 {
                                set_section(ui, p, "疊印形狀");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "形狀", "照 MusicBee「XBOX Music Style」六套 Overlay；點一下即換", 300.0, |ui| {
                                        for g in 0..6u8 {
                                            let lab = format!("{}", g + 1);
                                            if chip(ui, &lab, app.cfg.ov_geom == g, p).clicked() {
                                                app.cfg.ov_geom = g; app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                    set_row(ui, p, "隨機換一套", "從六套形狀裡隨機挑一個", 300.0, |ui| {
                                        if small_btn(ui, "隨機", p).clicked() {
                                            let s = ui.ctx().input(|i| i.time) as u64;
                                            app.cfg.ov_geom = ((s.wrapping_mul(2654435761)) % 6) as u8;
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                });
                                set_section(ui, p, "疊印強度");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "強度", "0.5～1.0，越大越明顯；即時生效", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.overlay_strength, 0.5..=1.0).fixed_decimals(2)).changed() { app.mark_cfg_dirty(); }
                                    });
                                    set_row(ui, p, "重繪照片", "疊印貼圖有殘影時重畫一次", 300.0, |ui| {
                                        if small_btn(ui, "重繪", p).clicked() { app.wall_tex = None; app.wall_tex_path = None; }
                                    });
                                });
                            }

                            if page == 17 {
                                set_section(ui, p, "主頁盒子");
                                set_card(ui, p, |ui| {
                                    let names = app.box_names();
                                    set_row(ui, p, "新建盒子", "盒子用來歸類主頁收藏磚（與分裝箱無關）", 300.0, |ui| {
                                        if small_btn(ui, "＋ 新建", p).clicked() { app.box_new_edit = Some(String::new()); }
                                    });
                                    if names.is_empty() {
                                        ui.label(RichText::new("還沒有盒子；在主頁收藏磚的右鍵可以「歸入組別」，或直接新建一個空盒。").size(10.0).color(p.weak));
                                    }
                                    for name in &names {
                                        let collapsed = app.box_is_collapsed(name);
                                        set_row(ui, p, name, if collapsed { "已收起" } else { "展開中" }, 300.0, |ui| {
                                            if small_btn(ui, if collapsed { "展開" } else { "收起" }, p).clicked() { app.box_toggle(name); }
                                            if small_btn(ui, if app.box_is_locked(name) { "解鎖" } else { "鎖定" }, p).clicked() { app.box_lock_toggle(name); }
                                            if small_btn(ui, "改名", p).clicked() { app.box_rename_edit = Some((name.clone(), name.clone())); }
                                            if small_btn(ui, "解散", p).clicked() { app.box_dissolve(name); }
                                        });
                                    }
                                });
                            }

                            // 以下三葉原本在「主葉設置」浮層（磚塊／翻葉／主葉內容），收進這裡。
                            if page == 18 {
                                set_section(ui, p, "磚塊");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "主葉磚塊大小", "主葉收藏磚的邊長（88–176 px）", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.home_tile, 88.0..=176.0).suffix(" px")).changed() { app.mark_cfg_dirty(); }
                                    });
                                });
                            }

                            if page == 19 {
                                set_section(ui, p, "翻葉特效");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "翻葉轉場", "主葉跨葉切換的轉場（含安卓 Launcher3／ViewPager 全系）", 460.0, |ui| {
                                        for (key, lab) in [
                                            ("slide","滑動"),("cube","立方"),("depth","深度"),
                                            ("stack","堆疊"),("accordion","手風琴"),("spin","旋轉"),
                                            ("spring","彈性"),("parallax","視差"),("bgfg","背景→前景"),
                                            ("fgbg","前景→背景"),("fadeout","淡入淡出"),("flipcard","翻卡"),
                                            ("coverflow","封面流"),("sheet","底部上滑"),("popup","彈出"),
                                        ] {
                                            if chip(ui, lab, app.cfg.page_fx == key, p).clicked() {
                                                app.cfg.page_fx = key.to_string(); app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                });
                            }

                            if page == 20 {
                                set_section(ui, p, "主葉內容");
                                set_card(ui, p, |ui| {
                                    set_row(ui, p, "每葉幾顆磚", "自動＝依可用寬度現算；指定值夾在 3–6，且不超過放得下的上限", 300.0, |ui| {
                                        for (val, lab) in [(0usize,"自動"),(3,"3"),(4,"4"),(5,"5"),(6,"6")] {
                                            if chip(ui, lab, app.cfg.home_per_page == val, p).clicked() {
                                                app.cfg.home_per_page = val; app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                    set_row(ui, p, "最少葉數", "磚不足時仍保留的葉數下限（1–10）", 300.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.home_pages_min, 1..=10).step_by(1.0)).changed() { app.mark_cfg_dirty(); }
                                    });
                                });
                            }

                            // ---- 面板與管理 ----

                            if page == 8 {
set_section(ui, p, "工具列按鈕");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "自訂工具列", "勾選要顯示的按鈕（關掉就從工具列移除，隨時可以再加回來）", 320.0, |ui| {
                                    ui.label(RichText::new(format!("目前 {} 顆", app.cfg.toolbar_items.len())).size(11.0).color(p.weak));
                                });
    let rows: [(&str, &str); 8] = [
        ("star", "收藏目前資料夾"),
        ("thumb", "縮圖設定"),
        ("sliders", "設定"), ("trash", "資源回收筒"),
        ("db", "縮圖庫"),
        ("p_kw", "關鍵字面板"), ("p_kwb", "關鍵字瀏覽"),
        ("p_info", "資訊面板（擱置保留）"),
    ];
                                for (key, label) in rows {
                                    set_row(ui, p, label, "", 260.0, |ui| {
                                        let on = app.tb_on(key);
                                        if toggle(ui, on, p).clicked() { app.tb_toggle(key); }
                                    });
                                }
                            });
                            // ── 順序與分隔線：工具列的圖示可以自由排位置 ───────────
                            set_section(ui, p, "工具列順序");
                            set_card(ui, p, |ui| {
                                let mut order: Vec<String> = app.cfg.toolbar_items.clone();
                                let mut changed = false;
                                // 以前在迴圈裡直接 remove(i)，刪掉一筆後後面的 i 還照舊長度取值就閃退。
                                // 改成「先記動作、迴圈跑完再套用」，同一幀連點也不會越界。
                                let mut remove_at: Option<usize> = None;
                                let mut swap_at: Option<(usize, usize)> = None;
                                let n = order.len();
                                for i in 0..n {
                                    let Some(key) = order.get(i).cloned() else { continue };
                                    let label = if key == "sep" { "｜分隔線".to_string() } else { tb_label(&key).to_string() };
                                    set_row(ui, p, &label, "", 250.0, |ui| {
                                        if i > 0 && tiny_btn(ui, "◀", p, 22.0).clicked() { swap_at = Some((i, i - 1)); }
                                        if i + 1 < n && tiny_btn(ui, "▶", p, 22.0).clicked() { swap_at = Some((i, i + 1)); }
                                        ui.add_space(2.0);
                                        if tiny_btn(ui, "✕", p, 22.0).clicked() { remove_at = Some(i); }
                                    });
                                }
                                if let Some((a, b)) = swap_at {
                                    if a < order.len() && b < order.len() { order.swap(a, b); changed = true; }
                                }
                                if let Some(i) = remove_at {
                                    if i < order.len() { order.remove(i); changed = true; }
                                }
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    if tiny_btn(ui, "＋ 分隔線", p, 74.0).clicked() {
                                        let at = order.iter().rposition(|k| k != "sep").map(|x| x + 1).unwrap_or(0);
                                        if !order.get(at.saturating_sub(1)).map(|k| k == "sep").unwrap_or(false) {
                                            order.insert(at, "sep".to_string()); changed = true;
                                        }
                                    }
                                    ui.label(RichText::new("（把每顆圖示用 ◀ ▶ 排位置，＋分隔線 就在目前尾端加一條）").size(10.0).color(p.weak));
                                });
                                if changed { app.cfg.toolbar_items = order; app.mark_cfg_dirty(); }
                            });
                            }

                            if page == 7 {
set_section(ui, p, "面板與管理");
                            set_card(ui, p, |ui| {
                                // 沿用現成的 Act::PanelToggle；收藏欄已砍，
                                // 關鍵字與資訊（擱置保留骨架）兩塊都參與面板組合。
                                for key in crate::app::PNL_KEYS {
                                    let shown = crate::app::pnl_of(&app.cfg, key).dock != 0;
                                    let desc = match key {
                                        "info" => "資訊面板（擱置保留骨架，內容本版不繪製）",
                                        _ => "關鍵字面板",
                                    };
                                    set_row(ui, p, pnl_title(key), desc, 132.0, |ui| {
                                        if toggle(ui, shown, p).clicked() {
                                            acts.push(Act::PanelToggle(key.to_string()));
                                        }
                                    });
                                }
                                // 已砍的「關鍵字管理員」獨立視窗：舊版這裡留了一顆只彈提示的死鈕，
                                // 一并移除；關鍵字編輯走上面的「關鍵字面板」。
                            });

                            }

                            // ---- 掃描與監看（從「資料夾與掃描」拆出來：監控範圍歸資料夾，掃描行為單獨一葉）----
                            if page == 9 {
set_section(ui, p, "掃描與監看");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "掃描範圍", "關鍵字／集合搜尋要掃到哪裡", 420.0, |ui| {
                                    for (lab, val) in [("只目前資料夾", 0u8), ("已加入＋子夾", 1), ("已加入（只本層）", 2)] {
                                        if chip(ui, lab, app.cfg.scan_scope == val, p).clicked() {
                                            app.cfg.scan_scope = val;
                                            app.mark_cfg_dirty();
                                        }
                                    }
                                });
                                set_row(ui, p, "檔案監視", "只盯目前選取的檔案；打開＝連整個資料夾一起盯", 60.0, |ui| {
                                    if toggle(ui, app.cfg.watch_all, p).clicked() {
                                        app.cfg.watch_all = !app.cfg.watch_all;
                                        app.mark_cfg_dirty();
                                    }
                                });
                                set_row(ui, p, "縮圖快取存硬碟", "換資料夾不必重新解碼（.chengming/thumbs）", 60.0, |ui| {
                                    if toggle(ui, app.cfg.thumbs_disk, p).clicked() {
                                        app.cfg.thumbs_disk = !app.cfg.thumbs_disk;
                                        app.mark_cfg_dirty();
                                    }
                                });
                                // 資料夾不可寫（光碟／網路唯讀）會自動退回上面的集中式快取。
                                set_row(ui, p, "縮圖庫跟隨資料夾", "每個資料夾自帶一個隱藏的 .folio-thumbs.db，只存縮圖；少於 5 張圖的資料夾不建庫", 60.0, |ui| {
                                    if toggle(ui, app.cfg.thumbs_sidecar, p).clicked() {
                                        app.cfg.thumbs_sidecar = !app.cfg.thumbs_sidecar;
                                        app.mark_cfg_dirty();
                                        crate::thumbdb::set_enabled(app.cfg.thumbs_disk && app.cfg.thumbs_sidecar);
                                    }
                                });
                                set_row(ui, p, "縮圖庫最佳化", "刪掉庫裡已經不存在的圖（改名／刪檔／搬走），再把庫檔壓小（背景跑，不卡畫面）", 210.0, |ui| {
                                    if small_btn(ui, "目前資料夾", p).clicked() {
                                        match &app.tab().source {
                                            crate::app::Source::Folder(d) => {
                                                let d = d.clone();
                                                let st = crate::thumbdb::prune_folder(&d);
                                                app.toast = Some((format!(
                                                    "縮圖庫最佳化：刪 {} 筆、留 {} 筆，{} → {}",
                                                    st.removed, st.kept, fmt_size(st.before), fmt_size(st.after)
                                                ), 0.0));
                                            }
                                            _ => app.toast = Some(("這個檢視沒有對應的資料夾".into(), 0.0)),
                                        }
                                    }
                                    if small_btn(ui, "全部相簿", p).clicked() { app.optimize_all_thumb_dbs(); }
                                });
                                set_row(ui, p, "檔名自動簡→繁", "改名時把簡體字轉成繁體並記錄", 60.0, |ui| {
                                    if toggle(ui, app.cfg.auto_trad_filename, p).clicked() {
                                        app.cfg.auto_trad_filename = !app.cfg.auto_trad_filename;
                                        app.mark_cfg_dirty();
                                        if let crate::app::Source::Folder(_) = app.tab().source { app.reload(None); }
                                    }
                                });
                                set_row(ui, p, "立即重新掃描", "重新載入目前資料夾與所有根相簿", 150.0, |ui| {
                                    if small_btn(ui, "重新掃描", p).clicked() { app.reload(Some(ctx)); }
                                });
                            });

                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if ui.button("關閉").clicked() { close = true; }
                            });
                            }

                            // ---- 檢視與排列（從「縮圖」拆出來：排法歸檢視，大小外觀歸縮圖）----
                            if page == 11 {
set_section(ui, p, "檢視與排列");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "檢視模式", "六種排法；跟上方四顆縮圖形式按鈕／清單詳細同一組", 430.0, |ui| {
                                    for (lab, key) in [("普通", "plain"), ("網格", "grid"), ("自適應", "fit"), ("瀑布流", "mason")] {
                                        if chip(ui, lab, app.cfg.view == key, p).clicked() {
                                            app.cfg.view = key.to_string(); app.mark_cfg_dirty();
                                        }
                                    }
                                });
                                // 網格（照 YiziView）：只顯示網格自己的兩個設定，切到別的視圖就隱藏
                                if app.cfg.view == "grid" || app.cfg.view == "card" {
                                    set_row(ui, p, "網格縮圖", "照 YiziView 的 --grid-item-size：100～600 px（Ctrl＋滾輪也改這個）", 320.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.grid_size, 100.0..=600.0).suffix(" px").fixed_decimals(0)).changed() {
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "網格間距", "照 YiziView 的 gap-4：卡片之間的距離（0～48 px），只影響網格", 320.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.grid_gap, 0.0..=48.0).suffix(" px").fixed_decimals(0)).changed() {
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                }
                                if app.cfg.view == "mason" {
                                set_row(ui, p, "瀑布流欄數", "照 PicRand：2～8 欄，預設 4 欄；拉到 6 欄以上會提示卡頓", 300.0, |ui| {
                                    let mut c = if app.cfg.mason_cols >= 2 { app.cfg.mason_cols as i32 } else { 4 };
                                    if ui.add(egui::Slider::new(&mut c, 2..=8).show_value(false)).changed() {
                                        app.cfg.mason_cols = c as u8; app.mark_cfg_dirty();
                                    }
                                    ui.label(RichText::new(format!("{}列", c)).size(11.0).color(p.weak));
                                    if c >= 6 {
                                        ui.label(RichText::new("⚠").size(11.0).color(p.star));
                                    }
                                });
                                // 三個視圖各有各的設定：切到哪個視圖，就只顯示那一個視圖的滑桿
                                set_row(ui, p, "瀑布流間距", "瀑布流每格之間的距離（4～40 px），只影響瀑布流", 320.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.thumb_gap, 4.0..=40.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                }
                                if app.cfg.view == "fit" {
                                set_row(ui, p, "自適應間距", "只給「自適應」視圖用（0～48 px），不跟瀑布流／網格共用", 320.0, |ui| {
                                    if ui.add(egui::Slider::new(&mut app.cfg.fit_gap, 0.0..=48.0).suffix(" px").fixed_decimals(0)).changed() {
                                        app.mark_cfg_dirty();
                                    }
                                });
                                }
                                // 三個縮圖視圖各自的「關鍵字」開關：只顯示當前視圖那一個
                                if app.cfg.view == "grid" || app.cfg.view == "card" {
                                    set_row(ui, p, "關鍵字", "網格縮圖左下角顯示套用的關鍵字（最多兩顆）", 60.0, |ui| {
                                        if toggle(ui, app.cfg.kw_grid, p).clicked() { app.cfg.kw_grid = !app.cfg.kw_grid; app.mark_cfg_dirty(); }
                                    });
                                }
                                if app.cfg.view == "mason" {
                                    set_row(ui, p, "關鍵字", "瀑布流縮圖左下角顯示套用的關鍵字（最多兩顆）", 60.0, |ui| {
                                        if toggle(ui, app.cfg.kw_mason, p).clicked() { app.cfg.kw_mason = !app.cfg.kw_mason; app.mark_cfg_dirty(); }
                                    });
                                }
                                if app.cfg.view == "fit" {
                                    set_row(ui, p, "關鍵字", "自適應縮圖左下角顯示套用的關鍵字（最多兩顆）", 60.0, |ui| {
                                        if toggle(ui, app.cfg.kw_fit, p).clicked() { app.cfg.kw_fit = !app.cfg.kw_fit; app.mark_cfg_dirty(); }
                                    });
                                }
                                if app.cfg.view == "plain" {
                                    set_row(ui, p, "方格大小", "普通視圖（LightCraft 正方形格狀檢視）一格的邊長", 320.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.thumb_size, 96.0..=320.0).suffix(" px").fixed_decimals(0)).changed() {
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "檔名與格式", "照 LightCraft：格子上緣顯示檔名，右上角顯示格式", 60.0, |ui| {
                                        if toggle(ui, app.cfg.plain_names, p).clicked() {
                                            app.cfg.plain_names = !app.cfg.plain_names; app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "評分與旗標", "照 LightCraft：有評分／滑過時、總是、不顯示", 320.0, |ui| {
                                        for (lab, key) in [("有評分／滑過時", "auto"), ("總是", "always"), ("不顯示", "never")] {
                                            if chip(ui, lab, app.cfg.plain_badges == key, p).clicked() {
                                                app.cfg.plain_badges = key.to_string(); app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                    set_row(ui, p, "圖片陰影", "普通視圖自己的圖片投影強度（0～30，0＝不畫）；跟其它視圖的縮圖陰影分開", 320.0, |ui| {
                                        if ui.add(egui::Slider::new(&mut app.cfg.plain_shadow, 0.0..=SHADOW_MAX).suffix("").fixed_decimals(0)).changed() {
                                            app.mark_cfg_dirty();
                                        }
                                    });
                                    set_row(ui, p, "關鍵字位置", "追蹤＝關鍵字自己找空白帶（豎圖貼右框線、橫圖貼照片下方靠左、最多 4 枚）；預設＝舊排版，貼最右側格線", 320.0, |ui| {
                                        for (lab, on) in [("追蹤", true), ("預設", false)] {
                                            if chip(ui, lab, app.cfg.plain_kw_track == on, p).clicked() {
                                                app.cfg.plain_kw_track = on; app.mark_cfg_dirty();
                                            }
                                        }
                                    });
                                }
                                if app.cfg.view != "grid" && app.cfg.view != "card" && app.cfg.view != "mason" && app.cfg.view != "fit" {
                                    set_row(ui, p, "關鍵字", "這個檢視顯示照片的彩色關鍵字（貼右上角、不壓圖）", 60.0, |ui| {
                                        if toggle(ui, app.cfg.kw_other, p).clicked() { app.cfg.kw_other = !app.cfg.kw_other; app.mark_cfg_dirty(); }
                                    });
                                }
                                // 檔名：顯示／隱藏 ＋ 對齊（四檢視共用，畫在圖片下方的說明帶，不壓圖）

                            });

                            }

                            // ---- 介面（資訊條獨立一葉；配色功能已移除）----
                            if page == 12 {
set_section(ui, p, "介面");
                            set_card(ui, p, |ui| {
                                // 介面配色功能已移除：固定在出廠亮色，不再提供色卡／深色模式／重置。
                                set_row(ui, p, "檢視器資訊條", "全視窗瀏覽時在底部顯示檔名／尺寸／EXIF", 60.0, |ui| {
                                    if toggle(ui, app.cfg.overlay, p).clicked() {
                                        app.cfg.overlay = !app.cfg.overlay;
                                        app.mark_cfg_dirty();
                                    }
                                });
                            });
                            // 主葉壁紙整段已收進「主頁 → 壁紙」葉，這裡不再重複。
                            // 字形替換：2026-12-02 從 TypeSwap 搬進主程序。
                            // 寫入口只有這裡與它開出來的窗口；視窗歸主程序調用，TypeSwap 仍由工具頁「漢」啟動。
                            set_section(ui, p, "字形替換（最高優先）");
                            set_card(ui, p, |ui| {
                                set_row(ui, p, "字形替換表", "最後套用，只換單字字形、不換詞彙（例如 霸→覇）", 320.0, |ui| {
                                    if ui.add(egui::Button::new(RichText::new("開啟…").size(12.0))
                                        .min_size(Vec2::new(78.0, 24.0))).clicked()
                                    {
                                        acts.push(Act::Dialog(crate::app::Dialog::GlyphSub));
                                    }
                                });
                                set_row(ui, p, "目前生效", "點上面按鈕點選字形；字形簿仍由文件工具葉「漢」啟動", 320.0, |ui| {
                                    ui.label(RichText::new(format!("{} 組", crate::glyphsub::pairs_count()))
                                        .size(12.0).color(p.text));
                                });
                            });

                            }



                        });
                            };
                            // 換葉動畫：無／交叉淡出／滑動／翻轉（照「首選項葉面」那組）
                            if anim_k < 1.0 && anim_kind == "slide" {
                                let base = ui.available_rect_before_wrap();
                                let r = Rect::from_min_size(
                                    Pos2::new(base.min.x + anim_dir * (1.0 - anim_k) * 110.0, base.min.y),
                                    Vec2::new(cw, body_h - 32.0));
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(r), |ui| { ui.set_width(cw - 10.0); body(ui); });
                            } else if anim_k < 1.0 && anim_kind == "fade" {
                                ui.set_opacity(0.15 + 0.85 * anim_k);
                                body(ui);
                                ui.set_opacity(1.0);
                            } else if anim_k < 1.0 && anim_kind == "flip" {
                                // 沒有真的 3D，用「淡入＋一條掃過去的亮線」做出翻葉感
                                ui.set_opacity(0.20 + 0.80 * anim_k);
                                body(ui);
                                ui.set_opacity(1.0);
                                let br = ui.min_rect();
                                let sx = br.min.x + br.width() * anim_k;
                                ui.painter().line_segment(
                                    [Pos2::new(sx, br.min.y), Pos2::new(sx, br.max.y)],
                                    Stroke::new(2.0_f32, p.accent.gamma_multiply(0.45)));
                            } else {
                                body(ui);
                            }
                    });
                    });
                    // 底部按鈕列（依既有設計：左邊重設、右邊確定／取消）
                    ui.add_space(4.0);
                    let (br, _) = ui.allocate_exact_size(Vec2::new(cw + 8.0, 1.0), Sense::hover());
                    ui.painter().rect_filled(br, 0.0, crate::theme::frame_line(p));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("重設為預設值 (R)").size(12.0))
                            .min_size(Vec2::new(132.0, 26.0))).on_hover_text("只還原顯示／外觀，資料面的東西不動").clicked()
                        {
                            reset_cfg_display(app);
                            app.toast = Some(("已重設顯示相關設定".into(), ctx.input(|i| i.time)));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let r_cancel = ui.add(egui::Button::new(RichText::new("取消").size(12.0)).min_size(Vec2::new(78.0, 26.0)));
                            // 別讓「取消」開窗就吃到焦點框（看起來像預設鈕）
                            if r_cancel.has_focus() && !r_cancel.clicked() { r_cancel.surrender_focus(); }
                            if r_cancel.clicked() {
                                // 取消＝把開啟對話框時的那份設定整份還原
                                if let Some(bak) = app.set_bak.take() {
                                    app.cfg = bak;
                                    app.theme_light = true;
                                    app.apply_theme(ctx);
                                    app.mark_cfg_dirty();
                                }
                                close = true;
                            }
                            let r_ok = ui.add(egui::Button::new(RichText::new("確定").size(12.0)).min_size(Vec2::new(78.0, 26.0)));
                            if r_ok.has_focus() && !r_ok.clicked() { r_ok.surrender_focus(); }
                            if r_ok.clicked() {
                                app.mark_cfg_dirty();
                                close = true;
                            }
                        });
                    });
                    // 直接按標題列 × 或 Esc 關窗＝視同「確定」（保留已套用的設定，不留快照）
                    if close { app.set_bak = None; }
                });
        }

        // 只放 catalog.db 真的有資料的維度；person／camera／lens 沒有索引就不放假選項。
        _ => {}
    }
    if commit { acts.push(Act::DoDialog); }
    // 標題列上的 × 只發一個共用旗標，這裡統一收掉（所有 dlg_show 開的對話框都吃得到）
    let xhit = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("dlg_close_all"))).unwrap_or(false);
    if xhit { ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("dlg_close_all"))); }
    if close || xhit { acts.push(Act::CloseDialog); }
    let _ = p;
}

fn handle_keys(ctx: &egui::Context, app: &mut App, acts: &mut Vec<Act>) {
    // 文件模式隔離（不與其他模式通用）：覆蓋層開啟時，所有全域快捷鍵一律交給
    // 文件模式自己處理（doc_overlay → doc_hotkeys），這裡直接讓路。
    // 否則 Ctrl+A／Ctrl+Z／Ctrl+F／Delete／Ctrl+L 會同時改到圖片模式的選取、
    // 收藏撤銷棧、搜尋框與網址列——那是另一套狀態，不能共用。
    if app.doc.open {
        return;
    }
    // 必須排在 Ctrl+L 之前、且在 `wants_keyboard_input` 之前處理，
    // 否則在輸入框裡按 Ctrl+P 會被吞掉。
    // Ctrl+F1＝折疊／展開功能區（Office 的預設鍵；wordcraft/gridcraft 的 ribbon 也用同一個鍵）
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F1)) && !app.addr_edit {
        app.cfg.rib_collapsed = !app.cfg.rib_collapsed;
        app.mark_cfg_dirty();
        return;
    }
    // Ctrl+P：所有設定視窗統一快捷鍵（用戶定案）。
    // 圖片模式：主頁 → 主頁設置專用視窗；非主頁 → 程式設定窗。
    // 文件模式：開文件模式自己的設定窗（壓縮／會話／菜單收藏／介面·字形替換）。
    // 文字框／改名框編輯中不吃此捷徑；主頁設置已開著時不重複開、不重置分類。
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::P))
        && !app.addr_edit && app.col_rename.is_none() && app.rename_edit.is_none()
    {
        if app.doc.open {
            app.doc.doc_set_open = true;
        } else {
            match crate::app::ctrlp_decision(app.home) {
                crate::app::CtrlP::HomeSet => {
                    // 主葉設置浮層已移除：直接開全域設定窗的「主頁」羣組。
                    app.set_page = 14;
                    acts.push(Act::Dialog(crate::app::Dialog::Settings));
                }
                crate::app::CtrlP::Settings => { acts.push(Act::Dialog(crate::app::Dialog::Settings)); }
            }
        }
        return;
    }
    // Ctrl+T＝標籤快欄（搜尋／新建／套用同一個輸入框；TagStudio 的 Ctrl+T 習慣）
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::T)) && !app.addr_edit && !app.full.open {
        app.tagbar_open = !app.tagbar_open;
        app.tagbar_focus = app.tagbar_open;
        app.tagbar_sel = 0;
        if !app.tagbar_open { app.tagbar_text.clear(); }
        return;
    }
    // Ctrl+F＝把搜尋框叫出來（檔案總管的習慣鍵）
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) && !app.addr_edit && !app.full.open {
        app.search_open = true;
        app.search_focus = true;
        return;
    }
    // Ctrl+L／F4 都能叫出網址列（檔案總管的習慣鍵是 F4，兩個都收）
    if ctx.input(|i| (i.modifiers.ctrl && i.key_pressed(egui::Key::L)) || i.key_pressed(egui::Key::F4)) && !app.addr_edit {
        app.addr_edit = true;
        app.addr_text = app.cur_dir().map(|d| d.display().to_string()).unwrap_or_else(|| app.tab().source.title());
        app.addr_focus = true;
        return;
    }
    // v1.153：收藏夾還原（放在 wants_keyboard_input 閘門之前，改名框剛收起來也能吃到）
    if !app.addr_edit && app.rename_edit.is_none() && !app.tagbar_open
        && app.col_rename.is_none() && app.col_menu.is_none()
        && ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z))
    {
        if (app.home || ribbon_tab(app) == "fav" || app.col_sel.is_some()) && !app.col_undo.is_empty() {
            if app.col_undo_step() {
                app.toast = Some(("已復原上一個收藏夾改動".into(), 0.0));
                ctx.request_repaint();
            }
        }
    }
    if ctx.wants_keyboard_input() { return; }
    // 標籤快欄開著時，Enter／Esc／↑↓ 全歸快欄自己處理（不然 Enter 會順便開全視窗）
    if app.tagbar_open || app.rename_edit.is_some() { return; }
    // v1.191.0：右鍵拖動手勢狀態機（在鍵盤閘門之後；文字框焦點下禁用）
    gesture_tick(ctx, app, acts);
    // v1.195 P0：取鎖閉包外先把指標位置／禁用區／記憶體焦點／螢幕矩形取好，
    // 閉包內只讀純輸入與推 act，不再二次取 Context 鎖（parking_lot 非可重入，嵌套自死鎖）。
    let hw_pos = ctx.input(|i| i.pointer.hover_pos());
    let gest_off = gesture_disabled(ctx, app, hw_pos);
    let focus_none = ctx.memory(|m| m.focused().is_none());
    let scr = ctx.screen_rect();
    ctx.input(|i| {
        // v1.191.0：五鍵滑鼠側鍵 X1＝後退 X2＝前進（僅照片區，禁用區不觸發）
        if !gest_off {
            if i.pointer.button_pressed(egui::PointerButton::Extra1) { acts.push(Act::NavBack); }
            if i.pointer.button_pressed(egui::PointerButton::Extra2) { acts.push(Act::NavForward); }
        }
        if i.key_pressed(egui::Key::Escape) && app.rename_edit.is_none() && !app.typed.is_empty() {
            // 打字跳選的緩衝：Esc 先把它清掉（檔案總管沒有這一步，但這裡留著比較不容易誤跳）
            app.typed.clear();
        }
        if i.key_pressed(egui::Key::Escape) && app.rename_edit.is_some() {
            acts.push(Act::RenameCancel);
        } else if i.key_pressed(egui::Key::Escape) {
            if app.dir_menu.is_some() { acts.push(Act::CloseDirMenu); }
            if app.ctx_menu.is_some() { acts.push(Act::CloseCtx); }
            else if app.addr_edit { app.addr_edit = false; }
            else if app.full.open { acts.push(Act::CloseFull); }
            else if app.viewer.open { acts.push(Act::ToggleViewer); }
        }
        if app.full.open {
            if i.key_pressed(egui::Key::ArrowRight) { acts.push(Act::FullNext); }
            if i.key_pressed(egui::Key::ArrowLeft) { acts.push(Act::FullPrev); }
            if i.key_pressed(egui::Key::Space) { acts.push(Act::FullNext); }
            if i.key_pressed(egui::Key::S) { acts.push(Act::FullPlayToggle); }
            if i.key_pressed(egui::Key::T) { acts.push(Act::ToggleFullTag); }
        } else {
            // Windows 檔案總管：←／→ 換選取，Alt+←／→ 才是上一葉／下一葉
            if i.key_pressed(egui::Key::ArrowRight) {
                acts.push(if i.modifiers.alt { Act::Forward } else { Act::StepFocus(1) });
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                acts.push(if i.modifiers.alt { Act::Back } else { Act::StepFocus(-1) });
            }
        }
        // Alt＋↓／Alt＋↑＝就地展開／收合（Directory Opus 的鍵盤習慣，
        // 展開的是資料夾面板上選取的那個資料夾，沒選就用第一個）
        if i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown) && !app.full.open {
            let d = app.tab_state.dir_sel.clone()
                .or_else(|| app.tab().dirs.first().cloned())
                .or_else(|| app.cur_dir());
            if let Some(d) = d { app.expand_toggle(&d, false); }
        }
        if i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp) && !app.full.open {
            // 收合目前最深的那个展开文件夹
            let deepest = app.expand_open.iter().max_by_key(|p| p.components().count()).cloned();
            if let Some(d) = deepest { app.expand_toggle(&d, false); }
        }
        if i.key_pressed(egui::Key::Num0) { acts.push(Act::SetRating(0)); }
        for k in 1..=5u8 {
            let key = match k { 1=>egui::Key::Num1, 2=>egui::Key::Num2, 3=>egui::Key::Num3, 4=>egui::Key::Num4, _=>egui::Key::Num5 };
            if i.key_pressed(key) { acts.push(Act::SetRating(k as i32)); }
        }
        // 檔案總管的「打字跳選」：打字母就跳到名字以此開頭的項目（連打會累積成前綴）。
        // 原本單鍵 P＝設旗標的捷徑拿掉了——Windows 裡單鍵字母屬於打字跳選，旗標走右鍵／工具列。
        if !i.modifiers.ctrl && !i.modifiers.alt && !app.full.open {
            const LETTERS: [(egui::Key, char); 26] = [
                (egui::Key::A,'a'),(egui::Key::B,'b'),(egui::Key::C,'c'),(egui::Key::D,'d'),
                (egui::Key::E,'e'),(egui::Key::F,'f'),(egui::Key::G,'g'),(egui::Key::H,'h'),
                (egui::Key::I,'i'),(egui::Key::J,'j'),(egui::Key::K,'k'),(egui::Key::L,'l'),
                (egui::Key::M,'m'),(egui::Key::N,'n'),(egui::Key::O,'o'),(egui::Key::P,'p'),
                (egui::Key::Q,'q'),(egui::Key::R,'r'),(egui::Key::S,'s'),(egui::Key::T,'t'),
                (egui::Key::U,'u'),(egui::Key::V,'v'),(egui::Key::W,'w'),(egui::Key::X,'x'),
                (egui::Key::Y,'y'),(egui::Key::Z,'z'),
            ];
            let over_tree = i.pointer.hover_pos()
                .map(|q| app.tree_rect.map(|r| r.contains(q)).unwrap_or(false)).unwrap_or(false);
            for (key, ch) in LETTERS {
                if i.key_pressed(key) {
                    if over_tree {
                        // 樹上：只換選取，不進資料夾（跟檔案總管一致）
                        if let Some(d) = app.type_ahead_tree(ch, i.time) {
                            app.tab_state.dir_sel = Some(d);
                        }
                    } else if let Some(p) = app.type_ahead(ch, i.time) {
                        acts.push(Act::Select(p, false));
                    }
                }
            }
        }
        // Windows 檔案總管：Delete 直接進資源回收筒（不跳確認框）；
        // Shift+Delete 才是永久刪除，這一步仍然要確認（避免誤按把原檔刪掉）。
        if i.key_pressed(egui::Key::Delete) {
            if i.modifiers.shift {
                acts.push(Act::Dialog(crate::app::Dialog::Confirm {
                    msg: "按 Shift+Delete 會永久刪除選取的檔案（不進資源回收筒），確定？".into(),
                    action: crate::app::ConfirmAct::TrashPermanent,
                }));
            } else if app.cfg.use_recycle_bin {
                acts.push(Act::Dialog(crate::app::Dialog::Confirm {
                    msg: "確定要把選取的檔案移到資源回收筒？".into(),
                    action: crate::app::ConfirmAct::Trash,
                }));
            } else {
                acts.push(Act::Dialog(crate::app::Dialog::Confirm {
                    msg: "「使用資源回收筒」已關閉，刪除會直接從磁碟移除，確定？".into(),
                    action: crate::app::ConfirmAct::Trash,
                }));
            }
        }
        // F5＝重新整理（Explorer 的習慣鍵）
        if i.key_pressed(egui::Key::F5) { acts.push(Act::Reload); }
        // v30.245：Ctrl+Z＝復原上一個檔案操作（改名／搬移／複製／刪除）。
        // 文字框有焦點時不攔，留給 egui 自己的文字復原。
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z)
            && !app.full.open && app.rename_edit.is_none() && !app.addr_edit && !app.tagbar_open
            && focus_none
        {
            // 收藏視圖（或已選收藏夾）先還原收藏夾改動，其他情況才走檔案還原
            if (app.home || ribbon_tab(app) == "fav" || app.col_sel.is_some()) && !app.col_undo.is_empty() {
                if app.col_undo_step() {
                    app.toast = Some(("已復原上一個收藏夾改動".into(), 0.0));
                }
            } else {
                acts.push(Act::Undo);
            }
        }
        // v30.244：「選擇」「篩選」選單印着的加速鍵（先前一個都沒接）
        if !app.full.open {
            if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::I) { acts.push(Act::SelAll); }
            if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Backslash) { acts.push(Act::SelFlagged); }
            if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::D) { acts.push(Act::SelNone); }
            if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::I) { acts.push(Act::SelInvert); }
            let plus = i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals);
            let minus = i.key_pressed(egui::Key::Minus);
            if i.modifiers.ctrl && (plus || minus) {
                let want_desc = minus;
                if app.cfg.desc != want_desc {
                    app.cfg.desc = want_desc;
                    app.mark_cfg_dirty();
                    acts.push(Act::Reload);
                }
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::I) {
                app.fmenu = !app.fmenu;
                app.fmenu_pos = Pos2::new((scr.max.x - 228.0).max(6.0), scr.min.y + 132.0);
                app.fmenu_time = i.time;
                app.fpop = None;
            }
        }
        // v30.244：F7～F10＝四種排法（先前「檢視」選單印着 F8／F9，鍵位卻沒實作）
        if !app.full.open {
            for (k, v) in [
                (egui::Key::F7, "plain"),
                (egui::Key::F8, "grid"),
                (egui::Key::F9, "fit"),
                (egui::Key::F10, "mason"),
            ] {
                if i.key_pressed(k) && app.cfg.view != v {
                    app.cfg.view = v.to_string();
                    app.mark_cfg_dirty();
                    acts.push(Act::Reload);
                }
            }
        }
        // Backspace＝回上一層資料夾（Explorer 的習慣鍵）
        if i.key_pressed(egui::Key::Backspace) && !app.full.open { acts.push(Act::NavUp); }
        // Ctrl+Shift+N＝新資料夾（Explorer 的習慣鍵）
        if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::N) {
            acts.push(Act::NewFolder);
        }
        // Enter＝開啟選取的檔案；Alt+Enter＝內容／屬性
        if i.key_pressed(egui::Key::Enter) && !app.full.open && !app.addr_edit && app.rename_edit.is_none() && !app.tagbar_open
            && i.time - app.tagbar_ate > 0.10 {
            let target = app.focus.clone().or_else(|| if app.sel.len() == 1 { app.sel.iter().next().cloned() } else { None });
            if let Some(q) = target {
                if i.modifiers.alt { acts.push(Act::FileProps); } else { acts.push(Act::OpenFull(q)); }
            }
        }
        // v30.232：F2＝就地改名（Windows 檔案總管）。改的是「有焦點的那一張」，
        // 沒有焦點就用唯一選取的那一張；多選時不比照 Explorer 亂猜，直接不動作。
        if i.key_pressed(egui::Key::F2) && !i.modifiers.shift && !app.full.open {
            let target = app.focus.clone().filter(|f| app.sel.is_empty() || app.sel.contains(f))
                .or_else(|| if app.sel.len() == 1 { app.sel.iter().next().cloned() } else { None });
            if let Some(q) = target { acts.push(Act::BeginRename(q)); }
        }
        // YiziView 增強型網格：Ctrl+A 全選
        if i.modifiers.ctrl && i.key_pressed(egui::Key::A) && !app.full.open { acts.push(Act::SelAll); }
        // 檔案總管的空格語意是「預覽」，不是「切換」：已經開著就維持，不會被再按一次關掉。
        // 要收掉預覽用 Esc（或右上角那顆「關閉」）。
        if i.key_pressed(egui::Key::Space) && !app.full.open && !app.viewer.open { acts.push(Act::PeekOpen); }
        if i.key_pressed(egui::Key::Tab) {}
        if i.modifiers.ctrl && i.key_pressed(egui::Key::R) { acts.push(Act::Reload); }
        // 檔案總管的剪貼簿三鍵：Ctrl+C 複製、Ctrl+X 剪下、Ctrl+V 貼上（貼到目前資料夾）
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::C) && !app.sel.is_empty() {
            acts.push(Act::FileCopy);
        }
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::X) && !app.sel.is_empty() {
            acts.push(Act::FileCut);
        }
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::V) && app.cur_dir().is_some() {
            acts.push(Act::FilePaste);
        }
        // Win11 的「複製路徑」＝Ctrl+Shift+C
        if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::C) {
            acts.push(Act::CopySelPaths);
        }
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::N) {
            if let Some(q) = app.album_sel.clone() { acts.push(Act::NewFolderAt(q)); }
        }
        if i.modifiers.shift && i.key_pressed(egui::Key::F2) {
            if let Some(q) = app.album_sel.clone() { acts.push(Act::AlbumRename(q)); }
        }
    });

    // digiKam：每個關鍵字可以有自己的快捷鍵 → 按一下就把選取的照片「貼上／拿掉」這個關鍵字
    if !app.sel.is_empty() {
        let keys = app.cfg.tag_keys.clone();
        let mut hit: Option<String> = None;
        ctx.input(|inp| {
            for (pth, spec) in keys.iter() {
                if let Some(_k) = tag_key_from_spec(inp, spec) { hit = Some(pth.clone()); break; }
            }
        });
        if let Some(pth) = hit {
            for p in app.selected_paths() {
                let has = app.item_by_path(&p).and_then(|it| it.meta.as_ref())
                    .map(|m| m.keywords.iter().any(|k| k == &pth)).unwrap_or(false);
                if has { acts.push(Act::TagRemove(pth.clone(), p.clone())); }
                else { acts.push(Act::TagApply(pth.clone(), p.clone())); }
            }
            app.toast = Some((format!("快捷鍵：{}「{}」", if app.item_by_path(&app.selected_paths()[0]).and_then(|it| it.meta.as_ref()).map(|m| m.keywords.iter().any(|k| k==&pth)).unwrap_or(false) { "移除" } else { "套用" }, pth.replace('|', " › ")), 0.0));
        }
    }
}

/// v16：背景圖載入（先縮小再放大＝模糊；只在上傳尺寸內吃記憶體）
fn ensure_bg_texture(ctx: &egui::Context, app: &mut App) {
    let path = app.cfg.bg_image.trim().to_string();
    let blur = app.cfg.bg_blur.clamp(0.0, 40.0);
    let key = format!("{}@{:.0}", path, blur);
    if app.bg_key == key { return; }
    app.bg_key = key;
    app.bg_tex = None;
    if path.is_empty() { return; }
    let pb = std::path::PathBuf::from(&path);
    let ext = pb.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let Some(img) = crate::decode::decode_path(&pb, &ext) else { return };
    let factor = (1.0 + blur).max(1.0);
    let maxw = 1600.0f32;
    let scale0 = (maxw / img.width() as f32).min(1.0);
    let tw = ((img.width() as f32 * scale0 / factor).max(24.0)) as u32;
    let th = ((img.height() as f32 * scale0 / factor).max(16.0)) as u32;
    let small = img.resize_exact(tw, th, image::imageops::FilterType::Triangle).to_rgba8();
    let ci = crate::decode::to_egui(&small);
    app.bg_tex = Some(ctx.load_texture("jhenhuajing_bg", ci, egui::TextureOptions::LINEAR));
    ctx.request_repaint();
}

pub fn draw(ctx: &egui::Context, app: &mut App) {
    if crate::debugflags::present(crate::debugflags::Flag::PanelDbg) {
        use std::io::Write;
        use std::sync::Once;
        static DBG_ONCE: Once = Once::new();
        let mut first = false;
        DBG_ONCE.call_once(|| { first = true; });
        if first { if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("jhenhuajing_dbg.log")) {
            let sr = ctx.screen_rect();
            let _ = writeln!(f, "screen=({:.1},{:.1})-({:.1},{:.1}) ppp={:.4} native={:?} zoom={:.4}",
                sr.min.x, sr.min.y, sr.max.x, sr.max.y, ctx.pixels_per_point(),
                ctx.input(|i| i.viewport().native_pixels_per_point), ctx.zoom_factor());
        } }
    }
    // [TEMP-SELFTEST] 模擬「把資料夾拖進收藏區」的防呆判定（Xvfb 無法模擬 OS 拖放，用這個取證）
    if let Ok(dir) = std::env::var("COL_SIMDROP") {
        if ctx.data(|d| d.get_temp::<bool>(egui::Id::new("col_simdrop_done")).is_none()) {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("col_simdrop_done"), true));
            let ws = app.ws_key();
            let d = std::path::PathBuf::from(dir);
            let nm = crate::app::dropped_dir_name(&d);
            let read_only = crate::app::dropped_dir_is_readonly(&d);
            app.col_from_dropped_dir(&d, &ws);
            app.toast = Some((if read_only {
                format!("已建立只讀引用「{}」（雙擊磚進該資料夾）", nm)
            } else {
                format!("已建立收藏夾「{}」（空文件夾，可以拖資料夾進來）", nm)
            }, 0.0));
        }
    }
    ensure_bg_texture(ctx, app);
    // 收藏落點每幀重登記（ribbon 收藏葉磚／主頁磚／收藏頁卡／收藏面板列）
    app.col_rects.clear();
    app.col_blank.clear();
    // 每幀開頭清掉「本幀已占用」彈層標記；owner 保留到本幀關閉決策（見 PopupOwn 契約）。
    // 漏接會讓第一個選單宿主占用後，後面不同宿主的選單永遠 claim 失敗（右鍵選單只能彈一次）。
    app.popup_own.begin_frame();
    let mut p = crate::palette::palette_at(0).pal; // 介面配色已移除：固定出廠亮色
    // 面板透明度：有背景圖時才有意義（純色底降透明度只會變灰）
    if (app.bg_tex.is_some() || app.cfg.glass_mode != 0) && app.cfg.ui_alpha < 0.999 {
        p = crate::theme::fade(&p, app.cfg.ui_alpha);
    }
    crate::theme::POPUP_ACRYLIC.store(app.menu_ac, std::sync::atomic::Ordering::Relaxed);
    // egui 內建的選單（ui.menu_button 那套）走 style.visuals.window_fill，
    // 要一起換成半透明，否則「檔案／檢視」下拉會是實心的一塊。
    {
        let base = crate::theme::popup_fill(p.card2);
        ctx.style_mut(|st| { st.visuals.window_fill = base; });
    }
    // 先把整個視窗鋪滿底色：玻璃模式 clear_color 是全透明的，沒畫到的區域
    // 會直接透出桌面（看起來就是視窗底部／右側破一條透明帶）
    {
        let scr0 = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background()).rect_filled(scr0, 0.0, p.panel);
    }
    if let Some(t) = &app.bg_tex {
        let scr = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background())
            .image(t.id(), scr, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
    app.sync_tree();
    // v29.43：拖放落點每幀重算。
    app.drop_tag = None;
    // v20：不再「每幀」把樹的展開狀態砍回目前路徑那條鏈——那會讓使用者剛點開的資料夾
    // 下一幀又被收回來，看起來就是「點很多下才展開／有時完全沒反應」。
    // 現在 tree_open 是真正的手動展開集合，只在數量失控時做一次粗清（保留目前路徑的祖先鏈）。
    if app.tree_open.len() > 400 {
        if let Some(cur) = app.cur_dir() {
            let keep: std::collections::HashSet<std::path::PathBuf> =
                cur.ancestors().skip(1).map(|a| a.to_path_buf()).collect();
            app.tree_open.retain(|q| keep.contains(q));
        }
    }
    app.pump(ctx);
    let mut acts: Vec<Act> = vec![];
    // 單模式互斥：處於文件隔離模式時，圖片牆與圖片側邊面板不再配置版面，
    // 避免背後縮圖牆每幀白燒 CPU／GPU（記憶體已在 enter 時釋放）。
    let isolated = app.isolated_mode();
    top_bar(ctx, app, &p, &mut acts);
    // 使用者要求：收藏欄（頂部書籤條）由「收藏」選項卡裡的收藏面板取代，整條不再顯示。
    let _ = &mut p;
    // 地址欄（含導覽鈕、麵包屑、搜尋入口）與「篩選／群組／排序…」命令列各自是一條橫貫視窗的列，
    // 依微軟 Office 工作區的排法：ribbon → 地址列 → 命令列 → 面板區。
    // 這樣左右停駐欄（含收邊的直排標籤）只能從命令列下面開始，不會再壓到地址欄。
    // 隔離模式：圖片模式的中間列／縮圖牆不再繪製。既是多餘畫面（會從覆蓋層縫隙漏出），
    // 也是進文件卡頓的來源之一。頂列仍照畫（承載窗控鈕）。
    if !isolated {
        bars_panel(ctx, app, &p, &mut acts);
        viewer_panel(ctx, app, &p, &mut acts);
    }
    app.dock_rects.clear();
    app.thumb_rects.clear();
    app.dir_rects.clear();
    app.hover_rect = None;
    app.frame_no = app.frame_no.wrapping_add(1);
    app.tag_rows.clear();
    app.dock_w_left = 0.0;
    app.dock_w_right = 0.0;
    app.dock_w_l2 = 0.0;
    app.dock_w_r2 = 0.0;
    // 面板組合：關鍵字與資訊（擱置骨架）共用一套拆離／吸附／合併／縮放／tab 切換。
    if !isolated { panels_win11(ctx, app, &p, &mut acts); }
    // 關鍵字分頁的彈層（子標籤刪除／改名、磚右鍵改名刪除、空白新增）：
    // 新舊兩版共用同一份 cfg.kw_* 資料，統一在全螢幕層繪製，舊版火狐分頁也一樣能彈。
    {
        let krc = rib_colors(&p);
        kw_sub_popups(ctx, app, &krc, &p);
        kw_tile_ctx_menu(ctx, app, &p, &mut acts);
    }
    if !isolated { center(ctx, app, &p, &mut acts); }
    // 隔離模式（文件）：圖片模式的全屏看圖、縮圖選單、ACD 排序／篩選
    // 等浮層一律不畫。它們在 Foreground/Tooltip 層，殘態未清時會浮在文件模式之上，
    // 就是使用者看到的「排序面板文字／行高／固實隱藏檔名…」串進 ribbon 的來源。
    if !isolated {
        draw_full(ctx, app, &p, &mut acts);
        draw_thumb_menu(ctx, app, &p, &mut acts);
        draw_ratio_menu(ctx, app, &p, &mut acts);
        draw_fx_menu(ctx, app, &p, &mut acts);
        draw_root_menu(ctx, app, &p, &mut acts);
        acd_menu_popup(ctx, app, &p, &mut acts);
        acd_sub_popup(ctx, app, &p, &mut acts);
        filter_popup(ctx, app, &p, &mut acts);
        filter_add_menu(ctx, app, &p);
        draw_dir_menu(ctx, app, &p, &mut acts);
        draw_tag_more(ctx, app, &p, &mut acts);
        draw_ctx_menu(ctx, app, &p, &mut acts);
    }
    draw_toast(ctx, app, &p, &mut acts);
    // LUT：編輯模式先畫深色遮罩，展開畫廊後畫（同 Tooltip 層、後者在上面），
    // 否則展開面板會被遮罩蓋住，只剩按鈕文字從「展開」變「收起」。
    lut_edit_overlay(ctx, app, &p);
    lut_expand_overlay(ctx, app, &p);
    doc_overlay(ctx, app, &p);
    // §2.26：地址列撤除後，路徑膠囊的右鍵選單改在這裡統一繪製
    addr_ctx_menu(ctx, app, &p, &mut acts);
    // 從系統拖檔案進來時的提示框
    if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
        let n = ctx.input(|i| i.raw.hovered_files.len());
        let lg = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drop_hint"));
        let painter = ctx.layer_painter(lg);
        let scr = ctx.screen_rect();
        let r = Rect::from_center_size(scr.center(), Vec2::new(392.0, 62.0));
        painter.rect_filled(r, 8.0, p.card.gamma_multiply(0.97));
        painter.rect_stroke(r, 8.0, Stroke::new(crate::theme::BORDER_W, p.accent));
        painter.text(Pos2::new(r.center().x, r.min.y + 14.0), Align2::CENTER_TOP,
            format!("放開即加入目前資料夾（{} 個）", n), FontId::proportional(14.0), p.text);
        painter.text(Pos2::new(r.center().x, r.min.y + 34.0), Align2::CENTER_TOP,
            "按住 Shift 放開＝移入（不保留原檔）", FontId::proportional(11.0), p.weak);
        ctx.request_repaint();
    }
    draw_tag_drag(ctx, app, &p, &mut acts);
    // 所有關鍵字面板（瀏覽／編輯／浮動）共用的 digiKam 拖曳改層級：
    // 拖曳中的小牌＋「移動至此／合併於此／取消」放手選單。
    dk_tagv_drag_global(ctx, app, &p, &mut acts);
    dk_drop_menu(ctx, app, &p, &mut acts);
    dk_dup_window(ctx, app, &p);
    tagbar_overlay(ctx, app, &p, &mut acts);
    rename_overlay(ctx, app, &p, &mut acts);
    dialogs(ctx, app, &p, &mut acts);
    image_browse_window(ctx, app, &p, &mut acts);


    resize_grip(ctx);
    // v30.158：刪掉原本畫在 Foreground 獨立圖層的 ws_frame 工作區外框。
    // 它跟 center() 裡「縮圖牆畫完之後」那圈框是同一個 pane 矩形、畫了兩遍（雙線），
    // 而且 Foreground 獨立圖層排在全屏看圖／側欄標籤之上，才會出現：
    //   - 全屏看圖時一條淡紫線橫穿整張照片
    //   - 一條豎線壓在淡紫色標籤欄上
    // 現在只保留正常圖層那一圈（四邊等距內縮 7px），不再有穿內容的多餘線。
    draw_file_drag_ghost(ctx, app, &p);
    // 全局動作小標籤：所有搬運型拖曳都顯示移動／複製／加入／打標。
    crate::dragbadge::draw(ctx, app, &p);
    gesture_preview(ctx, app);
    handle_keys(ctx, app, &mut acts);
    // 手勢 HUD 須在 handle_keys（含 gesture_tick 寫入 gest_hud）之後再畫，否則落一幀。
    draw_gest_hud(ctx, app, &p);
    // 收藏夾磚原地展開（安卓資料夾式）：畫在整窗層，不受面板裁切影響；它的 actions 併入本幀。
    draw_col_expand(ctx, app, &p, &mut acts);
    // 關鍵字容器浮層：與收藏夾浮層同型，資料源標籤樹子節點。
    draw_kw_expand(ctx, app, &mut acts);
    // 3a：容器磚懸停下拉（仲裁＋子容器／只讀磚兩段＋第二層返回）；主頁網格與 ribbon 共用同一套。
    draw_col_dropdown(ctx, app, &p, &mut acts);
    // v1.191.0：手勢已消費（consumed=true）→ 本幀不彈任何右鍵選單
    let gest_block = app.gest_consumed;
    for a in acts {
        if gest_block && matches!(a, Act::OpenDirCtx(..) | Act::OpenBlankCtx(..)) { continue; }
        app.apply(a, ctx);
    }
    // 跨幀記住「拖曳途中最後壓在哪個收藏落點」（舊版 v30.261 的 drag_last_over_bm 同款作法）：
    // 放手那一幀 egui 常把 interact_pos 清成 None，只憑放手當下座標判定 → 使用者眼裡就是「放手沒反應」。
    if app.drag_files.is_some() || app.drag_dir.is_some() {
        if let Some(q) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
            let hit = app.col_rects.iter()
                .filter(|z| z.rect.expand(4.0).contains(q))
                .min_by(|a, b| {
                    let (aa, bb) = (a.rect.width() * a.rect.height(), b.rect.width() * b.rect.height());
                    aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|z| (z.id, z.group.clone()));
            app.col_last_hit = hit.as_ref().map(|(id, _)| *id);
            app.col_last_group = hit.map(|(_, g)| g).unwrap_or_default();
            let blank_group = if app.col_last_hit.is_none() {
                app.col_blank.iter().find(|z| z.rect.expand(2.0).contains(q))
                    .map(|z| z.group.clone())
            } else { None };
            if let Some(g) = &blank_group { app.col_last_group = g.clone(); }
            app.col_last_blank = app.col_last_hit.is_none() && !app.col_last_group.is_empty()
                || blank_group.is_some();
        }
    } else if app.col_last_hit.is_some() || app.col_last_blank {
        // 沒有拖曳中的檔案：清掉上一輪記憶，避免影響下一次拖曳
        app.col_last_hit = None;
        app.col_last_group.clear();
        app.col_last_blank = false;
    }

    flush_drop(ctx, app);
    // 關鍵字列：按下去先記住，位移超過 6px 才真的開始拖（拖曳的視覺圖層在 draw_tag_drag 畫）
    {
        let q = ctx.input(|i| i.pointer.interact_pos());
        let down = ctx.input(|i| i.pointer.primary_down());
        let pressed_now = ctx.input(|i| i.pointer.primary_pressed());
        if pressed_now {
            if let Some(c) = q {
                for (path, r, depth) in app.tag_rows.iter() {
                    if *depth == 9 { continue; }
                    if r.contains(c) && c.y < r.max.y - 1.0 {
                        app.tag_press = Some((path.clone(), c));
                        break;
                    }
                }
            }
        }
        let tp = app.tag_press.clone();
        if let Some((k, o)) = tp {
            if !down { app.tag_press = None; }
            else if let Some(c) = q {
                if app.tag_drag.is_none() && c.distance(o) > 6.0 {
                    app.tag_drag = Some(k);
                    app.tag_drag_multi.clear();
                    app.tag_press = None;
                    ctx.request_repaint();
                }
            }
        }
    }
    // 面板標題列拖曳（拆離／吸附／合併／縮放）已改由 panels_win11 自己處理：
    // 舊這裡靠 app.dock_rects 命中，但那些矩形早就沒有寫入點，整段是死代碼，
    // 還會跟新版搶 app.panel_press，故移除。
    // 拖曳殘態兜底：任何路徑漏接放手都要清掉，否則下一次點收藏夾容器會被
    // `col_drag.is_some()` 判成編輯／拖曳中，只選中不展開（看起來像 Android 展開失效）。
    if app.col_drag.is_some() && !ctx.input(|i| i.pointer.primary_down()) {
        app.col_drag = None;
        app.col_drag_off = None;
    }
}






/// R-7：照片視圖垂直手勢的拖曳中預覽。主葉（app.home）為真整段不進。
/// 下拖 dy≥28：拖著的同時就滑出關鍵字打標面板，保留 drag_files，可直接放到晶片上放手打標；
/// 放到別處放手＝照片不動、什麼都不發生。上拖不落盲加，交給既有 hover 磚落點（home.rs／viewer.rs）。
fn gesture_preview(ctx: &egui::Context, app: &mut App) {
    if app.home { return; }
    let Some(files) = app.drag_files.as_ref() else { return };
    if files.is_empty() { return; }
    let Some(o) = ctx.input(|i| i.pointer.press_origin()) else { return };
    let Some(q) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) else { return };
    let dy = q.y - o.y;
    // 只認主鍵按住時的往下拖：右鍵點菜單不再把關鍵字面板帶出來。
    let primary = ctx.input(|i| i.pointer.primary_down());
    if primary && dy >= 28.0 {
        app.kw3_open = true;
        app.kw3_mode = 1;
    }
}

/// 拖曳浮標：壓在收藏落點（磚／收藏空白帶）＝「加入收藏（留在原處）」；
/// 壓在地址欄路徑節點＝「移動到此資料夾」；其餘位置一律顯示拒絕語。
fn draw_file_drag_ghost(ctx: &egui::Context, app: &App, p: &Pal) {
    let Some(files) = app.drag_files.as_ref() else { return };
    if !ctx.input(|i| i.pointer.primary_down()) { return }
    let (Some(o), Some(q)) = (ctx.input(|i| i.pointer.press_origin()),
        ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))) else { return };
    if (q - o).length() < 6.0 { return }
    let n = files.len();
    if n == 0 { return }
    // 地址欄路徑節點＝移動落點，跟收藏落點分開給提示。
    let over_addr = app.addr_rects.iter()
        .filter(|(d, _)| d.is_dir())
        .find(|(_, r)| r.expand(2.0).contains(q));
    if let Some((_, r)) = over_addr {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("dragaddr")));
        lp.rect_filled(*r, 4.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 48));
        lp.rect_stroke(*r, 4.0, Stroke::new(1.5_f32, p.accent));
    }
    // 面板／收藏頁空白落點要有看得見的回饋：accent 淡底（alpha 30）＋1px accent 細框；主頁空白不收，不畫。
    if !app.home {
        for z in app.col_blank.iter() {
            if z.rect.expand(2.0).contains(q) {
                let hp = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("dragblank")));
                hp.rect_filled(z.rect, 8.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 30));
                hp.rect_stroke(z.rect, 8.0, Stroke::new(1.0_f32, p.accent));
            }
        }
    }
    // 動作文字改由全局 dragbadge 統一畫在置頂層，這裡只保留落點高亮，避免兩個浮標疊在一起。
    ctx.request_repaint();
}


/// 拖放收尾：放手時只認收藏落點（磚／收藏空白帶）記書籤；其餘位置一律取消，不進任何搬檔管線。
fn flush_drop(ctx: &egui::Context, app: &mut App) {
    // 已移除「拖出視窗就交給 Windows 原生 OLE 拖放」那整段（#[cfg(windows)]）。
    // 內部拖放只需要 egui 自己的拖放結算，不需要 OLE。
    if !ctx.input(|i| i.pointer.any_released()) {
        return;
    }
    if crate::debugflags::present(crate::debugflags::Flag::DropDbg) {
        eprintln!("[drop] release-entry files={:?} dir={:?} origin={:?} pos={:?}",
            app.drag_files.as_ref().map(|v| v.len()), app.drag_dir.as_ref(),
            ctx.input(|i| i.pointer.press_origin()), ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())));
    }
    if let (Some(o), Some(q)) = (ctx.input(|i| i.pointer.press_origin()), ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))) {
        if (q - o).length() < 6.0 {
            app.drag_files = None;
            app.drag_dir = None;
            return;
        }
    }
    // 地址欄路徑節點（麵包屑／「剛才的位置」尾巴）：拖到某一段＝把檔案真正移動到那個資料夾。
    // 這是內部拖放唯一會搬檔的落點；其餘落點仍是收藏／打標，不碰使用者檔案。
    let addr_drop = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
        .and_then(|q| app.addr_rects.iter()
            .filter(|(d, r)| d.is_dir() && r.expand(2.0).contains(q))
            .min_by(|a, b| {
                let aa = a.1.width() * a.1.height();
                let bb = b.1.width() * b.1.height();
                aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(d, _)| d.clone()));
    if let Some(dir) = addr_drop {
        let taken = app.drag_files.take().filter(|v| !v.is_empty())
            .or_else(|| app.drag_dir.take().map(|d| vec![d]));
        if let Some(files) = taken {
            let n = app.move_dropped_files_to(&dir, &files);
            let nm = dir.file_name().map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| dir.display().to_string());
            app.toast = Some((if n > 0 {
                format!("已移動 {} 個項目到「{}」", n, nm)
            } else {
                format!("「{}」沒有可移動的項目", nm)
            }, 0.0));
            if n > 0 { app.reload(Some(ctx)); }
        }
        app.drag_files = None;
        app.drag_dir = None;
        ctx.request_repaint();
        return;
    }
    // 工作區／功能區分頁標籤＝投放落點：拖過去先切到該分頁，資料夾收進該頁收藏。
    let tab_hit = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
        .and_then(|q| app.tab_drop_rects.iter()
            .find(|(r, _)| r.expand(2.0).contains(q))
            .map(|(_, k)| k.clone()));
    if let Some(key) = tab_hit {
        app.bm_switch_tab(&key);
        let taken = app.drag_files.take().filter(|v| !v.is_empty())
            .or_else(|| app.drag_dir.take().map(|d| vec![d]));
        if let Some(fs) = taken {
            let (dirs, files) = crate::app::split_drop_dirs(&fs);
            // group 必須和 ws_key() 同一套規則：只有工作區葉籤 ctN 才歸到 ctN；
            // 「收藏」fav 與其他功能分頁一律歸根 ""。用顯示名當 group 會寫進
            // 功能區永不顯示的槽位——表面提示成功，實際上收藏項「消失」。
            let group = if App::ct_slot(&key).is_some() { key.clone() } else { String::new() };
            // 提示仍用使用者看得見的標籤名，與內部 group 鍵分離。
            let label = App::ct_slot(&key)
                .and_then(|i| app.cfg.custom_tabs.get(i).cloned())
                .unwrap_or_else(|| if key == "fav" {
                    app.cfg.fav_tab_name.clone().unwrap_or_else(|| "收藏".to_string())
                } else { key.clone() });
            for d in &dirs { app.col_from_dropped_dir(d, &group); }
            app.toast = Some((if !dirs.is_empty() {
                format!("已切到「{}」並收下 {} 個資料夾（檔案留在原處）", label, dirs.len())
            } else if !files.is_empty() {
                format!("已切到「{}」；圖片模式不把檔案收進收藏夾", label)
            } else {
                format!("已切到「{}」", label)
            }, 0.0));
        }
        app.drag_files = None;
        app.drag_dir = None;
        ctx.request_repaint();
        return;
    }
    // 收藏落點總兜底：只要放手位置壓在任一登記過的收藏落點（主頁磚／ribbon 收藏葉磚／
    // 收藏頁白卡／收藏面板列），一律當「放進該收藏夾」，不再去找資料夾搬移。
    // 這段不看各磚自己的 hovered/clicked 判定，純幾何，任何一條繪製路徑漏接都吃得到。
    let hit = {
        let now = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
            .and_then(|q| app.col_rects.iter()
            // 外擴 ≤4px：超出 4px 就交給空白帶自成新磚，不鑽進旁邊的資料夾。
            .filter(|z| z.rect.expand(4.0).contains(q))
            .min_by(|a, b| {
                let (aa, bb) = (a.rect.width() * a.rect.height(), b.rect.width() * b.rect.height());
                aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|z| (z.id, z.group.clone()))
            .filter(|(id, group)| {
                group.starts_with(crate::app::DOC_FAV_DROP_PREFIX)
                    || group.starts_with(crate::app::DOC_HOME_FAV_DROP_PREFIX)
                    || *id == 0
                    || app.cfg.cols.iter().any(|c| c.id == *id)
                    || app.cfg.doc_home_favs.iter().any(|g| g.id == *id)
            }));
        // 放手當下座標若已被 egui 清掉，退回拖曳途中最後壓到的那顆磚與它所屬區域。
        now.or_else(|| app.col_last_hit
            .filter(|id| {
                *id == 0
                    || app.cfg.doc_groups.iter().any(|g| g.id == *id)
                    || app.cfg.doc_home_favs.iter().any(|g| g.id == *id)
                    || app.cfg.cols.iter().any(|c| c.id == *id)
            })
            .map(|id| (id, app.col_last_group.clone())))
    };
    {
        if let Some((id, group)) = hit {
            let taken = app.drag_files.take().filter(|v| !v.is_empty())
                .or_else(|| app.drag_dir.take().map(|d| vec![d]));
            if let Some(fs) = taken {
                // 主頁收藏落點（dochome: 前綴）：只寫 cfg.doc_home_favs，
                // 與瀏覽頁收藏 cfg.doc_groups 完全不通——拖到主頁磚絶不進瀏覽頁收藏。
                if group.starts_with(crate::app::DOC_HOME_FAV_DROP_PREFIX) {
                    let gid = if id == 0 {
                        let base = fs.first().and_then(|p| p.file_name())
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "新收藏夾".to_string());
                        app.doc_home_fav_new_group(&base)
                    } else { id };
                    let _ = app.doc_home_fav_add_paths(Some(gid), &fs);
                    app.drag_files = None;
                    app.drag_dir = None;
                    ctx.request_repaint();
                    return;
                }
                // 文件收藏落點（doc: 前綴）：寫 cfg.doc_groups，絶不進圖片 cfg.cols。
                if group.starts_with(crate::app::DOC_FAV_DROP_PREFIX) {
                    let gid = if id == 0 {
                        let base = fs.first().and_then(|p| p.file_name())
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "新收藏組".to_string());
                        app.doc_fav_new_group(&base)
                    } else { id };
                    let _ = app.doc_fav_add_paths(Some(gid), &fs);
                    app.drag_files = None;
                    app.drag_dir = None;
                    ctx.request_repaint();
                    return;
                }
                let (dirs, files) = crate::app::split_drop_dirs(&fs);
                // 落在「＋ 新建」格：空夾＝容器；非空夾＝只讀引用；圖片／其他檔案一律拒收。
                if id == 0 {
                    for d in &dirs { app.col_from_dropped_dir(d, &group); }
                    let ro = dirs.iter().filter(|d| crate::app::dropped_dir_is_readonly(d)).count();
                    if !files.is_empty() {
                        app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                    } else if dirs.len() == ro {
                        app.toast = Some((format!("已建立 {} 個只讀引用（雙擊磚進資料夾）", ro), 0.0));
                    } else if ro > 0 {
                        app.toast = Some((format!("已建立 {} 個只讀引用、{} 個空收藏夾", ro, dirs.len() - ro), 0.0));
                    } else if !dirs.is_empty() {
                        app.toast = Some(("已建立收藏夾（空文件夾，可以拖資料夾進來）".to_string(), 0.0));
                    }
                    app.drag_files = None; app.drag_dir = None;
                    ctx.request_repaint();
                    return;
                }
                // 非空夾永遠自成只讀磚，不進落點、也不把只讀落點轉成容器。
                let (ro_dirs, plain_dirs): (Vec<_>, Vec<_>) = dirs.into_iter()
                    .partition(|d| crate::app::dropped_dir_is_readonly(d));
                for d in &ro_dirs { app.col_from_dropped_dir(d, &group); }
                if !ro_dirs.is_empty() {
                    app.toast = Some((format!("已建立 {} 個只讀引用（雙擊磚進資料夾）", ro_dirs.len()), 0.0));
                }
                if !plain_dirs.is_empty() {
                    let is_shell = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.no_container).unwrap_or(false);
                    if is_shell {
                        app.toast = Some(("這是引用，不是收藏夾".into(), 0.0));
                    } else {
                        let k = app.col_add(id, &plain_dirs);
                        app.col_touch(id);
                        let nm = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
                        app.toast = Some((if k == 0 {
                            format!("這些資料夾已經在「{}」裡了（檔案留在原處）", nm)
                        } else {
                            format!("已放入「{}」· {} 個資料夾（檔案留在原處）", nm, k)
                        }, 0.0));
                    }
                }
                if !files.is_empty() {
                    app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                }
                app.drag_files = None; app.drag_dir = None;
                ctx.request_repaint();
                return;
            }
        }
    }
    // 收藏帶／收藏面板的空白區：放手一律「收下」，不走搬檔。
    // 資料夾→各自長成新磚；檔案→收進目前收藏夾（沒有就預設那一個）。
    // 跨幀記憶 `col_last_blank`：放手幀 egui 常把 interact_pos/latest_pos 清成 None，
    // 只憑當下座標會漏接，這正是「浮標顯示加入收藏、放手卻沒反應」的根因之一。
    let blank_hit: Option<String> = {
        let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        let now = q.and_then(|q| app.col_blank.iter()
            .find(|z| z.rect.expand(2.0).contains(q))
            .map(|z| z.group.clone()));
        now.or_else(|| if app.col_last_blank { Some(app.col_last_group.clone()) } else { None })
    };
    if let Some(group) = blank_hit {
        {
            let taken = app.drag_files.take().filter(|v| !v.is_empty())
                .or_else(|| app.drag_dir.take().map(|d| vec![d]));
            if let Some(fs) = taken {
                // 主頁收藏空白帶：新建主頁收藏夾（doc_home_favs），不碰瀏覽頁收藏。
                if group.starts_with(crate::app::DOC_HOME_FAV_DROP_PREFIX) {
                    let base = fs.first().and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "新收藏夾".to_string());
                    let gid = app.doc_home_fav_new_group(&base);
                    let _ = app.doc_home_fav_add_paths(Some(gid), &fs);
                    app.drag_files = None;
                    app.drag_dir = None;
                    ctx.request_repaint();
                    return;
                }
                // 文件收藏空白帶：新建 doc_group 並把東西收進去，不碰圖片 cfg.cols。
                if group.starts_with(crate::app::DOC_FAV_DROP_PREFIX) {
                    let base = fs.first().and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "新收藏組".to_string());
                    let gid = app.doc_fav_new_group(&base);
                    let _ = app.doc_fav_add_paths(Some(gid), &fs);
                    app.drag_files = None;
                    app.drag_dir = None;
                    ctx.request_repaint();
                    return;
                }
                let (dirs, files) = crate::app::split_drop_dirs(&fs);
                // 收藏 tab 點了不離開主頁（縮圖區不變），但 Ribbon 收藏帶在主頁也照樣收資料夾；
                // 以前這裡的 `if app.home 拒絕` 把拖入整個擋掉，使用者看到浮標說可收、放手卻失敗。
                let made = dirs.len();
                for d in &dirs { app.col_from_dropped_dir(d, &group); }  // 空夾＝容器；非空夾＝只讀引用
                if !files.is_empty() {
                    app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                } else if made > 0 {
                    app.toast = Some((format!("已收下 {} 個資料夾（檔案留在原處）", made), 0.0));
                }
                app.drag_files = None; app.drag_dir = None;
                ctx.request_repaint();
            }
            return;
        }
    }
    // 關鍵字節點落點：收藏落點都沒吃到，才認關鍵字貼上。
    if let Some(tag) = app.drop_tag.take() {
        let files = app.drag_files.take().unwrap_or_default();
        // 關鍵字貼上只吃圖片：資料夾與其他類型檔案不接。
        let imgs: Vec<PathBuf> = files.iter()
            .filter(|f| !f.is_dir() && crate::model::is_img_ext(
                &f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()))
            .cloned().collect();
        let mut batch: Vec<(String, PathBuf, bool)> = Vec::new();
        for f in imgs.iter().take(400) { batch.push((tag.clone(), f.clone(), true)); }
        if !batch.is_empty() { app.apply(Act::TagBatch(batch), ctx); }
        return;
    }
    // 不是收藏／關鍵字／地址欄路徑落點：其餘位置一律取消拖曳，不碰使用者檔案。
    // （唯一會搬檔的內部落點是上面處理過的地址欄麵包屑節點。）
    app.drag_files = None;
    app.drag_dir = None;
}

// ---------------- 獨立瀏覽視窗（Picasa 式半透明全視窗） ----------------
fn draw_full(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.full.open { return; }
    let screen = ctx.screen_rect();
    let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.1);

    // 淡入：整層 0→1，換張時圖面再淡一次
    app.full.alpha = (app.full.alpha + dt * 6.0).min(1.0);
    app.full.img_alpha = (app.full.img_alpha + dt * 5.0).min(1.0);

    // 滑鼠靜止 2.2 秒工具列自動淡出（Picasa 的浮層行為）
    let moved = ctx.input(|i| i.pointer.delta().length() > 0.1 || i.pointer.any_click());
    if moved { app.full.idle = 0.0; } else { app.full.idle += dt as f64; }
    let chrome_target = if app.full.idle > 2.2 { 0.0 } else { 1.0 };
    app.full.chrome += (chrome_target - app.full.chrome) * (dt * 7.0).min(1.0);
    if (chrome_target - app.full.chrome).abs() > 0.005 { ctx.request_repaint(); }
    if app.full.alpha < 1.0 || app.full.img_alpha < 1.0 { ctx.request_repaint(); }

    let list = app.tab().filtered.clone();
    let cur_path = app.focus.clone();
    let cur_pos = cur_path.as_ref().and_then(|f| list.iter().position(|i| &app.tab().items[*i].path == f)).unwrap_or(0);
    let total = list.len();

    // 投影片：3 秒一張，到尾自動回到第一張
    if app.full.play && app.full.alpha > 0.9 {
        let now = ctx.input(|i| i.time);
        if now - app.full.play_t >= 3.0 {
            app.full.play_t = now;
            if cur_pos + 1 < total { acts.push(Act::FullNext); } else { acts.push(Act::FullLoop); }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
    }

    egui::Area::new(egui::Id::new("fullviewer"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let painter = ui.painter().clone();
            let alpha = app.full.alpha;

            // 半透明黑底：底下的縮圖牆仍隱約可見，這是 Picasa 的觀感
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha((236.0 * alpha) as u8));

            let resp = ui.interact(screen, egui::Id::new("fv_area"), Sense::click_and_drag());

            // ---------- 圖片 ----------
            let area = Rect::from_min_max(
                Pos2::new(screen.min.x + 24.0, screen.min.y + 78.0),
                Pos2::new(screen.max.x - 24.0, screen.max.y - 128.0),
            );
            if let Some(tex) = &app.full.tex {
                let size = tex.size_vec2();
                let fit = ((area.width()) / size.x).min((area.height()) / size.y);
                let target = if app.full.target <= 0.0 { fit } else { app.full.target };
                app.full.zoom += (target - app.full.zoom) * 0.25;
                if (target - app.full.zoom).abs() > 0.001 { ctx.request_repaint(); }
                app.full.pan += (app.full.target_pan - app.full.pan) * 0.25;
                if (app.full.target_pan - app.full.pan).length() > 0.3 { ctx.request_repaint(); }

                let scale = app.full.zoom.max(0.02);
                // 本程式的 ViewPane：圖比視窗大→手掌捲動；按住拖曳→移動；中鍵放大鏡→十字
                if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                    if area.contains(pos) {
                        let bigger = size.x * scale > area.width() + 1.0 || size.y * scale > area.height() + 1.0;
                        app.cursor_kind = if bigger { 1 } else { 0 };
                        if resp.dragged() { app.cursor_kind = 3; }
                        if ui.input(|i| i.pointer.middle_down()) { app.cursor_kind = 2; }
                    }
                }
                let img = Rect::from_center_size(area.center() + app.full.pan, size * scale);
                painter.rect_filled(img.expand(10.0), 6.0, Color32::from_black_alpha((90.0 * alpha) as u8));
                painter.image(
                    tex.id(),
                    img,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_white_alpha((255.0 * app.full.img_alpha) as u8),
                );

                // 中鍵放大鏡（與下方檢視器一致的操作）
                if ui.input(|i| i.pointer.middle_down()) {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if area.contains(pos) {
                            let loupe = Rect::from_center_size(pos, Vec2::splat(160.0));
                            let uv_pos = Pos2::new(
                                ((pos.x - img.min.x) / img.width()).clamp(0.0, 1.0),
                                ((pos.y - img.min.y) / img.height()).clamp(0.0, 1.0),
                            );
                            let half = (80.0 / 3.0) / img.width();
                            let uv = Rect::from_min_max(
                                Pos2::new((uv_pos.x - half).max(0.0), (uv_pos.y - half).max(0.0)),
                                Pos2::new((uv_pos.x + half).min(1.0), (uv_pos.y + half).min(1.0)),
                            );
                            painter.rect_filled(loupe.expand(3.0), 4.0, Color32::from_black_alpha(80));
                            painter.image(tex.id(), loupe, uv, Color32::WHITE);
                            painter.rect_stroke(loupe, 4.0, Stroke::new(2.0_f32, Color32::WHITE));
                        }
                    }
                }
            } else {
                // 大圖還沒解好：先把縮圖放大頂著（雙擊後立刻有畫面，不是一片黑）
                let cur = app.focus.clone();
                let failed = cur.as_ref().map(|f| app.full_err.as_ref() == Some(f)).unwrap_or(false);
                if failed {
                    painter.text(screen.center(), Align2::CENTER_CENTER, "無法解碼此檔",
                                 FontId::proportional(14.0), Color32::from_white_alpha(200));
                } else if let Some(t) = cur.and_then(|p| app.thumbs.get(&p).map(|t| (t.tex.id(), t.tex.size_vec2()))) {
                    let (id, size) = t;
                    if size.x > 0.5 && size.y > 0.5 {
                        let fit = (area.width() / size.x).min(area.height() / size.y);
                        let ir = Rect::from_center_size(area.center(), (size * fit).max(Vec2::splat(1.0)));
                        painter.image(id, ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                      Color32::from_white_alpha(235));
                        painter.text(Pos2::new(area.center().x, area.max.y - 10.0), Align2::CENTER_BOTTOM,
                                     "載入中…", FontId::proportional(11.0), Color32::from_white_alpha(140));
                    }
                } else {
                    painter.text(screen.center(), Align2::CENTER_CENTER, "載入中…", FontId::proportional(14.0), Color32::from_white_alpha(180));
                }
            }

            // 拖曳平移（放大後才有效果）
            if resp.dragged() {
                let d = ui.input(|i| i.pointer.delta());
                app.full.target_pan += d;
                app.full.pan += d;
            }

            // 滾輪：翻張；Ctrl+滾輪：縮放（既有設計/本程式的習慣）
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            let ctrl = ui.input(|i| i.modifiers.ctrl);
            if resp.hovered() && scroll.abs() > 1.0 {
                if ctrl {
                    let base = if app.full.target <= 0.0 { app.full.zoom } else { app.full.target };
                    let z = (base * (1.0 + scroll * 0.0018)).clamp(0.05, 12.0);
                    app.full.target = z;
                } else if scroll < -8.0 {
                    acts.push(Act::FullNext);
                } else if scroll > 8.0 {
                    acts.push(Act::FullPrev);
                }
            }

            // 雙擊：適應 ↔ 100%；右鍵：返回縮圖牆
            if resp.double_clicked() { acts.push(Act::FullZoomToggle); }
            if resp.secondary_clicked() { acts.push(Act::CloseFull); }

            // ---------- 浮層工具列 ----------
            let ca = (alpha * app.full.chrome * 255.0) as u8;
            let txt = Color32::from_rgba_unmultiplied(240, 240, 242, ca);
            let weak = Color32::from_rgba_unmultiplied(170, 172, 178, ca);

            let top = Rect::from_min_max(screen.min, Pos2::new(screen.max.x, screen.min.y + 54.0));
            let bot = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 104.0), screen.max);
            if app.full.chrome > 0.01 {
                // 完全不畫灰條（用戶要求）：黑底已經夠暗，文字／按鈕直接浮在上面

                // 返回
                let back = Rect::from_min_size(top.min + Vec2::new(12.0, 13.0), Vec2::new(78.0, 28.0));
                let br = ui.interact(back, egui::Id::new("fv_back"), Sense::click());
                if br.hovered() { painter.rect_filled(back, 5.0, Color32::from_white_alpha(34)); }
                painter.text(back.center(), Align2::CENTER_CENTER, "← 返回", FontId::proportional(13.0), txt);
                if br.clicked() { acts.push(Act::CloseFull); }

                // 檔名 + 張數
                let name = cur_path.as_ref().and_then(|f| f.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let name = crate::opencc::to_traditional(&name);
                let gname = painter.layout_no_wrap(fit_text(&name, 13.5, 360.0), FontId::proportional(14.0), txt);
                painter.galley(Pos2::new(back.max.x + 14.0, top.center().y - gname.size().y / 2.0), gname.clone(), txt);
                painter.text(Pos2::new(back.max.x + 26.0 + gname.size().x, top.center().y), Align2::LEFT_CENTER, format!("{} / {}", cur_pos + 1, total), FontId::proportional(12.0), weak);

                // 右上：縮放切換與關閉
                let mut bx = screen.max.x - 16.0;
                let fbtn = |ui: &mut Ui, bx: &mut f32, label: &str, key: &str| -> bool {
                    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.0), txt);
                    let w = galley.size().x + 20.0;
                    let r = Rect::from_min_size(Pos2::new(*bx - w, top.center().y - 13.0), Vec2::new(w, 26.0));
                    *bx -= w + 6.0;
                    let rr = ui.interact(r, egui::Id::new(("fv", key)), Sense::click());
                    if rr.hovered() { ui.painter().rect_filled(r, 5.0, Color32::from_white_alpha(28)); }
                    ui.painter().galley(r.center() - galley.size() / 2.0, galley, txt);
                    rr.clicked()
                };
                if fbtn(ui, &mut bx, "關閉", "close") { acts.push(Act::CloseFull); }
                if fbtn(ui, &mut bx, if app.full.target > 0.0 { "適應" } else { "1:1" }, "zoom") { acts.push(Act::FullZoomToggle); }
                if fbtn(ui, &mut bx, if app.full.play { "暫停" } else { "播放" }, "play") { acts.push(Act::FullPlayToggle); }
                if fbtn(ui, &mut bx, "＋關鍵字", "qtag") { acts.push(Act::ToggleFullTag); }

                // 底部：星等 + 標記 + 膠片條
                let stars_y = bot.min.y + 16.0;
                painter.text(Pos2::new(bot.min.x + 16.0, stars_y), Align2::LEFT_CENTER, "評分", FontId::proportional(11.0), weak);
                let rating = cur_path.as_ref().and_then(|f| app.item_by_path(f)).and_then(|i| i.meta.as_ref()).map(|m| m.rating).unwrap_or(0);
                for i in 1..=5 {
                    let r = Rect::from_min_size(Pos2::new(bot.min.x + 52.0 + (i - 1) as f32 * 22.0, stars_y - 11.0), Vec2::new(20.0, 22.0));
                    let rr = ui.interact(r, egui::Id::new(("fvstar", i)), Sense::click());
                    let on = rating >= i as i32 && rating > 0;
                    let sc = if on { Color32::from_rgb(0xF5, 0xB3, 0x01).gamma_multiply(alpha) } else { Color32::from_white_alpha(120) };
                    crate::icons::draw(&painter, r.center(), if on { "star_fill" } else { "star" }, sc, 15.0);
                    if rr.clicked() { acts.push(Act::SetRating(i as i32)); }
                }
                let pick = cur_path.as_ref().and_then(|f| app.item_by_path(f)).and_then(|i| i.meta.as_ref()).map(|m| m.flag == Flag::Pick).unwrap_or(false);
                let pr = Rect::from_min_size(Pos2::new(bot.min.x + 176.0, stars_y - 11.0), Vec2::new(64.0, 22.0));
                let prr = ui.interact(pr, egui::Id::new("fv_pick"), Sense::click());
                if pick || prr.hovered() { painter.rect_filled(pr, 4.0, Color32::from_white_alpha(24)); }
                let stx = pr.center().x - if pick { 25.0 } else { 15.0 };
                crate::icons::draw(&painter, Pos2::new(stx, pr.center().y), if pick { "star_fill" } else { "star" }, txt, 11.0);
                painter.text(Pos2::new(stx + 8.0, pr.center().y), Align2::LEFT_CENTER, if pick { "已標記" } else { "標記" }, FontId::proportional(11.0), txt);
                if prr.clicked() { acts.push(Act::SetFlag(if pick { Flag::None } else { Flag::Pick })); }

                if let Some(f) = cur_path.as_ref() {
                    if let Some(it) = app.item_by_path(f) {
                        let m = it.meta.clone().unwrap_or_default();
                        let meta_line = format!(
                            "{} × {} ・ {} ・ {} ・ {}",
                            it.width(), it.height(), fmt_size(it.size),
                            m.taken.map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default(),
                            m.camera
                        );
                        painter.text(Pos2::new(bot.min.x + 250.0, stars_y), Align2::LEFT_CENTER, fit_text(&meta_line, 11.0, 520.0), FontId::proportional(11.0), weak);
                    }
                }

                // 膠片條
                let strip = Rect::from_min_max(Pos2::new(bot.min.x + 12.0, bot.min.y + 38.0), Pos2::new(bot.max.x - 12.0, bot.max.y - 10.0));
                let cell = 52.0;
                let visible = ((strip.width() / (cell + 6.0)) as usize).max(1);
                let start = cur_pos.saturating_sub(visible / 2);
                let end = (start + visible).min(total);
                // 預先向縮圖佇列補單：膠片條以前只讀 app.thumbs、從不排隊，
                // 沒載過（或被 LRU 清掉）的那幾格就永遠是灰框（「有的縮圖會變灰」）。
                // 照網格同一套 400px 規格、每幀最多補到 40 張上限。
                let mut queue: Vec<(std::path::PathBuf, String, u32)> = Vec::new();
                for k in start..end {
                    let it = app.tab().items[list[k]].clone();
                    if !app.thumbs.contains_key(&it.path) && !app.thumb_pending.contains(&it.path) {
                        queue.push((it.path.clone(), it.ext.clone(), it.meta.as_ref().map(|m| m.orientation).unwrap_or(1)));
                    }
                }
                for (path, ext, orientation) in queue {
                    app.want_thumb(&path, &ext, 400, orientation);
                }
                let mut x = strip.min.x;
                for k in start..end {
                    let it = app.tab().items[list[k]].clone();
                    let r = Rect::from_min_size(Pos2::new(x, strip.min.y), Vec2::splat(cell));
                    let rr = ui.interact(r, egui::Id::new(("fvthumb", k)), Sense::click());
                    painter.rect_filled(r, 3.0, Color32::from_white_alpha((30.0 * alpha) as u8));
                    if let Some(t) = app.thumbs.get(&it.path) {
                        let s = t.tex.size_vec2();
                        let sc = ((r.width() - 4.0) / s.x).min((r.height() - 4.0) / s.y);
                        painter.image(t.tex.id(), Rect::from_center_size(r.center(), s * sc), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_white_alpha((255.0 * alpha) as u8));
                    } else {
                        // 排隊中：灰格上畫「載入中」小字，有進度感而不是死灰
                        painter.text(r.center(), Align2::CENTER_CENTER, "…", FontId::proportional(11.0), Color32::from_white_alpha((120.0 * alpha) as u8));
                    }
                    if k == cur_pos { painter.rect_stroke(r, 3.0, Stroke::new(2.0_f32, p.accent.gamma_multiply(alpha))); }
                    if rr.clicked() {
                        let path = it.path.clone();
                        acts.push(Act::OpenFull(path));
                    }
                    x += cell + 6.0;
                }
            }

            // ---------- 快速加關鍵字輸入框（T 鍵／＋關鍵字） ----------
            if app.full_tag_open {
                let r = Rect::from_center_size(Pos2::new(screen.center().x, screen.max.y - 150.0), Vec2::new(440.0, 34.0));
                painter.rect_filled(r.expand(3.0), 7.0, Color32::from_rgba_unmultiplied(26, 28, 33, 240));
                painter.rect_stroke(r.expand(3.0), 7.0, Stroke::new(1.0_f32, p.accent));
                let ir = r.shrink2(Vec2::new(10.0, 6.0));
                let te = ui.put(
                    ir,
                    egui::TextEdit::singleline(&mut app.full_tag)
                        .hint_text("輸入關鍵字，Enter 套用（a/b 為層級）")
                        .font(egui::TextStyle::Body),
                );
                if app.full_tag_focus { te.request_focus(); app.full_tag_focus = false; }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    app.full_tag_open = false;
                    app.full_tag.clear();
                } else if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if !app.full_tag.trim().is_empty() {
                        app.tag_input = app.full_tag.clone();
                        acts.push(Act::CommitTagInput);
                    }
                    app.full_tag_open = false;
                    app.full_tag.clear();
                } else if te.lost_focus() {
                    app.full_tag_open = false;
                }
                ui.painter().text(Pos2::new(r.min.x, r.min.y - 12.0), Align2::LEFT_BOTTOM, "快速加關鍵字", FontId::proportional(11.0), Color32::from_white_alpha(190));
            }
        });
}



/// v30.17：相簿面板右鍵，逐項對上 digiKam 相簿樹選單（截圖＋core/app/items/utils/
/// contextmenuhelper.cpp 的 addActionNewAlbum / addActionRenameAlbum /
/// addActionResetAlbumIcon / addOpenAndNavigateActions）。
fn draw_dir_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some((path, pos)) = app.dir_menu.clone() else { return };
    let dk = dk_tag_pal(p);
    let name = crate::opencc::to_traditional(
        &path.file_name().map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string()));
    // digiKam：根相簿不能改名／重設圖示
    let is_root = path.parent().is_none();
    let mut pick: Option<u8> = None;
    let mut rect: Option<Rect> = None;
    egui::Area::new(egui::Id::new("dir_menu"))
        .order(egui::Order::Foreground).fixed_pos(pos)
        .show(ctx, |aui| {
            let ir = egui::Frame::popup(&aui.style()).show(aui, |ui2| {
                ui2.set_min_width(252.0);
                // QMenu::addSection：選中的相簿名稱
                let (hr, _) = ui2.allocate_exact_size(Vec2::new(ui2.available_width(), 20.0), Sense::hover());
                dk_menu_icon(ui2.painter(), "folder", Pos2::new(hr.min.x + 17.0, hr.center().y), dk.icon);
                ui2.painter().text(Pos2::new(hr.min.x + 34.0, hr.center().y), Align2::LEFT_CENTER,
                    name.as_str(), FontId::proportional(11.0), dk.dim);
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "new", "新增(N)…", "Ctrl+N", false, true, false) { pick = Some(1); }
                if dk_menu_row(ui2, &dk, "folder", "在檔案管理員開啟", "", false, true, false) { pick = Some(2); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "rename", "重新命名…", "Shift+F2", false, !is_root, false) { pick = Some(3); }
                if dk_menu_row(ui2, &dk, "reset", "重設相簿圖示", "", false, !is_root, false) { pick = Some(4); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "v", "展開選取的節點", "", false, true, false) { pick = Some(5); }
                if dk_menu_row(ui2, &dk, "^", "遞迴折疊選取的項目", "", false, true, false) { pick = Some(6); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "v_all", "展開所有相簿", "", false, true, false) { pick = Some(7); }
                if dk_menu_row(ui2, &dk, "^_all", "折疊所有相簿", "", false, true, false) { pick = Some(8); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "wand", "尋找重複項目…", "", false, true, false) { pick = Some(9); }
                if dk_menu_row(ui2, &dk, "reset", "重新整理", "", false, true, false) { pick = Some(10); }
                dk_sep(ui2, &dk);
                // 只釘到主頁：資料夾磚只在主頁出現，不進 ribbon 功能區。
                if !app.is_pinned("home", &path.to_string_lossy()) {
                    if dk_menu_row(ui2, &dk, "pin_home", "釘選主葉", "", false, true, false) { pick = Some(18); }
                } else {
                    if dk_menu_row(ui2, &dk, "pin_home", "取消釘選主葉", "", false, true, false) { pick = Some(19); }
                }
                if dk_menu_row(ui2, &dk, "props", "修復隱藏項目", "", false, true, false) { pick = Some(17); }
            });
            rect = Some(ir.response.rect);
        });
    let q = path.clone();
    let mut close = false;
    if let Some(k) = pick {
        match k {
            1 => { acts.push(Act::NewFolderAt(q.clone())); close = true; }
            2 => { acts.push(Act::AlbumOpenInManager(q.clone())); close = true; }
            3 => { acts.push(Act::AlbumRename(q.clone())); close = true; }
            4 => { acts.push(Act::AlbumIconReset(q.clone())); close = true; }
            5 => { acts.push(Act::AlbumExpandSel(q.clone())); close = true; }
            6 => { acts.push(Act::AlbumCollapseSel(q.clone())); close = true; }
            7 => { acts.push(Act::AlbumExpandAll); close = true; }
            8 => { acts.push(Act::AlbumCollapseAll); close = true; }
            9 => { acts.push(Act::AlbumFindDuplicates(q.clone())); close = true; }
            10 => { acts.push(Act::Refresh); close = true; }
            17 => { acts.push(Act::AlbumRepairHidden(q.clone())); close = true; }
            18 => if let Some(nm) = app.pin_folder_to("home", &q) {
                app.toast = Some((format!("已釘選「{}」到主葉", nm), 0.0)); close = true;
            }
            19 => {
                app.toggle_pin("home", &q.to_string_lossy());
                // 資料夾只為主頁釘選而生：取消釘選時把對應的引用磚一併撤掉，
                // 不留一顆在主頁也不在 ribbon 的孤兒磚。
                let ps = q.to_string_lossy().to_string();
                let ids: Vec<u64> = app.cfg.cols.iter()
                    .filter(|c| c.items.iter().any(|i| i.path == ps))
                    .map(|c| c.id).collect();
                for id in ids { app.col_delete(id); }
                app.toast = Some(("已取消釘選主葉".into(), 0.0)); close = true;
            }
            _ => {}
        }
    }
    // Qt QMenu：點在選單外才關；開窗 0.15 秒內不收，避免同一次右鍵的放開事件馬上關掉
    let since = ctx.input(|i| i.time) - app.dir_menu_t;
    if close || (since > 0.15 && dk_outside_click(ctx, rect)) {
        acts.push(Act::CloseDirMenu);
    }
}


/// 無系統標題列時右下角的自繪縮放把手（拖曳即改內尺寸，左上角固定）
fn resize_grip(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return; }
    let sr = ctx.screen_rect();
    let size = Vec2::new(18.0, 18.0);
    egui::Area::new(egui::Id::new("resize_grip"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(sr.max.x - size.x, sr.max.y - size.y))
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(size, Sense::drag());
            if resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe); }
            let c = r.max - Vec2::new(9.0, 9.0);
            let col = Color32::from_black_alpha(70);
            for k in 0..3 {
                let off = k as f32 * 4.0;
                ui.painter().line_segment(
                    [c + Vec2::new(off - 7.0, 7.0), c + Vec2::new(7.0, off - 7.0)],
                    Stroke::new(1.0_f32, col),
                );
            }
            if resp.dragged() {
                let d = ctx.input(|i| i.pointer.delta());
                if let Some(ir) = ctx.input(|i| i.viewport().inner_rect) {
                    let w = (ir.width() + d.x).max(980.0);
                    let h = (ir.height() + d.y).max(620.0);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
                }
            }
        });
}


/// 縮圖顯示方案（設定視窗與工具列「縮圖」小選單共用同一份 UI）
fn thumb_opts(ui: &mut Ui, app: &mut App, p: &Pal) {
    ui.horizontal(|ui| {
        // 網格用自己的 grid_size（照 YiziView 100～600），其餘視圖用 thumb_size
        let grid_mode = app.cfg.view == "grid" || app.cfg.view == "card";
        ui.label(RichText::new(if grid_mode { "網格縮圖" } else { "縮圖大小" }).size(11.0).color(p.weak));
        let sl = if grid_mode {
            ui.add_sized(Vec2::new(150.0, 18.0),
                egui::Slider::new(&mut app.cfg.grid_size, 100.0..=600.0).show_value(true).suffix(" px"))
        } else {
            ui.add_sized(Vec2::new(150.0, 18.0),
                egui::Slider::new(&mut app.cfg.thumb_size, 96.0..=320.0).show_value(true).suffix(" px"))
        };
        if sl.changed() { app.mark_cfg_dirty(); }
    });
}

/// 工具列「縮圖」小選單（獨立於設定視窗，內容跟設定裡同一組）
/// 小選單彈出：從上方 9px 處用 POP 彈簧落到位（照 Pulse 的選單進場）
fn menu_dy(ctx: &egui::Context, t0: f64) -> f32 {
    let now = ctx.input(|i| i.time);
    let age = ((now - t0) * 1000.0) as f32;
    if age < 0.0 || age > 400.0 {
        return 0.0;
    }
    ctx.request_repaint();
    -9.0 * (1.0 - crate::motion::spring_progress(crate::motion::POP, age))
}

/// 縮圖特效小選單（Picrand 那一組圓角／間距／陰影／發光／欄數）
fn fx_opts(ui: &mut Ui, app: &mut App, p: &Pal) {
    ui.spacing_mut().slider_width = 150.0;
    let plain_view = app.cfg.view == "plain";
    if !plain_view {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("圓角").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.thumb_radius, 0.0..=30.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
    }
    // 三個視圖各有各的設定：選單裡只出現當前視圖那幾條，其餘整段隱藏
    let view = app.cfg.view.clone();
    if view == "plain" {
        // 普通視圖＝LightCraft 的正方形格狀檢視，設定項也照它：
        // 方格大小（thumb_size）、顯示檔名與格式、評分與旗標、關鍵字
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("方格大小").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.thumb_size, 96.0..=320.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("檔名與格式").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.plain_names, p).clicked() { app.cfg.plain_names = !app.cfg.plain_names; app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("評分與旗標").size(12.0).color(p.text)));
            for (lab, key) in [("有評分／滑過時", "auto"), ("總是", "always"), ("不顯示", "never")] {
                if chip(ui, lab, app.cfg.plain_badges == key, p).clicked() {
                    app.cfg.plain_badges = key.to_string(); app.mark_cfg_dirty();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.kw_other, p).clicked() { app.cfg.kw_other = !app.cfg.kw_other; app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("圖片陰影").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.plain_shadow, 0.0..=SHADOW_MAX).suffix("").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        // 標籤位置：追蹤＝豎圖貼右框線、橫圖貼照片下方靠左（最多 4 枚）／預設＝舊排版、貼最右側格線
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字位置").size(12.0).color(p.text)));
            for (lab, on) in [("追蹤", true), ("預設", false)] {
                if chip(ui, lab, app.cfg.plain_kw_track == on, p).clicked() {
                    app.cfg.plain_kw_track = on; app.mark_cfg_dirty();
                }
            }
        });
    }
    if view == "grid" || view == "card" {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("網格縮圖").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.grid_size, 100.0..=600.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("網格間距").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.grid_gap, 0.0..=48.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.kw_grid, p).clicked() { app.cfg.kw_grid = !app.cfg.kw_grid; app.mark_cfg_dirty(); }
        });
    }
    if view == "mason" {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("瀑布流間距").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.thumb_gap, 4.0..=40.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.kw_mason, p).clicked() { app.cfg.kw_mason = !app.cfg.kw_mason; app.mark_cfg_dirty(); }
        });
    }
    if view != "grid" && view != "card" && view != "mason" && view != "fit" && view != "plain" {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.kw_other, p).clicked() { app.cfg.kw_other = !app.cfg.kw_other; app.mark_cfg_dirty(); }
        });
    }
    if view == "fit" {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("自適應間距").size(12.0).color(p.text)));
            if ui.add(egui::Slider::new(&mut app.cfg.fit_gap, 0.0..=48.0).suffix(" px").fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("關鍵字").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.kw_fit, p).clicked() { app.cfg.kw_fit = !app.cfg.kw_fit; app.mark_cfg_dirty(); }
        });
    }
    if !plain_view {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("陰影").size(12.0).color(p.text)));
            for (lab, key) in [("無", "none"), ("輕微", "light"), ("立體", "heavy")] {
                if chip(ui, lab, app.cfg.thumb_shadow == key, p).clicked() { app.cfg.thumb_shadow = key.to_string(); app.mark_cfg_dirty(); }
            }
        });
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("選中發光").size(12.0).color(p.text)));
            if toggle(ui, app.cfg.thumb_glow, p).clicked() { app.cfg.thumb_glow = !app.cfg.thumb_glow; app.mark_cfg_dirty(); }
        });
    }
    if view == "mason" {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("瀑布流欄數").size(12.0).color(p.text)));
            let mut c = if app.cfg.mason_cols >= 2 { app.cfg.mason_cols as i32 } else { 4 };
            if ui.add(egui::Slider::new(&mut c, 2..=8).show_value(false)).changed() { app.cfg.mason_cols = c as u8; app.mark_cfg_dirty(); }
            ui.label(RichText::new(format!("{}列", c)).size(11.0).color(p.weak));
        });
    }
}

/// 下方提示條：彈一下出現、2.1 秒後淡出（Pulse 的 toast 進場）
fn draw_toast(ctx: &egui::Context, app: &mut App, p: &Pal, _acts: &mut Vec<Act>) {
    let now = ctx.input(|i| i.time);
    // 撤銷條到期清掃
    if let Some(tu) = &app.toast_undo {
        if now > tu.deadline { app.toast_undo = None; }
    }
    // 可撤銷提示條（優先於普通提示）：點「撤銷」復用 col_undo 棧還原原頁原槽。
    if let Some(tu) = app.toast_undo.clone() {
        let label = crate::opencc::to_traditional(&tu.label);
        let galley = ctx.fonts(|f| f.layout_no_wrap(label.clone(), FontId::proportional(13.0), Color32::WHITE));
        let br0 = Rect::from_min_size(Pos2::ZERO, Vec2::new(64.0, 26.0));
        let size = Vec2::new(galley.size().x + 30.0 + br0.width() + 10.0, 30.0);
        let screen = ctx.screen_rect();
        let c = Pos2::new(screen.center().x, screen.max.y - 84.0);
        let r = Rect::from_center_size(c, size);
        let layer = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toastbar")));
        layer.rect_filled(r.translate(egui::vec2(0.0, 2.0)), 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
        layer.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(p.card2.r(), p.card2.g(), p.card2.b(), 245));
        layer.rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::theme::frame_line(p).r(), crate::theme::frame_line(p).g(), crate::theme::frame_line(p).b(), 230)));
        layer.text(Pos2::new(r.min.x + 15.0, c.y), Align2::LEFT_CENTER, label,
            FontId::proportional(13.0), Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), 235));
        let br = Rect::from_min_size(r.right_top() + Vec2::new(10.0, 2.0), Vec2::new(64.0, 26.0));
        let hit = ctx.input(|i| i.pointer.any_click())
            && ctx.input(|i| i.pointer.interact_pos()).map(|q| br.contains(q)).unwrap_or(false);
        layer.rect_filled(br, 6.0, p.accent);
        layer.text(br.center(), Align2::CENTER_CENTER, "撤銷", FontId::proportional(12.0), Color32::WHITE);
        if hit {
            if app.col_undo_step() { app.toast = Some(("已還原到原葉原槽".into(), 0.0)); }
            app.toast_undo = None;
        }
        return;
    }
    let Some((msg, t0)) = app.toast.clone() else { return };
    let now = ctx.input(|i| i.time);
    let age = ((now - t0) * 1000.0) as f32;
    if age < 0.0 { return; }
    let pop = crate::motion::spring_progress(crate::motion::POP, age).clamp(0.0, 1.0);
    let fade = if age > 2100.0 { (1.0 - (age - 2100.0) / 420.0).clamp(0.0, 1.0) } else { 1.0 };
    if fade <= 0.0 { return; }
    ctx.request_repaint();
    let text = crate::opencc::to_traditional(&msg);
    let galley = ctx.fonts(|f| f.layout_no_wrap(text.clone(), FontId::proportional(13.0), Color32::WHITE));
    let size = egui::vec2(galley.size().x + 30.0, 30.0);
    let scale = 0.90 + 0.10 * pop;
    let screen = ctx.screen_rect();
    let c = egui::pos2(screen.center().x, screen.max.y - 84.0);
    let r = Rect::from_center_size(c, size * scale);
    let layer = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toastbar")));
    let a = |al: f32| (al * fade).clamp(0.0, 255.0) as u8;
    layer.rect_filled(r.translate(egui::vec2(0.0, 2.0)), 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, a(120.0)));
    layer.rect_filled(r, 6.0, Color32::from_rgba_unmultiplied(p.card2.r(), p.card2.g(), p.card2.b(), a(245.0)));
    layer.rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(crate::theme::frame_line(p).r(), crate::theme::frame_line(p).g(), crate::theme::frame_line(p).b(), a(230.0))));
    layer.text(c, Align2::CENTER_CENTER, text, FontId::proportional(13.0),
               Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), a(235.0)));
}

fn draw_fx_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.fx_menu { return; }
    let dy = menu_dy(&ctx, app.fx_menu_time);
    let mut popup_rect = Rect::NOTHING;
    egui::Area::new(egui::Id::new("fx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.fx_menu_pos + egui::vec2(0.0, dy))
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(2.0)
                .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(330.0);
                    ui.label(RichText::new("縮圖特效（設定視窗裡也有同一組）").size(11.0).color(p.weak));
                    ui.add_space(4.0);
                    fx_opts(ui, app, p);
                    popup_rect = ui.max_rect();
                });
        });
    let clicked_outside = ctx.input(|i| i.pointer.any_click()
        && !popup_rect.contains(i.pointer.interact_pos().unwrap_or(Pos2::ZERO)));
    if clicked_outside && ctx.input(|i| i.time) - app.fx_menu_time > 0.05 {
        acts.push(Act::FxMenu(false));
    }
}

fn draw_thumb_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.thumb_menu { return; }
    let dy = menu_dy(&ctx, app.thumb_menu_time);
    let mut popup_rect = Rect::NOTHING;
    egui::Area::new(egui::Id::new("thumb_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.thumb_menu_pos + egui::vec2(0.0, dy))
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(2.0)
                .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.label(RichText::new("縮圖設定（設定視窗裡也有同一組）").size(11.0).color(p.weak));
                    ui.add_space(4.0);
                    thumb_opts(ui, app, p);
                    popup_rect = ui.max_rect();
                });
        });
    let thumb_hit = menu_hit::hit_rect(popup_rect, menu_hit::HIT_MIN_H);
    let clicked_outside = ctx.input(|i| i.pointer.any_click()
        && !thumb_hit.contains(i.pointer.interact_pos().unwrap_or(Pos2::ZERO)));
    if clicked_outside && ctx.input(|i| i.time) - app.thumb_menu_time > 0.05 {
        acts.push(Act::ThumbMenu(false));
    }
}

// ---------------- 面板停靠選單（既有設計 式自由組合） ----------------
/// 工具列「格比例」選單（固定位置 Area，跟縮圖選單同一套；YiziView 的五種比例）
fn draw_ratio_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.ratio_menu { return; }
    let dy = menu_dy(&ctx, app.ratio_menu_time);
    let mut popup_rect = Rect::NOTHING;
    egui::Area::new(egui::Id::new("ratio_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.ratio_menu_pos + egui::vec2(0.0, dy))
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(2.0)
                .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(168.0);
                    ui.label(RichText::new("格比例（圖片裁切填滿）").size(11.0).color(p.weak));
                    ui.add_space(4.0);
                    // v30.158：原本用 Button + "      " 空白硬把文字往右推、圖標再畫在 +24px，
                    // 空白寬度與圖標寬度對不齊 → 圖標壓住比例文字第一個字（⊡1:1／⊡6:9）。
                    // 改成自繪一列：圖標固定佔左側 34px、文字從 +44px 起，永不重疊；
                    // 選中列用 accent 底＋白字白圖標，對比清楚、一眼可辨。
                    for r in ["1:1", "16:9", "9:16", "4:3", "3:4"] {
                        let sel = app.cfg.wall_ratio == r;
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(152.0, 30.0), Sense::click());
                        let bg = if sel { p.accent }
                                 else if resp.hovered() { p.hover }
                                 else { Color32::TRANSPARENT };
                        if bg.a() > 0 { ui.painter().rect_filled(rr, 4.0, bg); }
                        let fg = if sel { Color32::WHITE } else { p.text };
                        let icon_col = if sel { Color32::WHITE } else { p.accent };
                        crate::ui::ratio_icon(ui.painter(), Pos2::new(rr.min.x + 22.0, rr.center().y), r, icon_col);
                        ui.painter().text(Pos2::new(rr.min.x + 44.0, rr.center().y), Align2::LEFT_CENTER,
                            r, FontId::proportional(12.5), fg);
                        if resp.clicked() {
                            app.cfg.wall_ratio = r.to_string();
                            app.mark_cfg_dirty();
                            acts.push(Act::RatioMenu(false));
                        }
                    }
                    popup_rect = ui.max_rect();
                });
        });
    let clicked_outside = ctx.input(|i| i.pointer.any_click()
        && !popup_rect.contains(i.pointer.interact_pos().unwrap_or(Pos2::ZERO)));
    if clicked_outside && ctx.input(|i| i.time) - app.ratio_menu_time > 0.05 {
        acts.push(Act::RatioMenu(false));
    }
}


// ---------------- 位址列根目錄選單（桌面／主文件夾／磁碟／收藏欄） ----------------
fn draw_root_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.root_menu { return; }
    let mut rect = Rect::NOTHING;
    let mut picked: Option<Act> = None;
    egui::Area::new(egui::Id::new("root_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.root_menu_pos)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(2.0)
                .inner_margin(egui::Margin::symmetric(4.0, 5.0))
                .show(ui, |ui| {
                    ui.set_width(238.0);
                    for _ in 0..1 {}
                    let row = |ui: &mut Ui, label: &str, icon: &str, arrow: bool, p: &Pal| -> Response {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(230.0, 22.0), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 3.0, p.hover); }
                        menu_glyph(ui.painter(), Pos2::new(r.min.x + 11.0, r.center().y), icon, p);
                        ui.painter().text(Pos2::new(r.min.x + 25.0, r.center().y), Align2::LEFT_CENTER,
                            label, FontId::proportional(12.0), p.text);
                        if arrow { sep_chevron(ui.painter(), Pos2::new(r.max.x - 8.0, r.center().y), p.weak); }
                        resp
                    };
                    // ① 常用位置
                    for (nm, ic, pth) in [
                        ("桌面", "desktop", dirs::desktop_dir()),
                        ("主文件夾", "home", dirs::home_dir()),
                    ] {
                        if let Some(d) = pth {
                            if row(ui, nm, ic, false, p).clicked() { picked = Some(Act::AddressGo(d.display().to_string())); }
                        }
                    }
                    if row(ui, "此電腦", "computer", false, p).clicked() {
                        if let Some(root) = app.drive_list.first().cloned() {
                            picked = Some(Act::AddressGo(root.display().to_string()));
                        }
                    }
                    for (nm, ic, pth) in [
                        ("文件", "folder", dirs::document_dir()),
                        ("圖片", "photo", dirs::picture_dir()),
                        ("下載", "download", dirs::download_dir()),
                    ] {
                        if let Some(d) = pth {
                            if row(ui, nm, ic, false, p).clicked() { picked = Some(Act::AddressGo(d.display().to_string())); }
                        }
                    }
                    ui.separator();
                    // ② 所有磁碟（卷標＋代號）
                    let dl = app.drive_list.clone();
                    for d in dl {
                        let lbl = app.labels.get(&d).cloned().unwrap_or_default();
                        let code = d.display().to_string();
                        let txt = if lbl.trim().is_empty() { code.clone() } else { format!("{} ({})", crate::opencc::to_traditional(lbl.trim()), code.trim_end_matches('\\')) };
                        if row(ui, &txt, "drive", false, p).clicked() { picked = Some(Act::AddressGo(code.clone())); }
                    }
                    rect = ui.max_rect();
                });
        });
    if let Some(a) = picked { acts.push(a); acts.push(Act::RootMenu(false)); }
    let ptr = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO);
    let inside = rect.contains(ptr);
    let out = ctx.input(|i| i.pointer.any_click() && !inside);
    if out && ctx.input(|i| i.time) - app.root_menu_time > 0.05 { acts.push(Act::RootMenu(false)); }
}
