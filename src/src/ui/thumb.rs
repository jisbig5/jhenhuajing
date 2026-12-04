// 資料夾樹節點／標籤視圖（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）








/// 手繪「關鍵字」圖示（吊牌形狀）
fn tag_glyph(painter: &egui::Painter, c: Pos2, color: Color32) {
    let w = 13.0;
    let h = 10.0;
    let body = Rect::from_center_size(c + Vec2::new(1.0, 0.0), Vec2::new(w, h));
    painter.rect_filled(body, 3.0, color.gamma_multiply(0.9));
    // 吊牌的三角頭
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(body.min.x - 4.0, c.y), Pos2::new(body.min.x + 1.0, c.y - 4.5), Pos2::new(body.min.x + 1.0, c.y + 4.5)],
        color,
        Stroke::NONE,
    ));
    painter.circle_filled(Pos2::new(body.min.x + 4.0, c.y), 1.6, Color32::from_white_alpha(230));
}

/// 左側「更多」小選單
fn draw_tag_more(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    if !app.tag_more_menu { return; }
    let anchor = egui::Pos2::new(30.0, 700.0);
    let mut pick: Option<&str> = None;
    egui::Area::new(egui::Id::new("tag_more_menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            egui::Frame::none().fill(p.card).stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p))).rounding(egui::Rounding::same(crate::theme::R_CONTROL))
                .shadow(crate::theme::pulse_frame_shadow())
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.set_width(200.0);
                    for it in ["移除選取照片的所有關鍵字", "從關鍵字目錄重新整理"] {
                        if ctx_row(ui, p, it, true) { pick = Some(it); }
                    }
                });
        });
    if let Some(it) = pick {
        match it {
            "移除選取照片的所有關鍵字" => { acts.push(Act::ClearTags); }
            _ => { acts.push(Act::Filter(app.filter.clone())); }
        }
        acts.push(Act::TagMore(false));
    } else if ctx.input(|i| i.pointer.any_pressed()) {
        let inside = ctx.input(|i| i.pointer.interact_pos()).map(|q| q.x < 240.0 && q.y > 640.0).unwrap_or(false);
        if !inside { acts.push(Act::TagMore(false)); }
    }
}


/// 關鍵字圖示：全部自繪（字型缺這些符號，用字形會變豆腐塊）
fn draw_tag_sym(painter: &egui::Painter, c: Pos2, kind: &str, color: Color32) {
    match kind {
        "star" => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 6.0 } else { 2.6 };
                pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        "heart" => {
            painter.circle_filled(Pos2::new(c.x - 3.0, c.y - 2.0), 3.6, color);
            painter.circle_filled(Pos2::new(c.x + 3.0, c.y - 2.0), 3.6, color);
            painter.add(egui::Shape::convex_polygon(
                vec![Pos2::new(c.x - 6.3, c.y - 0.6), Pos2::new(c.x + 6.3, c.y - 0.6), Pos2::new(c.x, c.y + 6.4)],
                color, Stroke::NONE));
        }
        "flag" => {
            painter.line_segment([Pos2::new(c.x - 4.0, c.y - 6.0), Pos2::new(c.x - 4.0, c.y + 7.0)], Stroke::new(crate::theme::BORDER_W, color));
            painter.add(egui::Shape::convex_polygon(
                vec![Pos2::new(c.x - 3.0, c.y - 6.0), Pos2::new(c.x + 7.0, c.y - 3.5), Pos2::new(c.x - 3.0, c.y - 0.5)],
                color, Stroke::NONE));
        }
        "folder" => {
            painter.rect_filled(Rect::from_min_size(Pos2::new(c.x - 6.5, c.y - 2.0), Vec2::new(13.0, 8.0)), 2.0, color);
            painter.rect_filled(Rect::from_min_size(Pos2::new(c.x - 6.5, c.y - 5.0), Vec2::new(6.0, 3.5)), 1.5, color);
        }
        "person" => {
            painter.circle_filled(Pos2::new(c.x, c.y - 3.2), 3.2, color);
            painter.add(egui::Shape::convex_polygon(
                vec![Pos2::new(c.x - 5.6, c.y + 6.0), Pos2::new(c.x + 5.6, c.y + 6.0), Pos2::new(c.x, c.y + 0.6)],
                color, Stroke::NONE));
            painter.rect_filled(Rect::from_min_size(Pos2::new(c.x - 4.6, c.y + 4.4), Vec2::new(9.2, 1.8)), 1.0, color);
        }
        _ => tag_glyph(painter, c, color),
    }
}

/// 關鍵字查看面板（digiKam 的 Tag View）：只管「看／過濾」，沒有勾選框，
/// 點一個關鍵字＝只看那個關鍵字的照片；要改關鍵字請到「關鍵字」編輯面板。

/// v30.18：PicRand「圖形審計」的雙色板，直接放在照片／資訊面板上。
/// 左邊＝參照色（傳統色，方形）｜右邊＝普通色（照片主色，圓形），中間一條垂直分割線。
/// 方形／圓形是刻意分開的：傳統色是「有名字的色票」，圓點是「這張照片實際的取樣色」。
fn dual_palette(ui: &mut Ui, app: &App, p: &Pal, pal: &[[u8; 4]], d0: f32) {
    if pal.is_empty() { return; }
    let n = pal.len().min(6);
    let hits = crate::tradcolor::match_colors(pal, &app.cfg.color_ref);
    let label = match app.cfg.color_ref.as_str() {
        "pantone" | "comm" => "商用色票", "jp" => "日式傳統色", "wairo" => "和色", _ => "中式傳統色",
    };
    let w = ui.available_width().max(80.0);
    let gap = 4.0_f32;
    let sep = 14.0_f32;
    let label_h = 13.0_f32;
    let denom = (n as f32 * 2.0 + (n as f32 - 1.0) * 2.0).max(1.0);
    let d = d0.min(((w - sep - 12.0) / denom).max(5.0));
    let group_w = n as f32 * d + (n as f32 - 1.0) * gap;
    let total = group_w * 2.0 + sep + 8.0;
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, d + label_h + 6.0), Sense::hover());
    let x0 = r.min.x + ((w - total) * 0.5).max(0.0);
    let y0 = r.min.y + label_h;
    ui.painter().text(Pos2::new(x0, r.min.y), Align2::LEFT_TOP,
                      label, FontId::proportional(10.0), p.weak);
    let xb = x0 + group_w + sep + 4.0;
    ui.painter().text(Pos2::new(xb, r.min.y), Align2::LEFT_TOP,
                      "普通色", FontId::proportional(10.0), p.weak);
    // ── 傳統色：方形 ──
    for i in 0..n {
        let rr = Rect::from_min_size(Pos2::new(x0 + i as f32 * (d + gap), y0), Vec2::splat(d));
        let (col, tip) = match hits.get(i) {
            Some(h) => (
                Color32::from_rgb(h.rgb[0], h.rgb[1], h.rgb[2]),
                format!("{}  {}\n照片取樣 {}\nΔE00 {:.2}",
                        crate::opencc::to_traditional(h.tname),
                        crate::tradcolor::hex(h.rgb), crate::tradcolor::hex(h.src), h.de),
            ),
            None => (Color32::from_rgb(pal[i][0], pal[i][1], pal[i][2]), String::new()),
        };
        ui.painter().rect_filled(rr, 1.0, col);
        ui.painter().rect_stroke(rr, 1.0, Stroke::new(1.0_f32, crate::theme::lighten(p.border, 18)));
        let q = ui.interact(rr, ui.id().with(("trad_sq", i)), Sense::hover());
        if !tip.is_empty() { q.on_hover_text(tip); }
    }
    // ── 兩個色板之間的分割線 ──
    let sx = x0 + group_w + sep * 0.5;
    ui.painter().vline(sx, (r.min.y + label_h - 3.0)..=(r.max.y - 2.0),
                       Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    // ── 普通色：圓形 ──
    for i in 0..n {
        let c = pal[i];
        let x = xb + i as f32 * (d + gap);
        let center = Pos2::new(x + d * 0.5, y0 + d * 0.5);
        let col = Color32::from_rgb(c[0], c[1], c[2]);
        ui.painter().circle_filled(center, d * 0.5, col);
        ui.painter().circle_stroke(center, d * 0.5,
                                   Stroke::new(1.0_f32, crate::theme::lighten(p.border, 12)));
        let rr = Rect::from_min_size(Pos2::new(x, y0), Vec2::splat(d));
        let q = ui.interact(rr, ui.id().with(("norm_ci", i)), Sense::hover());
        q.on_hover_text(format!("主色 {}\nRGB {}, {}, {}",
                                crate::tradcolor::hex([c[0], c[1], c[2]]), c[0], c[1], c[2]));
    }
}


//   ① 頂端一顆「開啟標籤管理員」按鈕（全寬、置中）
//   ② 「沒有標籤／既存的標籤」兩顆單選＝照片過濾
//   ③ 可折疊的分組標題「標籤」＋右側細線箭頭
//   ④ Qt 風格的樹：層級導線、L 形轉角、細線三角、葉面／吊牌圖示、整列實心選取
//   ⑤ 底部一條「搜尋…」輸入框（無外框、只有底線），釘在面板底
// 樹列本身仍唯讀：沒有三態勾選框、沒有張數、沒有「→」；點名稱＝只看這個關鍵字。
// ─────────────────────────────────────────────────────────────────────────────

