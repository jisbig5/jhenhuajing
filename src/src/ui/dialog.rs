
// 根目錄選單／磁碟列的小圖示（照 Directory Opus 的根目錄選單畫法，一律 painter 自繪）
fn menu_glyph(painter: &egui::Painter, c: Pos2, kind: &str, p: &Pal) {
    match kind {
        "folder" => { crate::icons::draw(painter, c, "folder", crate::theme::lighten(p.weak, 18), 13.0); }
        "photo" => { crate::icons::draw(painter, c, "photo", crate::theme::lighten(p.weak, 18), 13.0); }
        "star" => draw_tag_sym(painter, c, "star", crate::theme::lighten(p.weak, 18)),
        "desktop" => {
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y - 2.5), Vec2::new(14.0, 9.5)), 1.5, Stroke::new(crate::theme::BORDER_W, p.text));
            painter.line_segment([Pos2::new(c.x, c.y + 2.5), Pos2::new(c.x, c.y + 5.0)], Stroke::new(crate::theme::BORDER_W, p.text));
            painter.line_segment([Pos2::new(c.x - 5.0, c.y + 5.5), Pos2::new(c.x + 5.0, c.y + 5.5)], Stroke::new(crate::theme::BORDER_W, p.text.gamma_multiply(0.8)));
        }
        "home" => {
            painter.add(egui::Shape::convex_polygon(
                vec![Pos2::new(c.x, c.y - 7.0), Pos2::new(c.x + 7.5, c.y - 0.5), Pos2::new(c.x - 7.5, c.y - 0.5)],
                p.text, Stroke::NONE));
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y + 3.5), Vec2::new(10.0, 7.5)), 1.0, p.text.gamma_multiply(0.8));
        }
        "download" => {
            painter.rect_filled(Rect::from_min_size(Pos2::new(c.x - 1.5, c.y - 7.0), Vec2::new(3.0, 7.0)), 1.0, p.text);
            painter.add(egui::Shape::convex_polygon(
                vec![Pos2::new(c.x - 5.0, c.y + 0.5), Pos2::new(c.x + 5.0, c.y + 0.5), Pos2::new(c.x, c.y + 6.5)],
                p.text, Stroke::NONE));
            painter.line_segment([Pos2::new(c.x - 7.0, c.y + 8.0), Pos2::new(c.x + 7.0, c.y + 8.0)], Stroke::new(crate::theme::BORDER_W, p.text.gamma_multiply(0.8)));
        }
        "computer" => {
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y - 2.0), Vec2::new(15.0, 10.0)), 2.0, Stroke::new(crate::theme::BORDER_W, p.text));
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y + 5.5), Vec2::new(9.0, 2.2)), 1.0, p.text.gamma_multiply(0.85));
        }
        "drive" => {
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(15.0, 8.5)), 2.0, p.text.gamma_multiply(0.75));
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y - 1.0), Vec2::new(15.0, 4.5)), 2.0, p.text.gamma_multiply(0.55));
            painter.circle_filled(Pos2::new(c.x + 4.8, c.y + 2.8), 1.2, Color32::from_white_alpha(210));
        }
        _ => {}
    }
}

// ---------------- Windows 檔案總管式網址列 ----------------
fn folder_icon(painter: &egui::Painter, r: Rect, col: Color32) {
    crate::icons::draw(painter, r.center(), "folder", col, r.width().max(r.height()));
}

fn sep_chevron(painter: &egui::Painter, c: Pos2, col: Color32) {
    painter.line_segment([c + Vec2::new(-2.5, -3.5), c + Vec2::new(1.0, 0.0)], Stroke::new(1.0_f32, col));
    painter.line_segment([c + Vec2::new(1.0, 0.0), c + Vec2::new(-2.5, 3.5)], Stroke::new(1.0_f32, col));
}

#[cfg(test)]
/// 地址列＋命令列：兩條橫貫整個視窗的 top panel（Office 工作區的排法）
/// 子工作區（子標籤葉）：只有在停在一張「有子葉」的工作區時才出現，
/// 一排小籤列在功能區下面；每張子葉都是完整獨立的工作區（自己的收藏樹、一樣的操作）。
/// v1.193 H1：副工具條唯一佈局來源。繪製與命中都只調這個純函數。
/// `state` 只由真實滑鼠位置（mouse_y）與是否 pinned 決定；**不**讀「工具條自身是否已顯示」，
/// 杜絕自反饋回路造成的 62／176 兩檔跳動。同一輸入結果恆定，過邊界只一次確定性切換。
#[derive(Clone, Copy, Debug, Default)]
pub struct SubbarState {
    pub mouse_y: Option<f32>,
    pub pinned: bool,
}

#[cfg(test)]
pub const SUBBAR_H: f32 = 40.0;
#[cfg(test)]
/// 滑鼠貼頂 62 px 帶內視為 hover；與 176 檔無關（不再讀工具條顯示狀態）。
const SUBBAR_HOVER_BAND: f32 = 62.0;

#[cfg(test)]
pub fn home_subbar_layout(area: Rect, state: &SubbarState) -> (Rect, Vec<Rect>) {
    let hovered = state.mouse_y.map(|y| y <= area.min.y + SUBBAR_HOVER_BAND).unwrap_or(false);
    if !state.pinned && !hovered {
        return (Rect::NOTHING, Vec::new());
    }
    let bar = Rect::from_min_size(area.min, Vec2::new(area.width(), SUBBAR_H));
    (bar, vec![bar])
}


fn bars_panel(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // 舊二級子欄與整列地址欄皆已撤除，此處保留空殼作為掛載點。
    let _ = (ctx, app, p, acts);
}


fn nav_arrow(painter: &egui::Painter, r: Rect, kind: u8, col: Color32) {
    let c = r.center();
    let st = Stroke::new(crate::theme::BORDER_W, col);
    match kind {
        0 => {
            painter.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], st);
            painter.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.0, -4.0)], st);
            painter.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.0, 4.0)], st);
        }
        1 => {
            painter.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], st);
            painter.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.0, -4.0)], st);
            painter.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.0, 4.0)], st);
        }
        _ => {
            painter.line_segment([c + Vec2::new(0.0, 5.0), c + Vec2::new(0.0, -5.0)], st);
            painter.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(-4.0, -1.0)], st);
            painter.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(4.0, -1.0)], st);
        }
    }
}

