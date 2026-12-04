// 面板停靠／收藏與標籤面板（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）


// v1.190 P5②：ribbon_search（右上角搜尋框）連定義帶調用徹底刪除。
// 刪除原因：搜尋列早已從功能區移除（見 C15），此函數為無調用死碼；保留半截只會讓
// 後續維護者以為還有第二條搜尋入口。search_open／search_focus 欄位由其他搜尋面板沿用，保留。








fn tag_desc_paths(n: &TagNode, out: &mut Vec<String>) {
    for c in n.children.iter() { out.push(c.path.clone()); tag_desc_paths(c, out); }
}

/// 關鍵字「編輯」面板——照 digiKam 的 Tag Check View（`core/libs/tags/widgets/tagcheckview.cpp`）：
/// 一棵帶三態勾選框的關鍵字樹（全部有＝實心勾、部分有＝橫線、沒有＝空框）＋張數；
/// 勾選＝把這個關鍵字加給選取的照片、取消＝從照片移除；點名字＝選中它（右側屬性可編）。
/// 標題列的「自動勾選」＝digiKam 的 Toggle Auto（None／子／父／兩者）。
fn kw_edit_body(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // 每幀重登記拖曳落點：關鍵字樹／編輯面板切換时不殘留上一面板的列矩形。
    app.tagv_rows.clear();
    app.tag_rows.clear();
    // v29.20：三個面板共用一份「只含目前資料夾」的快取樹，不再每幀整棵複製
    let tl_arc = app.tagtree_local_arc();
    ui.add_space(4.0);
    // v2.1.0：使用者要求移除「關鍵字管理員」入口（三欄視窗已廢除），此處不再放任何按鈕。
    // v1.80：工作區改成「只列葉層、扁平」之後，父／子／孫的自動勾選連動沒有對象了，
    // 這一排只留「全部加上」。
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if small_btn(ui, "全部加上", p).clicked() {
            let seln = app.selected_paths();
            // digiKam：每個節點都是可以被單獨 assign 的 tag，所以「全部加上」就是
            // 把樹上每一條（父與子都算）各自貼成一條記錄，不替使用者挑層級。
            // v29.30（Lightroom）：只貼葉子。父級只是路徑的一段，不是獨立關鍵字；
            // 全貼（含父）等於把「自然」「季節」單獨寫進照片，正是要避免的父集。
            fn all(n: &TagNode, seln: &[std::path::PathBuf], ops: &mut Vec<(String, std::path::PathBuf, bool)>) {
                if n.children.is_empty() {
                    for q in seln.iter() { ops.push((n.path.clone(), q.clone(), true)); }
                }
                for c in n.children.iter() { all(c, seln, ops); }
            }
            let mut ops: Vec<(String, std::path::PathBuf, bool)> = Vec::new();
            for n in tl_arc.iter() { all(n, &seln, &mut ops); }
            if !ops.is_empty() { acts.push(Act::TagBatch(ops)); }
            else { app.toast = Some(("先選照片，再按「全部加上」".to_string(), 0.0)); }
        }
    });
    // v1.80：沒有樹了，展開／收合兩顆一起下架；只留「只看已勾選」。
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        // 這個資料夾的關鍵字本來就只會列出「有圖的」；真正難找的是「這幾張選取的照片上
        // 到底打了哪幾個」——所以這裡過濾的是「已勾選」（已套用到選取照片）的關鍵字。
        let on = app.kw_only_checked;
        let resp = small_btn(ui, if on { "只看已勾選" } else { "列出全部" }, p);
        if resp.clicked() {
            if app.selected_paths().is_empty() {
                app.toast = Some(("先選照片，才能只看已勾選的關鍵字".into(), 0.0));
            } else { app.kw_only_checked = !on; }
        }
        if on { resp.on_hover_text("只顯示已套用到選取照片的關鍵字"); }
    });
    let q = app.cfg.kw_search.trim().to_lowercase();
    // v1.80（使用者定調）：關鍵字工作區只列「葉層」關鍵字——沒有子節點的才算一條，
    // 父／爺層只是路徑的中間段，不再當成獨立條目、也不做縮排分級。
    // 做法：把目前在這個資料夾出現過的樹（tagtree_local_arc）攤平，取 leaves，依名稱排序。
    fn leaves_of<'a>(nodes: &'a [TagNode], out: &mut Vec<&'a TagNode>) {
        for n in nodes {
            if n.children.is_empty() { out.push(n); } else { leaves_of(&n.children, out); }
        }
    }
    let sel = app.selected_paths();
    let mut any: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut cnt: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    // 只掃「被選取的那幾張」，不再整份清單掃一遍
    for sp in app.sel.iter() {
        if let Some(it) = app.item_by_path(sp) {
            if let Some(m) = &it.meta {
                for k in &m.keywords {
                    any.insert(k.clone());
                    *cnt.entry(k.clone()).or_insert(0) += 1;
                }
            }
        }
    }
    let n_sel = sel.len();
    let have_all: std::collections::HashSet<String> = if n_sel == 0 { Default::default() }
        else { cnt.iter().filter(|(_, c)| **c >= n_sel).map(|(k, _)| k.clone()).collect() };
    let empty = std::collections::HashSet::new();
    let have_any_ref = if n_sel == 0 { &empty } else { &any };
    // 葉層不會有子節點，這一組折疊狀態永遠是空的；沿用同一個繪製函式才不必再做一份。
    let collapsed: std::collections::HashSet<String> = app.collapsed.clone();

    let mut leaves: Vec<TagNode> = Vec::new();
    {
        let mut lv: Vec<&TagNode> = Vec::new();
        leaves_of(tl_arc.as_slice(), &mut lv);
        for n in lv {
            // 篩選字比對整條路徑（打「季節」也能找到「自然|季節|冬天」這種葉子）
            if !q.is_empty() && !crate::opencc::to_traditional(&n.path).to_lowercase().contains(&q) { continue; }
            leaves.push(TagNode { name: n.name.clone(), path: n.path.clone(), count: n.count, children: Vec::new() });
        }
    }
    // 「只看已勾選」：留下選取照片上真的打了的葉層
    if app.kw_only_checked && n_sel > 0 { leaves.retain(|n| have_any_ref.contains(&n.path)); }
    leaves.sort_by(|a, b| {
        crate::opencc::to_traditional(&a.name).to_lowercase()
            .cmp(&crate::opencc::to_traditional(&b.name).to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });

    // Ribbon「新增」的自訂關鍵字磚（cfg.kw_tiles，不進關鍵字樹）：在編輯面板臨時置頂，
    // 與樹裡既有標籤以分隔線區分；釘選自樹的條目不進這份，同名已在樹上的不重複列。
    // 查看（瀏覽）面板不套用此原則。
    let leaf_paths: std::collections::HashSet<&str> = leaves.iter().map(|n| n.path.as_str()).collect();
    let mut fresh_seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut fresh: Vec<TagNode> = Vec::new();
    for (_, name) in app.cfg.kw_tiles.iter() {
        if leaf_paths.contains(name.as_str()) { continue; }
        if !fresh_seen.insert(name.clone()) { continue; }
        fresh.push(TagNode { name: name.clone(), path: name.clone(), count: 0, children: Vec::new() });
    }
    fresh.sort_by(|a, b| {
        crate::opencc::to_traditional(&a.name).to_lowercase()
            .cmp(&crate::opencc::to_traditional(&b.name).to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });

    let avail = ui.available_height().max(80.0);
    scroll_box(ui, Axis::V, "kw_edit_tree", ScrollOpts { max_h: Some(avail), drag: true, auto_shrink: [false, false], ..Default::default() }, |ui| {
            if fresh.is_empty() && leaves.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(if q.is_empty() {
                    "這個資料夾還沒有任何關鍵字"
                } else {
                    "沒有符合的關鍵字"
                }).size(11.0).color(p.weak));
            }
            let fresh_list = fresh.clone();
            for n in fresh.iter() {
                draw_tagview_tree(ui, app, p, std::slice::from_ref(n), 0, &collapsed, &have_all, have_any_ref, &sel, fresh_list.as_slice(), true, acts);
            }
            if !fresh.is_empty() && !leaves.is_empty() {
                ui.add_space(4.0);
                let (sep_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
                ui.painter().line_segment([sep_r.min, sep_r.max], egui::Stroke::new(1.0_f32, p.border));
                ui.add_space(4.0);
            }
            let list = leaves.clone();
            for n in leaves.iter() {
                draw_tagview_tree(ui, app, p, std::slice::from_ref(n), 0, &collapsed, &have_all, have_any_ref, &sel, list.as_slice(), true, acts);
            }
        });
    // ── 打標建議詞（LightCraft）：共現優先、前綴優先、排除已打上的詞 ──
    // 資料只從「目前詞表＋目前資料夾照片」算，不建私有庫。點一下就套用到選取照片。
    {
        let seln = app.selected_paths();
        if !seln.is_empty() {
            let mut already: Vec<String> = Vec::new();
            for sp in &seln {
                if let Some(it) = app.item_by_path(sp) {
                    if let Some(m) = &it.meta {
                        for k in &m.keywords { if !already.contains(k) { already.push(k.clone()); } }
                    }
                }
            }
            let cooccur: Vec<Vec<String>> = app.items().iter().filter_map(|it| {
                it.meta.as_ref().map(|m| m.keywords.clone()).filter(|v| !v.is_empty())
            }).collect();
            let sugg = crate::app::suggest_keywords(&app.tag_new_child, &app.cfg.tags, &cooccur, &already, 5);
            if !sugg.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("建議").size(10.0).color(p.weak));
                    for s in sugg.iter() {
                        let leaf = crate::opencc::to_traditional(s.rsplit('|').next().unwrap_or(s));
                        let resp = small_btn(ui, &leaf, p);
                        if resp.clicked() {
                            let mut ops = Vec::new();
                            for sp in &seln { ops.push((s.clone(), sp.clone(), true)); }
                            if !ops.is_empty() { acts.push(Act::TagBatch(ops)); }
                            app.toast = Some((format!("已套用建議詞「{}」", leaf), 0.0));
                        }
                        resp.on_hover_text(format!("點一下＝套用到選取照片（{}）", s.replace('|', " › ")));
                    }
                });
            }
        }
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let mut t = app.tag_new_child.clone();
        let w = (ui.available_width() - 18.0).max(60.0);
        let resp = ui.add(egui::TextEdit::singleline(&mut t).hint_text("在此輸入關鍵字，Enter 加入")
            .desired_width(w).font(FontId::proportional(12.0)));
        if resp.changed() { app.tag_new_child = t.clone(); }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let v = app.tag_new_child.trim().to_string();
            if !v.is_empty() { acts.push(Act::NewTagChild(v)); app.tag_new_child.clear(); }
        }
        // 定案 3：空詞右鍵「新增關鍵字」等價入口——不進樹，只在 Ribbon 磚區長一顆冷色方塊。
        // 純滑鼠：打完名字按這顆即可，不需要 Enter。
        if small_btn(ui, "加到磚區", p).clicked() {
            let v = app.tag_new_child.trim().to_string();
            if !v.is_empty() {
                let sub = app.cfg.kw_subs_active;
                if app.kw_add_tile(sub, &v) { app.tag_new_child.clear(); }
            }
        }
    });
    // 右鍵選單（v30.16）：TagCheckView 的 Check／Select／Toggle Auto
    // ＋ TagFolderView 的完整標籤動作，每一項都接真正會執行的 Act。
    dk_edit_ctx_menu(ui, app, p, acts);
    tag_icon_pick_popup(ui.ctx(), app, p, acts);
    ui.add_space(4.0);
}