/// 虛擬根節點「標籤」的折疊鍵（一般標籤路徑不會帶控制字元，不會跟使用者資料撞名）
const DK_ROOT_KEY: &str = "\u{1}digikam-tag-root";
const DK_ROW: f32 = 26.0;
const DK_INDENT: f32 = 20.0;
const DK_LEFT: f32 = 6.0;
const DK_ARROW: f32 = 7.0;

#[derive(Clone, Copy)]
struct DkTagPal {
    bg: Color32,
    head: Color32,
    edge: Color32,
    guide: Color32,
    text: Color32,
    dim: Color32,
    sel: Color32,
    hover: Color32,
    icon: Color32,
}

/// 不寫死 digiKam 的 #3C3C3C：拿「目前主題的面板底」往文字色混，
/// 深主題得到略亮的灰、亮主題得到略暗的灰，標題條／導線／選取列都跟著主題走。
fn dk_tag_pal(p: &Pal) -> DkTagPal {
    let m = |t: f32| crate::theme::mix(p.panel, p.text, t);
    DkTagPal {
        bg: p.panel,
        head: m(0.06),
        edge: m(0.16),
        guide: m(0.30),
        text: p.text,
        dim: m(0.70),
        sel: m(0.135),
        hover: m(0.07),
        icon: m(0.82),
    }
}


/// digiKam 標籤過濾器的單選圓鈕：空心圓＋選中實心點，整列可點，再點一次＝取消（不限）。
fn dk_tag_radio(ui: &mut Ui, label: &str, on: bool, dk: &DkTagPal) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 0.0, dk.hover); }
    let c = Pos2::new(r.min.x + 14.0, r.center().y);
    ui.painter().circle_stroke(c, 6.0, Stroke::new(1.0_f32, dk.guide));
    if on { ui.painter().circle_filled(c, 3.0, dk.text); }
    ui.painter().text(Pos2::new(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER,
        label, FontId::proportional(12.0), if on { dk.text } else { dk.dim });
    resp.clicked()
}

/// 分組標題條：「標籤」＋右側細線折疊箭頭；點整條折疊，右鍵開面板選單。
fn dk_tag_header(ui: &mut Ui, app: &mut App, dk: &DkTagPal) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.0), Sense::click());
    ui.painter().rect_filled(r, 0.0, dk.head);
    ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0_f32, dk.edge));
    ui.painter().hline(r.x_range(), r.max.y - 1.0, Stroke::new(1.0_f32, dk.edge));
    ui.painter().text(Pos2::new(r.min.x + 9.0, r.center().y), Align2::LEFT_CENTER,
        "關鍵字", FontId::proportional(12.0), dk.text);
    let c = Pos2::new(r.max.x - 14.0, r.center().y);
    let st = Stroke::new(crate::theme::BORDER_W, dk.dim);
    // 展開時 ∧、收合時 ∨
    let (y0, y1) = if app.tagv_dk_fold { (c.y - 1.5, c.y + 2.0) } else { (c.y + 1.5, c.y - 2.0) };
    ui.painter().line_segment([Pos2::new(c.x - 3.5, y0), Pos2::new(c.x, y1)], st);
    ui.painter().line_segment([Pos2::new(c.x, y1), Pos2::new(c.x + 3.5, y0)], st);
    if resp.clicked() { app.tagv_dk_fold = !app.tagv_dk_fold; }
    if resp.secondary_clicked() {
        let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(r.center());
        app.tag_tree_ctx = Some((String::new(), pos));
        app.tag_tree_time = ui.input(|i| i.time);
        app.tag_ctx_edit = false;
        // 選單互斥：開關鍵字樹選單就關掉檔案區選單，避免兩個選單疊在一起。
        app.ctx_menu = None; app.ctx_blank = false;
    }
}

/// 虛擬根節點用的「葉面」圖示（右上角折角），跟一般標籤的吊牌區分。
fn dk_page_glyph(painter: &egui::Painter, c: Pos2, col: Color32, bg: Color32) {
    let r = Rect::from_center_size(c, Vec2::new(11.0, 13.0));
    painter.add(egui::Shape::convex_polygon(vec![
        Pos2::new(r.min.x, r.min.y), Pos2::new(r.max.x - 4.0, r.min.y),
        Pos2::new(r.max.x, r.min.y + 4.0), Pos2::new(r.max.x, r.max.y),
        Pos2::new(r.min.x, r.max.y),
    ], col, Stroke::NONE));
    let cut = Stroke::new(crate::theme::BORDER_W, bg);
    painter.line_segment([Pos2::new(r.max.x - 4.0, r.min.y), Pos2::new(r.max.x - 4.0, r.min.y + 4.0)], cut);
    painter.line_segment([Pos2::new(r.max.x - 4.0, r.min.y + 4.0), Pos2::new(r.max.x, r.min.y + 4.0)], cut);
}

/// 樹節點分類圖標 key：庫存指定（且向量庫認得）優先，臉孔標記退人像，其餘依名稱匹配。
fn node_icon_key(app: &App, n: &TagNode) -> String {
    if let Some(k) = app.cfg.tag_icons.get(&n.path) {
        if crate::ui::kw_icon_known(k) { return k.clone(); }
    }
    if app.cfg.tag_person.contains(&n.path) { return "portrait".to_string(); }
    crate::ui::kw_icon(&n.name, Some(&n.path)).to_string()
}

/// 一列標籤（虛擬根節點與一般節點共用）：
/// 層級導線 → 細線展開三角 → 葉面／吊牌圖示 → 名稱；整列選取是無圓角的實心矩形。
/// 沒有三態勾選框、沒有張數、沒有篩選箭頭——照 digiKam 的 Tag View。
#[allow(clippy::too_many_arguments)]
fn dk_tag_node(ui: &mut Ui, app: &mut App, dk: &DkTagPal, n: &TagNode,
               depth: usize, guides: &[bool], is_last: bool, has_kids: bool, is_root: bool,
               collapsed: &std::collections::HashSet<String>, acts: &mut Vec<Act>) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), DK_ROW), Sense::click_and_drag());
    app.tagv_rows.push((n.path.clone(), rect));
    let cy = rect.center().y;
    let selected = !is_root && (matches!(&app.tab().source, Source::Keyword(k) if k == &n.path)
        || app.tag_sel_multi.contains(&n.path));
    if selected { ui.painter().rect_filled(rect, 0.0, dk.sel); }
    else if resp.hovered() { ui.painter().rect_filled(rect, 0.0, dk.hover); }
    // 拖曳中：合法落點整列亮邊（digiKam accepts() 禁止拖到自己／自己的子孫）
    if let Some(from) = app.tagv_drag_from.as_deref() {
        let pref = format!("{}|", from);
        let ok = is_root || (n.path != from && !n.path.starts_with(&pref));
        if ok && from != n.path && resp.hovered() {
            ui.painter().rect_stroke(rect, 0.0, Stroke::new(2.0_f32, dk.text));
        }
    }

    // Qt QTreeView 的 branch 線：每一層一條豎線，最內層在中間轉彎接出橫線。
    let st = Stroke::new(1.0_f32, dk.guide);
    for k in 0..depth {
        let x = rect.min.x + DK_LEFT + k as f32 * DK_INDENT + DK_ARROW;
        if k + 1 < depth {
            if guides.get(k).copied().unwrap_or(false) {
                ui.painter().vline(x, rect.y_range(), st);
            }
        } else {
            ui.painter().vline(x, egui::Rangef::new(rect.min.y, if is_last { cy } else { rect.max.y }), st);
            ui.painter().hline(egui::Rangef::new(x, x + DK_INDENT - 5.0), cy, st);
        }
    }

    let bx = rect.min.x + DK_LEFT + depth as f32 * DK_INDENT + DK_ARROW;
    let open = !collapsed.contains(&n.path);
    if has_kids {
        let c = Pos2::new(bx, cy);
        if open {
            ui.painter().line_segment([Pos2::new(c.x - 3.0, c.y - 1.5), Pos2::new(c.x, c.y + 1.5)], st);
            ui.painter().line_segment([Pos2::new(c.x, c.y + 1.5), Pos2::new(c.x + 3.0, c.y - 1.5)], st);
        } else {
            ui.painter().line_segment([Pos2::new(c.x - 1.5, c.y - 3.0), Pos2::new(c.x + 1.5, c.y)], st);
            ui.painter().line_segment([Pos2::new(c.x + 1.5, c.y), Pos2::new(c.x - 1.5, c.y + 3.0)], st);
        }
    }

    // 圖示：根節點＝葉面；其餘條目前畫分類圖標，墨色取層級分配色（保留層級色區分）。
    let ic = Pos2::new(bx + 19.0, cy);
    if is_root {
        dk_page_glyph(ui.painter(), ic, dk.icon, dk.bg);
    } else {
        let pp = n.path.rsplit_once('|').map(|(p, _)| p.to_string());
        let prgb = pp.as_deref().and_then(|x| crate::wairo::assigned(&format!("tag:{x}")));
        let rgb = crate::wairo::alloc_color(&format!("tag:{}", n.path), prgb, &[]);
        let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let kind = node_icon_key(app, n);
        let _ = crate::ui::kw_icon_draw(ui.painter(), ic, &kind, col, 13.0);
    }

    let name = if is_root { "關鍵字".to_string() } else { crate::opencc::to_traditional(&n.name) };
    let tx = bx + 30.0;
    let room = (rect.max.x - 6.0 - tx).max(20.0);
    ui.painter().text(Pos2::new(tx, cy), Align2::LEFT_CENTER, fit_text(&name, 12.5, room),
        FontId::proportional(13.0), if selected { dk.text } else { dk.dim });
    if !is_root {
        if let Some(syns) = app.cfg.tag_synonyms.get(&n.path) {
            if !syns.is_empty() { resp.clone().on_hover_text(format!("同義詞：{}", syns.join("、"))); }
        }
    }

    if resp.drag_started() && !is_root {
        app.tagv_drag_from = Some(n.path.clone());
        app.tagv_drag_multi = if app.tag_sel_multi.contains(&n.path) && app.tag_sel_multi.len() > 1 {
            app.tag_sel_multi.clone()
        } else {
            Vec::new()
        };
        app.tagv_drop_menu = None;
        app.tag_tree_ctx = None;
    }
    if resp.secondary_clicked() {
        let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        // 空路徑＝標題列／面板選單；其餘＝這一顆標籤的選單
        app.tag_tree_ctx = Some((if is_root { String::new() } else { n.path.clone() }, pos));
        app.tag_tree_time = ui.input(|i| i.time);
        app.tag_ctx_edit = false;
        app.tagv_drop_menu = None;
        // 選單互斥：開關鍵字樹選單就關掉檔案區選單，避免兩個選單疊在一起。
        app.ctx_menu = None; app.ctx_blank = false;
    }
    if resp.clicked() {
        let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift) && !is_root;
        if add {
            // Ctrl/Shift 點＝多選，不切換目前關鍵字視圖；拖任一顆就整組搬動。
            if let Some(pos) = app.tag_sel_multi.iter().position(|x| x == &n.path) {
                app.tag_sel_multi.remove(pos);
            } else {
                app.tag_sel_multi.push(n.path.clone());
            }
        } else {
            app.tag_sel_multi.clear();
            let cx = ui.input(|i| i.pointer.interact_pos()).map(|q| q.x).unwrap_or(rect.center().x);
            if has_kids && cx < bx + 9.0 {
            acts.push(Act::ToggleCollapse(n.path.clone()));
        } else if is_root {
            // 點根「標籤」＝回到資料夾（丟掉關鍵字篩選），跟 digiKam 點根節點同義
            match app.tab().source.clone() {
                Source::Folder(d) => acts.push(Act::Open(Source::Folder(d))),
                _ => { if let Some(d) = app.last_dir.clone() { acts.push(Act::Open(Source::Folder(d))); } }
            }
        } else {
            acts.push(Act::Open(Source::Keyword(n.path.clone())));
        }
        }
    }
}