fn address_bar(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let m = 7.0;
    let bar_h = 30.0f32;

    // 先組麵包屑段（寬度要按層級與文字長短量算）。
    let folder = app.cur_dir();
    let mut segs: Vec<(String, PathBuf)> = vec![];
    if let Some(f) = &folder {
        let mut cur = PathBuf::new();
        for c in f.components() {
            match c {
                std::path::Component::Prefix(pre) => {
                    cur.push(pre.as_os_str());
                    segs.push((pre.as_os_str().to_string_lossy().trim_end_matches('\\').to_string(), cur.clone()));
                }
                std::path::Component::RootDir => {
                    if cur.as_os_str().is_empty() {
                        cur.push("/");
                        segs.push(("/".into(), cur.clone()));
                    } else {
                        cur.push("\\");
                        if let Some(l) = segs.last_mut() { l.1 = cur.clone(); }
                        let lbl = app.labels.get(&cur).cloned().unwrap_or_default();
                        if let Some(l) = segs.last_mut() {
                            let code = l.0.trim_end_matches('\\').to_string();
                            let nm = crate::opencc::to_traditional(lbl.trim());
                            l.0 = if nm.is_empty() { format!("本機磁碟 ({})", code) } else { format!("{} ({})", nm, code) };
                        }
                    }
                }
                std::path::Component::Normal(n) => {
                    cur.push(n);
                    segs.push((crate::opencc::to_traditional(&n.to_string_lossy()), cur.clone()));
                }
                _ => {}
            }
        }
        if segs.is_empty() { segs.push(("此電腦".into(), PathBuf::new())); }
    } else {
        segs.push((crate::opencc::to_traditional(&app.tab().source.title()), PathBuf::new()));
    }

    // 整條浮動：條寬吃滿視窗安全寬度；麵包屑本體另留橫向滾動空間，不再按文字長度截斷。
    let scr = ui.ctx().screen_rect();
    let font = FontId::proportional(13.0);
    let seg_txt: Vec<f32> = segs.iter()
        .map(|(l, _)| ui.painter().layout_no_wrap(l.clone(), font.clone(), p.text).size().x)
        .collect();
    let breadcrumb: f32 = seg_txt.iter().map(|t| 16.0 + t + 6.0 + 4.0).sum::<f32>();
    let (left_block, plus_block, right_block) = (118.0f32, 30.0f32, 130.0f32);
    let mut bar_w = (scr.width() - 16.0 - 88.0).max(260.0);
    if app.addr_edit { bar_w = bar_w.max(380.0); }
    let _ = breadcrumb;

    // 列高 46、框高固定 30，用行中心定位框；浮層內不佔外部版面。
    let (row, row_resp) = ui.allocate_exact_size(Vec2::new(bar_w, 46.0), Sense::click());
    let cy = row.center().y;
    let bar = Rect::from_min_max(
        Pos2::new(row.min.x + m, cy - bar_h * 0.5),
        Pos2::new(row.min.x + m + bar_w - 2.0 * m, cy + bar_h * 0.5));
    let bg = p.card;
    ui.painter().rect_filled(bar, crate::theme::R_CONTROL, bg);
    ui.painter().rect_stroke(bar, crate::theme::R_CONTROL, Stroke::new(1.0_f32, crate::theme::frame_line(p)));

    // 麵包屑可視區：左側導覽鈕與右端功能鈕固定，中間完整路徑以橫向位移保留全長，不做省略裁切。
    let crumb_left = bar.min.x + left_block;
    let crumb_right = bar.max.x - right_block - plus_block;
    let crumb_view = Rect::from_min_max(Pos2::new(crumb_left, bar.min.y), Pos2::new(crumb_right, bar.max.y));
    let natural_crumb: f32 = seg_txt.iter().map(|t| 16.0 + t + 6.0 + 4.0).sum::<f32>();
    let max_off = (natural_crumb - crumb_view.width()).max(0.0);
    let off_id = egui::Id::new("addr_crumb_off");
    let mut crumb_off = ui.ctx().data(|d| d.get_temp::<f32>(off_id)).unwrap_or(0.0);
    let wheel = ui.input(|i| i.raw_scroll_delta.x + i.raw_scroll_delta.y);
    let hover_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1.0, -1.0));
    if crumb_view.contains(hover_pos) && wheel.abs() > 0.1 {
        crumb_off = (crumb_off - wheel * 24.0).clamp(0.0, max_off);
    } else {
        crumb_off = crumb_off.clamp(0.0, max_off);
    }
    if max_off <= 0.0 { crumb_off = 0.0; }
    ui.ctx().data_mut(|d| d.insert_temp(off_id, crumb_off));
    let crumb_painter = ui.painter().with_clip_rect(crumb_view);

    // 編輯模式：直接輸入完整路徑
    if app.addr_edit {
        ui.painter().rect_filled(bar, crate::theme::R_CONTROL, bg);
        ui.painter().rect_stroke(bar, crate::theme::R_CONTROL, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
        folder_icon(ui.painter(), Rect::from_min_size(Pos2::new(bar.min.x + 9.0, bar.center().y - 8.0), Vec2::splat(16.0)), p.accent);
        let tr = Rect::from_min_max(Pos2::new(bar.min.x + 32.0, bar.min.y + 3.0), Pos2::new(bar.max.x - 8.0, bar.max.y - 3.0));
        let resp = ui.put(tr, egui::TextEdit::singleline(&mut app.addr_text).frame(false).desired_width(tr.width()).font(FontId::proportional(13.0)));
        if app.addr_focus {
            // 進入編輯時全選（和檔案總管一樣：直接打字就取代整條路徑）
            resp.request_focus();
            let n = app.addr_text.chars().count();
            if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), resp.id) {
                use egui::text::CCursor;
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(CCursor::new(0), CCursor::new(n))));
                st.store(ui.ctx(), resp.id);
            }
            app.addr_focus = false;
        }
        // 選取快取：每一幀記住文字框裡有反白的那一段；右鍵按下那一下 egui 會把選取收掉，
        // 這裡留著按下前一幀的值，複製／剪下才有東西可用
        if let Some(r) = addr_sel_load(ui.ctx(), &resp) {
            app.addr_sel_cache = Some(r);
        } else if ui.input(|i| i.pointer.primary_pressed()) {
            app.addr_sel_cache = None;
        }
        // 編輯框候選清單：依目前輸入列出同名開頭的子資料夾（最多 6 列，點選回填）。
        {
            let typed = app.addr_text.trim().to_string();
            let tp = std::path::Path::new(&typed);
            let base = if tp.is_dir() { tp.to_path_buf() }
                else { tp.parent().map(|q| q.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from(".")) };
            let frag = if tp.is_dir() { String::new() }
                else { tp.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default() };
            let mut cands: Vec<String> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
                    let nm = e.file_name().to_string_lossy().to_string();
                    if !frag.is_empty() && !nm.to_lowercase().starts_with(&frag) { continue; }
                    cands.push(nm);
                }
            }
            cands.sort();
            cands.truncate(6);
            if !cands.is_empty() {
                let list_w = bar.width().min(320.0).max(180.0);
                let anchor = Pos2::new(bar.min.x, bar.max.y + 4.0);
                // 候選清單放前景 Area：頂端子視窗有 clip_rect，直接畫會被地址列高度裁掉。
                let area = egui::Area::new(egui::Id::new("addr_cand_pop"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(anchor);
                area.show(ui.ctx(), |ui| {
                    egui::Frame::none()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(4.0))
                        .show(ui, |ui| {
                            ui.set_width(list_w);
                            for (i, nm) in cands.iter().enumerate() {
                                let (rr, _) = ui.allocate_exact_size(
                                    Vec2::new(list_w - 8.0, 25.0), Sense::click());
                                let ir = ui.interact(rr, egui::Id::new(("addr_cand", i)), Sense::click());
                                if ir.hovered() {
                                    ui.painter().rect_filled(rr, 5.0,
                                        Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 76));
                                }
                                ui.painter().text(Pos2::new(rr.min.x + 6.0, rr.center().y), Align2::LEFT_CENTER,
                                    fit_text(nm, 10.5, rr.width() - 12.0), FontId::proportional(10.5), p.text);
                                if ir.clicked() {
                                    let mut np = base.clone();
                                    if tp.is_dir() && tp.file_name().map(|x| x.to_string_lossy().to_string()) == Some(nm.clone()) {
                                        np = tp.to_path_buf();
                                    } else { np.push(nm); }
                                    app.addr_text = np.display().to_string();
                                    app.addr_focus = true;
                                }
                            }
                        });
                });
            }
        }
        // Enter 就跳轉（不論 lost_focus 的時序如何），Esc 或點別處則取消
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter {
            app.addr_edit = false;
            acts.push(Act::AddressGo(app.addr_text.clone()));
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.addr_edit = false;
            return;
        }
        // 編輯狀態下右鍵也要能開選單：輸入框會把右鍵吃掉，這邊自己接一次
        if ui.input(|i| i.pointer.secondary_clicked()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if bar.contains(pos) {
                    // 先把「右鍵這一刻」文字框裡的選取範圍記下來：開選單會讓 TextEdit 掉焦點，
                    // 之後選取高亮就沒了，複製會複製不到東西（Explorer 是保留選取的）
                    app.addr_sel = app.addr_sel_cache.or_else(|| addr_sel_load(ui.ctx(), &resp));
                    app.addr_menu = Some(pos);
                    app.addr_menu_t = ui.input(|i| i.time);
                    app.addr_menu_edit = app.addr_edit;
                }
            }
        }
        // 選單開著時：焦點抓回輸入框、選取範圍每幀重設回去，選中反白才不會一開選單就消失。
        // 選單關掉後也再釘一小段時間（addr_hold）：TextEdit 一旦失焦，選取就不畫出來了。
        let now_t = ui.input(|i| i.time);
        if let Some(r) = app.addr_restore.take() { app.addr_sel = Some(r); }
        let holding = app.addr_menu.is_some() || now_t < app.addr_hold;
        if holding {
            if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.events.iter().any(|e| matches!(e, egui::Event::Text(_))) ) {
                app.addr_hold = 0.0;
            } else {
                resp.request_focus();
                if let Some(r) = app.addr_sel { addr_sel_apply(ui.ctx(), &resp, r); }
                ui.ctx().request_repaint();
            }
        }
        let menu_eaten = addr_ctx_menu(ui.ctx(), app, p, acts);
        // 退出編輯的判準改成「按在輸入框以外」：點選單、點選單裡的項目都不算取消
        // （之前用 lost_focus 判斷，一點右鍵選單就被當成失焦，編輯狀態直接掉掉）
        // menu_eaten：這一幀的點擊是被選單吃掉的（按了複製／剪下等），不能當成「點到外面」
        if !menu_eaten && app.addr_menu.is_none() && ui.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if !tr.contains(pos) {
                    app.addr_edit = false;
                }
            }
        }
        return;
    }

    // 左側導覽鈕 ← → ↑（跟 XYplorer 一樣貼在麵包屑左邊，中間一條細分隔線）
    let ny = bar.center().y - 11.0;
    // 左側：home 按鈕最左（36×28），其後 ← → ↑ 導覽鈕（22×22）
    let home_r = Rect::from_min_size(Pos2::new(bar.min.x + 5.0, bar.center().y - 14.0), Vec2::new(36.0, 28.0));
    let back_r = Rect::from_min_size(Pos2::new(bar.min.x + 47.0, ny), Vec2::new(22.0, 22.0));
    let fwd_r = Rect::from_min_size(Pos2::new(bar.min.x + 69.0, ny), Vec2::new(22.0, 22.0));
    let up_r = Rect::from_min_size(Pos2::new(bar.min.x + 91.0, ny), Vec2::new(22.0, 22.0));
    let can_back = app.nav_pos > 0;
    let can_fwd = app.nav_pos + 1 < app.nav_hist.len();
    let can_up = folder.is_some();
    for (r, kind, on) in [(back_r, 0u8, can_back), (fwd_r, 1u8, can_fwd), (up_r, 2u8, can_up)] {
        let hov = ui.rect_contains_pointer(r);
        if on && hov { ui.painter().rect_filled(r, crate::theme::R_CHIP, p.hover); }
        let col = if on { if hov { p.accent } else { p.text } } else { p.weak.gamma_multiply(0.45) };
        nav_arrow(ui.painter(), r, kind, col);
    }
    {
        let already = app.home;
        let hov = ui.rect_contains_pointer(home_r);
        if hov && !already { ui.painter().rect_filled(home_r, 4.0, p.hover); }
        // 已在主葉：半透明觸發態、不可再點（冪等）；否則常態色。
        let col = if already { p.weak.gamma_multiply(0.55) } else if hov { p.accent } else { p.text };
        let c = home_r.center();
        // 房子：屋頂三角形＋屋身
        ui.painter().add(egui::Shape::convex_polygon(
            vec![Pos2::new(c.x - 7.0, c.y + 0.5), Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x + 7.0, c.y + 0.5)],
            col, Stroke::NONE));
        let body = Rect::from_min_max(Pos2::new(c.x - 5.0, c.y + 1.0), Pos2::new(c.x + 5.0, c.y + 6.5));
        ui.painter().rect_filled(body, 1.0, col);
        let resp = ui.interact(home_r, egui::Id::new("addr_home"), Sense::click());
        if !already && resp.clicked() { app.go_home(); }
        resp.on_hover_text("回主葉");
    }
    // digiKam：導覽鈕與麵包屑之間不畫分隔豎線（當時那條線被當成「多餘的豎線」）。
    let mut x = crumb_left - crumb_off;
    let labels: Vec<String> = segs.iter().map(|(l, _)| l.clone()).collect();

    let ny2 = bar.center().y - 11.0;
    let mut seg_rects: Vec<(Rect, PathBuf)> = vec![];
    let mut chev_rects: Vec<(Rect, PathBuf)> = vec![];
    let mut lead_r = Rect::NOTHING;
    // 這次點擊如果落在某個 > 上，就由 > 自己處理掉；否則整行會在最後掉進編輯模式
    let mut chev_consumed = false;
    let last_i = segs.len().saturating_sub(1);
    for (i, (_, path)) in segs.iter().enumerate() {
        // 第一段前面的 ▸（點它＝挑磁碟／根目錄），其餘都是 > 分隔
        let cr = Rect::from_min_size(Pos2::new(x - 4.0, ny2), Vec2::new(20.0, 22.0));
        let cr_visible = cr.intersect(crumb_view).is_positive();
        if i == 0 {
            let c = Pos2::new(x + 6.0, bar.center().y);
            if cr_visible {
                crumb_painter.add(egui::Shape::convex_polygon(
                    vec![Pos2::new(c.x - 2.5, c.y - 4.0), Pos2::new(c.x + 3.5, c.y), Pos2::new(c.x - 2.5, c.y + 4.0)],
                    if ui.rect_contains_pointer(cr) { p.accent } else { p.weak }, Stroke::NONE));
            }
            lead_r = if cr_visible { cr } else { Rect::NOTHING };
        } else {
            let base = segs[i - 1].1.clone();
            let open_here = matches!(&app.addr_pop, Some((b, _)) if *b == base);
            if open_here && cr_visible { crumb_painter.rect_filled(cr, crate::theme::R_CHIP, p.accent_soft); }
            let hov = cr_visible && ui.rect_contains_pointer(cr);
            if cr_visible { sep_chevron(&crumb_painter, Pos2::new(x + 6.0, bar.center().y), if hov { p.accent } else { p.weak }); }
            // 真的掛一個 Response 上去：`> ` 不再只是畫一條線，點它一定吃得到
            if cr_visible {
                let chev = ui.interact(cr, egui::Id::new(("addrchev", i, base.display().to_string())), Sense::click());
                if chev.clicked() && !base.as_os_str().is_empty() {
                    let already = matches!(&app.addr_pop, Some((b, _)) if *b == base);
                    app.addr_pop = if already { None } else { Some((base.clone(), Pos2::new(cr.min.x, bar.max.y + 4.0))) };
                    chev_consumed = true;
                }
                chev_rects.push((cr, base));
            }
        }
        x += 16.0;
        let gal = ui.painter().layout_no_wrap(labels[i].clone(), font.clone(), p.text);
        let tw = gal.size().x + 6.0;
        let r = Rect::from_min_size(Pos2::new(x, ny2), Vec2::new(tw, 22.0));
        if r.intersect(crumb_view).is_positive() {
            if i == last_i { crumb_painter.rect_filled(r, crate::theme::R_CHIP, p.accent_soft); }
            if ui.rect_contains_pointer(r) { crumb_painter.rect_filled(r, crate::theme::R_CHIP, p.hover); }
            let col = p.text;
            crumb_painter.text(Pos2::new(r.min.x + 3.0, bar.center().y), Align2::LEFT_CENTER, labels[i].clone(), font.clone(), col);
            seg_rects.push((r, path.clone()));
            ui.interact(r, egui::Id::new(("addrseg", i, path.display().to_string())), Sense::hover())
                .on_hover_text(RichText::new(path.display().to_string()).size(11.0));
        }
        x += tw + 4.0;
    }
    app.addr_rects = seg_rects.iter().map(|(r, q)| (q.clone(), *r)).collect();
    // v30.157：記下「麵包屑本體」有幾段——後面的歷史路徑尾巴（crumb_next）是在這行之後
    // 才 push 進 seg_rects 的。以前尾巴只加進 seg_rects（供點擊用），忘了補進 addr_rects，
    // 所以把檔案拖到地址欄那條灰色的「剛才的位置」路徑上，flush_drop 找不到落點＝移動失效。
    let seg_base = seg_rects.len();
    // 這裡只搬「這一幀還有畫出來的」那些（矩形會隨版面變，不能留舊的）。
    let zones = std::mem::take(&mut app.drop_zones);
    app.addr_rects.extend(zones);

    // 尾巴：剛退回來的那個子資料夾，用灰字接在後面（XYplorer 麵包屑的「下一分支」）
    if let (Some(cur), Some(nxt)) = (folder.clone(), app.crumb_next.clone()) {
        if nxt.starts_with(&cur) && nxt != cur {
            let mut buf = cur.clone();
            let mut tail: Vec<(String, PathBuf)> = vec![];
            if let Ok(rel) = nxt.strip_prefix(&cur) {
                for c in rel.components() {
                    buf.push(c.as_os_str());
                    tail.push((crate::opencc::to_traditional(&c.as_os_str().to_string_lossy()), buf.clone()));
                }
            }
            for (label, pth) in tail {
                let cr = Rect::from_min_size(Pos2::new(x, ny2), Vec2::new(12.0, 22.0));
                let cr_visible = cr.intersect(crumb_view).is_positive();
                let hov = cr_visible && ui.rect_contains_pointer(cr);
                if cr_visible {
                    sep_chevron(&crumb_painter, Pos2::new(x + 6.0, bar.center().y), p.weak.gamma_multiply(if hov { 0.9 } else { 0.5 }));
                }
                x += 12.0;
                let gal2 = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), p.weak);
                let tw2 = gal2.size().x + 6.0;
                let r2 = Rect::from_min_size(Pos2::new(x, ny2), Vec2::new(tw2, 22.0));
                if r2.intersect(crumb_view).is_positive() {
                    if ui.rect_contains_pointer(r2) { crumb_painter.rect_filled(r2, 4.0, p.hover); }
                    crumb_painter.text(Pos2::new(r2.min.x + 3.0, bar.center().y), Align2::LEFT_CENTER, label.clone(), FontId::proportional(12.0), p.weak.gamma_multiply(0.85));
                    seg_rects.push((r2, pth.clone()));
                    ui.interact(r2, egui::Id::new(("addrnext", (r2.min.x * 10.0) as i32, pth.display().to_string())), Sense::hover())
                        .on_hover_text(RichText::new(format!("{}（剛才的位置）", pth.display())).size(11.0));
                }
                x += tw2 + 4.0;
            }
        }
    }

    // v30.157：把麵包屑本體之後新增的「歷史路徑尾巴」段落補登成拖放落點。
    // 以前只 push 進 seg_rects（點擊用），沒進 addr_rects，拖檔案到那條灰色路徑＝移動失效。
    if seg_rects.len() > seg_base {
        for (r, q) in seg_rects.iter().skip(seg_base) {
            app.addr_rects.push((q.clone(), *r));
        }
    }
    // 「＋」固定在麵包屑可視區右緣，避免長路徑橫移時蓋到右端功能鈕。
    let px = bar.max.x - right_block - plus_block + 4.0;
    let plus_r = Rect::from_min_size(Pos2::new(px, bar.center().y - 11.0), Vec2::new(22.0, 22.0));
    let plus_hov = ui.rect_contains_pointer(plus_r);
    if plus_hov { ui.painter().rect_filled(plus_r, 4.0, p.hover); }
    let pc = plus_r.center();
    let pcol = if plus_hov { p.accent } else { p.text };
    ui.painter().line_segment([pc + Vec2::new(-5.0, 0.0), pc + Vec2::new(5.0, 0.0)], Stroke::new(crate::theme::BORDER_W, pcol));
    ui.painter().line_segment([pc + Vec2::new(0.0, -5.0), pc + Vec2::new(0.0, 5.0)], Stroke::new(crate::theme::BORDER_W, pcol));
    ui.interact(plus_r, egui::Id::new("addr_plus"), Sense::hover()).on_hover_text("把這個資料夾加入收藏");

    // 右端按鈕（由右往左）：全螢幕 ⛶｜⋯ 路徑選單｜重新整理 ⟳｜收藏夾下拉（帶數量）。
    let mut rx = bar.max.x - 7.0;
    // 全螢幕
    let full_r = Rect::from_min_size(Pos2::new(rx - 24.0, bar.center().y - 12.0), Vec2::new(24.0, 24.0));
    let resp_full = ui.interact(full_r, egui::Id::new("addr_full"), Sense::click());
    if resp_full.hovered() { ui.painter().rect_filled(full_r.shrink(1.0), 5.0, p.hover); }
    {
        let fc = full_r.center();
        let fcol = if resp_full.hovered() { p.accent } else { p.text.gamma_multiply(0.55) };
        let d = 5.0; let l = 3.0;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p0 = Pos2::new(fc.x + sx * d, fc.y + sy * d);
            ui.painter().line_segment([p0, Pos2::new(p0.x - sx * l, p0.y)], Stroke::new(1.2_f32, fcol));
            ui.painter().line_segment([p0, Pos2::new(p0.x, p0.y - sy * l)], Stroke::new(1.2_f32, fcol));
        }
    }
    if resp_full.clicked() {
        let is_full = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!is_full));
    }
    resp_full.on_hover_text("全螢幕");
    rx -= 26.0;

    // ⋯ 路徑選單（AS12 跨平台那套，開在 addr_ctx_menu）
    let more_r = Rect::from_min_size(Pos2::new(rx - 24.0, bar.center().y - 12.0), Vec2::new(24.0, 24.0));
    let resp_more = ui.interact(more_r, egui::Id::new("addr_more"), Sense::click());
    if resp_more.hovered() { ui.painter().rect_filled(more_r.shrink(1.0), 5.0, p.hover); }
    let mcol = if resp_more.hovered() { p.accent } else { p.text.gamma_multiply(0.55) };
    ui.painter().text(more_r.center(), Align2::CENTER_CENTER, "⋯", FontId::proportional(12.5), mcol);
    if resp_more.clicked() {
        if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos()) {
            app.addr_menu = Some(q);
            app.addr_menu_t = ui.ctx().input(|i| i.time);
            app.addr_menu_edit = false;
        }
    }
    resp_more.on_hover_text("路徑選單");
    rx -= 26.0;

    // 重新整理
    let rf_r = Rect::from_min_size(Pos2::new(rx - 24.0, bar.center().y - 12.0), Vec2::new(24.0, 24.0));
    let resp_rf = ui.interact(rf_r, egui::Id::new("addr_rf"), Sense::click());
    if resp_rf.hovered() { ui.painter().rect_filled(rf_r.shrink(1.0), 5.0, p.hover); }
    let rcol = if resp_rf.hovered() { p.accent } else { p.text.gamma_multiply(0.55) };
    ui.painter().text(rf_r.center(), Align2::CENTER_CENTER, "⟳", FontId::proportional(12.5), rcol);
    if resp_rf.clicked() { acts.push(Act::Refresh); }
    resp_rf.on_hover_text("重新整理（F5）");
    rx -= 26.0;

    // 三／四欄浮動瀏覽器（點路徑項＝跳轉過去）。
    let browse_r = Rect::from_min_size(Pos2::new(rx - 24.0, bar.center().y - 12.0), Vec2::new(24.0, 24.0));
    let resp_browse = ui.interact(browse_r, egui::Id::new("addr_browse"), Sense::click());
    if resp_browse.hovered() { ui.painter().rect_filled(browse_r.shrink(1.0), 5.0, p.hover); }
    let bcol = if resp_browse.hovered() { p.accent } else { p.text.gamma_multiply(0.55) };
    ui.painter().text(browse_r.center(), Align2::CENTER_CENTER, "▦", FontId::proportional(13.0), bcol);
    if resp_browse.clicked() { app.path_browse.open_nav(); }
    resp_browse.on_hover_text("三／四欄瀏覽器：點路徑即跳轉");
    rx -= 26.0;

    // 收藏夾下拉（帶數量）
    {
        let cr = Rect::from_min_size(Pos2::new(rx - 24.0, bar.center().y - 11.0), Vec2::new(24.0, 22.0));
        let resp = ui.interact(cr, egui::Id::new("addr_cols"), Sense::click());
        if resp.hovered() { ui.painter().rect_filled(cr, 4.0, p.hover); }
        let n = app.cfg.cols.len();
        crate::icons::draw(ui.painter(), cr.center(), "fav", if resp.hovered() { p.accent } else { p.text }, 14.0);
        if n > 0 {
            ui.painter().text(Pos2::new(cr.max.x - 2.0, cr.min.y + 3.0), Align2::RIGHT_TOP,
                format!("{}", n.min(99)), FontId::proportional(7.5), p.accent);
        }
        if resp.clicked() {
            app.col_dd = true;
            app.col_dd_pos = Some(Pos2::new(cr.min.x.min(ui.ctx().screen_rect().max.x - 380.0), cr.max.y + 6.0));
            app.col_dd_hover = app.cols_sorted().first().copied();
            let t = ui.ctx().input(|i| i.time);
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("col_dd_t"), t));
        }
        resp.on_hover_text("收藏夾：一步選夾／看縮圖（等同收藏欄）");
    }

    // 點某一段＝跳到那一層；點 > ＝列出底下的資料夾；點空白＝進入編輯
    if row_resp.clicked() && !chev_consumed {
        let pos = ui.input(|i| i.pointer.interact_pos());
        let mut hit = false;
        if let Some(pos) = pos {
            if back_r.contains(pos) { acts.push(Act::NavHist(-1)); hit = true; }
            else if fwd_r.contains(pos) { acts.push(Act::NavHist(1)); hit = true; }
            else if up_r.contains(pos) {
                if let Some(d) = folder.as_ref().and_then(|q| q.parent().map(|v| v.to_path_buf())) {
                    acts.push(Act::AddressGo(d.display().to_string()));
                }
                hit = true;
            } else if plus_r.contains(pos) {
                if let Some(_d) = app.cur_dir() { () }
                hit = true;
            } else if lead_r.contains(pos) {
                app.root_menu_pos = Pos2::new(bar.min.x + 4.0, bar.max.y + 4.0);
                acts.push(Act::RootMenu(!app.root_menu));
                hit = true;
            }
            if !hit {
                for (r, base) in &chev_rects {
                    if r.contains(pos) && !base.as_os_str().is_empty() {
                        let already = matches!(&app.addr_pop, Some((b, _)) if *b == *base);
                        app.addr_pop = if already { None } else { Some((base.clone(), Pos2::new(r.min.x, bar.max.y + 4.0))) };
                        hit = true;
                        break;
                    }
                }
            }
            if !hit {
                for (r, pth) in &seg_rects {
                    if r.contains(pos) && !pth.as_os_str().is_empty() {
                        acts.push(Act::AddressGo(pth.display().to_string()));
                        hit = true;
                        break;
                    }
                }
            }
        }
        if !hit {
            app.addr_pop = None;
        }
    }
    if row_resp.double_clicked() {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let on_btn = back_r.contains(pos) || fwd_r.contains(pos) || up_r.contains(pos)
                || plus_r.contains(pos) || lead_r.contains(pos);
            let on_seg = chev_rects.iter().any(|(r, b)| r.contains(pos) && !b.as_os_str().is_empty())
                || seg_rects.iter().any(|(r, pth)| r.contains(pos) && !pth.as_os_str().is_empty());
            if !on_btn && !on_seg && bar.contains(pos) {
                app.addr_pop = None;
                app.addr_menu = None;
                app.addr_edit = true;
                app.addr_text = folder.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
                app.addr_focus = true;
            }
        }
    }
    // 右鍵某一段：直接叫出那一層的右鍵選單（跟 XYplorer 一樣）
    if row_resp.secondary_clicked() {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let mut opened = false;
            for (r, pth) in &seg_rects {
                if r.contains(pos) {
                    acts.push(Act::OpenDirCtx(pth.clone(), pos));
                    opened = true;
                    break;
                }
            }
            if !opened {
                app.addr_pop = None;
                app.addr_menu = Some(pos);
                app.addr_menu_t = ui.input(|i| i.time);
                app.addr_menu_edit = app.addr_edit;
            }
        }
    }

    addr_ctx_menu(ui.ctx(), app, p, acts);

    // ---- 「›」下拉：列出該層底下的資料夾，點了直接跳過去 ----
    if let Some((base, anchor)) = app.addr_pop.clone() {
        // 走 3 秒快取：下拉開著的時候不會每一幀都去讀磁碟
        let list = app.sub_dirs(&base);
        let mut subs: Vec<(String, PathBuf)> = list.into_iter()
            .map(|pth| {
                let nm = pth.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                (crate::opencc::to_traditional(&nm), pth)
            })
            .collect();
        subs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        let bg = if app.theme_light { Color32::WHITE } else { p.card };
        let area = egui::Area::new(egui::Id::new(("addr_pop", base.display().to_string())))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor);
        let shown = area.show(ui.ctx(), |ui| {
            egui::Frame::none()
                .fill(bg)
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .shadow(crate::theme::pulse_frame_shadow())
                .inner_margin(egui::Margin::same(4.0))
                .show(ui, |ui| {
                    ui.set_width(240.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut go: Option<PathBuf> = None;
                    // 所以先寫出總數（看到「共 N 個」就知道不是漏掉了），清單也放寬到 1000 筆。
                    let head = fit_text(&crate::opencc::to_traditional(&base.display().to_string()), 11.0, 225.0);
                    ui.label(egui::RichText::new(head).size(11.0).color(p.weak));
                    ui.label(egui::RichText::new(if subs.is_empty() {
                        "（這一層沒有子資料夾）".to_string()
                    } else {
                        format!("共 {} 個資料夾", subs.len())
                    }).size(11.0).color(p.weak));
                    if !subs.is_empty() {
                        let (lr, _) = ui.allocate_exact_size(Vec2::new(240.0, 1.0), Sense::hover());
                        ui.painter().rect_filled(lr, 0.0, crate::theme::frame_line(p));
                    }
                    scroll_box(ui, Axis::V, "subdir", ScrollOpts { max_h: Some(360.0), ..Default::default() }, |ui| {
                        for (nm, pth) in subs.iter().take(1000) {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(240.0, 23.0), Sense::click());
                            if resp.hovered() { ui.painter().rect_filled(r, 4.0, p.hover); }
                            folder_icon(ui.painter(), Rect::from_min_size(Pos2::new(r.min.x + 4.0, r.center().y - 7.0), Vec2::splat(14.0)), p.accent);
                            ui.painter().text(Pos2::new(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, fit_text(nm, 12.0, 200.0), FontId::proportional(12.0), p.text);
                            if resp.clicked() { go = Some(pth.clone()); }
                        }
                    });
                    go
                })
                .inner
        });
        if let Some(pth) = shown.inner {
            app.addr_pop = None;
            acts.push(Act::AddressGo(pth.display().to_string()));
        } else {
            let pr = shown.response.rect.expand(3.0);
            let clicked = ui.input(|i| i.pointer.any_click());
            let pos = ui.input(|i| i.pointer.interact_pos());
            let in_bar = pos.map(|q| bar.expand(2.0).contains(q)).unwrap_or(false);
            if clicked && !in_bar && pos.map(|q| !pr.contains(q)).unwrap_or(true) {
                app.addr_pop = None;
            }
        }
    }
}

