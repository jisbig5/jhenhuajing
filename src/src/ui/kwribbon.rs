use egui::Rounding;
// Ribbon「關鍵字」主標籤：只有一顆主標籤（不可多開），子標籤由使用者自己新建，
// 子標籤靠類型圖標區分：釘選＝📌、自訂＝▦。子標籤內容就是磚塊格。


#[derive(Clone, Debug)]
pub struct KwSubTab {
    pub title: String,
}

/// 子標籤列高度（Ribbon 內嵌一行）
pub const KW_TAB_H: f32 = 26.0;
/// 單顆子標籤最小寬
pub const KW_TAB_MIN_W: f32 = 72.0;

/// 畫子標籤列。回傳：(點中的子標籤索引或 `Some(len)`＝按了「＋」, 各晶片矩形, 「＋」矩形)。
/// 定案 5：放不下往右延伸，橫向滾動＋滾輪捲動；不縮字、不換行、不出溢出箭頭。
/// 改名／右鍵刪除／拖曳排序由 home.rs 用回傳矩形做第二輪幾何互動。
pub fn kw_subtab_strip(ui: &mut egui::Ui, tabs: &[KwSubTab], active: usize, p_text: Color32, p_line: Color32, accent: Color32) -> (Option<usize>, Vec<egui::Rect>, egui::Rect) {
    let mut clicked: Option<usize> = None;
    let mut rects: Vec<egui::Rect> = Vec::new();
    let h = KW_TAB_H;
    // 「＋」固定在條尾 26px 加上 4px 留白；滾動可視區先讓出這段，
    // 否則滾到最後一顆會被＋蓋住（圖片子標籤帶早留了 plus_size+4，這裡補齊）。
    let plus_w = 30.0_f32;
    let avail_w = (ui.max_rect().width() - plus_w - 4.0).max(60.0);
    let out = crate::scrollkit::scroll_box(ui, crate::scrollkit::Axis::H, "kw_sub_strip",
        crate::scrollkit::ScrollOpts {
            max_w: Some(avail_w),
            max_h: Some(h),
            hide_bar: true,
            auto_shrink: [false, false],
            ..Default::default()
        },
        |ui| {
            let mut x = ui.max_rect().min.x;
            let y = ui.max_rect().min.y;
            for (i, t) in tabs.iter().enumerate() {
                let label = t.title.clone();
                // 寬度按實際字寬（中英混排不再用字符數估算），長名把後面標籤往右推、靠滾輪到達。
                let g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), p_text);
                let w = (g.size().x + 22.0).max(KW_TAB_MIN_W);
                let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
                let on = i == active;
                let bg = if on { accent } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(r, Rounding::same(4.0), bg);
                ui.painter().rect_stroke(r, Rounding::same(4.0), Stroke::new(1.0_f32, p_line));
                let fg = if on { Color32::WHITE } else { p_text };
                ui.painter().text(r.center(), Align2::CENTER_CENTER, &label, FontId::proportional(12.0), fg);
                let resp = ui.interact(r, egui::Id::new(("kwsubtab", i)), Sense::click());
                if resp.clicked() { clicked = Some(i); }
                rects.push(r);
                x = r.max.x + 4.0;
            }
        });
    // 定案 5：直滾輪在本橫向條上直接橫滾（egui 單軸預設不把直滾輪對到橫軸）；純滑鼠，不加鍵盤操作。
    let hovered = ui.ctx().input(|i| i.pointer.hover_pos())
        .map(|q| out.viewport.contains(q)).unwrap_or(false);
    if hovered {
        let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
        if dy != 0.0 {
            let max_off = (out.content_size.x - out.viewport.width()).max(0.0);
            let off = (out.offset.x - dy).clamp(0.0, max_off);
            crate::scrollkit::set_h_offset(&ui.ctx(), out.id, off);
        }
    }
    // 「＋」固定在條尾（不隨橫向捲動跑掉），否則子標籤一多就找不到新建按鈕。
    let plus = Rect::from_min_size(Pos2::new(ui.max_rect().max.x - 30.0, ui.max_rect().min.y), Vec2::new(26.0, h));
    ui.painter().rect_filled(plus, Rounding::same(4.0), Color32::from_rgba_unmultiplied(255, 255, 255, 235));
    ui.painter().rect_stroke(plus, Rounding::same(4.0), Stroke::new(1.0_f32, p_line));
    ui.painter().text(plus.center(), Align2::CENTER_CENTER, "+", FontId::proportional(13.0), p_text);
    let rp = ui.interact(plus, egui::Id::new("kwsubtab_new"), Sense::click());
    if rp.clicked() { clicked = Some(tabs.len()); }
    (clicked, rects, plus)
}