/// 遞迴畫標籤森林；guides[k]＝第 k 層的豎線要不要一路穿過這幾列。
fn dk_tag_tree(ui: &mut Ui, app: &mut App, dk: &DkTagPal, nodes: &[TagNode],
               depth: usize, guides: &[bool],
               collapsed: &std::collections::HashSet<String>, acts: &mut Vec<Act>) {
    let last = nodes.len().saturating_sub(1);
    for (i, n) in nodes.iter().enumerate() {
        let is_last = i == last;
        let has_kids = !n.children.is_empty();
        dk_tag_node(ui, app, dk, n, depth, guides, is_last, has_kids, false, collapsed, acts);
        if has_kids && !collapsed.contains(&n.path) {
            let mut g = guides.to_vec();
            g.push(!is_last);
            dk_tag_tree(ui, app, dk, &n.children, depth + 1, &g, collapsed, acts);
        }
    }
}

/// 關鍵字查看面板：digiKam「標籤」停靠欄版面（唯讀）。
fn tagview_panel_body(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let dk = dk_tag_pal(p);
    app.tagv_rows.clear();

    // ① 「開啟標籤管理員」按鈕

    // ② 兩顆單選＝「沒有標籤／既存的標籤」照片過濾（再點一次回到不限）
    if dk_tag_radio(ui, "沒有關鍵字", app.filter.untagged, &dk) {
        let on = !app.filter.untagged;
        app.filter.untagged = on;
        app.filter.tagged = false;
        acts.push(Act::Filter(app.filter.clone()));
    }
    if dk_tag_radio(ui, "既存的關鍵字", app.filter.tagged, &dk) {
        let on = !app.filter.tagged;
        app.filter.tagged = on;
        app.filter.untagged = false;
        acts.push(Act::Filter(app.filter.clone()));
    }
    ui.add_space(2.0);

    // ③ 分組標題條
    dk_tag_header(ui, app, &dk);

    // ④ 樹：名稱含字串才留下（有命中的子節點就連父節點一起保留）
    let tl_arc = app.tagtree_local_arc();
    let q = app.cfg.kw_search.trim().to_lowercase();
    let filtered: Vec<TagNode> = if q.is_empty() { Vec::new() } else {
        fn keep(n: &TagNode, q: &str) -> Option<TagNode> {
            let kids: Vec<TagNode> = n.children.iter().filter_map(|c| keep(c, q)).collect();
            let hit = crate::opencc::to_traditional(&n.name).to_lowercase().contains(q);
            if hit || !kids.is_empty() {
                Some(TagNode { name: n.name.clone(), path: n.path.clone(), count: n.count, children: kids })
            } else { None }
        }
        tl_arc.iter().filter_map(|n| keep(n, &q)).collect()
    };
    let tl: &[TagNode] = if q.is_empty() { tl_arc.as_slice() } else { filtered.as_slice() };
    let collapsed = app.collapsed.clone();
    let root = TagNode { name: "關鍵字".into(), path: DK_ROOT_KEY.to_string(), count: 0, children: vec![] };
    // 底部搜尋行已併入外殼單行頭，樹捲動區吃滿可用高度（父容器算好傳入）。
    let tree_h = ui.available_height().max(60.0);
    scroll_box(ui, Axis::V, "dk_tagview_tree", ScrollOpts { max_h: Some(tree_h), drag: true, auto_shrink: [false, false], ..Default::default() }, |ui| {
            if !app.tagv_dk_fold {
                dk_tag_node(ui, app, &dk, &root, 0, &[], true, !tl.is_empty(), true, &collapsed, acts);
                if !collapsed.contains(DK_ROOT_KEY) {
                    if tl.is_empty() {
                        let (er, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
                        ui.painter().text(Pos2::new(er.min.x + DK_LEFT + DK_INDENT + 30.0, er.center().y),
                            Align2::LEFT_CENTER,
                            if q.is_empty() { "這個資料夾還沒有關鍵字" } else { "沒有符合的關鍵字" },
                            FontId::proportional(11.0), dk.dim);
                    } else {
                        dk_tag_tree(ui, app, &dk, tl, 1, &[false], &collapsed, acts);
                    }
                }
            }
            ui.add_space(4.0);
        });

    // ⑥ 右鍵選單（v30.16 完整版，照 tagfolderview.cpp）
    // ⑦ 拖曳選單（tagdragdrop.cpp）⑧ 重複項目結果
    // 拖曳選單改由全域 draw 統一呼叫，讓所有關鍵字面板（瀏覽／編輯／浮動）共用。
    dk_tag_ctx_menu(ui, app, p, acts);
    tag_icon_pick_popup(ui.ctx(), app, p, acts);
    // 拖放選單與重複項目結果提到全域 draw，兩個面板都能顯示

}

// ─────────────────────────────────────────────────────────────────────────────
//   · core/libs/tags/widgets/tagfolderview.cpp  TagFolderView::addCustomContextMenuActions
//     （New Tag / Reset Tag Icon / Expand Selected Nodes / Collapse Selected Recursively /
//       Find Duplicates / Export / Delete Tag / Mark As Face Tag / Properties Alt+Return）
//   · core/app/items/utils/contextmenuhelper.cpp  addActionNewTag、addActionDeleteTag、
//     addActionEditTag(Alt+Return)、addActionTagToFaceTag、addExportMenu
//   · core/app/dragdrop/tagdragdrop.cpp  TagDragDropHandler::dropEvent
//     （&Move Here / M&erge Here / C&ancel；Merge 走 AlbumManager::mergeTAlbum 語意）
//   「展開所有／折疊所有」來自 TagTreeView 共用動作；本程式沒有人臉辨識，
//   「標記為臉孔標籤」接的是既有的人名標籤開關（已設定時照截圖灰顯）。
// ─────────────────────────────────────────────────────────────────────────────

/// 選單簡筆圖示：全部用線段畫，不靠字型有沒有 emoji。
fn dk_menu_icon(q: &egui::Painter, key: &str, c: Pos2, col: Color32) {
    let st = Stroke::new(crate::theme::BORDER_W, col);
    let (x, y) = (c.x, c.y);
    let seg = |a: (f32, f32), b: (f32, f32)| {
        q.line_segment([Pos2::new(x + a.0, y + a.1), Pos2::new(x + b.0, y + b.1)], st);
    };
    match key {
        "tag" | "new" => {
            seg((-6.0, -3.5), (-1.0, -8.0));
            seg((-1.0, -8.0), (6.0, -3.0));
            seg((6.0, -3.0), (1.0, 6.0));
            seg((1.0, 6.0), (-6.0, -3.5));
            q.circle_filled(Pos2::new(x - 3.5, y - 4.3), 1.1, col);
            if key == "new" { seg((4.0, 2.5), (9.0, 2.5)); seg((6.5, 0.0), (6.5, 5.0)); }
        }
        "reset" => {
            seg((-5.0, -1.0), (-6.0, 3.0)); seg((-6.0, 3.0), (-1.0, 5.0));
            seg((5.0, 1.0), (6.0, -3.0)); seg((6.0, -3.0), (1.0, -5.0));
            seg((-1.0, 5.0), (-6.0, 5.0)); seg((1.0, -5.0), (6.0, -5.0));
        }
        "v" => { seg((-4.0, -2.0), (0.0, 2.0)); seg((0.0, 2.0), (4.0, -2.0)); }
        "^" => { seg((-4.0, 2.0), (0.0, -2.0)); seg((0.0, -2.0), (4.0, 2.0)); }
        "v_all" => { seg((-5.0, -5.0), (5.0, -5.0)); seg((-4.0, -1.0), (0.0, 3.0)); seg((0.0, 3.0), (4.0, -1.0)); }
        "^_all" => { seg((-5.0, 5.0), (5.0, 5.0)); seg((-4.0, 1.0), (0.0, -3.0)); seg((0.0, -3.0), (4.0, 1.0)); }
        "wand" => {
            seg((-6.0, 6.0), (2.0, -2.0));
            seg((3.0, -7.0), (3.0, -3.0)); seg((1.0, -5.0), (5.0, -5.0));
            seg((6.0, 1.0), (6.0, 4.0)); seg((4.5, 2.5), (7.5, 2.5));
        }
        "trash" => {
            seg((-6.0, -3.0), (6.0, -3.0)); seg((-2.0, -5.5), (2.0, -5.5));
            seg((-2.0, -5.5), (-2.0, -3.0)); seg((2.0, -5.5), (2.0, -3.0));
            q.rect_stroke(Rect::from_min_size(Pos2::new(x - 5.0, y - 2.0), Vec2::new(10.0, 9.0)), 1.0, st);
            seg((-2.0, 0.0), (-2.0, 5.0)); seg((2.0, 0.0), (2.0, 5.0));
        }
        "face" => {
            q.circle_stroke(c, 6.0, st);
            q.circle_filled(Pos2::new(x - 2.2, y - 1.5), 0.9, col);
            q.circle_filled(Pos2::new(x + 2.2, y - 1.5), 0.9, col);
            seg((-2.5, 2.0), (0.0, 3.5)); seg((0.0, 3.5), (2.5, 2.0));
        }
        "props" => {
            q.rect_stroke(Rect::from_min_size(Pos2::new(x - 6.0, y - 5.0), Vec2::new(12.0, 10.0)), 1.0, st);
            seg((-6.0, -1.5), (6.0, -1.5));
            seg((-3.5, 1.5), (2.0, 1.5)); seg((-3.5, 3.5), (0.0, 3.5));
        }
        "eye" => {
            seg((-6.0, 0.0), (-3.0, -3.0)); seg((-3.0, -3.0), (3.0, -3.0));
            seg((3.0, -3.0), (6.0, 0.0)); seg((6.0, 0.0), (3.0, 3.0));
            seg((3.0, 3.0), (-3.0, 3.0)); seg((-3.0, 3.0), (-6.0, 0.0));
            q.circle_filled(c, 1.6, col);
        }
        "move" => {
            seg((-5.0, -4.0), (1.0, 0.0)); seg((1.0, 0.0), (-5.0, 4.0));
            q.circle_filled(Pos2::new(x + 5.0, y), 1.2, col);
        }
        "merge" => {
            q.rect_stroke(Rect::from_min_size(Pos2::new(x - 6.0, y - 5.0), Vec2::new(5.0, 4.0)), 1.0, st);
            q.rect_stroke(Rect::from_min_size(Pos2::new(x - 6.0, y + 1.0), Vec2::new(5.0, 4.0)), 1.0, st);
            seg((1.0, -3.0), (6.0, -3.0)); seg((3.5, -5.5), (3.5, -0.5));
        }
        "cancel" => { q.circle_stroke(c, 6.0, st); seg((-4.2, -4.2), (4.2, 4.2)); }
        "folder" => {
            seg((-6.0, -4.0), (-6.0, 5.0)); seg((-6.0, -4.0), (-1.0, -4.0));
            seg((-1.0, -4.0), (1.0, -2.0)); seg((1.0, -2.0), (6.0, -2.0));
            seg((6.0, -2.0), (6.0, 5.0)); seg((-6.0, 5.0), (6.0, 5.0));
        }
        "rename" => {
            q.rect_stroke(Rect::from_min_size(Pos2::new(x - 6.0, y - 5.0), Vec2::new(12.0, 10.0)), 1.0, st);
            seg((-3.0, -1.0), (3.0, -1.0)); seg((-3.0, 2.0), (1.0, 2.0));
        }
        "import" => {
            seg((0.0, -6.0), (0.0, 3.0)); seg((-3.0, 0.0), (0.0, 3.0)); seg((3.0, 0.0), (0.0, 3.0));
            seg((-6.0, 5.0), (6.0, 5.0));
        }
        "export" => {
            seg((0.0, -3.0), (0.0, 6.0)); seg((-3.0, 3.0), (0.0, 6.0)); seg((3.0, 3.0), (0.0, 6.0));
            seg((-6.0, -5.0), (6.0, -5.0));
        }
        "dot" => { q.circle_filled(c, 1.8, col); }
        _ => {}
    }
}

/// 選單列：左圖示／標題／右側快捷鍵或子選單箭頭／停用灰字／危險列。
/// Win11 風格：寬 232、行高 28、字 12.5、圖示 x+18、文字 x+40、hover 圓角 6。
fn dk_menu_row(ui: &mut Ui, dk: &DkTagPal, icon: &str, label: &str,
               right: &str, sub: bool, enabled: bool, danger: bool) -> bool {
    let w = ui.available_width().max(232.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if enabled && resp.hovered() { ui.painter().rect_filled(r.shrink2(Vec2::new(3.0, 1.0)), 6.0, dk.hover); }
    let col = if !enabled { dk.dim }
        else if danger { Color32::from_rgb(0xC0, 0x39, 0x2B) }
        else { dk.text };
    if !icon.is_empty() {
        dk_menu_icon(ui.painter(), icon, Pos2::new(r.min.x + 18.0, r.center().y), col);
    }
    ui.painter().text(Pos2::new(r.min.x + 40.0, r.center().y), Align2::LEFT_CENTER,
        label, FontId::proportional(12.5), col);
    if !right.is_empty() {
        ui.painter().text(Pos2::new(r.max.x - (if sub { 24.0 } else { 12.0 }), r.center().y),
            Align2::RIGHT_CENTER, right, FontId::proportional(10.5), dk.dim);
    }
    if sub {
        ui.painter().text(Pos2::new(r.max.x - 12.0, r.center().y), Align2::CENTER_CENTER,
            "›", FontId::proportional(15.0), dk.dim);
    }
    enabled && resp.clicked()
}

fn dk_sep(ui: &mut Ui, dk: &DkTagPal) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(egui::Rangef::new(r.min.x + 12.0, r.max.x - 12.0), r.center().y,
        Stroke::new(1.0_f32, dk.edge));
}

/// 點在選單外才收掉（Qt QMenu 的行為）；rect 由 Frame::show 量出來，含展開的子項。
fn dk_outside_click(ctx: &egui::Context, rect: Option<Rect>) -> bool {
    ctx.input(|i| {
        if !i.pointer.any_click() { return false; }
        match (i.pointer.interact_pos(), rect) {
            (Some(q), Some(r)) => !r.contains(q),
            _ => true,
        }
    })
}

/// 選中標籤（或根節點）右鍵：逐項對上 tagfolderview.cpp 的 addCustomContextMenuActions。
fn dk_tag_ctx_menu(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let dk = dk_tag_pal(p);
    let Some((path, pos)) = app.tag_tree_ctx.clone().filter(|_| !app.tag_ctx_edit) else { return };
    let is_root = path.is_empty() || path == DK_ROOT_KEY;
    let title = if is_root { "關鍵字".to_string() }
        else { crate::opencc::to_traditional(path.rsplit('|').next().unwrap_or(&path)) };
    let is_person = !is_root && app.cfg.tag_person.contains(&path);
    let pinned_now = !is_root && app.cfg.pin_ribbon.contains(&path);
    let mut pick: Option<u8> = None;
    let mut rect: Option<Rect> = None;
    egui::Area::new(egui::Id::new("dk_tagv_ctx"))
        .order(egui::Order::Foreground).fixed_pos(pos)
        .show(ui.ctx(), |aui| {
            let ir = egui::Frame::popup(&aui.style()).show(aui, |ui2| {
                ui2.set_min_width(248.0);
                // QMenu::addSection(contextMenuIcon(), contextMenuTitle())
                let (hr, _) = ui2.allocate_exact_size(Vec2::new(ui2.available_width(), 24.0), Sense::hover());
                dk_menu_icon(ui2.painter(), "tag", Pos2::new(hr.min.x + 18.0, hr.center().y), dk.icon);
                ui2.painter().text(Pos2::new(hr.min.x + 40.0, hr.center().y), Align2::LEFT_CENTER,
                    title.as_str(), FontId::proportional(12.0), dk.dim);
                dk_sep(ui2, &dk);
                if !pinned_now {
                    if dk_menu_row(ui2, &dk, "pin", "釘選成關鍵字磚", "", false, !is_root, false) { pick = Some(15); }
                } else {
                    if dk_menu_row(ui2, &dk, "pin", "取消釘選", "", false, !is_root, false) { pick = Some(16); }
                }
                if dk_menu_row(ui2, &dk, "new", "新增關鍵字…", "", false, true, false) { pick = Some(1); }
                // digiKam Tag Properties…：名稱就在這裡改（整支子孫跟著改）
                if dk_menu_row(ui2, &dk, "edit", "重新命名…", "", false, !is_root, false) { pick = Some(17); }
                // LightCraft 屬性卡：同義詞／快捷鍵／人物詞，只寫 cfg。
                if dk_menu_row(ui2, &dk, "props", "屬性…", "", false, !is_root, false) { pick = Some(21); }
                if dk_menu_row(ui2, &dk, "reset", "重設關鍵字圖示", "", false, !is_root, false) { pick = Some(2); }
                if !is_root && dk_menu_row(ui2, &dk, "tag", "變更圖標…", "", true, true, false) {
                    pick = Some(20);
                }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "v", "展開選取的節點", "", false, !is_root, false) { pick = Some(3); }
                if dk_menu_row(ui2, &dk, "^", "遞迴折疊選取的項目", "", false, !is_root, false) { pick = Some(4); }
                if dk_menu_row(ui2, &dk, "v_all", "展開所有關鍵字", "", false, true, false) { pick = Some(5); }
                if dk_menu_row(ui2, &dk, "^_all", "折疊所有關鍵字", "", false, true, false) { pick = Some(6); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "wand", "尋找重複項目…", "", false, !is_root, false) { pick = Some(7); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "trash", "刪除關鍵字", "", false, !is_root, true) { pick = Some(13); }
                dk_sep(ui2, &dk);
                // digiKam：不是人臉標籤且非根節點才可用；已設定就照截圖灰顯
                if dk_menu_row(ui2, &dk, "face", "標記為臉孔關鍵字", "", false, !is_root && !is_person, false) { pick = Some(14); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "trash", "清理未使用關鍵字…", "", false, true, false) { pick = Some(22); }
            });
            rect = Some(ir.response.rect);
        });
    let mut close = false;
    if let Some(k) = pick {
        let q = path.clone();
        match k {
            15 | 16 => { app.toggle_pin("ribbon", &q); close = true; }
            1 => {
                let pre = if is_root { String::new() } else { format!("{}|", q) };
                acts.push(Act::Dialog(crate::app::Dialog::NewTagDef { path: pre }));
                close = true;
            }
            17 => {
                acts.push(Act::Dialog(crate::app::Dialog::RenameTagDef {
                    from: q.clone(), text: q.clone(),
                }));
                close = true;
            }
            21 | 70 => {
                let syn = app.cfg.tag_synonyms.get(&q).cloned().unwrap_or_default().join(", ");
                let sc = app.cfg.tag_keys.get(&q).cloned().unwrap_or_default();
                let person = app.cfg.tag_person.contains(&q);
                acts.push(Act::Dialog(crate::app::Dialog::TagProps {
                    path: q.clone(), synonyms: syn, shortcut: sc, person,
                }));
                close = true;
            }
            22 | 71 => { acts.push(Act::TagPurgeUnused); close = true; }
            2 => { acts.push(Act::TagIconReset(q)); close = true; }
            3 => { acts.push(Act::TagExpandRecursive(q)); close = true; }
            4 => { acts.push(Act::TagCollapseRecursive(q)); close = true; }
            5 => { acts.push(Act::TagCollapseAll(false)); close = true; }
            6 => { acts.push(Act::TagCollapseAll(true)); close = true; }
            7 => { acts.push(Act::TagFindDuplicates(q)); close = true; }
            13 => {
                let leaf = crate::opencc::to_traditional(q.rsplit('|').next().unwrap_or(&q));
                acts.push(Act::Dialog(crate::app::Dialog::Confirm {
                    msg: format!("確定刪除關鍵字「{}」及其子關鍵字？\n照片上的標記也會一併移除。", leaf),
                    action: crate::app::ConfirmAct::DeleteTag(q),
                }));
                close = true;
            }
            14 => { acts.push(Act::TagPersonToggle(q)); close = true; }
            20 => { app.tag_icon_pick = Some((q, pos)); close = true; }
            _ => {}
        }
    }
    let since = ui.input(|i| i.time) - app.tag_tree_time;
    if close || (since > 0.15 && dk_outside_click(ui.ctx(), rect)) {
        app.tag_tree_ctx = None;
    }
}