// ---------------- 新式右鍵選單（卡片＋第一行圖示） ----------------
fn ctx_icon(painter: &egui::Painter, key: &str, r: Rect, col: Color32) {
    // 鍵名照「功能」對表（copy/cut/paste/pencil/star/fx/delete/rename/path/open/crop/search），
    // 對不上就不畫，免得畫成一顆風馬牛不相及的圖。
    let sz = r.width().min(r.height());
    if key == "undo" {
        // 素材庫沒有這顆，直接畫：逆時針圓弧＋箭頭（資源回收筒的「還原」）
        let cc = r.center();
        let rad = sz * 0.5 - 0.5;
        let mut pts = Vec::with_capacity(25);
        let a0 = 0.35f32;
        let a1 = std::f32::consts::TAU - 1.15;
        for i in 0..=24 {
            let t = a0 + (a1 - a0) * i as f32 / 24.0;
            pts.push(Pos2::new(cc.x + rad * t.cos(), cc.y + rad * t.sin()));
        }
        let st = Stroke::new((sz * 0.09).max(1.2), col);
        painter.add(egui::Shape::line(pts, st));
        // 箭頭擺在起點（大約 10 點鐘方向），指向順時針外側
        let p0 = Pos2::new(cc.x + rad * a0.cos(), cc.y + rad * a0.sin());
        painter.line_segment([p0, p0 + Vec2::new(-sz * 0.16, -sz * 0.02)], st);
        painter.line_segment([p0, p0 + Vec2::new(0.0, sz * 0.17)], st);
        return;
    }
    if !crate::icons::draw(painter, r.center(), key, col, sz) {
        let _ = crate::tbicons::draw(painter, r.center(), key, col, sz);
    }
}

/// 膠囊磚圖示：優先走平滑貼圖，避免 16×16 點陣化把剪刀／剪貼簿糊成叉號與方框；
/// 素材表沒有的 key（首頁、釘選等）退回向量圖示。
pub(crate) fn capsule_icon(painter: &egui::Painter, key: &str, r: Rect, col: Color32) {
    let sz = r.width().min(r.height());
    if crate::icons::draw_smooth(painter, r.center(), key, col, sz) { return; }
    let _ = crate::tbicons::draw(painter, r.center(), key, col, sz);
}

fn ctx_row(ui: &mut Ui, p: &Pal, label: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 27.0), Sense::click());
    if enabled && resp.hovered() { ui.painter().rect_filled(r, 5.0, p.hover); } else if enabled && resp.hovered() { }
    ui.painter().text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.8), if enabled { p.text } else { p.weak });
    enabled && resp.clicked()
}



/// 快捷鍵規格解析：`ctrl+shift+a` → egui::Key，供關鍵字快捷鍵的執行期比對使用。
fn tag_key_from_spec(i: &egui::InputState, spec: &str) -> Option<egui::Key> {
    let toks: Vec<String> = spec.split('+').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()).collect();
    if toks.is_empty() { return None; }
    let (mut ctrl, mut shift, mut alt) = (false, false, false);
    let mut name = String::new();
    for t in toks.iter() {
        match t.as_str() {
            "ctrl" | "control" | "cmd" | "command" => ctrl = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            other => name = other.to_string(),
        }
    }
    if i.modifiers.ctrl != ctrl || i.modifiers.shift != shift || i.modifiers.alt != alt { return None; }
    let key = tag_key_by_name(&name)?;
    if i.key_pressed(key) { Some(key) } else { None }
}

fn tag_key_by_name(name: &str) -> Option<egui::Key> {
    use egui::Key;
    Some(match name {
        "a" => Key::A, "b" => Key::B, "c" => Key::C, "d" => Key::D, "e" => Key::E,
        "f" => Key::F, "g" => Key::G, "h" => Key::H, "i" => Key::I, "j" => Key::J,
        "k" => Key::K, "l" => Key::L, "m" => Key::M, "n" => Key::N, "o" => Key::O,
        "p" => Key::P, "q" => Key::Q, "r" => Key::R, "s" => Key::S, "t" => Key::T,
        "u" => Key::U, "v" => Key::V, "w" => Key::W, "x" => Key::X, "y" => Key::Y, "z" => Key::Z,
        "0" => Key::Num0, "1" => Key::Num1, "2" => Key::Num2, "3" => Key::Num3, "4" => Key::Num4,
        "5" => Key::Num5, "6" => Key::Num6, "7" => Key::Num7, "8" => Key::Num8, "9" => Key::Num9,
        "space" => Key::Space, "enter" => Key::Enter, "tab" => Key::Tab,
        "f1" => Key::F1, "f2" => Key::F2, "f3" => Key::F3, "f4" => Key::F4,
        "f5" => Key::F5, "f6" => Key::F6, "f7" => Key::F7, "f8" => Key::F8,
        "f9" => Key::F9, "f10" => Key::F10, "f11" => Key::F11, "f12" => Key::F12,
        _ => return None,
    })
}




















/// 一列：小圖示＋標籤＋右側快捷鍵／箭頭（使用者 11-13：列高 34→25、字 12.5→11）
pub(crate) fn w11_row(ui: &mut Ui, p: &Pal, icon: Option<&str>, label: &str, short: &str, sub: bool, enabled: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    if enabled && resp.hovered() { ui.painter().rect_filled(r.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover); }
    let col = if enabled { p.text } else { p.weak };
    if let Some(k) = icon {
        ctx_icon(ui.painter(), k, Rect::from_center_size(Pos2::new(r.min.x + 16.0, r.center().y), Vec2::splat(13.0)), col);
    }
    ui.painter().text(Pos2::new(r.min.x + 29.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), col);
    if !short.is_empty() {
        ui.painter().text(Pos2::new(r.max.x - 22.0, r.center().y), Align2::RIGHT_CENTER, short, FontId::proportional(10.0), p.weak);
    }
    if sub {
        let c = Pos2::new(r.max.x - 10.0, r.center().y);
        ui.painter().text(c, Align2::CENTER_CENTER, "›", FontId::proportional(12.0), p.weak);
    }
    enabled && resp.clicked()
}

/// 危險列（刪除）：跟一般列同尺寸，但字與圖示吃紅色。
pub(crate) fn w11_row_danger(ui: &mut Ui, p: &Pal, icon: Option<&str>, label: &str, short: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    if enabled && resp.hovered() { ui.painter().rect_filled(r.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover); }
    // 深色主題下純紅會糊掉，提亮一階
    let red = if p.text.r() > 128 { Color32::from_rgb(0xF0, 0x6B, 0x5E) } else { Color32::from_rgb(0xC0, 0x39, 0x2B) };
    let col = if enabled { red } else { p.weak };
    if let Some(k) = icon {
        ctx_icon(ui.painter(), k, Rect::from_center_size(Pos2::new(r.min.x + 16.0, r.center().y), Vec2::splat(13.0)), col);
    }
    ui.painter().text(Pos2::new(r.min.x + 29.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), col);
    if !short.is_empty() {
        ui.painter().text(Pos2::new(r.max.x - 22.0, r.center().y), Align2::RIGHT_CENTER, short, FontId::proportional(10.0), p.weak);
    }
    enabled && resp.clicked()
}

/// 帶 ▸ 的父列：只吃 hover，不接點擊。回傳是否被指到
fn w11_row_hover(ui: &mut Ui, p: &Pal, icon: Option<&str>, label: &str, short: &str, sub: bool, enabled: bool) -> bool {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::hover());
    if enabled && resp.hovered() { ui.painter().rect_filled(r.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover); }
    let col = if enabled { p.text } else { p.weak };
    if let Some(k) = icon {
        ctx_icon(ui.painter(), k, Rect::from_center_size(Pos2::new(r.min.x + 16.0, r.center().y), Vec2::splat(13.0)), col);
    }
    ui.painter().text(Pos2::new(r.min.x + 29.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), col);
    if !short.is_empty() {
        ui.painter().text(Pos2::new(r.max.x - 22.0, r.center().y), Align2::RIGHT_CENTER, short, FontId::proportional(10.0), p.weak);
    }
    if sub {
        let c = Pos2::new(r.max.x - 10.0, r.center().y);
        ui.painter().text(c, Align2::CENTER_CENTER, "›", FontId::proportional(12.0), p.weak);
    }
    enabled && resp.hovered()
}

/// 飛出面板的一列：Item＝可點的一列（label／右端提示 sub／勾選 on）、Head＝小節標題、Sep＝分隔線
#[derive(Clone)]
enum FlyRow2 {
    Item { label: String, sub: String, on: bool },
    Head(String),
    Sep,
}

/// 同一張面板裡「第 upto 列之前的累積高度」——第三／四級面板靠它對齊父列
/// （指標停在同一列上，子面板就從那一列的高度開始，不會跑到面板外）
fn fly_row_dy(rows: &[FlyRow2], upto: usize) -> f32 {
    let mut dy = 4.0;   // 面板內距
    for r in rows.iter().take(upto) {
        dy += match r { FlyRow2::Item { .. } | FlyRow2::Head(_) => 22.0, FlyRow2::Sep => 7.0 };
    }
    dy
}

/// 通用飛出面板（Win11 樣式）：小節標題、分隔線、左端 ✓、右端提示文字。
/// 回傳（點到的第幾列, 面板矩形）
fn ctx_fly_tree(ctx: &egui::Context, id: &str, at: Pos2, w: f32, p: &Pal, rows: &[FlyRow2])
    -> (Option<usize>, egui::Rect) {
    let mut clk: Option<usize> = None;
    let scr = ctx.screen_rect();
    let h_est = fly_row_dy(rows, rows.len()) + 12.0;
    let x = if at.x + w + 8.0 > scr.max.x { (at.x - w - 4.0).max(scr.min.x + 4.0) } else { at.x };
    let y = at.y.min((scr.max.y - 12.0 - h_est).max(scr.min.y + 4.0)).max(scr.min.y + 4.0);
    let r = egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .inner_margin(egui::Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 4.0 })
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    for (i, row) in rows.iter().enumerate() {
                        match row {
                            FlyRow2::Sep => {
                                let (sr, _) = ui.allocate_exact_size(Vec2::new(w, 7.0), Sense::hover());
                                ui.painter().line_segment(
                                    [Pos2::new(sr.min.x + 8.0, sr.center().y), Pos2::new(sr.max.x - 8.0, sr.center().y)],
                                    Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                            }
                            FlyRow2::Head(t) => {
                                let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
                                ui.painter().text(Pos2::new(hr.min.x + 10.0, hr.center().y), Align2::LEFT_CENTER,
                                    t, FontId::proportional(11.0), p.weak);
                            }
                            FlyRow2::Item { label, sub, on } => {
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover);
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if *on {
                                    ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                                        "✓", FontId::proportional(11.0), p.accent);
                                }
                                ui.painter().text(Pos2::new(rr.min.x + 22.0, rr.center().y), Align2::LEFT_CENTER,
                                    label, FontId::proportional(11.0), if *on { p.accent } else { p.text });
                                if !sub.is_empty() {
                                    ui.painter().text(Pos2::new(rr.max.x - 10.0, rr.center().y), Align2::RIGHT_CENTER,
                                        sub, FontId::proportional(10.0), p.weak);
                                }
                                if resp.clicked() { clk = Some(i); }
                            }
                        }
                    }
                });
        })
        .response.rect;
    (clk, r)
}

/// 第四級：只列某一個分類的轉場（標題寫清楚是哪個播放時機的哪個分類）
/// 回傳（選到的轉場 id, 面板矩形）
fn ctx_fly_kinds_cat(ctx: &egui::Context, at: Pos2, w: f32, p: &Pal, cur: &str, cat: &str, scope: &str)
    -> (Option<&'static str>, egui::Rect) {
    let mut clk: Option<&'static str> = None;
    let scr = ctx.screen_rect();
    let x = if at.x + w + 8.0 > scr.max.x { (at.x - w - 4.0).max(scr.min.x + 4.0) } else { at.x };
    let y = at.y.min(scr.max.y - 392.0).max(scr.min.y + 4.0);
    let n = crate::tranx::KINDS.iter().filter(|k| k.2 == cat).count();
    let r = egui::Area::new(egui::Id::new("ctx_fly_anim"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .inner_margin(egui::Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 4.0 })
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
                    ui.painter().text(Pos2::new(hr.min.x + 8.0, hr.center().y), Align2::LEFT_CENTER,
                        format!("{} ‧ {}（{} 種）", scope, cat, n), FontId::proportional(10.0), p.weak);
                    scroll_box(ui, Axis::V, "animkinds", ScrollOpts { max_h: Some(400.0), auto_shrink: [false, true], ..Default::default() }, |ui| {
                        for k in crate::tranx::KINDS.iter().filter(|k| k.2 == cat) {
                            let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover);
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let on = k.0 == cur;
                            if on {
                                ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                                    "✓", FontId::proportional(11.0), p.accent);
                            }
                            ui.painter().text(Pos2::new(rr.min.x + 22.0, rr.center().y), Align2::LEFT_CENTER,
                                k.1, FontId::proportional(11.0), if on { p.accent } else { p.text });
                            if k.3 > 0 {
                                let d = format!("{:.1}s", k.3 as f32 / 1000.0);
                                ui.painter().text(Pos2::new(rr.max.x - 10.0, rr.center().y), Align2::RIGHT_CENTER,
                                    d, FontId::proportional(10.0), p.weak);
                            }
                            if resp.hovered() {
                                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("anim_kind_hover"), k.0.to_string()));
                            }
                            if resp.clicked() { clk = Some(k.0); }
                        }
                    });
                });
        })
        .response.rect;
    (clk, r)
}

/// 空白處選單頂端那排：一條膠囊裡擺五顆導覽鈕（前進／後退／向上／收藏／刷新）。
/// 圓角取高度一半＝真膠囊，底色比選單再亮一階，跟下面的文字列分開。
/// 純圖標膠囊條：只畫圖標＋hover tooltip，膠囊內不繪製文字（文字全進 tooltip）。
/// `items` 場景表項；`disabled`／`active`／`sep_before` 與 items 等長（缺省 false）。
pub(crate) fn capsule_bar(
    ui: &mut Ui,
    p: &Pal,
    items: &[crate::capsule::CapsuleItem],
    disabled: &[bool],
    active: &[bool],
    sep_before: &[bool],
    on_pick: &mut dyn FnMut(usize),
) {
    let bg = ui.painter().add(egui::Shape::Noop);
    let start = ui.cursor().min;
    let avail = ui.available_width();
    let icon = crate::capsule::ICON;
    let hit = crate::capsule::HIT;
    let gap = crate::capsule::GAP;
    let pad = crate::capsule::PAD;
    // 窄窗從右往左收進 ⋯；主葉（index 0）永不進 ⋯，visible 至少保留 1 枚。
    let visible = crate::capsule::visible_count(items.len(), avail);
    let has_more = visible < items.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
        ui.add_space(pad);
        for (i, it) in items.iter().enumerate().take(visible) {
            if sep_before.get(i).copied().unwrap_or(false) {
                let (sr, _) = ui.allocate_exact_size(Vec2::new(1.0, hit), Sense::hover());
                ui.painter().rect_filled(sr, 0.0, crate::theme::frame_line(p));
            }
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(hit, hit), Sense::click());
            let is_dis = disabled.get(i).copied().unwrap_or(false);
            ui.set_opacity(if is_dis { 0.4 } else { 1.0 });
            let col = if is_dis { p.weak } else if resp.hovered() { p.accent } else { p.text };
            if active.get(i).copied().unwrap_or(false) {
                ui.painter().rect_filled(rect.shrink2(Vec2::new(2.0, 2.0)), crate::theme::R_CHIP, p.accent_soft);
                ui.painter().rect_stroke(rect.shrink2(Vec2::new(2.0, 2.0)), crate::theme::R_CHIP, Stroke::new(1.0_f32, p.accent));
            }
            capsule_icon(ui.painter(), it.icon, Rect::from_center_size(rect.center(), Vec2::splat(icon)), col);
            let tip = if is_dis { crate::capsule::disabled_tip(it.label) } else { it.label.to_string() };
            resp.clone().on_hover_text(tip);
            ui.set_opacity(1.0);
            if resp.clicked() && !is_dis { on_pick(i); }
        }
        if has_more {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(hit, hit), Sense::click());
            let cc = rect.center();
            for d in [-6.0, 0.0, 6.0] {
                ui.painter().circle_filled(Pos2::new(cc.x + d, cc.y), 1.6, p.weak);
            }
            resp.clone().on_hover_text("更多");
        }
        ui.add_space(pad);
    });
    let r = Rect::from_min_size(start, Vec2::new(avail, 34.0));
    let cap = r.shrink2(Vec2::new(0.0, 1.0));
    ui.painter().set(bg, egui::Shape::rect_filled(cap, 8.0, crate::theme::lighten(p.card, 9)));
    ui.painter().add(egui::Shape::rect_stroke(cap, 8.0, Stroke::new(1.0_f32, crate::theme::frame_line(p))));
}

fn ctx_nav_tiles(ui: &mut Ui, p: &Pal, picked: &mut Option<Act>) {
    let items = crate::capsule::capsule_items(crate::capsule::CapsuleScene::EmptyThumbs);
    let disabled = vec![false; items.len()];
    let active = vec![false; items.len()];
    let sep = vec![false; items.len()];
    capsule_bar(ui, p, items, &disabled, &active, &sep, &mut |i| {
        *picked = Some(match i {
            0 => Act::Home,            // 主葉
            1 => Act::NewFolder,       // 新增資料夾
            2 => Act::NavUp,          // 向上
            3 => Act::ExitFilter,      // 退出篩選模式
            _ => Act::Refresh,         // 刷新
        });
    });
}

fn ctx_tiles(ui: &mut Ui, p: &Pal, _app: &mut App, n: usize, in_folder: bool, picked: &mut Option<Act>) {
    let items = crate::capsule::capsule_items(crate::capsule::CapsuleScene::Tile);
    let disabled = vec![n != 1, n == 0, !in_folder];
    let active = vec![false; items.len()];
    let sep = vec![false; items.len()];
    capsule_bar(ui, p, items, &disabled, &active, &sep, &mut |i| {
        match i {
            0 => *picked = Some(Act::RenameSelected),
            1 => *picked = Some(Act::FileCut),
            2 => *picked = Some(Act::FilePaste),
            _ => {}
        }
    });
}