// ---------------- v11：可拆離面板（收藏欄／資料夾樹／關鍵字） ----------------
/// 面板標題列：左邊是拖曳區（拖＝移動或拆離），右邊兩顆「浮動」「關」。
/// 回傳（點浮動, 點關閉, 拖曳位移）。
// ---------------- v12：拖拽式停靠面板（既有設計的組合／分離／收邊／選項卡） ----------------

fn pnl_gid(key: &str) -> u8 { match key { "info" => 6, _ => 3 } }



fn pnl_title(key: &str) -> &'static str { match key { "info" => "資訊", _ => "關鍵字" } }

/// P21：關鍵字面板雙模式外殼。`kw_mode` 0＝套用/編輯，1＝瀏覽；
/// 切換不重建面板，展開/選中/滾動由各自宿主狀態保留。
fn kw_panel_body(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // Windows 分段摺疊面板式收合把：展開＝新版關鍵字面板，收合＝關鍵字樹豎排。
    let fold_rect = Rect::from_min_size(
        Pos2::new(ui.max_rect().max.x - 26.0, ui.max_rect().min.y + 2.0), Vec2::new(22.0, 20.0));
    let fr = ui.interact(fold_rect, egui::Id::new("kw_fold_btn"), Sense::click());
    let glyph = "⌃";
    ui.painter().text(fold_rect.center(), Align2::CENTER_CENTER, glyph,
        FontId::proportional(13.0), if fr.hovered() { p.accent } else { p.text });
    if fr.clicked() { app.cfg.pnl_tags.fold = true; app.mark_cfg_dirty(); return; }
    // 單行控制頭：搜尋框（彈性）＋ 套用／瀏覽 分段控件（panelhead 共享元件接入）。
    let mut q = app.cfg.kw_search.clone();
    let actions = vec![
        crate::panelhead::HeadAct::Chip { label: "套用".into(), active: app.cfg.kw_mode == 0 },
        crate::panelhead::HeadAct::Chip { label: "瀏覽".into(), active: app.cfg.kw_mode == 1 },
    ];
    let act_w = [46.0_f32, 46.0_f32];
    let resp = crate::panelhead::panel_head(
        ui, p, "", None, &actions, &act_w, Some(&mut q), "搜尋…", false, "kw_head",
    );
    app.cfg.kw_search = q;
    if let Some(sel) = resp.clicked {
        match sel {
            0 => { app.cfg.kw_mode = 0; app.mark_cfg_dirty(); }
            1 => {
                // 「關鍵字瀏覽」＝直接摺疊面板，收成 225px 關鍵字樹瀏覽態。
                app.cfg.kw_mode = 1;
                app.cfg.pnl_tags.fold = true;
                app.mark_cfg_dirty();
            }
            _ => {}
        }
    }
    if app.cfg.kw_mode == 1 {
        tagview_panel_body(ui, app, p, acts);
    } else {
        kw_edit_body(ui, app, p, acts);
    }
}
/// 這一組的組長（組長 key 決定整組的停靠方式）
fn gid_leader(app: &App, gid: u8) -> &'static str {
    for k in crate::app::PNL_KEYS { if pnl_eff(app, k) == gid { return k; } }
    "tags"
}