/// 關鍵字樹右鍵「變更圖標」：獨立浮層列出向量庫全部圖標，點選寫回 cfg.tag_icons。
fn tag_icon_pick_popup(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some((path, pos)) = app.tag_icon_pick.clone() else { return };
    let dk = dk_tag_pal(p);
    let area = egui::Area::new(egui::Id::new("tag_icon_pick"))
        .order(egui::Order::Tooltip).fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::popup(&ui.style()).show(ui, |ui2| {
                ui2.set_min_width(140.0);
                let (hr, _) = ui2.allocate_exact_size(Vec2::new(ui2.available_width(), 16.0), Sense::hover());
                ui2.painter().text(Pos2::new(hr.min.x + 14.0, hr.center().y), Align2::LEFT_CENTER,
                    "選擇圖標", FontId::proportional(10.0), dk.dim);
                dk_sep(ui2, &dk);
                egui::ScrollArea::vertical().max_height(320.0).show(ui2, |ui3| {
                    for (key, label) in crate::ui::KW_ICON_LABELS {
                        let (r, resp) = ui3.allocate_exact_size(Vec2::new(ui3.available_width(), 22.0), Sense::click());
                        if resp.hovered() { ui3.painter().rect_filled(r.shrink2(Vec2::new(2.0, 1.0)), 4.0, dk.hover); }
                        let _ = crate::ui::kw_icon_draw(ui3.painter(),
                            Pos2::new(r.min.x + 14.0, r.center().y), key, dk.text, 12.0);
                        ui3.painter().text(Pos2::new(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER,
                            label, FontId::proportional(11.5), dk.text);
                        if resp.clicked() {
                            acts.push(Act::TagIconSet(path.clone(), key.to_string()));
                            app.tag_icon_pick = None;
                        }
                    }
                });
            });
        });
    let mr = area.response.rect;
    if ctx.input(|i| i.pointer.any_click()) {
        let q = ctx.input(|i| i.pointer.interact_pos());
        if q.map(|x| !mr.contains(x)).unwrap_or(true) { app.tag_icon_pick = None; }
    }
}