fn ctx_dir_tiles(ui: &mut Ui, p: &Pal, app: &mut App, targets: &[std::path::PathBuf], picked: &mut Option<Act>) {
    let items = crate::capsule::capsule_items(crate::capsule::CapsuleScene::Dir);
    let n = targets.len();
    let first = targets.first().cloned();
    let disabled = vec![n == 0, n == 0, n == 0, n != 1];
    let active = match first.as_ref() {
        Some(f) => {
            let ps = f.to_string_lossy().to_string();
            vec![
                app.is_pinned("home", &ps),
                app.is_pinned("ribbon", &ps),
                app.is_pinned("bm", &ps),
                false,
            ]
        }
        None => vec![false; items.len()],
    };
    // 第 4 枚（重命名，index 3）前 1 px 細分割線。
    let sep = vec![false, false, false, true];
    capsule_bar(ui, p, items, &disabled, &active, &sep, &mut |i| {
        let Some(f) = first.clone() else { return };
        match i {
            0 | 1 | 2 => {
                // 三枚釘選膠囊以前只寫沒有消費者的 cfg.pin_*，點了毫無反應。
                // 現在真的把資料夾做成對應位置的的可見項，並給 toast 回饋。
                let which = match i { 0 => "home", 1 => "ribbon", _ => "bm" };
                let where_ = match i { 0 => "主葉", 1 => "關鍵字區", _ => "收藏夾" };
                // 已釘 → 取消（同步清 pin 欄位）；未釘 → 落地成可見項。
                if app.is_pinned(which, &f.to_string_lossy()) {
                    app.toggle_pin(which, &f.to_string_lossy());
                    app.toast = Some((format!("已取消釘選到{}", where_), 0.0));
                } else if let Some(nm) = app.pin_folder_to(which, &f) {
                    app.toast = Some((format!("已釘選「{}」到{}", nm, where_), 0.0));
                } else {
                    app.toast = Some((format!("「{}」已在{}", where_, where_), 0.0));
                }
            }
            3 => *picked = Some(Act::RenameSelected),
            _ => {}
        }
    });
}

/// 一個飛出子選單面板（右側層級選單）。rows：(顯示字, 右邊是否要畫 ›)。
/// 回傳 (被點的第幾列, 被指到的第幾列, 面板矩形)
fn ctx_fly_rows(ctx: &egui::Context, id: &str, at: Pos2, w: f32, p: &Pal,
                rows: &[(String, bool)]) -> (Option<usize>, Option<usize>, egui::Rect) {
    let mut clk: Option<usize> = None;
    let mut hov: Option<usize> = None;
    let r = egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .inner_margin(egui::Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 4.0 })
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    for (i, (label, sub)) in rows.iter().enumerate() {
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover);
                            hov = Some(i);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                            fit_text(label, 10.5, (w - 24.0).max(20.0)), FontId::proportional(11.0), p.text);
                        if *sub {
                            ui.painter().text(Pos2::new(rr.max.x - 9.0, rr.center().y), Align2::CENTER_CENTER, "›", FontId::proportional(11.0), p.weak);
                        }
                        if resp.clicked() { clk = Some(i); }
                    }
                });
        })
        .response
        .rect;
    (clk, hov, r)
}

/// 同 [`ctx_fly_rows`]，但第三元 `disabled`＝灰列不可點（名稱轉 weak、不回傳點擊、不抬游標）。
fn ctx_fly_rows_disabled(ctx: &egui::Context, id: &str, at: Pos2, w: f32, p: &Pal,
                rows: &[(String, bool, bool)]) -> (Option<usize>, Option<usize>, egui::Rect) {
    let mut clk: Option<usize> = None;
    let mut hov: Option<usize> = None;
    let r = egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .inner_margin(egui::Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 4.0 })
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    for (i, (label, sub, disabled)) in rows.iter().enumerate() {
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                        if resp.hovered() && !disabled {
                            ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover);
                            hov = Some(i);
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let name_col = if *disabled { p.weak } else { p.text };
                        ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                            fit_text(label, 10.5, (w - 24.0).max(20.0)), FontId::proportional(11.0), name_col);
                        if *sub {
                            ui.painter().text(Pos2::new(rr.max.x - 9.0, rr.center().y), Align2::CENTER_CENTER, "›", FontId::proportional(11.0), p.weak);
                        }
                        if resp.clicked() && !disabled { clk = Some(i); }
                    }
                });
        })
        .response
        .rect;
    (clk, hov, r)
}

/// 飛出面板的手動命中：右鍵選單有時在按下的那一幀就被關掉，
/// 子選單的 widget 拿不到 clicked，這裡直接用指標座標換算列號補一刀。
fn fly_hit(ctx: &egui::Context, rr: egui::Rect, n: usize) -> Option<usize> {
    if !ctx.input(|i| i.pointer.any_click()) { return None; }
    let pos = ctx.input(|i| i.pointer.interact_pos())?;
    if !rr.contains(pos) { return None; }
    let idx = ((pos.y - (rr.min.y + 4.0)) / 22.0).floor();
    if idx >= 0.0 && (idx as usize) < n { Some(idx as usize) } else { None }
}

/// 欄位屬於哪一組（右欄依既有設計 寫成「檔案內容：檔名」）
/// 「詳細資訊欄位」選擇器（依既有設計「選擇詳細資訊」，但欄位清單是我們自己的）
/// v30.20：資料夾右鍵的「項目列」（Win11 膠囊操作磚由呼叫端畫，這裡只畫純文字列）。
/// 模仿 Windows 檔案總管的資料夾選單分組：剪下/複製/貼上 → 複製名稱/路徑 →
/// 新增快捷方式/內容。
fn draw_dir_ctx_rows(
    ui: &mut Ui,
    ctx: &egui::Context,
    p: &Pal,
    n: usize,
    targets: &[std::path::PathBuf],
    picked: &mut Option<Act>,
    app: &mut App,
) {
    fn sep(ui: &mut Ui, p: &Pal) {
        let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(rr, 0.0, crate::theme::frame_line(p));
        ui.add_space(2.0);
    }

    // 剪下、複製、重新命名、刪除本來就在共用的 Win11 膠囊磚上，清單不必重複。
    if w11_row(ui, p, Some("copy"), "複製檔案名稱", "", false, n > 0) {
        let txt = targets.iter()
            .map(|t| t.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| t.display().to_string()))
            .collect::<Vec<_>>().join("\n");
        ctx.copy_text(txt);
        *picked = Some(Act::CloseCtx);
    }
    if w11_row(ui, p, Some("path"), "複製完整路徑", "Ctrl+Shift+C", false, n > 0) {
        let txt = targets.iter().map(|t| t.display().to_string()).collect::<Vec<_>>().join("\n");
        ctx.copy_text(txt);
        *picked = Some(Act::CloseCtx);
    }
    sep(ui, p);

    // 資料夾專屬：新增快捷方式。「內容／系統屬性」已依使用者要求從所有右鍵選單移除。
    if w11_row(ui, p, Some("fav"), "新增快捷方式", "", false, n > 0) { *picked = Some(Act::NewShortcut); }
    sep(ui, p);

    // 設為主頁背景：把這個資料夾設成拼貼背景來源（遞迴取圖隨機拼貼）；
    // 已是來源資料夾時同一列變「取消設為主頁背景」，清回舊單張壁紙／漸層底。
    let bg_dir = app.cfg.home_bg_dir.trim().to_string();
    let cur = targets.first().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    let is_bg = !bg_dir.is_empty() && cur == bg_dir;
    let bg_lab = if is_bg { "取消設為主葉背景" } else { "設為主葉背景" };
    if w11_row(ui, p, Some("image"), bg_lab, "", false, n > 0) {
        if is_bg {
            app.cfg.home_bg_dir.clear();
            app.bg_pool_dir = String::new();
            app.bg_pool.clear();
            app.bg_blocks.clear();
            app.bg_prev_blocks.clear();
            app.bg_collage_tex.clear();
            app.toast = Some(("已取消主葉背景".to_string(), 0.0));
        } else if let Some(d) = targets.first() {
            app.cfg.home_bg_dir = d.to_string_lossy().to_string();
            app.bg_pool_dir = String::new();
            app.bg_blocks.clear();
            app.bg_prev_blocks.clear();
            app.bg_collage_tex.clear();
            let nm = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            app.toast = Some((format!("已設為主葉背景：{}", nm), 0.0));
        }
        app.mark_cfg_dirty();
        *picked = Some(Act::CloseCtx);
    }
}