fn pnl_eff(app: &App, key: &str) -> u8 {
    let g = crate::app::pnl_of(&app.cfg, key).group;
    if g == 0 { pnl_gid(key) } else { g }
}

fn pnl_st_mut<'a>(app: &'a mut App, key: &str) -> &'a mut crate::app::PanelState {
    crate::app::pnl_of_mut(&mut app.cfg, key)
}



/// 普通視圖「圖片陰影」滑桿上限：再深就會頂到格線，所以封頂在 18
pub const SHADOW_MAX: f32 = 18.0;

#[cfg(test)]
/// 豎排導軌標題四周預留的內縮：單字 ink 不貼卡片圓角邊、不壓框線。
const RAIL_PAD_X: f32 = 3.0;
#[cfg(test)]
const RAIL_PAD_Y: f32 = 5.0;

#[cfg(test)]
/// 按導軌條矩形預算豎排字號（純函數）：寬度方向單字按 1em 見方預留，高度方向按行均分，
/// 兩者取小；封頂 `fs_max`、保底 8.0。條寬／條高不足時先縮字，不讓字形溢出卡片。
fn rail_fit_fs(strip: Rect, n: usize, fs_max: f32) -> f32 {
    let n = n.max(1) as f32;
    let by_w = (strip.width() - RAIL_PAD_X * 2.0).max(8.0);
    let by_h = (strip.height() - RAIL_PAD_Y * 2.0).max(8.0) / n;
    by_w.min(by_h).min(fs_max).max(8.0)
}

#[cfg(test)]
/// 滾動邊緣判定：回傳（頂端還有未顯示內容, 底端還有未顯示內容）。
/// 純幾何判定，不碰 UI；容差 1px 避免貼邊時抖出半透明帶。
fn edge_fade_edges(offset_y: f32, content_h: f32, view_h: f32) -> (bool, bool) {
    const EPS: f32 = 1.0;
    let top = offset_y > EPS;
    let bottom = content_h - offset_y - view_h > EPS;
    (top, bottom)
}





// ---------------- 既有設計 風：浮動面板的標題列 ----------------
// 規格抄 既有設計的獨立面板：左上一個「葉籤」把標題裝起來（上圓角、比身體亮一階、
// 上緣一道高光），右邊釘住／收邊／關閉三顆自繪圖標，整列是上亮下暗的漸層，下緣一條 1px 分隔。


// ---------------- P-HIDE：邊緣漸顯（2026-11-23） ----------------











/// 面板矩形（純幾何）：dock 1=貼左、2=貼右、3=浮動(x,y,w,h)、其餘=不畫。
/// 貼邊時高度從 Ribbon 下緣一路填到視窗底部；浮動時用記住的 x/y/w/h。
/// 抽成純函式，讓拖曳判定與繪製都用同一份座標，不會差幾個像素。
/// 關鍵字與資訊（擱置骨架）兩塊共用同一份幾何。
fn kw_panel_rect(st: &crate::app::PanelState, screen: Rect, top: f32) -> Option<Rect> {
    match st.dock {
        1 | 2 => {
            let pw = st.w.clamp(230.0, 520.0).min(screen.width() - 8.0);
            let y = top + 2.0;
            let ph = (screen.max.y - y).max(120.0);
            let x = if st.dock == 1 { screen.min.x } else { screen.max.x - pw };
            Some(Rect::from_min_max(Pos2::new(x, y),
                Pos2::new((x + pw).min(screen.max.x), (y + ph).min(screen.max.y))))
        }
        3 => {
            let w = st.w.clamp(200.0, 560.0);
            let h = st.h.clamp(180.0, screen.height() - 20.0);
            let x = st.x.clamp(screen.min.x, screen.max.x - w);
            let y = st.y.clamp(top, screen.max.y - h);
            Some(Rect::from_min_max(Pos2::new(x, y), Pos2::new(x + w, y + h)))
        }
        _ => None,
    }
}

/// 面板標題列的圖標（照 LightCraft 的語義：關鍵字＝標籤、資訊＝文件）。
/// 不靠 kw_icon_draw（那套只認關鍵字分類名），這裡自繪兩個 13px 小圖標。
fn panel_head_icon(p: &egui::Painter, c: Pos2, key: &str, ink: Color32) {
    let s = 13.0f32;
    let o = Pos2::new(c.x - s * 0.5, c.y - s * 0.5);
    let rr = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(Pos2::new(o.x + x, o.y + y), Vec2::new(w, h))
    };
    match key {
        "info" => {
            // 文件＋一橫一橫的文字線
            p.rect_stroke(rr(2.0, 1.0, 9.0, 11.0), 1.0, Stroke::new(1.2, ink));
            p.line_segment([Pos2::new(o.x + 4.0, o.y + 4.5), Pos2::new(o.x + 9.0, o.y + 4.5)], Stroke::new(1.0, ink));
            p.line_segment([Pos2::new(o.x + 4.0, o.y + 7.0), Pos2::new(o.x + 9.0, o.y + 7.0)], Stroke::new(1.0, ink));
            p.line_segment([Pos2::new(o.x + 4.0, o.y + 9.5), Pos2::new(o.x + 8.0, o.y + 9.5)], Stroke::new(1.0, ink));
        }
        _ => {
            // 標籤：斜角牌＋孔
            let v: Vec<Pos2> = vec![
                Pos2::new(o.x + 1.0, o.y + 1.0), Pos2::new(o.x + 8.5, o.y + 1.0),
                Pos2::new(o.x + 12.0, o.y + 4.5), Pos2::new(o.x + 8.5, o.y + 8.0),
                Pos2::new(o.x + 1.0, o.y + 8.0),
            ];
            p.add(egui::Shape::line(v, Stroke::new(1.2, ink)));
            p.circle_filled(Pos2::new(o.x + 3.5, o.y + 4.5), 1.0, ink);
        }
    }
}