/// 拖曳中的小牌＋放手判定（TagDragDropHandler::accepts：不可拖到自己或自己的子孫）。
/// 全域幀呼叫：任何關鍵字面板（瀏覽／編輯／浮動）拖曳改層級都走這裡。
/// 用 Context 而不是 Ui，因為拖曳可能從一個面板開始、在另一個面板放開。
pub(crate) fn dk_tagv_drag_global(ctx: &egui::Context, app: &mut App, p: &Pal,
    acts: &mut Vec<crate::app::Act>) {
    let dk = dk_tag_pal(p);
    egui::Area::new(egui::Id::new("dk_tagv_drag_global"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(0.0, 0.0))
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(ctx.screen_rect());
            dk_tagv_drag(ui, app, &dk, acts);
        });
}

fn dk_tagv_drag(ui: &mut Ui, app: &mut App, dk: &DkTagPal, acts: &mut Vec<crate::app::Act>) {
    let Some(from) = app.tagv_drag_from.clone() else { return };
    let srcs: Vec<String> = if app.tagv_drag_multi.is_empty() {
        vec![from.clone()]
    } else {
        app.tagv_drag_multi.clone()
    };
    let down = ui.input(|i| i.pointer.primary_down());
    let released = ui.input(|i| i.pointer.any_released());
    let q = ui.input(|i| i.pointer.interact_pos());
    if !down && !released {
        app.tagv_drag_from = None; app.tagv_drag_multi.clear(); return;
    }
    let Some(q) = q else { return };
    {
        let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("dk_tagv_chip")));
        let name = if srcs.len() > 1 { format!("{} 個關鍵字", srcs.len()) }
            else { crate::opencc::to_traditional(from.rsplit('|').next().unwrap_or(&from)) };
        let g = lp.layout_no_wrap(name.clone(), FontId::proportional(12.0), dk.text);
        let w = (g.size().x + 44.0).min(230.0);
        let r = Rect::from_min_size(Pos2::new(q.x + 14.0, q.y + 12.0), Vec2::new(w, 24.0));
        lp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(dk.head.r(), dk.head.g(), dk.head.b(), 235));
        lp.rect_stroke(r, 4.0, Stroke::new(1.0_f32, dk.edge));
        lp.text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
            format!("移動 {}", name), FontId::proportional(12.0), dk.text);
        lp.text(Pos2::new(q.x + 14.0, q.y + 42.0), Align2::LEFT_TOP,
            "鬆手＝選擇「移動至此／合併於此／取消」", FontId::proportional(11.0), dk.dim);
    }
    if !released { return; }
    let hit = app.tagv_rows.iter().find(|(dst, r)| {
        if !r.contains(q) { return false; }
        if dst == DK_ROOT_KEY { return true; }
        // digiKam accepts()：任一來源本身或其子孫都不能當落點（大小寫／斜線無關）。
        !srcs.iter().any(|s| crate::app::tag_is_under(dst, s))
    }).cloned();
    app.tagv_drag_from = None;
    app.tagv_drag_multi.clear();
    match hit {
        Some((dst, _)) => {
            // 拖到根「標籤」＝搬到最上層（tagdragdrop.cpp：destAlbum 為 null 時 newParentTag = root）
            let to = if dst == DK_ROOT_KEY { None } else { Some(dst) };
            if srcs.len() > 1 {
                // 多選一次搬完，不再逐條彈確認。
                for s in &srcs { acts.push(Act::TagReparent(s.clone(), to.clone())); }
                app.toast = Some((format!("已移動 {} 個關鍵字", srcs.len()), ui.input(|i| i.time)));
            } else {
                app.tagv_drop_menu = Some((from, to, q, ui.input(|i| i.time)));
            }
        }
        None => { app.toast = Some(("已取消：把關鍵字拖到另一個關鍵字上才會出現選單".into(), 0.0)); }
    }
}