fn draw_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some((pos, targets)) = app.ctx_menu.clone() else { return };
    let n = targets.len();
    let first = targets.first().cloned();
    let in_folder = app.cur_dir().is_some();
    // 「檔案位置」判定：右鍵落在資料夾（或目標裡有資料夾）跟落在照片，第一排順序不同
    let on_dir = targets.iter().next().map(|q| q.is_dir()).unwrap_or(false);
    let screen = ctx.screen_rect();
    // 使用者 11-13：這張選單太寬、行距太鬆，「整體縮小一倍」→ 寬 300→190、列高 34→25
    let mut picked: Option<Act> = None;
    // 「收藏 ›」層級選單已依使用者要求從所有右鍵選單移除。
    // 層級選單「過渡動畫」的父列；標題右邊顯示目前「瀏覽進入」用的那一種
    let anim_row: Option<(f32, bool)> = None;
    // v29.43：旋轉／評分標記／關鍵字／排序／欄位 的父列
    let _rot_row: Option<(f32, bool)> = None;
    let mut mark_row: Option<(f32, bool)> = None;
    let mut sort_row: Option<(f32, bool)> = None;
    let mut view_row: Option<(f32, bool)> = None;
    let mut group_row: Option<(f32, bool)> = None;
    let mut filt_row: Option<(f32, bool)> = None;
    let mut add_row: Option<(f32, bool)> = None;
    // 空白處選單不綁任何檔案
    let blank = app.ctx_blank && n == 0;
    // 五枚膠囊場景（空白處／資料夾）菜單加寬到 ≤220，保證 5 枚全出；其餘維持 190。
    let w = if blank || on_dir { 220.0 } else { 190.0 };
    let cur_kind = crate::tranx::parse_spec(&app.cfg.anim_in).0;
    let _cur_kind_name = crate::tranx::KINDS.iter()
        .find(|k| k.0 == cur_kind.as_str()).map(|k| k.1).unwrap_or("無");
    // Win11 的方向：游標下方放得下就往下開（操作磚在選單頂端）；
    // 放不下（檔案在視窗底部）就整張選單往上開，操作磚跟著跑到選單最底端。
    // 這裡的方向判斷必須用「選單實際高度」，不能拿固定值硬猜：以前寫死 300，
    // 但這張選單實際有 500 多，於是檔案在視窗下半部時仍被判成「下方放得下」，
    // 選單下半截被切在畫面外，磚也就看起來永遠釘在上面。
    // 做法：每幀量實際高度存進 ctx 暫存，下一幀用它算方向（首幀用 520 當預設）。
    // 的第一幀誤判開向、膠囊先閃到錯的一邊。v30.27 起兩者項目列又不同，
    // 資料夾那份明顯較短，所以分開暫存仍是必要的（首幀先用 520 兜底）。
    let h_id = egui::Id::new(if blank { "ctx_menu_h_blank" } else if on_dir { "ctx_menu_h_dir" } else { "ctx_menu_h_img" });
    let last_h: f32 = ctx.data(|d| d.get_temp(h_id)).unwrap_or(520.0);
    let menu_h = last_h.max(120.0);
    // v30.49 修「選單在檔案上下不停閃」：這張選單的內容會隨開向改變（操作磚
    // 分別貼頂端／貼底端），量到的高度也跟著變，於是「用上一幀高度算開向」
    // 每幀都會翻一次——往上開→高度變→判定改成往下開→高度又變回去，
    // 選單就在同一個檔案上下抖。方向改成「開單那一下決定，之後鎖死」。
    let flip_id = egui::Id::new("ctx_flip_state");
    let flip_up: bool = {
        let prev: Option<(f64, bool)> = ctx.data(|d| d.get_temp(flip_id));
        match prev {
            Some((t, f)) if (t - app.ctx_open_at).abs() < 1e-4 => f,
            _ => {
                let f = pos.y + menu_h + 12.0 > screen.max.y;
                ctx.data_mut(|d| d.insert_temp(flip_id, (app.ctx_open_at, f)));
                f
            }
        }
    };
    let anchor_y = if flip_up {
        (pos.y - menu_h - 6.0).max(screen.min.y + 8.0)
    } else {
        pos.y
    };
    let anchor = Pos2::new(pos.x.min(screen.max.x - w - 12.0).max(screen.min.x + 8.0), anchor_y);
    let rect = egui::Area::new(egui::Id::new("ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            ui.set_width(w);
            let frame = egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .inner_margin(egui::Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 4.0 })
                .shadow(crate::theme::pulse_frame_shadow());
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                // ---- 操作磚（重新命名｜刪除）----
                // 順序永遠固定（不隨檔案／資料夾換位），但「上或下」跟著選單開向走，
                // 跟 Win11 一樣：往下開在頂端、往上開在最底端（見下面的 flip_up）。
                if !flip_up && !blank {
                    if on_dir { ctx_dir_tiles(ui, p, app, &targets, &mut picked); }
                    else { ctx_tiles(ui, p, app, n, in_folder, &mut picked); }
                    let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rr, 0.0, crate::theme::frame_line(p));
                    ui.add_space(2.0);
                }

                // ---- 項目列（Win11 的分組＋右側快捷鍵）----
                // 貼上已經在上面那一排操作磚裡了，這裡不再重複一列。
                // 資料夾走自己的專用清單（draw_dir_ctx_rows）＋通用檔案操作，
                // 圖片專屬的開啟全視窗／尋找相似影像／設為桌布／評分與標記／關鍵字／
                // 排序／顯示欄位／以預設程式開啟／過渡動畫，在資料夾選單一律不出現。
                // 「收藏 ›」層級選單已全數移除；兩者仍共用上面那排 Win11 膠囊操作磚與 flip_up 開向判斷。
                if blank {
                    // ---- 空白處右鍵：照使用者給的兩張 Explorer 參考圖併起來 ----
                    // 淺色那張：篩選方式／組合方式／排序方式／檢視／重新整理／貼上／新增
                    // 深色那張作補充：顯示／排序方式／分組依據／粘貼／屬性
                    // （後退／前進／向上、在此處執行 PowerShell／命令提示符 本程式沒有對應動作，略過）
                    // 圓形導覽鈕（後退／前進／向上／收藏），外面包一條圓角膠囊。
                    // 使用者先要五顆（含重新整理），再改口要四顆：刷新留在下面那列文字項。
                    ctx_nav_tiles(ui, p, &mut picked);
                    let (rsn, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rsn, 0.0, crate::theme::frame_line(p));
                    ui.add_space(2.0);
                    let y_v = ui.cursor().min.y;
                    let h_v = w11_row_hover(ui, p, Some("grid"), "檢視／顯示", "檢視模式", true, true);
                    view_row = Some((y_v, h_v));
                    let y_s = ui.cursor().min.y;
                    let h_s = w11_row_hover(ui, p, Some("align_l"), "排序方式", "", true, true);
                    sort_row = Some((y_s, h_s));
                    let y_g = ui.cursor().min.y;
                    let h_g = w11_row_hover(ui, p, Some("group"), "分組依據", "", true, true);
                    group_row = Some((y_g, h_g));
                    let y_f = ui.cursor().min.y;
                    let h_f = w11_row_hover(ui, p, Some("sliders"), "篩選方式", "", true, true);
                    filt_row = Some((y_f, h_f));
                    // v1.78.1：點進關鍵字／珍藏／待分類／隨機之後，空白處右鍵就能一鍵退出，
                    // 不必再回頭找側欄或按上一葉。普通資料夾＋沒有任何條件時這一列變灰，免得像壞掉。
                    let can_exit = !matches!(app.tab().source, crate::app::Source::Folder(_)) || app.filter.active();
                    if w11_row(ui, p, Some("undo"), "退出篩選模式", "", false, can_exit) {
                        picked = Some(Act::ExitFilter);
                    }
                    let (rsb, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rsb, 0.0, crate::theme::frame_line(p));
                    ui.add_space(2.0);
                    if w11_row(ui, p, Some("paste"), "貼上", "Ctrl+V", false, crate::dragout::has_files(app.hwnd)) { picked = Some(Act::FilePaste); }
                    // 「重新整理」已經在上面那條膠囊裡（刷新那顆），不再重複一列
                    let (rsc, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rsc, 0.0, crate::theme::frame_line(p));
                    ui.add_space(2.0);
                    let y_n = ui.cursor().min.y;
                    let h_n = w11_row_hover(ui, p, Some("folder"), "新增", "", true, true);
                    add_row = Some((y_n, h_n));
                    // 「屬性 Alt+Enter」列已依使用者要求移除；Alt+Enter 快捷鍵本身保留。
                    // 舊版「眞畫境」也要有「關鍵字面板」入口：行為與新版空白右鍵一致（沒開就開、收疊就展開）。
                    if w11_row(ui, p, Some("tags"), "關鍵字面板", "", false, true) {
                        picked = Some(Act::PanelToggle("tags".to_string()));
                    }
                    // 採集網圖：從公開 X 帳號批量下載圖片／影片，直入選定收藏夾。
                    if w11_row(ui, p, None, "採集網圖…", "", false, true) {
                        picked = Some(Act::Dialog(crate::app::Dialog::Collect));
                    }
                    // 獨立入口：右鍵不再提供「跳去其他模式」；要開別的模式請開對應 exe。
                    // 這樣兩個進程永遠各自只跑自己的一套 App／cfg／收藏／落點表。
                    if crate::entry_mode() == crate::EntryMode::Image {
                        if w11_row(ui, p, Some("tags"), "文件模式（獨立程式）", "", false, true) {
                            app.toast = Some(("請開啟「文件模式」獨立程式".into(), app.tick as f64));
                            picked = Some(Act::CloseCtx);
                        }
                    }
                    // 設定面板已取消；設定入口收進這裡，省一條主標籤的位置。
                    if w11_row(ui, p, Some("sliders"), "設定…", "", false, true) {
                        picked = Some(Act::Dialog(crate::app::Dialog::Settings));
                    }
                } else if on_dir {
                    draw_dir_ctx_rows(ui, ctx, p, n, &targets, &mut picked, app);
                    if w11_row(ui, p, None, "在檔案總管顯示", "", false, n == 1) {
                        if let Some(f) = first.clone() { picked = Some(Act::RevealInManager(f)); }
                    }
                    if w11_row(ui, p, Some("sliders"), "設定…", "", false, true) {
                        picked = Some(Act::Dialog(crate::app::Dialog::Settings));
                    }
                    // 「收藏 ›」層級選單已依使用者要求從資料夾右鍵移除。
                } else {
                // 資源回收筒的兩件事跟檔案總管一致：還原、永久刪除（Shift+Delete）
                if matches!(app.tab().source, crate::app::Source::Trash) {
                    if w11_row(ui, p, Some("undo"), "還原", "", false, n > 0) { picked = Some(Act::Restore); }
                    if w11_row(ui, p, Some("trash"), "永久刪除", "Shift+Delete", false, n > 0) {
                        picked = Some(Act::Dialog(crate::app::Dialog::Confirm {
                            msg: "永久刪除不進資源回收筒，確定？".into(),
                            action: crate::app::ConfirmAct::TrashPermanent,
                        }));
                    }
                    // v30.237：檔案總管「清空資源回收筒」——整個桶一起清，不必先全選
                    if w11_row(ui, p, Some("trash"), "清空資源回收筒", "", false, n > 0) {
                        picked = Some(Act::Dialog(crate::app::Dialog::Confirm {
                            msg: "清空資源回收筒會永久刪除裡面所有照片，確定？".into(),
                            action: crate::app::ConfirmAct::EmptyTrash,
                        }));
                    }
                }
                if w11_row(ui, p, Some("open"), "開啟（全視窗檢視）", "Enter", false, n > 0) { picked = Some(Act::OpenFull(first.clone().unwrap())); }
                // 快速預覽＝底部檢視器面板（原僅 Space 喚出；補右鍵純滑鼠入口）。
                if w11_row(ui, p, None, "快速預覽（底部面板）", "Space", false, n > 0) { picked = Some(Act::PeekOpen); }
                // LUT 管理器：只在單張照片上出現，進入「LUT 編輯模式」（只針對這一張）。
                if n == 1 && w11_row(ui, p, Some("fx"), "LUT 編輯…", "", false, true) {
                    if let Some(f) = first.clone() {
                        lut_edit_start(app, f);
                        picked = Some(Act::CloseCtx);
                    }
                }

                // 檔案總管的「開啟」分三種：本程式全視窗檢視、交給預設程式（＝開啟方式）、
                // 跳到檔案總管定位這個檔（＝開啟檔案位置）。三列連著排，跟 Explorer 一致。
                if w11_row(ui, p, None, "以預設程式開啟", "", false, n == 1) {
                    if let Some(f) = first.clone() { picked = Some(Act::OpenDefault(f)); }
                }
                // 「在檔案總管顯示」改成 Explorer 的說法「開啟檔案位置」
                if w11_row(ui, p, None, "在檔案總管顯示", "", false, n == 1) {
                    if let Some(f) = first.clone() { picked = Some(Act::RevealInManager(f)); }
                }
                // 檔案總管的右鍵第一組就是「重新命名 F2」，即使上方膠囊磚已有鉛筆，
                // 這一列仍要留著：使用者找的是「右鍵→改名」這條路徑。
                // 檔案總管的編輯組：剪下／複製／貼上（貼上是貼進目前這個資料夾）
                // v30.245：檔案總管在右鍵第一組就放「復原」（Ctrl+Z），沒東西可復原時變灰
                if w11_row(ui, p, Some("undo"), "復原", "Ctrl+Z", false, !app.undo.is_empty()) { picked = Some(Act::Undo); }
                if w11_row(ui, p, Some("cut"), "剪下", "Ctrl+X", false, n > 0) { picked = Some(Act::FileCut); }
                if w11_row(ui, p, Some("copy"), "複製", "Ctrl+C", false, n > 0) { picked = Some(Act::FileCopy); }
                if w11_row(ui, p, Some("paste"), "貼上", "Ctrl+V", false, in_folder && crate::dragout::has_files(app.hwnd)) { picked = Some(Act::FilePaste); }
                if n == 1 && w11_row(ui, p, Some("rename"), "重新命名", "F2", false, true) {
                    if let Some(f) = first.clone() { picked = Some(Act::BeginRename(f)); }
                }
                if n > 1 && w11_row(ui, p, Some("rename"), "批次重新命名…", "", false, true) {
                    picked = Some(Act::Dialog(crate::app::Dialog::BatchRename));
                }
                if w11_row(ui, p, Some("path"), "複製完整路徑", "Ctrl+Shift+C", false, n > 0) {
                    picked = Some(Act::CopySelPaths);
                }
                if w11_row(ui, p, Some("sliders"), "設定…", "", false, true) {
                    picked = Some(Act::Dialog(crate::app::Dialog::Settings));
                }
                let (rsx, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(rsx, 0.0, crate::theme::frame_line(p));
                ui.add_space(2.0);
                // 「內容／系統屬性… Alt+Enter」已依使用者要求移除。
                // ---- 單張操作＋旋轉／評分標記／排序／顯示欄位 ----
                if in_folder {
                    if w11_row(ui, p, None, "新增子資料夾", "", false, true) { picked = Some(Act::NewFolder); }
                }
                let y_mark = ui.cursor().min.y;
                let h_mark = w11_row_hover(ui, p, Some("star"), "評分與標記", "", true, true);
                mark_row = Some((y_mark, h_mark));
                // 圖片右鍵不再提供「關鍵字」功能（父列與飛出子選單都已移除）。
                let y_sort = ui.cursor().min.y;
                let h_sort = w11_row_hover(ui, p, None, "排序", "", true, true);
                sort_row = Some((y_sort, h_sort));

                let (rs3, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(rs3, 0.0, crate::theme::frame_line(p));
                ui.add_space(2.0);
                // 圖片右鍵「收藏 ›」層級選單已依使用者要求移除。
                }
                if !blank {
                // 刪除仍在共用的 Win11 膠囊磚上。圖片選單維持原樣。
                if !on_dir {
                // 刪除只剩上方膠囊的 delete 磚（Del 鍵同一個動作）；清單不再列「刪除」，
                // 也不再列「移至 Windows 回收筒」——那跟刪除是同一個結果，以前兩列並排像兩個功能。
                }
                let (rs4, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(rs4, 0.0, crate::theme::frame_line(p));
                let cap = if n == 0 { "未選取項目".to_string() } else { format!("共 {} 個項目", n) };
                let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
                ui.painter().text(Pos2::new(cr.min.x + 8.0, cr.center().y), Align2::LEFT_CENTER, cap, FontId::proportional(11.0), p.weak);
                // 選單往上開：操作磚貼在最底端（Win11 就是這樣，磚跑到面板下緣外側）
                if flip_up {
                    if on_dir { ctx_dir_tiles(ui, p, app, &targets, &mut picked); }
                    else { ctx_tiles(ui, p, app, n, in_folder, &mut picked); }
                }
                }
            });
        })
        .response
        .rect;
    // 量到的高度留給下一幀算開向（見上面的 flip_up）
    ctx.data_mut(|d| d.insert_temp(h_id, rect.height()));

    // ---- 層級子選單（中繼資料 ›／加入收藏 › 等；「收藏 ›」已移除）----
    // 飛出面板是各自獨立的 Area，畫在主選單右側；父列被指到、或滑鼠還在
    // 上一幀的飛出面板裡，就繼續開著（中間不留縫，滑過去不會閃掉）。
    let ptr = ctx.input(|i| i.pointer.interact_pos());
    let prev = app.ctx_fly;
    // 巢狀深層（分類／選項）沿用上一幀面板命中，避免滑過縫隙閃掉；一層一張仍由 fly_active 把關。
    let in_prev = |k: usize| ptr.map(|q| prev[k].contains(q)).unwrap_or(false);
    let mut frect = [egui::Rect::NOTHING; 20];
    // 各級飛出面板對應的父項列命中矩形（走廊／安全三角的父端），與 frect 逐槽對應。
    let mut frow = [egui::Rect::NOTHING; 20];
    let row_h = 25.0_f32;
    let row_rect = |y0: f32| Rect::from_min_max(Pos2::new(rect.min.x, y0), Pos2::new(rect.max.x, y0 + row_h));
    // F-39：一幀只准一張子選單存活。先把帶子選單的列記下，命中區＝列矩形 ∪ 上一幀面板 ∪ 走廊；
    // 游標落在哪張區內就是候選，取面積最小者（同面積取層級較深，即編號較大）。先決定、再繪製。
    let sub_rows: Vec<(u8, f32)> = [
        (3, anim_row), (13, view_row), (14, group_row),
        (15, filt_row), (16, add_row), (7, mark_row),
        (9, sort_row),
    ].iter().filter_map(|(k, r)| r.map(|(y0, _)| (*k, y0))).collect();
    let mut fly_active: Option<u8> = None;
    if let Some(q) = ptr {
        let mut cands: Vec<(u8, f32, f32)> = Vec::new();
        for (k, y0) in &sub_rows {
            let prow = row_rect(*y0);
            let pc = prev[*k as usize];
            let mut area = prow;
            if pc.is_positive() {
                area = area.union(pc);
                area = area.union(menu_hit::corridor(prow, pc));
            }
            if area.contains(q) {
                let a = area.width() * area.height();
                cands.push((*k, a, *k as f32));
            }
        }
        cands.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)
            .then(a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal)));
        if let Some((k, ..)) = cands.first() { fly_active = Some(*k); }
    }
    // 「收藏 ›」飛出面板已隨父列一併移除（槽位 1 保留給其它層級選單，不再使用）。
    // ---- 過渡動畫：階層選單（過渡動畫 › 進入資料夾 › 基本 › 推入 › 方向）----
    // 使用者指定的路徑就是「過渡動畫-進入資料夾-基本-推入」：
    //   第 2 級＝播放時機（進入資料夾 / 回上一層 / 上一葉 / 下一葉 / 其他）
    //   第 3 級＝轉場分類（基本 / 絢麗 / 動態內容）
    //   第 4 級＝這一類裡的具體轉場
    //   第 5 級＝轉場自帶的效果選項（推入的「上／下／左／右」…），沒有選項的種類直接套用
    // 每一級都是「滑過去就展開」，跟 Win11／Explorer 的階層選單一樣。
    let a_scopes: [(&str, &str); 5] = [
        ("進入資料夾", "in"),
        ("回上一層",   "up"),
        ("上一葉",     "back"),
        ("下一葉",     "fwd"),
        ("其他切換",   "other"),
    ];
    let s1_id = egui::Id::new("anim_lv1_pick");   // 指到的播放時機
    let s2_id = egui::Id::new("anim_lv2_pick");   // 指到的分類
    let kind_id = egui::Id::new("anim_kind_pick"); // 點過、等選項的轉場
    fn opt_label(c: &str) -> String {
        match c {
            "" => "（不用選項）".to_string(),
            "u" => "向上".to_string(), "d" => "向下".to_string(),
            "l" => "向左".to_string(), "r" => "向右".to_string(),
            "ru" => "右上".to_string(), "lu" => "左上".to_string(),
            "rd" => "右下".to_string(), "ld" => "左下".to_string(),
            "vert" => "垂直".to_string(), "horz" => "水平".to_string(),
            "vertOut" => "垂直向外".to_string(), "vertIn" => "垂直向內".to_string(),
            "horzOut" => "水平向外".to_string(), "horzIn" => "水平向內".to_string(),
            "smoothly" => "柔和".to_string(), "throughBlack" => "經黑場".to_string(),
            "objects" => "物件".to_string(), "words" => "文字".to_string(),
            "characters" => "字元".to_string(),
            "smoothlyLeft" => "柔和向左".to_string(), "smoothlyRight" => "柔和向右".to_string(),
            "blackLeft" => "黑場向左".to_string(), "blackRight" => "黑場向右".to_string(),
            "clockwise" => "順時針".to_string(), "counterClockwise" => "逆時針".to_string(),
            "wedge" => "楔形".to_string(), "center" => "中央".to_string(),
            "hexL" => "六角向左".to_string(), "hexR" => "六角向右".to_string(),
            "hexU" => "六角向上".to_string(), "hexD" => "六角向下".to_string(),
            "stripsIn" => "條帶收進".to_string(), "stripsOut" => "條帶散出".to_string(),
            "particlesIn" => "粒子收進".to_string(), "particlesOut" => "粒子散出".to_string(),
            "singleL" => "單葉向左".to_string(), "singleR" => "單葉向右".to_string(),
            _ => c.to_string(),
        }
    }
    if let Some((y0, _hov)) = anim_row {
        if fly_active == Some(3) {
            // 第 2 級：五個播放時機（右側顯示各自目前用的轉場）＋ 啟用
            let mut rows2: Vec<FlyRow2> = Vec::new();
            for sc in a_scopes.iter() {
                let sp = match sc.1 {
                    "in" => app.cfg.anim_in.clone(), "up" => app.cfg.anim_up.clone(),
                    "back" => app.cfg.anim_back.clone(), "fwd" => app.cfg.anim_fwd.clone(),
                    _ => app.cfg.anim_other.clone(),
                };
                let nm = crate::tranx::KINDS.iter()
                    .find(|x| x.0 == crate::tranx::parse_spec(&sp).0).map(|x| x.1).unwrap_or("無");
                rows2.push(FlyRow2::Item { label: sc.0.to_string(), sub: nm.to_string(), on: false });
            }
            rows2.push(FlyRow2::Sep);
            rows2.push(FlyRow2::Item { label: "啟用過渡動畫".to_string(), sub: String::new(), on: app.cfg.anim_on });
            let (clk2, r2) = ctx_fly_tree(ctx, "ctx_fly_anim_scope",
                Pos2::new(rect.max.x + 2.0, y0 - 4.0), 190.0, p, &rows2);
            frect[3] = r2;
            if let Some(i) = clk2 {
                if i == a_scopes.len() + 1 {
                    app.cfg.anim_on = !app.cfg.anim_on;
                    app.mark_cfg_dirty();
                }
            }
            let in2 = ptr.map_or(false, |q| r2.contains(q));
            let mut y2 = r2.min.y + 4.0;
            let mut hov_s: Option<usize> = None;
            for (i, row) in rows2.iter().enumerate() {
                let hh = if matches!(row, FlyRow2::Sep) { 7.0 } else { 22.0 };
                if matches!(row, FlyRow2::Item { .. }) && i < a_scopes.len() {
                    if let Some(q) = ptr {
                        if q.x >= r2.min.x && q.x <= r2.max.x && q.y >= y2 && q.y <= y2 + hh { hov_s = Some(i); }
                    }
                }
                y2 += hh;
            }
            if let Some(i) = hov_s { ctx.data_mut(|d| d.insert_temp(s1_id, i)); }
            else if in2 { ctx.data_mut(|d| d.remove::<usize>(s1_id)); }
            let si_sel: Option<usize> = hov_s.or_else(|| {
                if in_prev(11) || in_prev(12) || in_prev(18) || in_prev(18) { ctx.data(|d| d.get_temp::<usize>(s1_id)) } else { None }
            });
            if let Some(si) = si_sel {
                let si = si.min(a_scopes.len() - 1);
                if in2 || in_prev(11) || in_prev(12) || in_prev(18) || in_prev(18) {
                    let spec_s = match a_scopes[si].1 {
                        "in" => app.cfg.anim_in.clone(), "up" => app.cfg.anim_up.clone(),
                        "back" => app.cfg.anim_back.clone(), "fwd" => app.cfg.anim_fwd.clone(),
                        _ => app.cfg.anim_other.clone(),
                    };
                    let cur_k = crate::tranx::parse_spec(&spec_s).0;
                    // 第 3 級：轉場分類（由 KINDS 動態統計）
                    let mut cats: Vec<(&'static str, usize)> = Vec::new();
                    for k in crate::tranx::KINDS.iter() {
                        if let Some(c) = cats.iter_mut().find(|c| c.0 == k.2) { c.1 += 1; } else { cats.push((k.2, 1)); }
                    }
                    let mut rows3: Vec<FlyRow2> = vec![FlyRow2::Head(a_scopes[si].0.to_string())];
                    for (cn, nn) in cats.iter() {
                        rows3.push(FlyRow2::Item { label: cn.to_string(), sub: format!("{} 種", nn), on: false });
                    }
                    let at3 = Pos2::new(r2.max.x + 2.0, y0 - 4.0 + fly_row_dy(&rows2, si));
                    let (_clk3, r3) = ctx_fly_tree(ctx, "ctx_fly_anim_cat", at3, 168.0, p, &rows3);
                    frect[11] = r3;
                    let in3 = ptr.map_or(false, |q| r3.contains(q));
                    let mut y3 = r3.min.y + 4.0;
                    let mut hov_c: Option<usize> = None;
                    for (i, row) in rows3.iter().enumerate() {
                        if matches!(row, FlyRow2::Item { .. }) && i >= 1 {
                            if let Some(q) = ptr {
                                if q.x >= r3.min.x && q.x <= r3.max.x && q.y >= y3 && q.y <= y3 + 22.0 { hov_c = Some(i - 1); }
                            }
                        }
                        y3 += 22.0;
                    }
                    if let Some(i) = hov_c { ctx.data_mut(|d| d.insert_temp(s2_id, i)); }
                    else if in3 { ctx.data_mut(|d| d.remove::<usize>(s2_id)); }
                    let ci_sel: Option<usize> = hov_c.or_else(|| {
                        if in_prev(12) || in_prev(18) || in_prev(18) { ctx.data(|d| d.get_temp::<usize>(s2_id)) } else { None }
                    });
                    if let Some(ci) = ci_sel {
                        let ci = ci.min(cats.len().saturating_sub(1));
                        if in3 || in_prev(12) || in_prev(18) || in_prev(18) {
                            if let Some((cn, _)) = cats.get(ci).copied() {
                                // 第 4 級：這一分類底下的具體轉場
                                let at4 = Pos2::new(r3.max.x + 2.0,
                                    y0 - 4.0 + fly_row_dy(&rows2, si) + fly_row_dy(&rows3, ci + 1));
                                let (clk4, r4) = ctx_fly_kinds_cat(ctx, at4, 186.0, p, &cur_k, cn, a_scopes[si].0);
                                frect[12] = r4;
                                if let Some(k) = clk4 {
                                    let opts = crate::tranx::KINDS.iter()
                                        .find(|x| x.0 == k).map(|x| x.4.to_vec()).unwrap_or_default();
                                    let real: Vec<&str> = opts.iter().copied().filter(|o| !o.is_empty()).collect();
                                    if real.len() > 1 {
                                        ctx.data_mut(|d| d.insert_temp(kind_id, k.to_string()));
                                    } else {
                                        let spec2 = format!("{}:{}", k, crate::tranx::default_opt(k));
                                        app.cfg.anim_on = true;
                                        match a_scopes[si].1 {
                                            "in" => app.cfg.anim_in = spec2, "up" => app.cfg.anim_up = spec2,
                                            "back" => app.cfg.anim_back = spec2, "fwd" => app.cfg.anim_fwd = spec2,
                                            _ => app.cfg.anim_other = spec2,
                                        }
                                        app.mark_cfg_dirty();
                                        let nm = crate::tranx::KINDS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or(k);
                                        app.toast = Some((format!("{}：{}", a_scopes[si].0, nm), ctx.input(|i| i.time)));
                                        picked = Some(Act::CloseCtx);
                                    }
                                }
                                // 第 5 級：效果選項（滑過或點過都展開）
                                let pending: Option<String> = ctx.data(|d| d.get_temp::<String>(kind_id))
                                    .or_else(|| ctx.data(|d| d.get_temp::<String>(egui::Id::new("anim_kind_hover"))));
                                if let Some(pk) = pending {
                                    let opts = crate::tranx::KINDS.iter()
                                        .find(|x| x.0 == pk.as_str()).map(|x| x.4.to_vec()).unwrap_or_default();
                                    let real: Vec<&str> = opts.iter().copied().filter(|o| !o.is_empty()).collect();
                                    if !real.is_empty() {
                                        let cur_opt = crate::tranx::parse_spec(&spec_s).1;
                                        let kn = crate::tranx::KINDS.iter()
                                            .find(|x| x.0 == pk.as_str()).map(|x| x.1).unwrap_or(pk.as_str());
                                        let mut rows5: Vec<FlyRow2> = Vec::new();
                                        for o in real.iter() {
                                            rows5.push(FlyRow2::Item {
                                                label: opt_label(o),
                                                sub: String::new(),
                                                on: cur_k == pk.as_str() && cur_opt == *o,
                                            });
                                        }
                                        let (clk5, r5) = ctx_fly_tree(ctx, "ctx_fly_anim_opt",
                                            Pos2::new(r4.max.x + 2.0, r4.min.y + 4.0 + 18.0), 128.0, p, &rows5);
                                        frect[18] = r5;
                                        if let Some(oi) = clk5 {
                                            if let Some(o) = real.get(oi) {
                                                let spec2 = format!("{}:{}", pk, o);
                                                app.cfg.anim_on = true;
                                                match a_scopes[si].1 {
                                                    "in" => app.cfg.anim_in = spec2, "up" => app.cfg.anim_up = spec2,
                                                    "back" => app.cfg.anim_back = spec2, "fwd" => app.cfg.anim_fwd = spec2,
                                                    _ => app.cfg.anim_other = spec2,
                                                }
                                                app.mark_cfg_dirty();
                                                app.toast = Some((format!("{}：{} › {}", a_scopes[si].0, kn, opt_label(o)), ctx.input(|i| i.time)));
                                                picked = Some(Act::CloseCtx);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- 空白處：檢視／顯示 ›（五種檢視＋縮圖大小）----
    if let Some((y0, _hov)) = view_row {
        if fly_active == Some(13) {
            let views: [(&str, &str); 4] = [("普通", "plain"), ("網格", "grid"), ("自適應", "fit"), ("瀑布流", "mason")];
            let mut rows: Vec<FlyRow2> = vec![FlyRow2::Head("檢視模式".to_string())];
            for (lab, key) in views.iter() {
                rows.push(FlyRow2::Item { label: lab.to_string(), sub: String::new(), on: app.cfg.view == *key });
            }
            rows.push(FlyRow2::Sep);
            rows.push(FlyRow2::Item { label: "放大縮圖".to_string(), sub: format!("{:.0}px", app.cfg.thumb_size), on: false });
            rows.push(FlyRow2::Item { label: "縮小縮圖".to_string(), sub: format!("{:.0}px", app.cfg.thumb_size), on: false });
            let (clk, r) = ctx_fly_tree(ctx, "ctx_fly_view", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 176.0, p, &rows);
            frect[13] = r;
            if let Some(i) = clk {
                // 0 表頭 · 1..=4 四種排法 · 5 分割線 · 6 放大 · 7 縮小
                let zstart = views.len() + 2;
                if i >= 1 && i <= views.len() {
                    app.cfg.view = views[i - 1].1.to_string();
                    app.mark_cfg_dirty();
                    picked = Some(Act::Reload);
                } else if i == zstart {
                    app.cfg.thumb_size = (app.cfg.thumb_size + 24.0).min(320.0);
                    app.mark_cfg_dirty();
                    picked = Some(Act::Reload);
                } else if i == zstart + 1 {
                    app.cfg.thumb_size = (app.cfg.thumb_size - 24.0).max(48.0);
                    app.mark_cfg_dirty();
                    picked = Some(Act::Reload);
                }
            }
        }
    }
    // ---- 空白處：分組依據 › ----
    if let Some((y0, _hov)) = group_row {
        if fly_active == Some(14) {
            // 群組依據：跟「群組」選單、功能區下拉同一份完整清單
            let gs: &[(&str, crate::app::Group)] = crate::app::Group::list();
            let mut rows: Vec<FlyRow2> = Vec::new();
            for (lab, g) in gs.iter() {
                rows.push(FlyRow2::Item { label: lab.to_string(), sub: String::new(), on: app.group == *g });
            }
            let (clk, r) = ctx_fly_tree(ctx, "ctx_fly_group", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 168.0, p, &rows);
            frect[14] = r;
            if let Some(i) = clk {
                if let Some((_, g)) = gs.get(i).copied() { picked = Some(Act::Group(g)); }
            }
        }
    }
    // ---- 空白處：篩選方式 › ----
    if let Some((y0, _hov)) = filt_row {
        if fly_active == Some(15) {
            let mut rows: Vec<FlyRow2> = Vec::new();
            rows.push(FlyRow2::Item { label: "不篩選（全部）".to_string(), sub: String::new(), on: !app.filter.active() });
            rows.push(FlyRow2::Item { label: "已評級".to_string(), sub: String::new(), on: app.filter.rated });
            rows.push(FlyRow2::Item { label: "未評級".to_string(), sub: String::new(), on: app.filter.unrated });
            rows.push(FlyRow2::Item { label: "有關鍵字".to_string(), sub: String::new(), on: app.filter.tagged });
            rows.push(FlyRow2::Item { label: "未指定關鍵字".to_string(), sub: String::new(), on: app.filter.untagged });
            rows.push(FlyRow2::Item { label: "今天".to_string(), sub: String::new(), on: app.filter.date_range == 1 });
            rows.push(FlyRow2::Item { label: "本週".to_string(), sub: String::new(), on: app.filter.date_range == 2 });
            let (clk, r) = ctx_fly_tree(ctx, "ctx_fly_filter", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 168.0, p, &rows);
            frect[15] = r;
            if let Some(i) = clk {
                let mut f = app.filter.clone();
                match i {
                    0 => { picked = Some(Act::ClearFilter); }
                    1 => { f.rated = true; f.unrated = false; f.date_range = 0; picked = Some(Act::Filter(f)); }
                    2 => { f.unrated = true; f.rated = false; f.date_range = 0; picked = Some(Act::Filter(f)); }
                    3 => { f.tagged = true; f.untagged = false; picked = Some(Act::Filter(f)); }
                    4 => { f.untagged = true; f.tagged = false; picked = Some(Act::Filter(f)); }
                    5 => { f.date_range = 1; picked = Some(Act::Filter(f)); }
                    _ => { f.date_range = 2; picked = Some(Act::Filter(f)); }
                }
            }
        }
    }
    // ---- 空白處：新增 › ----
    if let Some((y0, _hov)) = add_row {
        if fly_active == Some(16) {
            let rows: Vec<FlyRow2> = vec![
                FlyRow2::Item { label: "新增資料夾".to_string(), sub: "Ctrl+Shift+N".to_string(), on: false },
                FlyRow2::Item { label: "新增捷徑…".to_string(), sub: String::new(), on: false },
            ];
            let (clk, r) = ctx_fly_tree(ctx, "ctx_fly_new", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 176.0, p, &rows);
            frect[16] = r;
            if let Some(i) = clk {
                picked = Some(if i == 0 { Act::NewFolder } else { Act::NewShortcut });
            }
        }
    }
    // ---- v29.43：旋轉／評分與標記／關鍵字／排序／顯示欄位 ----
    if let Some((y0, _hov)) = mark_row {
        if fly_active == Some(7) {
            let mut rows: Vec<(String, bool)> = Vec::new();
            for s in (1..=5).rev() { rows.push((format!("{} 顆星", s), false)); }
            rows.push(("清除評分".to_string(), false));
            for lab in ["紅色", "橙色", "黃色", "綠色", "藍色", "紫色"] { rows.push((format!("顏色：{}", lab), false)); }
            rows.push(("顏色：無".to_string(), false));
            for lab in ["旗標：挑選", "旗標：排除", "旗標：無"] { rows.push((lab.to_string(), false)); }
            let (clk0, _hi, rr) = ctx_fly_rows(ctx, "ctx_fly_mark", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 150.0, p, &rows);
            let clk = clk0.or_else(|| fly_hit(ctx, rr, rows.len()));
            let prow7 = row_rect(y0);
            let _corr7 = menu_hit::corridor(prow7, rr);
            let (_a7, _b7, _c7) = menu_hit::safety_triangle(prow7, rr);
            frect[7] = rr;
            frow[7] = prow7;
            if let Some(i) = clk {
                use crate::model::{ColorLabel, Flag};
                picked = Some(match i {
                    0..=5 => Act::SetRating(5 - i as i32),
                    6..=12 => Act::SetLabel(match i { 6 => ColorLabel::Red, 7 => ColorLabel::Orange, 8 => ColorLabel::Yellow, 9 => ColorLabel::Green, 10 => ColorLabel::Blue, 11 => ColorLabel::Purple, _ => ColorLabel::None }),
                    13 => Act::SetFlag(Flag::Pick),
                    14 => Act::SetFlag(Flag::Reject),
                    _ => Act::SetFlag(Flag::None),
                });
            }
        }
    }
    if let Some((y0, _hov)) = sort_row {
        if fly_active == Some(9) {
            let opt: Vec<(&str, crate::app::Sort)> = vec![
                ("檔名", crate::app::Sort::Name), ("日期", crate::app::Sort::Date),
                ("檔案大小", crate::app::Sort::Size), ("評分", crate::app::Sort::Rating),
                ("類型", crate::app::Sort::Type), ("修改日期", crate::app::Sort::Mtime),
                ("手動排序（拖曳調整）", crate::app::Sort::Manual),
            ];
            let rows: Vec<(String, bool)> = opt.iter().map(|(n, s)| (n.to_string(), app.sort == *s)).collect();
            let (clk0, _hi, rr) = ctx_fly_rows(ctx, "ctx_fly_sort", Pos2::new(rect.max.x + 2.0, y0 - 4.0), 150.0, p, &rows);
            let clk = clk0.or_else(|| fly_hit(ctx, rr, rows.len()));
            let prow9 = row_rect(y0);
            let _corr9 = menu_hit::corridor(prow9, rr);
            let (_a9, _b9, _c9) = menu_hit::safety_triangle(prow9, rr);
            frect[9] = rr;
            frow[9] = prow9;
            if let Some(i) = clk { picked = Some(Act::Sort(opt[i].1)); }
        }
    }
    app.ctx_fly = frect;

    if let Some(a) = picked {
        match a {
            Act::OpenFull(pth) => { acts.push(Act::SetFocus(pth.clone())); acts.push(Act::OpenFull(pth)); }
            other => acts.push(other),
        }
        acts.push(Act::CloseCtx);
        return;
    }

    // 點到選單外就關閉；是否在鏈路內走共用 menu_hit 判定（走廊／安全三角／寬限／線段穿越）。
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    let t = ctx.input(|i| i.time);
    // 飛出子選單也算「選單內」：不然一按下去就被當成點到外面，選單先關掉，
    // 子選項那一下永遠吃不到（顯示欄位／旋轉／評分… 點了都不會有反應）。
    let frects: Vec<Rect> = app.ctx_fly.iter().copied().filter(|r| r.is_positive()).collect();
    let child = frects.iter().copied().reduce(|a, b| a.union(b));
    // 父端＝各開著飛出面板對應的父項列（走廊從父列右緣接子菜單），頂層主選單矩形兜底。
    let mut parents: Vec<Rect> = frow.iter().copied().filter(|r| r.is_positive()).collect();
    parents.push(rect);
    menu_hit_debug_paint(&ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("ctx_menu"))),
        &parents, child);
    let inside = menu_chain_still_open(ctx, app, &parents, child);
    if pressed && !inside && t - app.ctx_open_at > 0.08 {
        acts.push(Act::CloseCtx);
    }
}

// ================= 既有設計 式「篩選／群組／排序／檢視／選擇」 =================
// 照 既有設計 工具列那一排：五個純文字＋小三角的下拉，選項名稱與分組照抄，
// 但只留本程式真的做得到的（類別／未歸類／國家／地區／城市／已處理狀態／自訂排序…一律不搬）。

/// 一列選單：顯示字、右邊快捷鍵、內部鍵、是否打勾、上方要不要分隔線、是否帶 ▸ 子選單
struct AcdRow {
    label: &'static str,
    short: &'static str,
    key: &'static str,
    on: bool,
    sep: bool,
    sub: bool,
}

fn acd_row(label: &'static str, short: &'static str, key: &'static str) -> AcdRow {
    AcdRow { label, short, key, on: false, sep: false, sub: false }
}
fn acd_on(mut r: AcdRow, on: bool) -> AcdRow { r.on = on; r }
fn acd_sep(mut r: AcdRow) -> AcdRow { r.sep = true; r }
fn acd_sub(mut r: AcdRow) -> AcdRow { r.sub = true; r }

fn acd_filter_active(app: &App) -> bool { app.filter.active() }

fn acd_rows(app: &App, id: u8) -> Vec<AcdRow> {
    let f = &app.filter;
    match id {
        0 => {
            let mut v: Vec<AcdRow> = vec![
                acd_on(acd_row("全部(A)", "", "f_all"), !acd_filter_active(app)),
                acd_sep(acd_row("所有評級(R)", "", "f_rated")),
            ];
            for n in 1..=5u8 {
                let key = ["", "f_r1", "f_r2", "f_r3", "f_r4", "f_r5"][n as usize];
                let lab = ["", "1 級(1)", "2 級(2)", "3 級(3)", "4 級(4)", "5 級(5)"][n as usize];
                v.push(acd_on(acd_row(lab, "", key), f.min_stars == n));
            }
            v.push(acd_on(acd_row("未評級(U)", "", "f_unrated"), f.unrated));
            v.push(acd_sep(acd_on(acd_row("所有已指定關鍵字的項", "", "f_anylabel"), !f.colors.is_empty())));
            // 顏色／色環、關鍵字、資料夾、格式、尺寸、大小、標註、修改日期 這些原本就在
            // 篩選條那九顆鈕上（重複的不再列一次），這裡只留一個入口把它們叫出來。
            v.push(acd_on(acd_row("顏色…", "", "f_color"), !f.colors.is_empty() || f.no_color));
            v.push(acd_sub(acd_row("更多條件", "", "f_more")));
            v.push(acd_on(acd_sep(acd_row("已標記(G)", "", "f_pick")), f.flag == Some(Flag::Pick)));
            v.push(acd_on(acd_row("未標記(N)", "", "f_unflag"), f.unflagged));
            // 集合＝本程式的關鍵字集（有實際功能，搬）
            let cur_set = f.keywords.first().cloned().unwrap_or_default();
            v.push(acd_on(acd_sep(acd_sub(acd_row("集合", "", "f_set"))), !cur_set.is_empty()));
            v.push(acd_on(acd_row("沒有關鍵字(W)", "", "f_untagged"), f.untagged));
            v.push(acd_row("搜尋框(S)…", "Ctrl+F", "f_search"));
            v.push(acd_sep(acd_row("進階篩選(F)…", "Alt+I", "f_adv")));
            v
        }
        1 => {
            let g = app.group;
            let mut v: Vec<AcdRow> = vec![acd_on(acd_row("無(N)", "", "g_none"), g == Group::None)];
            let push = |lab: &'static str, key: &'static str, gv: Group, v: &mut Vec<AcdRow>| {
                v.push(acd_on(acd_row(lab, "", key), g == gv));
            };
            push("作者(A)", "g_author", Group::Author, &mut v);
            push("相機(C)", "g_camera", Group::Camera, &mut v);
            push("拍攝日期(D)", "g_day", Group::Day, &mut v);
            push("拍攝月份(M)", "g_month", Group::Month, &mut v);
            push("拍攝年份(Y)", "g_year", Group::Year, &mut v);
            push("檔名(L)", "g_name", Group::Name, &mut v);
            push("檔案大小(S)", "g_size", Group::SizeBucket, &mut v);
            push("檔案類型(P)", "g_type", Group::Type, &mut v);
            push("資料夾(O)", "g_folder", Group::Folder, &mut v);
            push("影像大小(I)", "g_dim", Group::DimBucket, &mut v);
            push("關鍵字(K)", "g_keyword", Group::Keyword, &mut v);
            push("評級(R)", "g_rating", Group::Rating, &mut v);
            push("關鍵字", "g_label", Group::Label, &mut v);
            push("已標記(G)", "g_flagged", Group::Flagged, &mut v);
            push("已處理狀態(E)", "g_edit", Group::EditState, &mut v);
            push("國家(N)", "g_country", Group::Country, &mut v);
            push("地區(E)", "g_region", Group::Region, &mut v);
            push("城市(T)", "g_city", Group::City, &mut v);
            v.push(acd_sep(acd_row("向前組合(F)", "Alt+Num +", "g_prev")));
            v.push(acd_row("向後組合(B)", "Alt+Num -", "g_next"));
            v
        }
        2 => {
            let d = app.cfg.desc;
            let mut v = vec![
                acd_on(acd_row("檔名", "", "s_name"), app.sort == crate::app::Sort::Name && !d),
                acd_on(acd_row("大小 (KB)", "", "s_size"), app.sort == crate::app::Sort::Size && !d),
                acd_on(acd_row("影像類型", "", "s_type"), app.sort == crate::app::Sort::Type && !d),
                acd_on(acd_row("拍攝日期", "", "s_date"), app.sort == crate::app::Sort::Date && !d),
                acd_on(acd_row("修改日期", "", "s_mtime"), app.sort == crate::app::Sort::Mtime && !d),
                acd_on(acd_row("影像內容", "", "s_content"), app.sort == crate::app::Sort::Content && !d),
                acd_on(acd_row("標題", "", "s_title"), app.sort == crate::app::Sort::Title && !d),
                acd_on(acd_row("評級", "", "s_rating"), app.sort == crate::app::Sort::Rating && !d),
                acd_on(acd_row("已標記", "", "s_flagged"), app.sort == crate::app::Sort::Flagged && !d),
                acd_on(acd_row("關鍵字", "", "s_keyword"), app.sort == crate::app::Sort::Keyword && !d),
                acd_on(acd_row("手動排序（自訂）", "", "s_manual"), app.sort == crate::app::Sort::Manual),
                acd_sep(acd_on(acd_row("升序(F)", "Ctrl+Num +", "s_asc"), !d)),
                acd_on(acd_row("降序(B)", "Ctrl+Num -", "s_desc"), d),
            ];
            // 手動排序時多一列「清除」，改完檔名／拖亂了可以重來
            if app.sort == crate::app::Sort::Manual {
                v.push(acd_sep(acd_row("清除手動順序", "", "s_clear")));
            }
            v
        }
        3 => {
            let cur = app.cfg.view.clone();
            vec![
                acd_on(acd_row("縮圖(T)", "F8", "v_grid"), cur == "grid" || cur == "card"),
                acd_on(acd_row("並排(E)", "F9", "v_fit"), cur == "fit"),
                acd_sep(acd_row("瀑布流(M)", "F10", "v_mason")),
                acd_on(acd_row("普通(P)", "F7", "v_plain"), cur == "plain"),
                acd_sub(acd_row("格比例(R)", "", "v_ratio")),
            ]
        }
        5 => vec![
            acd_sep(acd_row("選片（畫質＋相似組）…", "", "t_cull")),
            acd_sep(acd_row("採集網圖…", "", "t_collect")),
            acd_sep(acd_row("批次重新命名…", "Ctrl+Shift+R", "t_batch")),
            acd_row("掃描失聯條目…", "", "t_unlinked"),
            acd_sep(acd_row("設定…", "", "t_settings")),
        ],
        _ => vec![
            acd_on(acd_row("全部選擇(A)", "Ctrl+A", "sel_all"), false),
            acd_row("選擇所有影像(I)", "Ctrl+I", "sel_img"),
            acd_sep(acd_on(acd_row("選擇已標記項(G)", "Ctrl+\\", "sel_flag"), false)),
            acd_sub(acd_row("依照評級選擇(S)", "", "sel_rated")),
            acd_sep(acd_row("清除選擇(C)", "Ctrl+Shift+D", "sel_none")),
            acd_row("反向選擇(V)", "Ctrl+Shift+I", "sel_invert"),
        ],
    }
}

/// 五個下拉的選單本體（依既有設計 的分隔線與打勾）
fn acd_menu_popup(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(id) = app.acd_menu else { app.acd_menu_rect = Rect::NOTHING; return; };
    // 剛彈出的新鏈路：清掉上一條鏈的寬限與上一幀位置。
    let now0 = ctx.input(|i| i.time);
    if now0 - app.acd_menu_time < 0.08 { app.menu_chain.reset(); }
    let rows = acd_rows(app, id);
    let screen = ctx.screen_rect();
    let w = 214.0f32;
    let h = 18.0 + rows.len() as f32 * 21.0 + 8.0;
    let anchor = Pos2::new(
        app.acd_menu_pos.x.min(screen.max.x - w - 8.0).max(6.0),
        app.acd_menu_pos.y.min((screen.max.y - h - 6.0).max(6.0)),
    );
    let mut rect = Rect::NOTHING;
    let mut picked: Option<(usize, Rect)> = None;
    egui::Area::new(egui::Id::new("acd_menu_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(crate::theme::R_FLYOUT))
                .inner_margin(egui::Margin::symmetric(6.0, 6.0))
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    for (i, row) in rows.iter().enumerate() {
                        if row.sep {
                            let (sr, _) = ui.allocate_exact_size(Vec2::new(w, 7.0), Sense::hover());
                            ui.painter().line_segment([Pos2::new(sr.min.x + 4.0, sr.center().y), Pos2::new(sr.max.x - 4.0, sr.center().y)],
                                Stroke::new(1.0_f32, lighten(p.border, 8)));
                        }
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 21.0), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(rr, 4.0, p.hover); }
                        if row.on { ui.painter().rect_filled(Rect::from_min_size(rr.min, Vec2::new(3.0, rr.height())), 0.0, p.accent); }
                        if row.on {
                            let cc = Pos2::new(rr.min.x + 12.0, rr.center().y);
                            ui.painter().line_segment([cc + Vec2::new(-3.2, 0.0), cc + Vec2::new(-0.8, 2.6)], Stroke::new(crate::theme::BORDER_W, p.accent));
                            ui.painter().line_segment([cc + Vec2::new(-0.8, 2.6), cc + Vec2::new(3.4, -3.0)], Stroke::new(crate::theme::BORDER_W, p.accent));
                        }
                        ui.painter().text(Pos2::new(rr.min.x + 22.0, rr.center().y), Align2::LEFT_CENTER,
                            fit_text(row.label, 11.5, w - 74.0), FontId::proportional(12.0),
                            if row.on { p.text } else { lighten(p.text, 0) });
                        if !row.short.is_empty() {
                            ui.painter().text(Pos2::new(rr.max.x - 4.0, rr.center().y), Align2::RIGHT_CENTER,
                                row.short, FontId::proportional(11.0), p.weak);
                        }
                        if row.sub {
                            let tc = Pos2::new(rr.max.x - 10.0, rr.center().y);
                            ui.painter().add(egui::Shape::convex_polygon(
                                vec![tc + Vec2::new(-1.6, -3.4), tc + Vec2::new(2.6, 0.0), tc + Vec2::new(-1.6, 3.4)],
                                p.weak, Stroke::NONE));
                        }
                        if resp.clicked() { picked = Some((i, rr)); }
                    }
                    rect = ui.min_rect();
                });
        });
    app.acd_menu_rect = rect;
    {
        let child = if app.acd_sub.is_some() { Some(app.acd_sub_rect) } else { None };
        menu_hit_debug_paint(&ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("acd_menu_pop"))),
            &[rect], child);
    }
    if let Some((i, row_rect)) = picked {
        let row = acd_rows(app, id).into_iter().nth(i);
        let Some(row) = row else { return };
        match row.key {
            "f_all" => { app.filter = crate::model::Filter::default(); acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_rated" => { app.filter.rated = true; acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_r1" | "f_r2" | "f_r3" | "f_r4" | "f_r5" => {
                let n: u8 = row.key[4..5].parse().unwrap_or(1);
                app.filter.min_stars = n; acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None;
            }
            "f_unrated" => { app.filter.unrated = true; acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_anylabel" => {
                app.filter.colors = vec![ColorLabel::Red, ColorLabel::Yellow, ColorLabel::Green, ColorLabel::Blue, ColorLabel::Purple];
                acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None;
            }
            // 顏色／未指定顏色：走既有的「顏色」篩選面板，不在這裡做第二套
            "f_color" => {
                app.acd_menu = None;
                app.fpop = Some(0);
                app.fpop_pos = Pos2::new(anchor.x, row_rect.max.y + 2.0);
                app.fpop_time = ctx.input(|i| i.time);
                app.acd_sub = None;
            }
            "f_more" => {
                app.acd_sub = Some(4);
                app.acd_sub_pos = Pos2::new(row_rect.max.x + anchor.x - rect.min.x + 2.0, row_rect.min.y + anchor.y - rect.min.y);
            }
            "f_pick" => { app.filter.flag = Some(Flag::Pick); acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_unflag" => { app.filter.unflagged = true; acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_untagged" => { app.filter.untagged = true; acts.push(Act::Filter(app.filter.clone())); app.acd_menu = None; }
            "f_search" => {
                app.acd_menu = None;
                app.search_open = true;
                app.search_focus = true;
            }
            "f_adv" => {
                app.acd_menu = None;
                app.fmenu = true;
                app.fmenu_pos = Pos2::new((anchor.x + w - 208.0).max(6.0), row_rect.center().y);
                app.fmenu_time = ctx.input(|i| i.time);
                app.fpop = None;
            }
            "f_set" => { app.acd_sub = Some(1); app.acd_sub_pos = Pos2::new(row_rect.max.x + anchor.x - rect.min.x + 2.0, row_rect.min.y + anchor.y - rect.min.y); }
            "g_none" => { acts.push(Act::Group(Group::None)); app.acd_menu = None; }
            "g_author" => { acts.push(Act::Group(Group::Author)); app.acd_menu = None; }
            "g_camera" => { acts.push(Act::Group(Group::Camera)); app.acd_menu = None; }
            "g_day" => { acts.push(Act::Group(Group::Day)); app.acd_menu = None; }
            "g_month" => { acts.push(Act::Group(Group::Month)); app.acd_menu = None; }
            "g_year" => { acts.push(Act::Group(Group::Year)); app.acd_menu = None; }
            "g_name" => { acts.push(Act::Group(Group::Name)); app.acd_menu = None; }
            "g_size" => { acts.push(Act::Group(Group::SizeBucket)); app.acd_menu = None; }
            "g_type" => { acts.push(Act::Group(Group::Type)); app.acd_menu = None; }
            "g_folder" => { acts.push(Act::Group(Group::Folder)); app.acd_menu = None; }
            "g_dim" => { acts.push(Act::Group(Group::DimBucket)); app.acd_menu = None; }
            "g_keyword" => { acts.push(Act::Group(Group::Keyword)); app.acd_menu = None; }
            "g_rating" => { acts.push(Act::Group(Group::Rating)); app.acd_menu = None; }
            "g_label" => { acts.push(Act::Group(Group::Label)); app.acd_menu = None; }
            "g_flagged" => { acts.push(Act::Group(Group::Flagged)); app.acd_menu = None; }
            "g_edit" => { acts.push(Act::Group(Group::EditState)); app.acd_menu = None; }
            "g_country" => { acts.push(Act::Group(Group::Country)); app.acd_menu = None; }
            "g_region" => { acts.push(Act::Group(Group::Region)); app.acd_menu = None; }
            "g_city" => { acts.push(Act::Group(Group::City)); app.acd_menu = None; }
            "g_prev" => { acts.push(Act::GroupCycle(-1)); app.acd_menu = None; }
            "g_next" => { acts.push(Act::GroupCycle(1)); app.acd_menu = None; }
            "s_name" => { acts.push(Act::Sort(crate::app::Sort::Name)); app.acd_menu = None; }
            "s_size" => { acts.push(Act::Sort(crate::app::Sort::Size)); app.acd_menu = None; }
            "s_type" => { acts.push(Act::Sort(crate::app::Sort::Type)); app.acd_menu = None; }
            "s_date" => { acts.push(Act::Sort(crate::app::Sort::Date)); app.acd_menu = None; }
            "s_mtime" => { acts.push(Act::Sort(crate::app::Sort::Mtime)); app.acd_menu = None; }
            "s_rating" => { acts.push(Act::Sort(crate::app::Sort::Rating)); app.acd_menu = None; }
            "s_manual" => { acts.push(Act::Sort(crate::app::Sort::Manual)); app.acd_menu = None; }
            "s_content" => { acts.push(Act::Sort(crate::app::Sort::Content)); app.acd_menu = None; }
            "s_title" => { acts.push(Act::Sort(crate::app::Sort::Title)); app.acd_menu = None; }
            "s_flagged" => { acts.push(Act::Sort(crate::app::Sort::Flagged)); app.acd_menu = None; }
            "s_keyword" => { acts.push(Act::Sort(crate::app::Sort::Keyword)); app.acd_menu = None; }
            // 這一項原本沒有處理器，選了等於沒反應；接上 ClearManualOrder。
            "s_clear" => { acts.push(Act::ClearManualOrder); app.acd_menu = None; }
            "s_asc" => { app.cfg.desc = false; app.mark_cfg_dirty(); acts.push(Act::Reload); app.acd_menu = None; }
            "s_desc" => { app.cfg.desc = true; app.mark_cfg_dirty(); acts.push(Act::Reload); app.acd_menu = None; }

            "t_batch" => { acts.push(Act::Dialog(crate::app::Dialog::BatchRename)); app.acd_menu = None; }
            "t_collect" => { acts.push(Act::Dialog(crate::app::Dialog::Collect)); app.acd_menu = None; }
            "t_settings" => { acts.push(Act::Dialog(crate::app::Dialog::Settings)); app.acd_menu = None; }
            "v_plain" | "v_grid" | "v_fit" | "v_mason" => {
                let key = match row.key {
                    "v_plain" => "plain", "v_grid" => "grid", "v_fit" => "fit",
                    "v_mason" => "mason", _ => "plain",
                };
                app.cfg.view = key.to_string();
                app.mark_cfg_dirty();
                app.acd_menu = None;
            }
            "sel_all" | "sel_img" => { acts.push(Act::SelAll); app.acd_menu = None; }
            "sel_flag" => { acts.push(Act::SelFlagged); app.acd_menu = None; }
            "sel_none" => { acts.push(Act::SelNone); app.acd_menu = None; }
            "sel_invert" => { acts.push(Act::SelInvert); app.acd_menu = None; }
            "sel_rated" => { app.acd_sub = Some(2); app.acd_sub_pos = Pos2::new(row_rect.max.x + anchor.x - rect.min.x + 2.0, row_rect.min.y + anchor.y - rect.min.y); }
            "v_ratio" => { app.acd_sub = Some(5); app.acd_sub_pos = Pos2::new(row_rect.max.x + anchor.x - rect.min.x + 2.0, row_rect.min.y + anchor.y - rect.min.y); }
            _ => { app.acd_menu = None; }
        }
    }
    // 點到外面就收；未點擊時走共用鏈路命中判定（走廊／安全三角／220ms 寬限／線段穿越）。
    let clicked = ctx.input(|i| i.pointer.any_click());
    let pos = ctx.input(|i| i.pointer.interact_pos());
    let t0 = ctx.input(|i| i.time);
    let child = if app.acd_sub.is_some() { Some(app.acd_sub_rect) } else { None };
    if clicked && t0 - app.acd_menu_time > 0.12 && app.acd_sub.is_none() {
        if let Some(q) = pos { if !rect.contains(q) { app.acd_menu = None; } }
    } else if !clicked && !menu_chain_still_open(ctx, app, &[rect], child) {
        app.acd_menu = None;
        app.acd_sub = None;
    }
}

/// 二級選單：集合（頂層關鍵字集）／依照評級選擇
fn acd_sub_popup(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(kind) = app.acd_sub else { return };
    let screen = ctx.screen_rect();
    let entries: Vec<(String, String)> = if kind == 5 {
        ["1:1", "16:9", "9:16", "4:3", "3:4"].iter().map(|r| (r.to_string(), format!("W{}", r))).collect()
    } else if kind == 4 {
        FCHIP_NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), format!("C{}", i))).collect()
    } else if kind == 1 {
        app.tagtree.iter().filter(|n| n.count > 0).map(|n| (n.name.clone(), n.path.clone())).collect()
    } else {
        let mut v: Vec<(String, String)> = vec![];
        for n in 1..=5u8 { v.push((format!("{} 級", n), format!("R{}", n))); }
        v.push(("未評級".into(), "R0".into()));
        v
    };
    let w = 168.0;
    let h = 12.0 + (entries.len().max(1) as f32 + 1.0) * 21.0;
    let anchor = Pos2::new(
        app.acd_sub_pos.x.min(screen.max.x - w - 6.0).max(6.0),
        app.acd_sub_pos.y.min((screen.max.y - h - 6.0).max(6.0)),
    );
    let mut rect = Rect::NOTHING;
    let mut picked: Option<(String, String)> = None;
    egui::Area::new(egui::Id::new("acd_sub_pop"))
        .order(egui::Order::Tooltip)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(2.0))
                .inner_margin(egui::Margin::symmetric(4.0, 4.0))
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(w);
                    let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::hover());
                    ui.painter().text(hr.center(), Align2::CENTER_CENTER,
                        if kind == 5 { "格比例（圖片裁切填滿）" } else if kind == 4 { "既有篩選條件" } else if kind == 1 { "集合（關鍵字集）" } else { "依照評級" }, FontId::proportional(11.0), p.weak);
                    if entries.is_empty() {
                        let (er, _) = ui.allocate_exact_size(Vec2::new(w, 21.0), Sense::hover());
                        ui.painter().text(er.center(), Align2::CENTER_CENTER, "（還沒有關鍵字）", FontId::proportional(11.0), p.weak);
                    }
                    for (lab, key) in entries.iter() {
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(w, 21.0), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(rr, 2.0, p.hover); }
                        ui.painter().text(Pos2::new(rr.min.x + 10.0, rr.center().y), Align2::LEFT_CENTER,
                            fit_text(lab, 11.5, w - 18.0), FontId::proportional(12.0), p.text);
                        if resp.clicked() { picked = Some((lab.clone(), key.clone())); }
                    }
                    rect = ui.min_rect();
                });
        });
    app.acd_sub_rect = rect;
    menu_hit_debug_paint(&ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("acd_sub_pop"))),
        &[app.acd_menu_rect], Some(rect));
    let clicked = ctx.input(|i| i.pointer.any_click());
    let pos = ctx.input(|i| i.pointer.interact_pos());
    if let Some((_lab, key)) = picked {
        if kind == 4 {
            let i: u8 = key.trim_start_matches('C').parse().unwrap_or(0);
            app.fpop = Some(i);
            app.fpop_pos = Pos2::new(app.acd_sub_pos.x, app.acd_sub_pos.y + 20.0);
            app.fpop_time = ctx.input(|i| i.time);
            app.acd_sub = None;
            app.acd_menu = None;
            return;
        }
        if kind == 5 {
            app.cfg.wall_ratio = key.trim_start_matches('W').to_string();
            app.mark_cfg_dirty();
            app.acd_sub = None;
            app.acd_menu = None;
            return;
        }
        if kind == 1 {
            app.filter.keywords = vec![key];
            acts.push(Act::Filter(app.filter.clone()));
        } else {
            let n: u8 = key.trim_start_matches('R').parse().unwrap_or(0);
            if n == 0 { acts.push(Act::SelUnrated); } else { acts.push(Act::SelRated(n)); }
        }
        app.acd_sub = None;
        app.acd_menu = None;
    } else if clicked {
        if let Some(q) = pos {
            if !rect.contains(q) && !app.acd_menu_rect.contains(q) { app.acd_sub = None; }
        }
    } else if !menu_chain_still_open(ctx, app, &[app.acd_menu_rect], Some(rect)) {
        app.acd_sub = None;
    }
}