/// 資訊面板擱置骨架的內容：只畫一行說明，本版不繪製色彩／中繼資料等內容。
fn info_panel_placeholder(ui: &mut Ui, p: &Pal) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new("資訊面板").size(14.0).color(p.text));
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new("骨架保留，內容暫擱置。").size(11.0).color(p.weak));
    });
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new("可拖標題列與關鍵字面板合併成一組。").size(11.0).color(p.weak));
    });
}

/// 面板組合（照 LightCraft docking 行為）：
/// - 每塊面板可拖標題列拆離成浮動、拖到視窗左／右緣吸附回去；
/// - 拖一塊的標題列到另一塊面板上＝合成一個帶選項卡（tab）的窗口；
/// - 組內用 tab 切換顯示哪一塊；從組內拖出＝拆離；
/// - 內緣拖曳縮放；標題列左側是自繪面板圖標（關鍵字＝標籤、資訊＝文件）。
/// 資訊面板擱置：骨架在、預設不顯示，但一旦打開就與關鍵字面板共用整套組合。
fn panels_win11(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let screen = ctx.screen_rect();
    let top = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache")))
        .unwrap_or(216.0);

    // 可見面板：dock != 0 的都畫。按 group 分窗口（group=0 各成一窗）。
    let keys: Vec<&'static str> = crate::app::PNL_KEYS.iter().copied()
        .filter(|k| crate::app::pnl_of(&app.cfg, k).dock != 0)
        .collect();
    if keys.is_empty() { return; }

    // 每幀先把各窗口矩形登記給全局（拖曳命中別塊面板用）。
    // 窗口＝每塊 group=0 的面板各自一個，或同一 group 共用組長那個。
    let mut windows: Vec<(u8, &'static str, Vec<&'static str>, Option<Rect>)> = Vec::new();
    let mut seen_groups: Vec<u8> = Vec::new();
    for &k in &keys {
        let st = crate::app::pnl_of(&app.cfg, k);
        let g = if st.group == 0 { 0 } else { st.group };
        if g == 0 {
            let s = crate::app::pnl_of(&app.cfg, k);
            windows.push((0, k, vec![k], kw_panel_rect(s, screen, top)));
        } else if let Some(i) = seen_groups.iter().position(|x| *x == g) {
            windows[i].2.push(k);
        } else {
            seen_groups.push(g);
            let s = crate::app::pnl_of(&app.cfg, k);
            windows.push((g, k, vec![k], kw_panel_rect(s, screen, top)));
        }
    }

    let q = ctx.input(|i| i.pointer.interact_pos());
    let down = ctx.input(|i| i.pointer.primary_down());
    let pressed_now = ctx.input(|i| i.pointer.primary_pressed());

    // ── 標題列按下：記住「哪一塊 + 按下點」。用全域 pointer，游標離開標題列也不會斷 ──
    if pressed_now {
        if let Some(c) = q {
            'outer: for (_, leader, members, wr) in &windows {
                let Some(r) = wr else { continue };
                let head = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + 34.0));
                if !head.contains(c) { continue; }
                // 關閉鈕不吃拖曳
                let close_r = Rect::from_min_size(Pos2::new(head.max.x - 30.0, head.center().y - 11.0), Vec2::splat(22.0));
                if close_r.contains(c) { continue; }
                // 判斷按到哪個 tab（組內多塊）：落在 tab 帶就切到那塊，但仍允許拖整窗。
                let active = active_member(app, *leader, members);
                app.panel_press = Some((active.to_string(), c));
                break 'outer;
            }
        }
    }

    // ── 拖曳结算 ──
    if let Some((k, o)) = app.panel_press.clone() {
        if !down {
            let st = crate::app::pnl_of(&app.cfg, &k).clone();
            if st.dock == 3 {
                if let Some(c) = q {
                    // 先判「是否拖到另一塊面板上」→ 合併成 tab 組。
                    let mut merge_into: Option<(u8, &'static str)> = None;
                    for (gid, leader, members, wr) in &windows {
                        if members.contains(&k.as_str()) { continue; }
                        if let Some(r) = wr {
                            if r.contains(c) {
                                let g = if *gid == 0 { next_group_id(app) } else { *gid };
                                merge_into = Some((g, *leader));
                                break;
                            }
                        }
                    }
                    if let Some((g, leader)) = merge_into {
                        merge_panel_into_group(&mut app.cfg, &k, leader, g);
                        app.toast = Some((format!("已與另一面板合併（點標題列下方可切換）"), 0.0));
                    } else {
                        // 沒命中別塊 → 邊緣吸附或留浮動。
                        let edge = (screen.width() * 0.12).max(80.0);
                        let nd = if c.x < screen.min.x + edge { 1 }
                                 else if c.x > screen.max.x - edge { 2 }
                                 else { 3 };
                        let s = pnl_st_mut(app, &k);
                        s.dock = nd;
                    }
                }
            }
            app.panel_press = None;
            app.panel_drag = None;
            app.mark_cfg_dirty();
        } else if let Some(c) = q {
            if c.distance(o) > 8.0 {
                let st = crate::app::pnl_of(&app.cfg, &k).clone();
                // 從組內拖出：先拆成自己一組（group=0），再拆離成浮動。
                if st.group != 0 {
                    let s = pnl_st_mut(app, &k);
                    s.group = 0;
                }
                if st.dock != 3 {
                    let rmin = windows.iter()
                        .find(|(_, _, m, _)| m.contains(&k.as_str()))
                        .and_then(|(_, _, _, r)| *r).map(|r| r.min).unwrap_or(o);
                    let off = o - rmin;
                    app.panel_drag_off = off;
                    let s = pnl_st_mut(app, &k);
                    s.dock = 3;
                    s.x = c.x - off.x;
                    s.y = c.y - off.y;
                } else {
                    let off = app.panel_drag_off;
                    let s = pnl_st_mut(app, &k);
                    s.x = c.x - off.x;
                    s.y = c.y - off.y;
                }
                app.panel_drag = Some(k.clone());
                app.mark_cfg_dirty();
                ctx.request_repaint();
            }
        }
    }

    // ── 逐窗口繪製 ──
    for (gid, leader, members, _) in &windows {
        // 組長狀態決定窗口幾何（組內共用）。
        let st = crate::app::pnl_of(&app.cfg, leader).clone();
        let Some(r) = kw_panel_rect(&st, screen, top) else { continue };
        let head_h = 34.0;
        let head = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + head_h));
        let cs = 22.0;
        let close_r = Rect::from_min_size(Pos2::new(head.max.x - 8.0 - cs, head.center().y - cs / 2.0), Vec2::splat(cs));
        let tab_top = head.max.y;
        let tab_h = if members.len() > 1 { 26.0 } else { 0.0 };
        let body_top = tab_top + tab_h;

        // 每次绘製重算窗口矩形，覆蓋前面收集的（同座標，只是確保一致）。
        let area_id = egui::Id::new(format!("pnl_win_{}_{}", gid, leader));

        egui::Area::new(area_id)
            .order(egui::Order::Middle)
            .fixed_pos(r.min)
            .show(ctx, |ui| {
                ui.set_width(r.width());
                ui.set_min_height(r.height());
                let round = match st.dock {
                    1 => egui::Rounding { nw: 0.0, sw: 0.0, ne: 8.0, se: 8.0 },
                    2 => egui::Rounding { nw: 8.0, sw: 8.0, ne: 0.0, se: 0.0 },
                    _ => egui::Rounding::same(8.0),
                };
                if st.dock == 3 {
                    for (grow, a) in [(1.0_f32, 20u8), (3.0, 12), (6.0, 7)] {
                        ui.painter().rect_filled(r.expand(grow), egui::Rounding::same(10.0), Color32::from_black_alpha(a));
                    }
                }
                ui.painter().rect_filled(r, round, p.panel);
                ui.painter().rect_stroke(r, round, Stroke::new(1.0_f32, crate::theme::frame_line(p)));

                // 標題列：圖標＋標題；右側關閉（關掉整組）。
                ui.painter().rect_filled(head, egui::Rounding { nw: round.nw, ne: round.ne, sw: 0.0, se: 0.0 },
                    crate::theme::lighten(p.panel, 4));
                ui.painter().hline(head.x_range(), head.max.y, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                let active = active_member(app, *leader, members);
                let ic = Pos2::new(head.min.x + 15.0, head.center().y);
                panel_head_icon(ui.painter(), ic, active, p.accent);
                ui.painter().text(Pos2::new(head.min.x + 30.0, head.center().y), Align2::LEFT_CENTER,
                    pnl_title(active), FontId::proportional(13.0), p.text);
                let close = ui.interact(close_r, egui::Id::new(format!("pnl_close_{}", leader)), egui::Sense::click());
                if close.hovered() { ui.painter().rect_filled(close_r, 5.0, p.hover); }
                ui.painter().text(close_r.center(), Align2::CENTER_CENTER, "×", FontId::proportional(17.0), p.weak);
                if close.clicked() {
                    // 關掉：組長 dock=0 即整組不畫；組員各自收起。
                    for m in members {
                        let s = pnl_st_mut(app, m);
                        s.dock = 0;
                    }
                    app.mark_cfg_dirty();
                }

                // 選項卡帶：組內多塊時畫，點一下切換目前顯示誰。
                if members.len() > 1 {
                    let band = Rect::from_min_max(Pos2::new(r.min.x, tab_top), Pos2::new(r.max.x, body_top));
                    ui.painter().rect_filled(band, 0.0, p.panel);
                    let mut x = r.min.x + 4.0;
                    for &m in members {
                        let w = 62.0f32;
                        let tr = Rect::from_min_size(Pos2::new(x, tab_top + 2.0), Vec2::new(w, tab_h - 4.0));
                        let on = m == active;
                        if on {
                            ui.painter().rect_filled(tr, 4.0, p.accent.gamma_multiply(0.28));
                        }
                        let resp = ui.interact(tr, egui::Id::new(format!("pnl_tab_{}_{}", leader, m)), egui::Sense::click());
                        if resp.hovered() && !on { ui.painter().rect_filled(tr, 4.0, p.hover); }
                        ui.painter().text(tr.center(), Align2::CENTER_CENTER, pnl_title(m),
                            FontId::proportional(11.0), if on { p.accent } else { p.weak });
                        if resp.clicked() {
                            let s = pnl_st_mut(app, leader);
                            s.tab = members.iter().position(|x| *x == m).unwrap_or(0);
                            app.mark_cfg_dirty();
                        }
                        x += w + 2.0;
                    }
                }

                // 內容區：只畫目前 active 那塊。
                let body = Rect::from_min_max(Pos2::new(r.min.x, body_top), r.max);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| {
                    ui.set_clip_rect(body);
                    let mut inner = ui.max_rect();
                    inner.set_top(body_top + 2.0);
                    inner.set_bottom(r.max.y - 2.0);
                    inner.set_left(r.min.x + 2.0);
                    inner.set_right(r.max.x - 2.0);
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                        match active {
                            "info" => info_panel_placeholder(ui, p),
                            _ => kw_panel_body(ui, app, p, acts),
                        }
                    });
                });

                // ── 內緣縮放：貼左拖右緣、貼右拖左緣、浮動拖右緣改寬、下緣改高 ──
                let grip_w = 6.0f32;
                let grip = if st.dock == 2 {
                    Rect::from_min_size(Pos2::new(r.min.x - 2.0, body_top + 6.0),
                        Vec2::new(grip_w, (r.height() - head_h - tab_h - 12.0).max(20.0)))
                } else {
                    Rect::from_min_size(Pos2::new(r.max.x - 4.0, body_top + 6.0),
                        Vec2::new(grip_w, (r.height() - head_h - tab_h - 12.0).max(20.0)))
                };
                let g = ui.interact(grip, egui::Id::new(format!("pnl_resize_w_{}", leader)), egui::Sense::drag());
                if g.hovered() || g.dragged() {
                    ui.painter().rect_filled(grip.shrink2(Vec2::new(1.5, 0.0)), 3.0, p.accent.gamma_multiply(0.6));
                }
                if g.dragged() {
                    let dx = g.drag_delta().x;
                    let s = pnl_st_mut(app, leader);
                    let nw = (s.w + if st.dock == 2 { -dx } else { dx }).clamp(230.0, 520.0);
                    s.w = nw.min(screen.width() - 8.0);
                    app.mark_cfg_dirty();
                }
                if st.dock == 3 {
                    let grip_h = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.max.y - 4.0),
                        Vec2::new((r.width() - 16.0).max(20.0), grip_w));
                    let gh = ui.interact(grip_h, egui::Id::new(format!("pnl_resize_h_{}", leader)), egui::Sense::drag());
                    if gh.hovered() || gh.dragged() {
                        ui.painter().rect_filled(grip_h.shrink2(Vec2::new(0.0, 1.5)), 3.0, p.accent.gamma_multiply(0.6));
                    }
                    if gh.dragged() {
                        let dy = gh.drag_delta().y;
                        let s = pnl_st_mut(app, leader);
                        s.h = (s.h + dy).clamp(180.0, screen.height() - 20.0);
                        app.mark_cfg_dirty();
                    }
                }
            });
    }
}