/// 放手後的 QMenu：&Move Here / M&erge Here / C&ancel（M／E／A／Esc 也可按）。
fn dk_drop_menu(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some((from, to, pos, t0)) = app.tagv_drop_menu.clone() else { return };
    let dk = dk_tag_pal(p);
    let mut pick: Option<u8> = None;
    let mut rect: Option<Rect> = None;
    egui::Area::new(egui::Id::new("dk_tagv_drop_menu"))
        .order(egui::Order::Foreground).fixed_pos(pos)
        .show(ctx, |aui| {
            let ir = egui::Frame::popup(&aui.style()).show(aui, |ui2| {
                ui2.set_min_width(168.0);
                if dk_menu_row(ui2, &dk, "move", "移動至此(M)", "", false, true, false) { pick = Some(1); }
                // 目標是最上層時 Merge 無意義（digiKam dropEvent 直接 return false）
                if dk_menu_row(ui2, &dk, "merge", "合併於此(E)", "", false, to.is_some(), false) { pick = Some(2); }
                dk_sep(ui2, &dk);
                if dk_menu_row(ui2, &dk, "cancel", "取消(A)", "", false, true, false) { pick = Some(3); }
            });
            rect = Some(ir.response.rect);
        });
    let mut keys = ctx.input(|i| (
        i.key_pressed(egui::Key::M), i.key_pressed(egui::Key::E),
        i.key_pressed(egui::Key::A), i.key_pressed(egui::Key::Escape),
    ));
    // v30.35：正在搜尋框／命名框打字時，M／E／A 不能越權觸發移動或合併。
    // Esc 仍留著給「取消選單」。
    if ctx.wants_keyboard_input() { keys.0 = false; keys.1 = false; }
    let mut choice = pick;
    if keys.0 && choice.is_none() { choice = Some(1); }
    if keys.1 && choice.is_none() && to.is_some() { choice = Some(2); }
    if (keys.2 || keys.3) && choice.is_none() { choice = Some(3); }
    let mut close = false;
    match choice {
        Some(1) => { acts.push(Act::TagReparent(from, to)); close = true; }
        Some(2) => { if let Some(t) = to { acts.push(Act::TagMergeInto(from, t)); } close = true; }
        Some(3) => { close = true; }
        _ => {}
    }
    let since = ctx.input(|i| i.time) - t0;
    let clicked_out = ctx.input(|i| i.pointer.any_click());
    let q = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
    let outside = clicked_out && rect
        .map(|r| !menu_hit::hit_rect(r, menu_hit::HIT_MIN_H).contains(q))
        .unwrap_or(true);
    if close || (since > 0.15 && outside) { app.tagv_drop_menu = None; }
}

/// 「尋找重複項目…」結果：digiKam 用相似度搜尋，Folio 以「檔案大小＋尺寸完全相同」
/// 找候選重複（不是內容雜湊），結果可一次複製到剪貼簿，名稱誠實不假裝成原功能。
fn dk_dup_window(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((tag, groups)) = app.tagv_dup.clone() else { return };
    let title = format!("尋找重複項目 ─ {}",
        crate::opencc::to_traditional(tag.rsplit('|').next().unwrap_or(&tag)));
    let mut open = true;
    let mut close_clicked = false;
    let scr = ctx.screen_rect();
    egui::Window::new(title).open(&mut open).default_width(430.0)
        .current_pos(Pos2::new((scr.width() - 430.0) * 0.5, (scr.height() - 430.0) * 0.25))
        .min_size(Vec2::new(400.0, 180.0))
        .max_height(430.0).collapsible(false)
        .show(ctx, |w| {
            w.label(RichText::new(format!(
                "找到 {} 組候選重複（在此範圍內，檔案大小＋尺寸相同）", groups.len()))
                .size(12.0).color(p.text));
            w.add_space(3.0);
            w.separator();
            scroll_box(w, Axis::V, "dup", ScrollOpts { max_h: Some(300.0), ..Default::default() }, |s| {
                if groups.is_empty() {
                    s.label(RichText::new("沒有符合條件的重複項目。").size(12.0).color(p.weak));
                }
                for (i, g) in groups.iter().enumerate() {
                    s.label(RichText::new(format!("第 {} 組・{} 張", i + 1, g.len())).size(12.0).strong());
                    for f in g.iter().take(6) {
                        let nm = std::path::Path::new(f).file_name()
                            .map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| f.clone());
                        s.label(RichText::new(format!("　{}", nm)).size(11.0).color(p.weak));
                    }
                    if g.len() > 6 {
                        s.label(RichText::new(format!("　…還有 {} 張", g.len() - 6)).size(11.0).color(p.weak));
                    }
                    s.separator();
                }
            });
            w.horizontal(|h| {
                if h.button("複製完整清單").clicked() {
                    let txt = groups.iter().flatten().cloned().collect::<Vec<_>>().join("\n");
                    h.ctx().copy_text(txt);
                }
                if h.button("關閉").clicked() { close_clicked = true; }
            });
        });
    if !open || close_clicked { app.tagv_dup = None; }
}