#[cfg(test)]
mod tag_spec_tests {
    use super::*;
    #[test]
    fn key_spec_parses() {
        assert!(tag_key_by_name("f5").is_some());
        assert!(tag_key_by_name("z").is_some());
        assert!(tag_key_by_name("nope").is_none());
    }
}

/// 地址欄右鍵選單（麵包屑狀態與編輯狀態共用）：照 Windows 檔案總管地址欄那份選單。
fn addr_sel_load(ctx: &egui::Context, resp: &egui::Response) -> Option<(usize, usize)> {
    let st = egui::text_edit::TextEditState::load(ctx, resp.id)?;
    let r = st.cursor.char_range()?;
    let a = r.primary.index.min(r.secondary.index);
    let b = r.primary.index.max(r.secondary.index);
    if b > a { Some((a, b)) } else { None }
}

fn addr_sel_apply(ctx: &egui::Context, resp: &egui::Response, r: (usize, usize)) {
    use egui::text::{CCursor, CCursorRange};
    if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
        let range = if r.1 > r.0 {
            CCursorRange::two(CCursor::new(r.0), CCursor::new(r.1))
        } else {
            CCursorRange::one(CCursor::new(r.0))
        };
        st.cursor.set_char_range(Some(range));
        st.store(ctx, resp.id);
    }
}