/// 組內目前顯示的面板 key：用組長的 `tab` 索引，越界回第一個。
fn active_member(app: &App, leader: &str, members: &[&'static str]) -> &'static str {
    if members.len() <= 1 { return members[0]; }
    let t = crate::app::pnl_of(&app.cfg, leader).tab;
    members.get(t).copied().unwrap_or(members[0])
}

/// 找一個沒被佔用的 group 號（合併新組用）。
fn next_group_id(app: &App) -> u8 {
    let mut g = 1u8;
    loop {
        if !crate::app::PNL_KEYS.iter().any(|k| crate::app::pnl_of(&app.cfg, k).group == g) {
            return g;
        }
        g += 1;
        if g == 0 { return 1; }
    }
}

/// 把 `dragged` 併進 `leader` 所在的 tab 組。
/// 舊寫法只改被拖那塊的 group，目標還留在 group=0，下一幀根本沒合併；
/// 這裡兩塊都改成同一組，並把組長的 tab 指向剛拖進來的那塊。
fn merge_panel_into_group(cfg: &mut crate::app::Config, dragged: &str, leader: &str, gid: u8) {
    let leader_dock = crate::app::pnl_of(cfg, leader).dock;
    let tab = crate::app::PNL_KEYS.iter().position(|k| *k == dragged).unwrap_or(0);
    {
        let s = crate::app::pnl_of_mut(cfg, leader);
        s.group = gid;
        s.tab = tab;
    }
    let s = crate::app::pnl_of_mut(cfg, dragged);
    s.group = gid;
    s.dock = leader_dock;
    s.tab = 0;
    s.solo = false;
}














/// 關鍵字拖曳的可視回饋（digiKam 的拖放）：跟著游標的半透明關鍵字小牌、
/// 目標列的整列高亮、同層搬移時的插入線、拖到縮圖上的套用外框。
/// 沒有這一層，使用者根本看不出「這東西可以拖、放手會發生什麼」。
fn draw_tag_drag(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(src) = app.tag_drag.clone() else { return };
    let srcs: Vec<String> = if app.tag_drag_multi.is_empty() {
        vec![src.clone()]
    } else {
        app.tag_drag_multi.clone()
    };
    let Some(q) = ctx.input(|i| i.pointer.interact_pos()) else {
        app.tag_drag = None; app.tag_drag_multi.clear(); return
    };
    let released = ctx.input(|i| i.pointer.any_released());
    let down = ctx.input(|i| i.pointer.primary_down());
    if !down && !released { app.tag_drag = None; app.tag_drag_multi.clear(); return; }
    // 落點判定：關鍵字列（巢狀／同層）優先，其次縮圖（套用）
    let mut row_hit: Option<(String, Rect, u8, u8)> = None;   // (path, rect, depth, mode)
    for (path, r, depth) in app.tag_rows.iter() {
        if !r.contains(q) { continue; }
        if crate::app::tag_is_under(path, &src) { continue; }
        let mode = if *depth == 9 { 0 } else if q.y < r.min.y + 6.0 { 1 } else if q.y > r.max.y - 6.0 { 2 } else { 0 };
        row_hit = Some((path.clone(), *r, *depth, mode));
        break;
    }
    let thumb_hit = app.thumb_rects.iter().find(|(_, r)| r.contains(q)).map(|(pp, r)| (pp.clone(), *r));
    // 資料夾落點（縮圖區的資料夾磚）：拖關鍵字到資料夾＝整夾照片都打上這個關鍵字。
    let dir_hit = app.dir_rects.iter().find(|(_, r)| r.contains(q)).map(|(d, r)| (d.clone(), *r));
    let name = if srcs.len() > 1 {
        format!("{} 個關鍵字", srcs.len())
    } else {
        crate::opencc::to_traditional(src.rsplit('|').next().unwrap_or(&src))
    };
    // ── 跟著游標的小牌（半透明＋陰影＋左側色條，一眼看得出在搬東西） ──
    let mut hint = String::from("鬆手＝取消，關鍵字留在原位");
    {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tag_drag_chip")));
        let font = FontId::proportional(12.0);
        let galley = lp.layout_no_wrap(name.clone(), font.clone(), p.text);
        let w = (galley.size().x + 46.0).min(240.0);
        let r = Rect::from_min_size(Pos2::new(q.x + 18.0, q.y + 16.0), Vec2::new(w, 24.0));
        crate::theme::pulse_shadow(&lp, r, 4.0);
        lp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(p.card.r(), p.card.g(), p.card.b(), 235));
        lp.rect_stroke(r, 4.0, Stroke::new(1.0_f32, p.accent));
        lp.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 1.0, p.accent);
        let kind = app.cfg.tag_icons.get(&src).cloned().unwrap_or_default();
        draw_tag_sym(&lp, Pos2::new(r.min.x + 16.0, r.center().y), &kind, crate::theme::lighten(p.weak, 18));
        lp.text(Pos2::new(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER, fit_text(&name, 12.0, w - 36.0), font, p.text);
    }
    // ── 落點回饋：目標列整列亮起來 / 同層搬移畫插入線 / 照片外框 ──
    if let Some((path, r, depth, mode)) = row_hit.clone() {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tag_drop_hl")));
        if depth == 9 {
            lp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 45));
            lp.rect_stroke(r, 4.0, Stroke::new(1.0_f32, p.accent));
            hint = "鬆手＝搬到最上層".into();
        } else if mode == 0 {
            lp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 55));
            lp.rect_stroke(r, 4.0, Stroke::new(2.0_f32, p.accent));
            hint = format!("鬆手＝變成「{}」的子關鍵字", crate::opencc::to_traditional(path.rsplit('|').next().unwrap_or(&path)));
        } else {
            let y = if mode == 1 { r.min.y } else { r.max.y };
            let line = Rect::from_min_max(Pos2::new(r.min.x + 8.0, y - 1.0), Pos2::new(r.max.x - 4.0, y + 1.0));
            lp.rect_filled(line, 0.0, p.accent);
            lp.circle_filled(Pos2::new(r.min.x + 8.0, y), 3.0, p.accent);
            hint = "鬆手＝搬到同一層".into();
        }
    } else if let Some((_, r)) = dir_hit.clone() {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tag_drop_dir")));
        lp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 48));
        lp.rect_stroke(r, 4.0, Stroke::new(3.0_f32, p.accent));
        hint = "鬆手＝把這個關鍵字貼到這個資料夾的所有照片".into();
    } else if let Some((_, r)) = thumb_hit.clone() {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tag_drop_thumb")));
        lp.rect_stroke(r, 4.0, Stroke::new(3.0_f32, p.accent));
        hint = "鬆手＝把這個關鍵字貼到這張照片".into();
    }
    // ── 說明氣泡（掛在小牌下面，不壓住目標那一列） ──
    {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tag_drag_hint")));
        let font = FontId::proportional(11.0);
        let galley = lp.layout_no_wrap(hint.clone(), font.clone(), Color32::WHITE);
        let r = Rect::from_min_size(Pos2::new(q.x + 18.0, q.y + 44.0), Vec2::new(galley.size().x + 16.0, 20.0));
        lp.rect_filled(r, 10.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 235));
        lp.text(r.center(), Align2::CENTER_CENTER, hint, font, Color32::WHITE);
    }
    if !released { return; }
    // ── 放手：套用落點 ──
    let src2 = src.clone();
    let ask = app.tag_drop_ask;
    let mut drop: Option<Option<String>> = None;
    if let Some((path, _, depth, mode)) = row_hit {
        if depth == 9 { drop = Some(None); }
        else if mode == 0 { drop = Some(Some(path.clone())); }
        else {
            // 同層：父級＝那一列的上一層（頂層就 None）
            drop = Some(path.rsplit_once('|').map(|(pp, _)| pp.to_string()));
        }
    } else if let Some((dir, _)) = dir_hit {
        // 整夾打標：只吃資料夾這一層的圖片，跟標籤快欄／縮圖打標共用 Act::TagBatch。
        let mut photos: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_file() { continue; }
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if crate::model::is_img_ext(&ext) { photos.push(p); }
            }
        }
        photos.sort();
        if photos.is_empty() {
            app.toast = Some(("這個資料夾裡沒有圖片".into(), 0.0));
        } else {
            let n = photos.len();
            let mut ops = Vec::new();
            for tag in &srcs {
                for p in &photos { ops.push((tag.clone(), p.clone(), true)); }
            }
            acts.push(Act::TagBatch(ops));
            let tag_name = if srcs.len() > 1 { format!("{} 個關鍵字", srcs.len()) }
                else { crate::opencc::to_traditional(src2.rsplit('|').next().unwrap_or(&src2)) };
            app.toast = Some((format!("已把{}貼到「{}」的 {} 張照片",
                tag_name,
                dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| dir.display().to_string()), n), 0.0));
        }
    } else if let Some((pp, _)) = thumb_hit {
        for tag in &srcs { acts.push(Act::TagApply(tag.clone(), pp.clone())); }
    }
    if let Some(to) = drop {
        if ask && srcs.len() == 1 {
            // tagdragdrop.cpp：dropEvent 先 popMenu.exec()，選了才 moveTAlbum／mergeTAlbum
            app.tagv_drop_menu = Some((src2.clone(), to, q, ctx.input(|i| i.time)));
        } else {
            // 多選一次搬完整組，不再逐條彈確認干擾。
            for tag in &srcs { acts.push(Act::TagReparent(tag.clone(), to.clone())); }
        }
    }
    app.tag_drag = None;
    app.tag_drag_multi.clear();
    app.tag_drop_ask = false;
}