/// 子標籤內容：把 (名稱, 張數, 分類備援) 鋪成磚塊，回傳每顆磚矩形（拖放落點用）。
/// 磚塊只做選取與落點，點擊不打開任何內容。
pub fn kw_subtab_body(
    ui: &mut egui::Ui,
    area: egui::Rect,
    pinned: bool,
    items: &[(String, usize, Option<String>)],
    selected: &mut Option<usize>,
    app: &mut crate::app::App,
    scroll_y: f32,
    _max_rows: usize,
) -> (Vec<egui::Rect>, Option<usize>) {
    // 單行橫向磁貼：寬度由名字穩定隨機決定；scroll_y 參數復用作橫向位移。
    let names: Vec<&str> = items.iter().map(|(n, _, _)| n.as_str()).collect();
    let rects: Vec<egui::Rect> = crate::ui::kw_layout(area, &names, scroll_y);
    let mut out = Vec::new();
    let mut clicked: Option<usize> = None;
    // 同帶兄弟色相互拉開；父子色系在分配器內繼承。
    let mut used: Vec<[u8; 3]> = Vec::new();
    for (i, r) in rects.iter().enumerate() {
        let (name, cnt, cat) = &items[i];
        // 關鍵字專用淺色分配器：底色只取和色表淺色原色，父子仍沿用層級配色。
        // 與收藏夾／資料夾的通用分配器分開快取，不會互相污染候選池。
        let rgb = match cat.as_deref() {
            Some(path) => {
                let pp = path.rsplit_once('|').map(|(p, _)| p.to_string());
                let prgb = pp.as_deref().and_then(|x| crate::wairo::assigned_kw(&format!("tag:{x}")));
                crate::wairo::alloc_kw_color(&format!("tag:{path}"), prgb, &used)
            }
            None => crate::wairo::alloc_kw_top(&format!("kw:{name}"), &used),
        };
        used.push(rgb);
        // 圖標：庫存指定（向量庫認得的）優先，否則依關鍵字名稱（與分類備援）匹配，最後兜底。
        let stock = cat.as_deref().and_then(|pt| app.cfg.tag_icons.get(pt).cloned());
        let icon = match stock {
            Some(k) if crate::ui::kw_icon_known(&k) => k,
            _ => crate::ui::kw_icon(name, cat.as_deref()).to_string(),
        };
        let t = crate::ui::KwTile {
            name,
            count: *cnt,
            pinned,
            color: egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            icon,
        };
        let tag = cat.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| name.clone());
        let hv = selected == &Some(i) || app.tag_sel_multi.contains(&tag);
        let resp = crate::ui::draw_kw_tile(ui, *r, &t, hv);
        if resp.clicked() {
            let add = ui.input(|x| x.modifiers.ctrl || x.modifiers.shift);
            if add && !tag.trim().is_empty() {
                if let Some(pos) = app.tag_sel_multi.iter().position(|x| x == &tag) {
                    app.tag_sel_multi.remove(pos);
                } else {
                    app.tag_sel_multi.push(tag.clone());
                }
            } else {
                app.tag_sel_multi.clear();
            }
            *selected = Some(i);
            clicked = Some(i);
        }
        // 關鍵字磚起拖：交給全域 draw_tag_drag 畫小牌並處理落點
        // （拖到關鍵字列＝改層級；拖到照片＝打標；拖到資料夾＝整夾照片打標）。
        // Ctrl/Shift 多選後，拖任一顆就把整組關鍵字一起帶走。
        if resp.drag_started() {
            if !tag.trim().is_empty() {
                if app.tag_sel_multi.contains(&tag) && app.tag_sel_multi.len() > 1 {
                    app.tag_drag_multi = app.tag_sel_multi.clone();
                } else {
                    app.tag_drag_multi.clear();
                }
                app.tag_drag = Some(tag);
                app.tag_drop_ask = false;
            }
        }
        // 磚右鍵：記錄名稱／類型／位置，交給上層畫選單（改名／刪除）。
        if resp.secondary_clicked() {
            let pos = ui.ctx().input(|k| k.pointer.interact_pos()).unwrap_or(r.center());
            let tag_path = cat.clone().unwrap_or_default();
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new("kwtile_ctx"),
                    (name.clone(), pinned, tag_path, pos.x, pos.y));
                d.insert_temp(egui::Id::new("kwtile_ctx_t"), ui.ctx().input(|k| k.time));
            });
        }
        out.push(*r);
    }
    (out, clicked)
}

/// 釘選型子標籤的磚：直接取關鍵字樹的節點（節點名＝磚名、底下張數＝磚上張數、路徑＝分類備援）。
/// 這就是「釘選指的是原來關鍵字樹上的內容釘選」。
pub fn kw_items_from_tree(tree: &[crate::app::TagNode]) -> Vec<(String, usize, Option<String>)> {
    tree.iter().map(|n| (n.name.clone(), n.count, Some(n.path.clone()))).collect()
}

/// 依子標籤類型鋪磚並回傳落點矩形。
pub fn kw_subtab_render(
    ui: &mut egui::Ui,
    area: egui::Rect,
    pinned: bool,
    items: &[(String, usize, Option<String>)],
    selected: &mut Option<usize>,
    app: &mut crate::app::App,
    scroll_y: f32,
    max_rows: usize,
) -> (Vec<egui::Rect>, Option<usize>) {
    if items.is_empty() {
        ui.painter().rect_stroke(area.shrink(4.0), Rounding::same(6.0),
            egui::Stroke::new(1.0_f32, Color32::from_gray(190)));
        ui.painter().text(area.center(), Align2::CENTER_CENTER,
            if pinned { "把關鍵字樹上的節點釘選到這裡" } else { "把資料夾拖進來，名稱即新關鍵字" },
            FontId::proportional(12.0), Color32::from_gray(120));
        return (Vec::new(), None);
    }
    kw_subtab_body(ui, area, pinned, items, selected, app, scroll_y, max_rows)
}