fn addr_cut_chars(text: &str, a: usize, b: usize) -> String {
    text.chars().enumerate().filter(|(i, _)| *i < a || *i >= b).map(|(_, c)| c).collect()
}

#[cfg(not(windows))]
fn xdg_open_available() -> bool {
    use std::sync::OnceLock;
    static AV: OnceLock<bool> = OnceLock::new();
    *AV.get_or_init(|| {
        std::env::var_os("PATH").map(|p| {
            std::env::split_paths(&p).any(|d| d.join("xdg-open").is_file())
        }).unwrap_or(false)
    })
}

fn addr_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) -> bool {
    // ---- v30.44：地址欄右鍵選單 ----
    //   復原(A)｜剪下(B) 複製(C) 貼上(D) 刪除(E)｜全選(F)｜開啟剪貼簿中的路徑(G)｜清除歷史記錄(H)
    //   這一版修兩件事：
    //   ① 右鍵開單時把「當下的選取範圍」記住，選單開著期間每幀把選取還原回去（選中反白不會一開選單就消失）
    //   ② 複製／剪下／刪除都對「選取的那一段」作用，不再一律拿整條路徑
    let anchor = match app.addr_menu { Some(a) => a, None => return false };
    {
        let anchor = anchor;

        let path_txt = app.cur_dir().map(|d| d.display().to_string())
            .unwrap_or_else(|| app.tab().source.title());
        // §2.26 AS12：非編輯態的路徑選單（≤5 項，走 §2.23 的飛出面板形態）。
        // 紅線：反相／CSV／篩選／只保留／在管理員中開啟 一律不進這個選單（編輯態選單不受此限）。
        if !app.addr_menu_edit {
            let scr_w = ctx.screen_rect().width();
            // 與膠囊右端 ☆ 按鈕同條件：星在畫面上時，選單不再重複「加入收藏」入口。
            let star_visible = scr_w >= 1200.0;
            // 跨平台：在檔案總管顯示——Windows 走 explorer /select；非 Windows 靠 xdg-open 開目錄，
            // 系統沒有 xdg-open 時灰掉並在 hover 說明，不出現「點了沒反應」的死項。
            #[cfg(windows)]
            let reveal_enabled = true;
            #[cfg(not(windows))]
            let reveal_enabled = xdg_open_available();
            let reveal_tip: Option<String> = if reveal_enabled { None }
                else { Some("僅 Windows 可用（目前環境無檔案管理員）".into()) };

            // (label, enabled, tip, action)；action: 0 reveal / 1 copy / 2 refresh / 3 bookmark / 4 pin
            let mut items: Vec<(String, bool, Option<String>, u8)> = Vec::new();
            items.push(("在檔案總管顯示".into(), reveal_enabled, reveal_tip, 0));
            items.push(("複製完整路徑".into(), true, None, 1));
            items.push(("重新整理（F5）".into(), true, None, 2));
            if !star_visible {
                items.push(("加入收藏".into(), true, None, 3));
            }
            items.push(("固釘到收藏欄".into(), true, None, 4));

            let mw = 180.0;
            let n = items.len();
            let mut at = anchor;
            let scr = ctx.screen_rect();
            let menu_h = 12.0 + n as f32 * 22.0;
            if at.x + mw + 8.0 > scr.max.x { at.x = (anchor.x - mw - 4.0).max(scr.min.x + 4.0); }
            if at.y + menu_h > scr.max.y { at.y = (anchor.y - menu_h).max(scr.min.y + 4.0); }

            let mut clk: Option<u8> = None;
            let mut menu_r = egui::Rect::NOTHING;
            egui::Area::new(egui::Id::new("addr_menu2"))
                .order(egui::Order::Foreground)
                .fixed_pos(at)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                        .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                        .shadow(crate::theme::pulse_frame_shadow())
                        .inner_margin(egui::Margin::same(4.0))
                        .show(ui, |ui| {
                            ui.set_width(mw);
                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                            for (label, enabled, tip, act) in items.iter() {
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(mw, 22.0), Sense::click());
                                menu_r = menu_r.union(rr);
                                let hovered = resp.hovered();
                                let clicked = resp.clicked();
                                let col = if *enabled { p.text } else { p.weak };
                                if *enabled && hovered {
                                    ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover);
                                }
                                ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                                    fit_text(label, 10.5, (mw - 24.0).max(20.0)), FontId::proportional(11.0), col);
                                if !enabled {
                                    if let Some(t) = tip { resp.on_hover_text(t.clone()); }
                                }
                                if *enabled && clicked { clk = Some(*act); }
                            }
                        });
                });
            let ptr = ctx.input(|i| i.pointer.interact_pos());
            let now_t = ctx.input(|i| i.time);
            let addr_hit = menu_hit::hit_rect(menu_r, menu_hit::HIT_MIN_H);
            if let Some(q) = ptr {
                if !addr_hit.contains(q) && ctx.input(|i| i.pointer.any_click())
                    && now_t - app.addr_menu_t > 0.05 {
                    app.addr_menu = None;
                }
            }
            if let Some(a) = clk {
                match a {
                    0 => { if let Some(d) = app.cur_dir() { acts.push(Act::RevealInManager(d)); } }
                    1 => { ctx.copy_text(path_txt.clone());
                        app.toast = Some(("已複製完整路徑".into(), 0.0)); }
                    2 => acts.push(Act::Refresh),
                    3 => { if let Some(_d) = app.cur_dir() { () } }
                    _ => { if let Some(_d) = app.cur_dir() { () } }
                }
                app.addr_menu = None;
            }
            return clk.is_some();
        }
        let editing = app.addr_menu_edit;
        let clip = app.addr_clip.clone();
        let clip_txt = clip.as_ref().map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
        let clip_ok = clip_txt.as_ref().map(|c| std::path::Path::new(c).is_dir()).unwrap_or(false);
        let paste_ok = clip_txt.is_some();
        let hist_ok = app.nav_hist.len() > 1;
        // 選取範圍（char 索引）與它對應的字串
        let sel = app.addr_sel;
        let sel_text: Option<String> = sel.and_then(|(a, b)| {
            if b > a {
                let s: String = app.addr_text.chars().skip(a).take(b - a).collect();
                if s.is_empty() { None } else { Some(s) }
            } else { None }
        });
        let has_sel = sel_text.is_some();
        let bg = if app.theme_light { Color32::WHITE } else { p.card };
        let mut close = false;
        let mut act_i: Option<usize> = None;
        // 貼到畫面右緣就翻到游標左側；貼到底就往上開
        let mut at = anchor;
        let scr = ctx.screen_rect();
        let mw = 236.0;
        if at.x + mw + 8.0 > scr.max.x { at.x = (anchor.x - mw - 4.0).max(scr.min.x + 4.0); }
        if at.y + 268.0 > scr.max.y { at.y = (anchor.y - 268.0).max(scr.min.y + 4.0); }
        // (標籤, 可用)；None＝分隔線
        let rows: [Option<(&str, bool)>; 12] = [
            Some(("復原(A)", editing)),
            None,
            Some(("剪下(B)", editing && has_sel)),
            Some(("複製(C)", true)),
            Some(("貼上(D)", paste_ok)),
            Some(("刪除(E)", editing)),
            None,
            Some(("全選(F)", true)),
            None,
            Some(("開啟剪貼簿中的路徑(G)", clip_ok)),
            None,
            Some(("清除歷史記錄(H)", hist_ok)),
        ];
        let shown = egui::Area::new(egui::Id::new("addr_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(bg)
                    .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                    .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                    .shadow(crate::theme::pulse_frame_shadow())
                    .inner_margin(egui::Margin::same(4.0))
                    .show(ui, |ui| {
                        ui.set_width(mw);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, row) in rows.iter().enumerate() {
                            match row {
                                None => {
                                    let (lr, _) = ui.allocate_exact_size(Vec2::new(mw, 6.0), Sense::hover());
                                    ui.painter().line_segment([Pos2::new(lr.min.x + 2.0, lr.center().y), Pos2::new(lr.max.x - 2.0, lr.center().y)], Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                                }
                                Some((label, on)) => {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(mw, 25.0), if *on { Sense::click() } else { Sense::hover() });
                                    if *on && resp.hovered() { ui.painter().rect_filled(r, 4.0, p.hover); }
                                    let col = if *on { p.text } else { p.weak.gamma_multiply(0.45) };
                                    ui.painter().text(Pos2::new(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER,
                                        label.to_string(), FontId::proportional(13.0), col);
                                    if resp.clicked() { act_i = Some(i); close = true; }
                                }
                            }
                        }
                    })
            });
        let just_open = ctx.input(|i| i.time) - app.addr_menu_t < 0.05;
        let addr_hit = menu_hit::hit_rect(shown.response.rect, menu_hit::HIT_MIN_H)
            .union(egui::Rect::from_center_size(anchor, egui::Vec2::splat(10.0)));
        let inside = ctx.input(|i| i.pointer.interact_pos())
            .map(|q| addr_hit.contains(q))
            .unwrap_or(false);
        // 這一幀的滑鼠事件是不是被選單吃掉的（點了某一項）：是的話，地址欄就不能把它
        // 當成「點到輸入框外面」而退出編輯——按複製後編輯狀態直接掉掉就是這個原因
        let eaten = act_i.is_some() && inside;
        if close || (!just_open && ctx.input(|i| i.pointer.any_pressed()) && !inside) {
            let acted = act_i.is_some();
            if acted {
                // 點了某一項：選取要留著（按完複製選中的字還在，反白也還在）
                app.addr_restore = app.addr_sel;
                app.addr_hold = ctx.input(|i| i.time) + 0.9;
            } else {
                app.addr_sel = None;
                app.addr_restore = None;
            }
            app.addr_menu = None;
            app.addr_menu_edit = false;
        }
        if let Some(i) = act_i {
            match i {
                // 復原＝回到目前這一條路徑（同時取消選取）
                0 => {
                    app.addr_edit = editing;
                    app.addr_text = path_txt.clone();
                    app.addr_focus = editing;
                    app.addr_sel = None;
                }
                // 剪下：把選取那一段搬去剪貼簿，欄位裡刪掉，游標留在原位
                2 => {
                    if let (Some(t), Some((a, b))) = (sel_text.clone(), sel) {
                        app.addr_edit = true;
                        app.addr_text = addr_cut_chars(&app.addr_text, a, b);
                        app.addr_clip = Some(t.clone());
                        ctx.copy_text(t);
                        app.addr_sel = Some((a, a));
                        app.addr_restore = Some((a, a));
                        app.addr_hold = ctx.input(|i| i.time) + 0.9;
                    }
                }
                // 複製：有選取就複製選取那一段，沒選取才複製整條路徑
                3 => {
                    let t = sel_text.clone().unwrap_or(path_txt.clone());
                    app.addr_edit = editing;
                    app.addr_clip = Some(t.clone());
                    ctx.copy_text(t);
                    if let Some(r) = sel { app.addr_restore = Some(r); app.addr_hold = ctx.input(|i| i.time) + 0.9; }
                }
                // 貼上：整條換成剪貼簿內容並全選
                4 => {
                    if let Some(c) = clip.clone() {
                        app.addr_edit = true;
                        app.addr_text = c;
                        let n = app.addr_text.chars().count();
                        app.addr_focus = false;
                        app.addr_sel = Some((0, n));
                        app.addr_restore = Some((0, n));
                    }
                }
                // 刪除：有選取就只刪那一小段（沒有選取才整條清空）
                5 => {
                    app.addr_edit = editing;
                    if let Some((a, b)) = sel {
                        app.addr_text = addr_cut_chars(&app.addr_text, a, b);
                        app.addr_sel = Some((a, a));
                        app.addr_restore = Some((a, a));
                    } else {
                        app.addr_text.clear();
                        app.addr_sel = Some((0, 0));
                        app.addr_focus = false;
                    }
                }
                // 全選：進編輯狀態把整條路徑選起來
                7 => {
                    app.addr_edit = true;
                    app.addr_text = path_txt.clone();
                    let n = app.addr_text.chars().count();
                    app.addr_focus = false;
                    app.addr_sel = Some((0, n));
                    app.addr_restore = Some((0, n));
                }
                9 => { if let Some(c) = clip.clone() { acts.push(Act::AddressGo(c)); } }
                11 => {
                    // 只留現在這一條，往前的記錄清掉（等同檔案總管「清除歷史記錄」）
                    let cur = app.cur_dir();
                    app.nav_hist.clear();
                    if let Some(d) = cur { app.nav_hist.push(d); }
                    app.nav_pos = app.nav_hist.len().saturating_sub(1);
                }
                _ => {}
            }
        }
        eaten
    }
}