/// v30.16：關鍵字「編輯」面板右鍵選單（統一版，逐項以 digiKam 為準）。
/// core/libs/tags/widgets/tagcheckview.cpp 的 addCustomContextMenuActions 先呼叫
/// TagFolderView::addCustomContextMenuActions（＝查看面板那一整套），再補
/// ContextMenuHelper::addAlbumCheckUncheckActions（Select／Deselect ▸
/// All Tags／Children／Parents、Invert Selection）與 Toggle Auto ▸
/// None／Children／Parents／Both。本程式自加的項目一律不放在這裡。
fn dk_edit_ctx_menu(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let dk = dk_tag_pal(p);
    let Some((path, pos)) = app.tag_tree_ctx.clone().filter(|_| app.tag_ctx_edit) else { return };
    let sub = app.kw_ctx_sub;
    let is_person = app.cfg.tag_person.contains(&path);
    let auto = app.tag_auto;
    // v2.1.3 定案：右鍵三項。釘選狀態＝此關鍵字是否已在目前作用中的子標籤磚區（cfg.kw_tiles）。
    let pinned_now = app.cfg.pin_ribbon.contains(&path);
    let mut pick: Option<u16> = None;
    let mut rect: Option<Rect> = None;
    egui::Area::new(egui::Id::new("dk_kwedit_ctx"))
        .order(egui::Order::Foreground).fixed_pos(pos)
        .show(ui.ctx(), |aui| {
            let ir = egui::Frame::popup(&aui.style()).show(aui, |ui2| {
                ui2.set_min_width(248.0);
                let (hr, _) = ui2.allocate_exact_size(Vec2::new(ui2.available_width(), 24.0), Sense::hover());
                dk_menu_icon(ui2.painter(), "tag", Pos2::new(hr.min.x + 18.0, hr.center().y), dk.icon);
                ui2.painter().text(Pos2::new(hr.min.x + 40.0, hr.center().y), Align2::LEFT_CENTER,
                    "關鍵字", FontId::proportional(12.0), dk.dim);
                dk_sep(ui2, &dk);
                scroll_box(ui2, Axis::V, "tag_ctx", ScrollOpts { max_h: Some(400.0), ..Default::default() }, |m| {
                    // ── TagFolderView::addCustomContextMenuActions ──
                    // 定案：釘選／取消釘選。取消釘選只在已釘過的詞上出現（使用者要求）。
                    if !pinned_now {
                        if dk_menu_row(m, &dk, "pin", "釘選成關鍵字磚", "", false, true, false) { pick = Some(60); }
                    } else {
                        if dk_menu_row(m, &dk, "pin", "取消釘選", "", false, true, false) { pick = Some(61); }
                    }
                    if dk_menu_row(m, &dk, "new", "新增關鍵字…", "", false, true, false) { pick = Some(1); }
                    if dk_menu_row(m, &dk, "edit", "重新命名…", "", false, true, false) { pick = Some(17); }
                    if dk_menu_row(m, &dk, "props", "屬性…", "", false, true, false) { pick = Some(70); }
                    if dk_menu_row(m, &dk, "reset", "重設關鍵字圖示", "", false, true, false) { pick = Some(2); }
                    if dk_menu_row(m, &dk, "tag", "變更圖標…", "", true, true, false) {
                        pick = Some(62);
                    }
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "v", "展開選取的節點", "", false, true, false) { pick = Some(3); }
                    if dk_menu_row(m, &dk, "^", "遞迴折疊選取的項目", "", false, true, false) { pick = Some(4); }
                    if dk_menu_row(m, &dk, "v_all", "展開所有關鍵字", "", false, true, false) { pick = Some(5); }
                    if dk_menu_row(m, &dk, "^_all", "折疊所有關鍵字", "", false, true, false) { pick = Some(6); }
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "wand", "尋找重複項目…", "", false, true, false) { pick = Some(7); }
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "trash", "刪除關鍵字", "", false, true, true) { pick = Some(12); }
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "face", "標記為臉孔關鍵字", "", false, !is_person, false) { pick = Some(13); }
                    // ── ContextMenuHelper::addAlbumCheckUncheckActions ──
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "", "選取", "", true, true, false) { pick = Some(20); }
                    if sub == 1 {
                        if dk_menu_row(m, &dk, "dot", "　所有關鍵字", "", false, true, false) { pick = Some(21); }
                        if dk_menu_row(m, &dk, "dot", "　子關鍵字", "", false, true, false) { pick = Some(22); }
                        if dk_menu_row(m, &dk, "dot", "　父關鍵字", "", false, true, false) { pick = Some(23); }
                    }
                    if dk_menu_row(m, &dk, "", "取消選取", "", true, true, false) { pick = Some(30); }
                    if sub == 2 {
                        if dk_menu_row(m, &dk, "dot", "　所有關鍵字", "", false, true, false) { pick = Some(31); }
                        if dk_menu_row(m, &dk, "dot", "　子關鍵字", "", false, true, false) { pick = Some(32); }
                        if dk_menu_row(m, &dk, "dot", "　父關鍵字", "", false, true, false) { pick = Some(33); }
                    }
                    if dk_menu_row(m, &dk, "eye", "反相選擇", "", false, true, false) { pick = Some(40); }
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "trash", "清理未使用關鍵字…", "", false, true, false) { pick = Some(71); }
                    // ── TagCheckView::toggleAutoAction ──
                    dk_sep(m, &dk);
                    if dk_menu_row(m, &dk, "", "自動勾選", "", true, true, false) { pick = Some(50); }
                    if sub == 3 {
                        for (k, lab) in [(51u16, "　無"), (52, "　子關鍵字"), (53, "　父關鍵字"), (54, "　兩者")] {
                            let cur = (k - 51) as u8 == auto;
                            if dk_menu_row(m, &dk, "dot", lab, if cur { "✓" } else { "" }, false, true, false) { pick = Some(k); }
                        }
                    }
                });
            });
            rect = Some(ir.response.rect);
        });
    let mut close = false;
    if let Some(k) = pick {
        let q = path.clone();
        match k {
            60 | 61 => { app.toggle_pin("ribbon", &q); close = true; }
            1 => { acts.push(Act::Dialog(crate::app::Dialog::NewTagDef { path: format!("{}|", q) })); close = true; }
            17 => {
                acts.push(Act::Dialog(crate::app::Dialog::RenameTagDef {
                    from: q.clone(), text: q.clone(),
                }));
                close = true;
            }
            21 | 70 => {
                let syn = app.cfg.tag_synonyms.get(&q).cloned().unwrap_or_default().join(", ");
                let sc = app.cfg.tag_keys.get(&q).cloned().unwrap_or_default();
                let person = app.cfg.tag_person.contains(&q);
                acts.push(Act::Dialog(crate::app::Dialog::TagProps {
                    path: q.clone(), synonyms: syn, shortcut: sc, person,
                }));
                close = true;
            }
            22 | 71 => { acts.push(Act::TagPurgeUnused); close = true; }
            2 => { acts.push(Act::TagIconReset(q)); close = true; }
            3 => { acts.push(Act::TagExpandRecursive(q)); close = true; }
            4 => { acts.push(Act::TagCollapseRecursive(q)); close = true; }
            5 => { acts.push(Act::TagCollapseAll(false)); close = true; }
            6 => { acts.push(Act::TagCollapseAll(true)); close = true; }
            7 => { acts.push(Act::TagFindDuplicates(q)); close = true; }
            12 => {
                let leaf = crate::opencc::to_traditional(q.rsplit('|').next().unwrap_or(&q));
                acts.push(Act::Dialog(crate::app::Dialog::Confirm {
                    msg: format!("確定刪除關鍵字「{}」及其子關鍵字？\n照片上的標記也會一併移除。", leaf),
                    action: crate::app::ConfirmAct::DeleteTag(q),
                }));
                close = true;
            }
            13 => { acts.push(Act::TagPersonToggle(q)); close = true; }
            62 => { app.tag_icon_pick = Some((q, pos)); close = true; }
            20 => { app.kw_ctx_sub = if sub == 1 { 0 } else { 1 }; }
            21 => { acts.push(Act::TagFamilySet(q, 3, true)); close = true; }
            22 => { acts.push(Act::TagFamilySet(q, 1, true)); close = true; }
            23 => { acts.push(Act::TagFamilySet(q, 2, true)); close = true; }
            30 => { app.kw_ctx_sub = if sub == 2 { 0 } else { 2 }; }
            31 => { acts.push(Act::TagFamilySet(q, 3, false)); close = true; }
            32 => { acts.push(Act::TagFamilySet(q, 1, false)); close = true; }
            33 => { acts.push(Act::TagFamilySet(q, 2, false)); close = true; }
            40 => { acts.push(Act::InvertSel); close = true; }
            50 => { app.kw_ctx_sub = if sub == 3 { 0 } else { 3 }; }
            51..=54 => {
                app.tag_auto = (k - 51) as u8;
                let lab = ["無", "子關鍵字", "父關鍵字", "兩者"][app.tag_auto as usize];
                app.toast = Some((format!("自動勾選模式：{}", lab), 0.0));
                close = true;
            }
            _ => {}
        }
    }
    let since = ui.input(|i| i.time) - app.tag_tree_time;
    if close || (since > 0.15 && dk_outside_click(ui.ctx(), rect)) {
        app.tag_tree_ctx = None;
        app.kw_ctx_sub = 0;
    }
}