#[cfg(test)]
mod panel_hdr_hide_tests {
    use super::*;

    // ---- P-HDR 單行頭判定規則：尚未接線，留在測試模組（不進產物、不用 allow(dead_code) 續命） ----
    /// 單行頭搜尋框讓位形態（spec §2 三段；標題不在可收之列，永不換行）。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SearchFit {
        Flex120,
        Flex88,
        Icon,
    }
    /// 單行頭分段控件讓位形態。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SegFit {
        Flat,
        Icon,
    }
    fn hdr_plan(panel_w: f32) -> (SearchFit, SegFit) {
        if panel_w >= 320.0 { (SearchFit::Flex120, SegFit::Flat) }
        else if panel_w >= 240.0 { (SearchFit::Flex88, SegFit::Icon) }
        else { (SearchFit::Icon, SegFit::Icon) }
    }
    fn hdr_seg_fits(panel_w: f32, title_w: f32, seg_w: f32, icons_w: f32, search_min: f32) -> bool {
        let gap = crate::dp::GAP_IN * 2.0;
        panel_w - title_w - seg_w - icons_w >= search_min + gap
    }

    /// 豎排標題整體佔據的矩形（逐字 Galley 疊起、置中於導軌條）。單字按 1em 見方預算字寬。
    fn rail_title_rect(strip: Rect, n: usize, fs: f32) -> Rect {
        let n = n.max(1) as f32;
        Rect::from_center_size(strip.center(), Vec2::new(fs, n * fs))
    }
    /// 斷言：標題矩形完整落在導軌條矩形、且落在父級面板矩形之內——不壓邊、不溢出。
    fn rail_title_inside(strip: Rect, panel: Rect, n: usize, fs: f32) -> bool {
        let t = rail_title_rect(strip, n, fs);
        panel.contains(t.min) && panel.contains(t.max) && strip.contains(t.min) && strip.contains(t.max)
    }

    #[test]
    fn edge_fade_none_when_content_fits() {
        // 內容不超出視窗、貼頂：上下都不該出漸顯帶。
        assert_eq!(edge_fade_edges(0.0, 120.0, 160.0), (false, false));
    }

    #[test]
    fn edge_fade_top_when_scrolled_down() {
        let (top, _) = edge_fade_edges(8.0, 300.0, 160.0);
        assert!(top, "下滾後頂端應有未顯示內容");
    }

    #[test]
    fn edge_fade_bottom_when_more_below() {
        let (_, bottom) = edge_fade_edges(0.0, 300.0, 160.0);
        assert!(bottom, "底端應有未顯示內容");
    }

    #[test]
    fn edge_fade_eps_suppresses_edge_jitter() {
        // 貼邊容差 1px：offset 不到 EPS 不算已下滾；內容只溢 0.5px 不算底端還有。
        assert_eq!(edge_fade_edges(0.5, 160.6, 160.0), (false, false));
    }

    #[test]
    fn edge_fade_bottom_off_at_end() {
        // 滾到底：content - offset - view ≈ 0，底端漸顯帶關閉。
        let (top, bottom) = edge_fade_edges(140.0, 300.0, 160.0);
        assert!(top);
        assert!(!bottom);
    }

    #[test]
    fn hdr_plan_three_tiers() {
        assert_eq!(hdr_plan(340.0), (SearchFit::Flex120, SegFit::Flat));
        assert_eq!(hdr_plan(300.0), (SearchFit::Flex88, SegFit::Icon));
        assert_eq!(hdr_plan(200.0), (SearchFit::Icon, SegFit::Icon));
        // 邊界值：320 / 240 歸上一檔。
        assert_eq!(hdr_plan(320.0), (SearchFit::Flex120, SegFit::Flat));
        assert_eq!(hdr_plan(240.0), (SearchFit::Flex88, SegFit::Icon));
    }

    #[test]
    fn hdr_seg_fits_keeps_title_out_of_collapse() {
        // 236px 面板：標題 40、圖標 56、搜索最小 88，分段 64 → 放不下，分段該收進 ⋯。
        assert!(!hdr_seg_fits(236.0, 40.0, 64.0, 56.0, 88.0));
        // 320px 同樣分段：放得下。
        assert!(hdr_seg_fits(320.0, 40.0, 64.0, 56.0, 88.0));
    }

    // ---- 導軌豎排標題：標題矩形完整落在導軌條與面板矩形內 ----

    #[test]
    fn rail_title_inside_panel() {
        // 總斷言：左右兩側導軌標題矩形都完整落在各自面板矩形內（不壓邊、不溢出）。
        let cases = [
            (Rect::from_min_size(Pos2::new(0.0, 162.0), Vec2::new(40.0, 817.0)),
             Rect::from_min_size(Pos2::new(1.0, 163.0), Vec2::new(28.0, 816.0)), 3usize),
            (Rect::from_min_size(Pos2::new(1300.0, 162.0), Vec2::new(40.0, 817.0)),
             Rect::from_min_size(Pos2::new(1311.0, 163.0), Vec2::new(28.0, 816.0)), 2),
        ];
        for (panel, strip, n) in cases {
            let fs = rail_fit_fs(strip, n, 12.5);
            assert!(rail_title_inside(strip, panel, n, fs), "標題應完整落在面板內 fs={}", fs);
        }
    }

    #[test]
    fn rail_title_inside_panel_left() {
        // 左側摺疊條：欄 40 寬、條 28 寬，三個字（關鍵字）標題矩形不得越出條或欄。
        let panel = Rect::from_min_size(Pos2::new(0.0, 162.0), Vec2::new(40.0, 817.0));
        let strip = Rect::from_min_size(Pos2::new(1.0, 163.0), Vec2::new(28.0, 816.0));
        let n = 3;
        let fs = rail_fit_fs(strip, n, 12.5);
        assert!(rail_title_inside(strip, panel, n, fs), "左導軌標題應完整落在面板內 fs={}", fs);
    }

    #[test]
    fn rail_title_inside_panel_right() {
        // 右側摺疊條鏡像：欄貼視窗右緣，兩個字（資訊）同樣不得越出。
        let panel = Rect::from_min_size(Pos2::new(1300.0, 162.0), Vec2::new(40.0, 817.0));
        let strip = Rect::from_min_size(Pos2::new(1311.0, 163.0), Vec2::new(28.0, 816.0));
        let n = 2;
        let fs = rail_fit_fs(strip, n, 12.5);
        assert!(rail_title_inside(strip, panel, n, fs), "右導軌標題應完整落在面板內 fs={}", fs);
    }

    #[test]
    fn rail_fit_shrinks_font_on_narrow_strip() {
        // 窄條（autohide 26 寬）：字號被寬度預算壓到 ≤ 條寬減兩側內縮。
        let strip = Rect::from_min_size(Pos2::new(1.0, 168.0), Vec2::new(26.0, 150.0));
        let fs = rail_fit_fs(strip, 3, 12.0);
        assert!(fs <= strip.width() - RAIL_PAD_X * 2.0);
        assert!(rail_title_inside(strip, strip, 3, fs));
    }

    #[test]
    fn rail_title_rect_centered_in_strip() {
        let strip = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(28.0, 300.0));
        let t = rail_title_rect(strip, 3, 12.0);
        assert!((t.center().x - strip.center().x).abs() < f32::EPSILON);
        assert!((t.center().y - strip.center().y).abs() < f32::EPSILON);
    }

    #[test]
    fn rail_title_flags_overflow_when_strip_too_short() {
        // 條高不足（保底字號 8 仍排不下三行）：斷言如實回傳 false，不硬塞。
        let strip = Rect::from_min_size(Pos2::new(1.0, 163.0), Vec2::new(28.0, 20.0));
        let n = 3;
        let fs = rail_fit_fs(strip, n, 12.5);
        assert!(!rail_title_inside(strip, strip, n, fs), "過矮的條該被判定為放不下");
    }
}