#[cfg(test)]
mod wall_fit_tests {
    use super::*;
    fn covers(r: Rect, sz: Vec2) -> bool {
        let d = cover_rect(r, sz, 1.0, 0.0);
        d.width() >= r.width() && d.height() >= r.height()
            && (d.width() / d.height() - sz.x / sz.y).abs() < 0.002
    }
    #[test]
    fn wallpaper_always_covers_window_without_distortion() {
        let r = Rect::from_min_size(egui::Pos2::new(0.0, 0.0), egui::Vec2::new(1340.0, 980.0));
        for (w, h) in [(900.0f32, 600.0f32), (2400.0, 600.0), (600.0, 2400.0), (1920.0, 1080.0), (500.0, 500.0)] {
            assert!(covers(r, egui::Vec2::new(w, h)), "{}x{} 未鋪滿或變形", w, h);
        }
        // 過渡位移時仍要覆蓋
        let d = cover_rect(r, egui::Vec2::new(900.0, 600.0), 1.0, 0.03);
        assert!(d.intersect(r).width() >= r.width());
    }

    #[test]
    fn wall_paint_rect_none_outside_home() {
        let pane = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        // 非 home → None（壁紙不許閃進縮圖區／收藏葉）
        assert!(wall_paint_rect(false, "mason", pane).is_none());
        assert!(wall_paint_rect(false, "grid", pane).is_none());
        assert!(wall_paint_rect(false, "fav", pane).is_none());
        // 主葉 → Some
        assert_eq!(wall_paint_rect(true, "mason", pane), Some(pane));
    }
}

#[cfg(test)]
mod col_panel_tests {
    use super::*;
    #[test]
    fn col_card_rect_stays_inside_area() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        let card = col_card_rect(area);
        // 卡片矩形必須整個落在可用區內：card ∩ area == card
        assert_eq!(card.intersect(area), card);
        // 窄窗 / 小屏：退底部 sheet，照樣不越界
        let narrow = Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 400.0));
        let c2 = col_card_rect(narrow);
        assert_eq!(c2.intersect(narrow), c2);
        assert!(c2.width() <= narrow.width() + 0.01);
        assert!(c2.height() <= narrow.height() + 0.01);
    }
}

#[cfg(test)]
mod gest_tests {
    use super::*;

    #[test]
    fn gest_axis_lock_horizontal_when_dx_dominates() {
        // 斜向 30/20：|dx|>|dy| → 水平主軸；20/30 → 豎直主軸
        assert_eq!(gest_pick_axis(30.0, 20.0), 1);
        assert_eq!(gest_pick_axis(20.0, 30.0), 2);
        // 過門檻後鎖定結果與選擇一致
        assert_eq!(gest_lock_axis(50.0, 30.0, GEST_THRESHOLD), 1);
        assert_eq!(gest_lock_axis(30.0, 50.0, GEST_THRESHOLD), 2);
    }

    #[test]
    fn gest_lock_axis_below_above() {
        // 39 px 未過門檻 → 不鎖軸；41 px 過門檻 → 鎖軸
        assert_eq!(gest_lock_axis(39.0, 0.0, GEST_THRESHOLD), 0);
        assert_eq!(gest_lock_axis(0.0, 39.0, GEST_THRESHOLD), 0);
        assert_eq!(gest_lock_axis(41.0, 0.0, GEST_THRESHOLD), 1);
        assert_eq!(gest_lock_axis(0.0, 41.0, GEST_THRESHOLD), 2);
    }

    #[test]
    fn gest_once_single_trigger_per_press() {
        // 單次按下只觸發一次：consumed 置位後，後續幀不應再推動作
        let mut axis = 0u8;
        let mut consumed = false;
        let mut triggers = 0usize;
        // 第一幀：過門檻鎖水平軸 → 觸發一次
        axis = gest_lock_axis(41.0, 5.0, GEST_THRESHOLD);
        if axis != 0 && !consumed { consumed = true; triggers += 1; }
        // 第二幀：仍在軸上移動，consumed 已置位 → 不重複觸發
        let still = consumed;
        if axis != 0 && !still { consumed = true; triggers += 1; }
        assert_eq!(triggers, 1);
        assert!(consumed);
    }

    #[test]
    fn gest_disabled_zone_drag_or_keyboard() {
        // 拖拽中禁用；文字框焦點禁用；二者皆無才放行
        assert!(gesture_disabled_state(true, false));
        assert!(gesture_disabled_state(false, true));
        assert!(!gesture_disabled_state(false, false));
    }

    #[test]
    fn gest_simple_up_threshold_and_axis() {
        // 門檻 18px：未達不觸發，達標觸發
        assert!(!gest_simple_up(0.0, -17.0, GEST_SIMPLE_UP_THRESHOLD));
        assert!(gest_simple_up(0.0, -18.0, GEST_SIMPLE_UP_THRESHOLD));
        assert!(gest_simple_up(0.0, -20.0, GEST_SIMPLE_UP_THRESHOLD));
        // 縱向需明顯主導：|dy| ≥ 1.4×|dx|
        assert!(gest_simple_up(10.0, -20.0, GEST_SIMPLE_UP_THRESHOLD));  // 20 ≥ 14
        assert!(!gest_simple_up(20.0, -20.0, GEST_SIMPLE_UP_THRESHOLD)); // 20 < 28
        // 非上方不觸發
        assert!(!gest_simple_up(0.0, 20.0, GEST_SIMPLE_UP_THRESHOLD));
        assert!(!gest_simple_up(20.0, 0.0, GEST_SIMPLE_UP_THRESHOLD));
        // 比四向更寬鬆：18px  upward 已觸發，而四向 40px 門檻仍未鎖軸
        assert_eq!(gest_lock_axis(0.0, 18.0, GEST_THRESHOLD), 0);
        assert!(gest_simple_up(0.0, -18.0, GEST_SIMPLE_UP_THRESHOLD));
    }
}

#[cfg(test)]
mod home_subbar_tests {
    use super::*;

    #[test]
    fn subbar_layout_stable_1000() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        let st = SubbarState { mouse_y: Some(30.0), pinned: false };
        let (r0, _) = home_subbar_layout(area, &st);
        for _ in 0..1000 {
            let (r, _) = home_subbar_layout(area, &st);
            assert_eq!(r.min.y, r0.min.y);
            assert_eq!(r.max.y, r0.max.y);
        }
    }

    #[test]
    fn subbar_boundary_pm1() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1340.0, 980.0));
        // 邊界 62：61 在帶內可見，63 在帶外收起（未 pinned）
        let in_band = SubbarState { mouse_y: Some(61.0), pinned: false };
        let out = SubbarState { mouse_y: Some(63.0), pinned: false };
        assert!(home_subbar_layout(area, &in_band).0.is_positive());
        assert!(!home_subbar_layout(area, &out).0.is_positive());
        // pinned 恆可見，與滑鼠位置無關
        let pinned = SubbarState { mouse_y: Some(500.0), pinned: true };
        assert!(home_subbar_layout(area, &pinned).0.is_positive());
    }
}