/// 查看用的關鍵字樹——照 LightCraft 的「Keyword List」列解剖：
/// 每列高 24、每層縮排 14；[展開三角] [勾選框] [名稱] …… [張數] [→ 篩選]。
/// 勾選框三態：全部選取的照片都有（實心打勾）／只有部分有（橫線）／沒有（空框）。
/// 點名稱＝用這個關鍵字篩選；點勾選框＝把這個關鍵字套到選取的照片上（再點一次取消）；
/// 點三角＝展開／收合子層；滑過右側箭頭＝用這個關鍵字篩選（照 LightCraft 的 Show photos）。
fn draw_tagview_tree(ui: &mut Ui, app: &mut App, p: &Pal, nodes: &[TagNode], depth: usize,
                     collapsed: &std::collections::HashSet<String>,
                     have_all: &std::collections::HashSet<String>,
                     have_any: &std::collections::HashSet<String>,
                     sel: &[std::path::PathBuf],
                     roots: &[TagNode], edit: bool,
                     acts: &mut Vec<Act>) {
    const ROW_H: f32 = 24.0;
    const INDENT: f32 = 14.0;
    for n in nodes {
        let has_kids = !n.children.is_empty();
        let open = !collapsed.contains(&n.path);
        // 編輯模式下整列不再吃點擊（否則會跟勾選框搶），只有名稱區塊接「選中」這一件事
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H),
            Sense::click_and_drag());
        // 所有關鍵字編輯模式都支援拖曳改層級：把每一列登記成落點，
        // 讓 digiKam 的「移動／合併」選單能判斷放開時落在哪一列。
        app.tagv_rows.push((n.path.clone(), rect));
        let selected = matches!(&app.tab().source, Source::Keyword(k) if k == &n.path);
        if resp.secondary_clicked() {
            let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
            app.tag_tree_ctx = Some((n.path.clone(), pos));
            app.tag_tree_time = ui.input(|i| i.time);
            app.tag_ctx_edit = edit;
            app.kw_ctx_sub = 0;
            // 選單互斥：開關鍵字樹選單就關掉檔案區選單，避免兩個選單疊在一起。
            app.ctx_menu = None; app.ctx_blank = false;
        }
        // digiKam 的拖曳：把關鍵字拖到別的關鍵字＝改父級、拖到照片＝貼關鍵字。
        // 只有「關鍵字」編輯面板能拖；查看面板是唯讀的，不開始拖曳、也不當落點。
        // v29.20：捲動區不再搶拖曳（drag_to_scroll=false）；拖動中再補一次起拖，
        // 免得起拖門檻被吃掉而「按下去拖不動」。
        if edit && (resp.drag_started() || (resp.dragged() && app.tag_drag.is_none())) {
            app.tag_drag = Some(n.path.clone());
            app.tag_drag_multi.clear();
            app.tag_drop_ask = true;
        }
        if edit { app.tag_rows.push((n.path.clone(), rect, depth as u8)); }
        // v29.43：拖著照片壓在關鍵字列上＝放手貼上這個關鍵字（同樣只有編輯面板收）
        if edit && app.drag_files.is_some() && resp.hovered() {
            app.drop_tag = Some(n.path.clone());
            ui.painter().rect_stroke(rect, 4.0, Stroke::new(2.0_f32, p.accent));
        }
        let inner = Rect::from_min_max(Pos2::new(rect.min.x + 6.0, rect.min.y + 1.0),
                                       Pos2::new(rect.max.x - 6.0, rect.max.y - 1.0));
        if selected {
            ui.painter().rect_filled(inner, 4.0, p.accent_soft);
        } else if resp.hovered() {
            ui.painter().rect_filled(inner, 4.0, p.hover);
        }
        let x = inner.left() + 4.0 + depth as f32 * INDENT;
        let cy = rect.center().y;
        // 展開三角（16×16）
        let tri_r = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::splat(16.0));
        let _tri = if has_kids {
            let c = tri_r.center();
            let pcol = p.weak;
            let pts = if open {
                vec![Pos2::new(c.x - 4.0, c.y - 2.5), Pos2::new(c.x + 4.0, c.y - 2.5), Pos2::new(c.x, c.y + 3.0)]
            } else {
                vec![Pos2::new(c.x - 2.5, c.y - 4.0), Pos2::new(c.x - 2.5, c.y + 4.0), Pos2::new(c.x + 3.0, c.y)]
            };
            ui.painter().add(egui::Shape::convex_polygon(pts, pcol, Stroke::NONE));
            true
        } else { false };
        // 勾選框（13×13）：三態——只有編輯面板才畫（查看面板＝唯讀，沒有勾選框）
        if edit {
            let boxr = Rect::from_center_size(Pos2::new(x + 26.0, cy), Vec2::splat(13.0));
            let on = !sel.is_empty();
            let edge = if on { p.text } else { p.weak };
            if have_all.contains(&n.path) {
                ui.painter().rect_filled(boxr, 2.0, if on { p.accent } else { p.weak });
                let pts = vec![Pos2::new(boxr.min.x + 2.5, cy), Pos2::new(boxr.min.x + 5.5, boxr.max.y - 3.0),
                               Pos2::new(boxr.max.x - 2.5, boxr.min.y + 3.0)];
                ui.painter().add(egui::Shape::line(pts, Stroke::new(crate::theme::BORDER_W, Color32::WHITE)));
            } else {
                ui.painter().rect_stroke(boxr, 2.0, Stroke::new(1.0_f32, edge));
                if have_any.contains(&n.path) {
                    ui.painter().line_segment([Pos2::new(boxr.min.x + 3.0, cy), Pos2::new(boxr.max.x - 3.0, cy)],
                        Stroke::new(crate::theme::BORDER_W, if on { p.text } else { p.weak }));
                }
            }
        }
        // 張數（右端）＋篩選箭頭（滑過才出現）
        let num = format!("{}", n.count);
        let gal = ui.painter().layout_no_wrap(num.clone(), FontId::proportional(11.0), p.weak);
        let cw = gal.size().x;
        let count_r = Rect::from_min_size(Pos2::new(inner.right() - 8.0 - cw, cy - gal.size().y * 0.5), gal.size());
        ui.painter().galley(count_r.min, gal, p.weak);
        // digiKam 的 TagCheckView／標籤清單沒有那顆「→」：點名字就是篩選，全靠點列。
        let arrow_r = count_r; // 只用來算名稱可用寬度
        let room = (count_r.left() - 8.0 - (x + 40.0)).max(0.0);
        let pp = n.path.rsplit_once('|').map(|(p, _)| p.to_string());
        let prgb = pp.as_deref().and_then(|x| crate::wairo::assigned(&format!("tag:{x}")));
        let rgb = crate::wairo::alloc_color(&format!("tag:{}", n.path), prgb, &[]);
        let dot = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let kind = node_icon_key(app, n);
        let disp = crate::opencc::to_traditional(&n.name);
        if let Some(syns) = app.cfg.tag_synonyms.get(&n.path) { if !syns.is_empty() { resp.clone().on_hover_text(format!("同義詞：{}", syns.join("、"))); } }
        let label = fit_text(&disp, 12.5, room);
        let name_x = if edit { x + 40.0 } else { x + 8.0 };
        let _ = crate::ui::kw_icon_draw(ui.painter(), Pos2::new(name_x - 12.0, cy), &kind, dot, 12.0);
        ui.painter().text(Pos2::new(name_x, cy), Align2::LEFT_CENTER, label,
            FontId::proportional(13.0), if selected { p.text } else { p.text });
        // 互動：整列一次判定，再按 x 落點分派（三角／勾選框／箭頭／名稱）。
        // 不在同一塊矩形上疊多個 widget——疊了之後內層會吃不到點擊（勾選框按了沒反應）。
        let _ar_r = arrow_r;
        if resp.clicked() {
            let click_x = ui.input(|i| i.pointer.interact_pos()).map(|q| q.x).unwrap_or(rect.center().x);
            if has_kids && click_x < x + 18.0 {
                acts.push(Act::ToggleCollapse(n.path.clone()));
                continue;
            }
            if click_x < x + 38.0 {
                if !edit {
                    // 查看面板（唯讀）：沒有勾選框，點到同一個區域＝只看這個關鍵字
                    acts.push(Act::Open(Source::Keyword(n.path.clone())));
                    continue;
                }
                // 勾選框：digiKam TagCheckView
                let applied = have_all.contains(&n.path);
                // v29.30：父級是虛的（只是分類），葉子才是實體。
                //   勾父級＝把這一族「所有葉子」貼到照片（不寫父集）；
                //   取消父級＝把這一族從照片拔掉（TagBatch 端按 `|` 節段整族處理）。
                let mut targets: Vec<String> = Vec::new();
                if has_kids {
                    if applied {
                        targets.push(n.path.clone());
                    } else {
                        // 用 cfg.tags 算葉子（跟 mark_full_parents 同一套），不要用畫面上這棵樹：
                        // 樹只收「有張數」的節點，剛建好、還沒貼過任何照片的葉子不在樹上，
                        // 用樹去湊會少貼幾條，父級就永遠湊不到「實心勾」，按第二次也取消不掉。
                        let pre = format!("{}|", n.path);
                        for t in app.cfg.tags.iter() {
                            if !t.starts_with(&pre) { continue; }
                            let tp = format!("{}|", t);
                            if !app.cfg.tags.iter().any(|u| u.starts_with(&tp)) { targets.push(t.clone()); }
                        }
                    }
                } else {
                    targets.push(n.path.clone());
                }
                if edit && (app.tag_auto == 1 || app.tag_auto == 3) {
                    let mut sub = Vec::new();
                    tag_desc_paths(n, &mut sub);
                    targets.extend(sub);
                }
                // v30.35：Parents／Both 不再把父鏈寫進照片。
                // 父級本來就由葉級完整路徑在 digiKam 裡長出來；另外寫一條父路徑只會
                // 讓照片多一個光禿禿的父標籤，還會把兄弟葉全勾上（父展開成所有子孫）。
                {
                    // 以前是「每個標籤×每張照片」各 push 一個動作，每一筆都重算一次全表，
                    // 選 30 張照片按一下勾選框要跑 30+ 次 recompute（實機直接卡住）。
                    let mut ops: Vec<(String, std::path::PathBuf, bool)> = Vec::new();
                    for t in targets.iter() {
                        for pth in sel.iter() { ops.push((t.clone(), pth.clone(), !applied)); }
                    }
                    if !ops.is_empty() { acts.push(Act::TagBatch(ops)); }
                }
                if sel.is_empty() { acts.push(Act::Open(Source::Keyword(n.path.clone()))); }
                if edit { acts.push(Act::TagSelect(n.path.clone())); }
                continue;
            }
            if edit {
                acts.push(Act::TagSelect(n.path.clone()));
            } else {
                acts.push(Act::Open(Source::Keyword(n.path.clone())));
            }
        }
        if has_kids && open {
            draw_tagview_tree(ui, app, p, &n.children, depth + 1, collapsed, have_all, have_any, sel, roots, edit, acts);
        }
    }
}