#[cfg(test)]
mod panel_combine_tests {
    use super::*;

    fn scr() -> Rect { Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0)) }

    #[test]
    fn docked_panels_sit_on_opposite_edges() {
        // 關鍵字貼左、資訊貼右：兩窗口矩形不得重疊（面板組合的幾何地基）。
        let left = crate::app::PanelState { dock: 1, w: 260.0, ..Default::default() };
        let right = crate::app::PanelState { dock: 2, w: 260.0, ..Default::default() };
        let a = kw_panel_rect(&left, scr(), 216.0).unwrap();
        let b = kw_panel_rect(&right, scr(), 216.0).unwrap();
        assert!(!a.intersects(b), "貼左與貼右的面板不該重疊");
    }

    #[test]
    fn hidden_panel_has_no_rect() {
        let st = crate::app::PanelState { dock: 0, ..Default::default() };
        assert!(kw_panel_rect(&st, scr(), 216.0).is_none(), "擱置（dock=0）的資訊面板不畫矩形");
    }

    #[test]
    fn both_panel_keys_reachable() {
        // 收藏欄已砍，但關鍵字＋資訊（擱置骨架）兩塊都要在 key 清單裡，組合才有對象。
        assert_eq!(crate::app::PNL_KEYS, ["tags", "info"]);
    }

    #[test]
    fn merge_sets_both_groups_and_switches_to_dragged_panel() {
        let mut c = crate::app::Config::default();
        crate::app::pnl_of_mut(&mut c, "tags").dock = 1;
        crate::app::pnl_of_mut(&mut c, "info").dock = 3;
        merge_panel_into_group(&mut c, "info", "tags", 7);
        let tags = crate::app::pnl_of(&c, "tags");
        let info = crate::app::pnl_of(&c, "info");
        assert_eq!(tags.group, 7, "目標面板也要進同一組，否則下一幀拆開");
        assert_eq!(info.group, 7);
        assert_eq!(info.dock, tags.dock, "被拖面板跟著組長停靠");
        assert_eq!(tags.tab, 1, "活動 tab 要切到剛拖進來的資訊面板");
    }
}

