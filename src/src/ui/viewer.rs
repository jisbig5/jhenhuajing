// 疊印／主葉網格／各視圖與縮圖效果（由 ui.rs 機械搬入，include! 嵌入同一模塊，零語義改動）

/// 主葉：整片壁紙＋下面的收藏磚（照 Android 桌面：壁紙在下、圖示一格格排）。
/// 只讀當前這一葉／這一棵收藏樹的最上層，雙擊資料夾彈 Win11 式浮層，雙擊照片就看大圖；單擊只選中。

// ═══════════ 獨立收藏面板（v1.144）═══════════
// 資料只存在 cfg.fav2（FavNode 樹，縮圖輔助與舊字段保留）；顯示真源是 cfg.cols。
// v1.190：收藏頁與收藏面板共用同一份收藏，不與釘選互通（釘選＝視圖過濾）。
// 互動借 DeskBox 的 Win11 資料夾浮層（雙擊磚→浮層、點外面關、拖放排序），
// 折疊借 LumaShot 剪貼板的疊卡（三張小卡、每張右移 7i、旋轉 -(4i-2)°、縮 1-.06i）。

fn fav2_thumb(app: &mut App, path: &std::path::Path, px: f32) -> Option<egui::TextureId> {
    ensure_thumb(app, path, px);
    app.thumbs.get(path).map(|t| t.tex.id())
}

/// v1.193：主頁投影／收藏頁共用的縮圖取圖（與 col_thumb/col_cover 同一條取圖鏈）。
pub(crate) fn col_thumb_tex(app: &mut App, path: &std::path::Path, px: f32) -> Option<egui::TextureId> {
    ensure_thumb(app, path, px);
    let hit = app.thumbs.get(path).map(|t| t.tex.id());
    if crate::debugflags::cache_dbg_on() {
        let key = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
        let msg = if hit.is_some() {
            format!("thumb tex hit key={}", key)
        } else {
            format!("thumb tex miss→pending key={}", key)
        };
        crate::log_line(&msg);
    }
    hit
}

/// 主頁壁紙的 MusicBee XBOX 劇院模式疊印：畫在照片之上、收藏磚之下。
/// 首選 D:\MusicBee 原始 Overlay1..6 貼圖（已編進執行檔）；貼圖 unavailable 時才退回幾何近似。
fn paint_wall_overlay(painter: &egui::Painter, r: Rect, geom: u8, tex: Option<&egui::TextureHandle>, strength: f32, p: &Pal) {
    if r.width() < 16.0 || r.height() < 16.0 { return; }
    if let Some(t) = tex {
        let sz = t.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 {
            // XML 的 Overlay 是 widthDock/heightDock=Panel，也就是原圖直接拉伸鋪滿面板。
            // tint 只改 alpha：保留原圖內建的紫／酒紅漸層與上下暗角，強度滑桿即時生效。
            let alpha = (strength.clamp(0.0, 1.0) * 255.0) as u8;
            painter.with_clip_rect(r).image(
                t.id(), r,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::from_white_alpha(alpha),
            );
            return;
        }
    }
    let a = ((strength.clamp(0.5, 1.0)) * 76.0) as u8;
    let dark = Color32::from_rgba_unmultiplied(10, 13, 20, a);
    let light = Color32::from_rgba_unmultiplied(255, 255, 255, (a / 2).max(8));
    let accent = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), (a * 2).min(120));
    let pa = painter.with_clip_rect(r);
    let poly = |pts: Vec<Pos2>, c: Color32| pa.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    let w = r.width();
    let h = r.height();
    match geom % 6 {
        // 三角面
        0 => {
            poly(vec![Pos2::new(x0, y0), Pos2::new(x0 + w * 0.62, y0), Pos2::new(x0, y0 + h * 0.72)], dark);
            poly(vec![Pos2::new(x1, y1), Pos2::new(x1 - w * 0.48, y1), Pos2::new(x1, y1 - h * 0.46)], accent);
        }
        // 矩形面
        1 => {
            pa.rect_filled(Rect::from_min_max(Pos2::new(x1 - w * 0.38, y0), Pos2::new(x1, y1)), 0.0, dark);
            pa.rect_filled(Rect::from_min_max(Pos2::new(x0, y1 - h * 0.18), Pos2::new(x1, y1)), 0.0, light);
        }
        // 斜切方塊
        2 => {
            poly(vec![Pos2::new(x0 + w * 0.18, y0), Pos2::new(x1 - w * 0.12, y0 + h * 0.10),
                      Pos2::new(x1 - w * 0.36, y1), Pos2::new(x0, y1 - h * 0.16)], dark);
            poly(vec![Pos2::new(x1 - w * 0.28, y0 + h * 0.30), Pos2::new(x1, y0 + h * 0.20),
                      Pos2::new(x1, y1 - h * 0.24), Pos2::new(x1 - w * 0.44, y1 - h * 0.10)], accent);
        }
        // 立柱
        3 => {
            for i in 0..5u32 {
                let cx = x0 + w * (0.16 + i as f32 * 0.17);
                let bw = w * if i % 2 == 0 { 0.055 } else { 0.085 };
                pa.rect_filled(Rect::from_min_max(Pos2::new(cx, y0), Pos2::new(cx + bw, y1)), 0.0,
                    if i % 2 == 0 { dark } else { accent });
            }
        }
        // 六角／立方
        4 => {
            let cx = x0 + w * 0.5; let cy = y0 + h * 0.5;
            let rx = w * 0.34; let ry = h * 0.40;
            poly(vec![Pos2::new(cx - rx, cy), Pos2::new(cx - rx * 0.5, cy - ry),
                      Pos2::new(cx + rx * 0.5, cy - ry), Pos2::new(cx + rx, cy),
                      Pos2::new(cx + rx * 0.5, cy + ry), Pos2::new(cx - rx * 0.5, cy + ry)], dark);
            poly(vec![Pos2::new(cx - rx * 0.42, cy + ry * 0.12), Pos2::new(cx + rx * 0.05, cy - ry * 0.72),
                      Pos2::new(cx + rx * 0.48, cy + ry * 0.12)], accent);
        }
        // 大斜紋
        _ => {
            let step = w * 0.13;
            let mut x = -h;
            while x < w + h {
                poly(vec![Pos2::new(x0 + x, y0), Pos2::new(x0 + x + step * 0.36, y0),
                          Pos2::new(x0 + x + step * 0.36 + h * 0.55, y1),
                          Pos2::new(x0 + x + h * 0.55, y1)], if (x as i32 / step.max(1.0) as i32) % 2 == 0 { dark } else { light });
                x += step;
            }
        }
    }
}

/// F-83：依指針 x 與槽位中心比對，回傳插入槽索引（0..=len）。拖影落點線與放手判定共用同一支。
fn slot_insert_index(slots: &[&Rect], qx: f32) -> usize {
    for (i, s) in slots.iter().enumerate() {
        if qx < s.center().x { return i; }
    }
    slots.len()
}

/// 1px 絹鼠虛線框（#DDDCD6），不填色；原槽佔位專用。
fn dash_rect(painter: &egui::Painter, q: Rect, color: Color32) {
    let dash = Stroke::new(1.0_f32, color);
    let mut x = q.min.x;
    while x < q.max.x { painter.line_segment([Pos2::new(x, q.min.y), Pos2::new((x + 7.0).min(q.max.x), q.min.y)], dash); x += 12.0; }
    let mut x = q.min.x;
    while x < q.max.x { painter.line_segment([Pos2::new(x, q.max.y), Pos2::new((x + 7.0).min(q.max.x), q.max.y)], dash); x += 12.0; }
    let mut y = q.min.y;
    while y < q.max.y { painter.line_segment([Pos2::new(q.min.x, y), Pos2::new(q.min.x, (y + 7.0).min(q.max.y))], dash); y += 12.0; }
    let mut y = q.min.y;
    while y < q.max.y { painter.line_segment([Pos2::new(q.max.x, y), Pos2::new(q.max.x, (y + 7.0).min(q.max.y))], dash); y += 12.0; }
}

/// 面板縮放手柄命中：回傳邊角碼 0 上／1 下／2 左／3 右／4 左上／5 右上／6 左下／7 右下；
/// 角優先於邊。`edge`＝命中帶厚度（像素）。
fn hit_box_edge(panel: Rect, q: Pos2, edge: f32) -> Option<u8> {
    let near_l = (q.x - panel.min.x).abs() <= edge;
    let near_r = (q.x - panel.max.x).abs() <= edge;
    let near_t = (q.y - panel.min.y).abs() <= edge;
    let near_b = (q.y - panel.max.y).abs() <= edge;
    let in_x = q.x >= panel.min.x - edge && q.x <= panel.max.x + edge;
    let in_y = q.y >= panel.min.y - edge && q.y <= panel.max.y + edge;
    if near_l && near_t { return Some(4); }
    if near_r && near_t { return Some(5); }
    if near_l && near_b { return Some(6); }
    if near_r && near_b { return Some(7); }
    if near_t && in_x { return Some(0); }
    if near_b && in_x { return Some(1); }
    if near_l && in_y { return Some(2); }
    if near_r && in_y { return Some(3); }
    None
}

fn home_grid(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, area: Rect) {
    // Ctrl+Alt+W：跨盒快捷搜索（WitchDrawer 快捷面板）。只讀 cfg 路徑引用。
    if ui.ctx().input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::W)) {
        app.quick_find_open = !app.quick_find_open;
        if app.quick_find_open { app.quick_find_query.clear(); }
    }
    // 主頁整片空白（壁紙區）＝收藏收納區：拖檔案進來→收進目前收藏夾（只記路徑、不搬檔）；
    // 拖資料夾進來→那個資料夾直接長成一顆新磚。（磚本身有自己的落點，先命中先算。）
    app.col_blank.push(app.col_target(0, area, ""));
    // 段 S4：主葉左下角品牌標貼圖——壁紙之上、磚區之下；非互動；不參與翻頁特效／壁紙視差。
    if crate::brandmark::visible(app.home) {
        let brand_rect = crate::brandmark::mark_rect(area);
        if app.brand_tex.is_none() {
            app.brand_tex = crate::brandmark::load_brand(ui.ctx(), ui.ctx().pixels_per_point());
        }
        if let Some(tex) = &app.brand_tex {
            ui.painter().image(tex.id(), brand_rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE);
        }
    }
    let _rc = rib_colors(p);
    // ④ Esc：關閉右鍵浮層／展開磚並清空多選（Esc 是唯一允許的鍵盤例外）。
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        if app.col_menu.is_some() || app.col_ph_menu.is_some()
            || !app.home_multi.is_empty() || app.home_exp.is_some() || app.kw_exp.is_some()
            || app.col_group_edit.is_some() {
            app.col_menu = None;
            app.col_ph_menu = None;
            app.col_group_edit = None;
            app.home_bg_menu = None;
            app.rib_bg_menu = None;
            app.home_multi.clear();
            app.home_exp = None;
            app.kw_exp = None;
            app.kw_exp_layer = None;
            app.kw_exp_close = None;
        }
    }
    // v1.193（2b 主頁收藏投影）：只從 cols_sorted() 取頂層夾、items.len() 現算張數；
    // 投影快取只在 cols_rev 變化時重建（見 rebuild_home_projection），不輪詢、不每幀重算。
    let _ = app.rebuild_home_projection();
    if app.home_view_rev != app.cols_rev {
        let proj = app.home_proj.clone();
        let coldata_raw: Vec<(u64, String, usize, Option<std::path::PathBuf>)> = proj.iter().map(|(id, nm, cnt)| {
            let cover = app.col_cover_path(*id);
            (*id, crate::opencc::to_traditional(nm), *cnt, cover)
        }).collect();
        // 磚循環內不再每顆線性掃 cols；先按 id 建一次索引，避免 O(n²)。
        let col_index: std::collections::HashMap<u64, usize> =
            app.cfg.cols.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        // 主頁顯示序：按收藏組聚簇（未分組在前、「組 N」按數字），組內保持投影原序。
        let groups_raw: Vec<String> = coldata_raw.iter().map(|(id, _, _, _)| {
            col_index.get(id).map(|&i| app.cfg.cols[i].group.clone()).unwrap_or_default()
        }).collect();
        // 聚簇鍵：未分組在前；非空組按首次出現順序成組相鄰，組內保持投影原序。
        let mut group_seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut gseq = 0usize;
        for g in &groups_raw {
            if !g.is_empty() && !group_seen.contains_key(g) {
                group_seen.insert(g.clone(), gseq);
                gseq += 1;
            }
        }
        let grp_key = |s: &str| -> (i32, usize) {
            if s.is_empty() { (-1, 0) } else { (*group_seen.get(s).unwrap() as i32, 0) }
        };
        let n = coldata_raw.len();
        let mut cluster: Vec<usize> = (0..n).collect();
        cluster.sort_by(|&a, &b| {
            grp_key(&groups_raw[a]).cmp(&grp_key(&groups_raw[b])).then(a.cmp(&b))
        });
        app.home_view_coldata = std::sync::Arc::new(cluster.iter().map(|&i| coldata_raw[i].clone()).collect());
        app.home_view_groups = std::sync::Arc::new(cluster.iter().map(|&i| groups_raw[i].clone()).collect());
        app.home_view_rev = app.cols_rev;
    }
    let coldata = app.home_view_coldata.clone();
    let groups = app.home_view_groups.clone();
    let n = coldata.len();
    // ZSDesk peek：用上一幀盒子矩形判懸停；(盒名,時刻,是否仍懸停) 純運行期，cfg.collapsed 不變。
    let box_now = ui.ctx().input(|i| i.time);
    let box_hover = ui.ctx().pointer_hover_pos()
        .and_then(|q| crate::app::box_hit_from_prev(&app.home_box_hit_prev, q.x, q.y));
    let box_busy = app.box_menu.is_some() || app.box_new_edit.is_some()
        || app.box_rename_edit.is_some() || app.home_bg_menu.is_some()
        || app.home_box_drag.is_some() || app.home_box_resize.is_some()
        || app.drag_files.as_ref().map_or(false, |v| !v.is_empty());
    if crate::app::box_roll_tick(&mut app.home_box_roll, box_hover.as_deref(), box_now) {
        ui.ctx().request_repaint();
    }
    let col_index: std::collections::HashMap<u64, usize> =
        app.cfg.cols.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    // F-23：磚尺寸讀 cfg.home_tile（88–176，預設 104）；fav_tile 僅留向後兼容。
    let tile = app.cfg.home_tile.clamp(88.0, 176.0);
    // w11 盒子（分組即盒子，不另存成員、不進收藏樹）：聚簇序列拆成「單磚／盒子」塊。
    // 折疊盒佔 1 槽畫膠囊；展開盒成員各佔 1 槽、外套面板框。w10 不折疊、成員照常逐顆佔槽。
    struct HomeUnit { group: String, members: Vec<usize>, collapsed: bool, slot: usize }
    let mut units: Vec<HomeUnit> = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if g.is_empty() {
            units.push(HomeUnit { group: String::new(), members: vec![i], collapsed: false, slot: 0 });
            continue;
        }
        let cfg_coll = app.box_is_collapsed(g);
        let coll = !crate::app::box_roll_open(cfg_coll, &app.home_box_roll, g, box_now, box_busy);
        match units.last_mut() {
            Some(u) if u.group == *g => u.members.push(i),
            _ => units.push(HomeUnit { group: g.clone(), members: vec![i], collapsed: coll, slot: 0 }),
        }
    }
    // 補上還沒有成員磚的空盒子（獨立清單 home_boxes）；成員歸屬仍讀 Col.group。
    {
        let used: std::collections::HashSet<String> = units.iter().map(|u| u.group.clone()).collect();
        for bn in app.box_names() {
            if used.contains(&bn) { continue; }
            let cfg_coll = app.box_is_collapsed(&bn);
            let coll = !crate::app::box_roll_open(cfg_coll, &app.home_box_roll, &bn, box_now, box_busy);
            units.push(HomeUnit { group: bn, members: Vec::new(), collapsed: coll, slot: 0 });
        }
    }
    // v1.193：每頁卡片數由可用寬度現算，落在 3–6，不寫死像素／檔位。
    let gap = 12.0f32;
    let avail_w = (area.width() - 52.0).max(1.0);
    let cap = crate::app::home_page_cap(avail_w, tile, gap, app.cfg.home_per_page);
    app.home_cap = cap;
    // 槽位分配：w11 以「盒塊」為分頁原子——塊放不下當前頁就整塊移到下一頁首，
    // 同組成員不被翻頁拆成兩半；w10 走自己的網格裝箱，不在此打包。
    let mut slot_acc = 0usize;
    let mut page_fill = 0usize;
    for u in units.iter_mut() {
        // 跨頁搬過的盒（記錄了頁號）不再佔本頁槽位：本頁其他磚照常往前補位，
        // 成員只登記到目標頁的槽號，面板位置由「頁號＋頁內座標」另行覆蓋。
        if !u.group.is_empty() {
            if let Some(pg) = app.box_page_get(&u.group) {
                u.slot = pg.saturating_mul(cap);
                continue;
            }
        }
        let slots = if u.collapsed || u.members.is_empty() { 1 } else { u.members.len() };
        if page_fill > 0 && page_fill + slots > cap {
            slot_acc += cap - page_fill;
            page_fill = 0;
        }
        u.slot = slot_acc;
        slot_acc += slots;
        page_fill += slots;
    }
    let total_slots = slot_acc;
    // 磚索引 → w11 槽位；折疊盒成員不登記（不佔槽、不繪製）。
    let mut brick_slot: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for u in &units {
        if u.collapsed { continue; }
        for (k, &mi) in u.members.iter().enumerate() { brick_slot.insert(mi, u.slot + k); }
    }
    // 盒子板色：分組即盒子，按組名穩定分配一顆日本傳統色原色（只疊 alpha，不改明度／色相／飽和）。
    let mut box_used: Vec<[u8; 3]> = Vec::new();
    let box_color: Vec<[u8; 3]> = units.iter().map(|u| {
        if u.group.is_empty() { [0, 0, 0] } else {
            let c = crate::wairo::alloc_top(&format!("box:{}", u.group), &box_used);
            box_used.push(c);
            c
        }
    }).collect();
    // 基礎磚邊長（cfg.home_tile）；w10 四檔寬高於佈局段由 tile_size_px 另算。
    let (tw, th) = (tile, tile);
    let tier = app.cfg.fav_tile.clone();

    let rc = rib_colors(p);

    // ── H5：無任何照片根 → 中央拖放落區；有數據後整塊早退消失，不留空位 ──
    if app.cfg.roots.is_empty() {
        let dz = Rect::from_center_size(area.center(), Vec2::new(320.0, 120.0));
        let mut resp = ui.interact(dz, egui::Id::new("home_dropzone"), Sense::click());
        let dash = Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(120, 132, 150, 180));
        ui.painter().rect_stroke(dz, 12.0, dash);
        ui.painter().text(dz.center() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER,
            "＋", FontId::proportional(26.0), rc.weak);
        resp = resp.on_hover_text("把資料夾拖進來，或點這裡選擇");
        // 點「選擇」→ 系統資料夾選擇對話框；選到後 add_root（去重 + 守衛）
        if resp.clicked() {
            if let Some(d) = app.pick_folder() {
                if !app.add_root(d.clone()) {
                    app.toast = Some(("無法加入該資料夾（已存在或為系統目錄）".into(), 0.0));
                }
            }
        }
        // 拖入資料夾 → add_root（去重 + 拒絕盤符根／系統目錄）
        if let Some(fs) = app.drag_files.clone() {
            let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            if !fs.is_empty() && ui.ctx().input(|i| i.pointer.any_released())
                && q.map(|q| resp.rect.contains(q)).unwrap_or(false) {
                for f in fs {
                    if f.is_dir() { app.add_root(f); }
                }
                app.drag_files = None;
            }
        }
    }

    // 「繼續上次收藏／最近新增」兩張概況卡已整項刪除：連帶的「查看更多收藏 ›」提示條一併移除，
    // 主頁右上角不再有任何卡片殘留。

    // L2：整行貼底——行底距內容區底 84（122 檔 96、88 檔 72），行上方壁紙全露
    let bottom_pad = match tier.as_str() { "s" => 72.0, "l" => 96.0, _ => 84.0 };
    // 分組跨度：聚簇序裡每組的 [首, 末] 索引；供組標題與整組拖拽。
    let mut group_spans: Vec<(String, usize, usize)> = Vec::new();
    for (i, _) in coldata.iter().enumerate() {
        let g = groups[i].clone();
        match group_spans.last_mut() {
            Some(last) if last.0 == g => last.2 = i,
            _ => group_spans.push((g, i, i)),
        }
    }
    // 磚底色：取日本傳統色全表（wairo::TABLE）原色直填，不重設明度／彩度。
    // 主頁列出的皆是頂層收藏 → 各自隨機一顆板色；同層兄弟色差拉開、不撞相近色。
    // 同一啟動內分配結果快取穩定；子容器色在展開浮層按父色繼承鄰近色系。
    let tile_colors: Vec<[u8; 3]> = {
        let mut used: Vec<[u8; 3]> = Vec::new();
        let mut out: Vec<[u8; 3]> = Vec::with_capacity(coldata.len());
        for i in 0..coldata.len() {
            let id = coldata[i].0;
            let rgb = crate::wairo::alloc_top(&format!("col:{id}"), &used);
            used.push(rgb);
            out.push(rgb);
        }
        out
    };
    let tile_pages = if total_slots == 0 { 1 } else { (total_slots + cap - 1) / cap };
    // 盒子可以住在磚流之外的那一頁（跨頁拖拽）；頁數至少要蓋到最遠那個盒。
    let box_page_max = units.iter()
        .filter(|u| !u.group.is_empty())
        .filter_map(|u| app.box_page_get(&u.group))
        .max().unwrap_or(0);
    let pages = tile_pages.max(app.cfg.home_pages_min.max(1)).max(box_page_max + 1);
    if app.home_page >= pages { app.home_page = pages - 1; }
    let rows_w = |k: usize| (k.max(1) as f32) * (tw + gap) - gap;
    let row_top = area.max.y - bottom_pad - th;
    let slots_here = n.saturating_sub(app.home_page * cap).min(cap);
    let cur_w = rows_w(slots_here);
    let row_x0 = (area.center().x - cur_w / 2.0).max(area.min.x + 26.0);
    // 翻页步长＝整个内容区宽：邻页起始点落在画面外，只有「正在滑动」时才露出来
    let page_w = (area.width() - 52.0).max(1.0);
    let target = app.home_page as f32 * page_w;
    let mut shift = ui.ctx().animate_value_with_time(egui::Id::new("home_page_x"), target, crate::pagedrag::FLIP_ANIM_SECS as f32);
    if (shift - target).abs() > 0.5 { ui.ctx().request_repaint(); }
    let drag_dx = app.home_swipe.unwrap_or(0.0);
    shift -= drag_dx;
    // w11 槽位矩形：與磚循環同一落位公式，盒子面板／折疊膠囊據此對齊成員磚。
    let slot_rect = |sl: usize| -> Rect {
        let pg = sl / cap;
        let col = sl % cap;
        let kslot = total_slots.saturating_sub(pg * cap).min(cap);
        let px0 = (area.center().x - rows_w(kslot) / 2.0).max(area.min.x + 26.0);
        let bx = px0 + col as f32 * (tw + gap) + pg as f32 * page_w - shift;
        Rect::from_min_size(Pos2::new(bx, row_top), Vec2::splat(th))
    };
    // 段4 取證：FrameLog 開啟時記錄當前特效與翻頁進度 t，供三張 t=0.5 幀比對。
    let fx_t = ((target - shift) / page_w).abs().clamp(0.0, 1.0);
    // 供壁紙層複用（它在 home_grid 之前繪製，只能吃上一幀的進度）。
    app.home_fx_t = fx_t;
    app.home_fx_dir = app.home_flip_dir;
    let fx_kind = crate::pagefx::fx_kind(&app.cfg.page_fx);
    // 內容／壁紙水平位移統一由 t 經純層入口取（0.42 視差），磚層與壁紙同口徑。
    let (content_x, wall_x) = crate::pagefx::layout_offset(fx_t, page_w, fx_kind);
    if crate::debugflags::present(crate::debugflags::Flag::FrameLog) && fx_t > 0.01 {
        crate::log_line(&format!("mode={} t={:.3} content_x={:.2} wall_x={:.2}",
            app.cfg.page_fx, fx_t, content_x, wall_x));
    }

    // 手勢區：只取「這一行」的橫帶（行外拖拽不會被誤判成滑叶）
    // ③ 框選背景層先註冊（下層）：翻頁 band 與磚在上層優先收手勢，背景只收空白殘餘拖曳。
    let home_bg = ui.interact(area, egui::Id::new("home_marq_bg"), Sense::click_and_drag());
    let band = Rect::from_min_max(
        Pos2::new(area.min.x, row_top - 40.0),
        Pos2::new(area.max.x, row_top + th + 28.0));
    let swipe = ui.interact(band, egui::Id::new("home_swipe"), Sense::drag());
    let dragging_tile = app.col_drag.is_some();
    let prim_down = ui.ctx().input(|i| i.pointer.primary_down());
    if prim_down && home_bg.drag_started() && !dragging_tile {
        let p0 = ui.input(|i| i.pointer.press_origin()).or_else(|| home_bg.interact_pointer_pos());
        if let Some(p0) = p0 {
            let add = ui.ctx().input(|i| i.modifiers.ctrl || i.modifiers.shift);
            app.home_marq_base = if add { app.home_multi.clone() } else { Vec::new() };
            if !add { app.home_multi.clear(); }
            app.home_marq = Some((p0, p0));
        }
    } else if prim_down && home_bg.dragged() {
        if let Some((s, _)) = app.home_marq {
            if let Some(pos) = home_bg.interact_pointer_pos() {
                app.home_marq = Some((s, pos));
                ui.ctx().request_repaint();
            }
        }
    }
    if home_bg.drag_stopped() || !prim_down { app.home_marq = None; }
    // 空白雙擊不再新建收藏夾：主頁新建只走空白右鍵選單（收藏夾／盒子／文件夾）。
    if swipe.dragged() && !dragging_tile {
        let mut dx = swipe.drag_delta().x;
        let acc = app.home_swipe.unwrap_or(0.0);
        // H6：首頁左拖／末頁右拖 → overscroll 阻尼 0.35（不靜默吃掉手勢）
        if (app.home_page == 0 && acc + dx > 0.0)
            || (app.home_page + 1 >= pages && acc + dx < 0.0) { dx *= 0.35; }
        app.home_swipe = Some(acc + dx);
    }
    let mut want_page: Option<usize> = None;
    if swipe.drag_stopped() && !dragging_tile {
        if let Some(a) = app.home_swipe.take() {
            // 段4：翻頁判定重用 pagefx 純層（速度 >0.35 W/s 或位移過半）；方向取位移/速度符號。
            let vx = ui.ctx().input(|i| i.pointer.velocity().x);
            let flip = crate::pagefx::should_flip(vx, a, page_w);
            let next = vx < 0.0 || a < 0.0;
            if flip && next && app.home_page + 1 < pages { want_page = Some(app.home_page + 1); }
            else if flip && !next && app.home_page > 0 { want_page = Some(app.home_page - 1); }
        }
    }
    if let Some(q) = ui.ctx().pointer_hover_pos() {
        if band.contains(q) {
            let sy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if sy.abs() > 6.0 {
                let now = ui.ctx().input(|i| i.time);
                if now - app.home_t > 0.35 {
                    app.home_t = now;
                    if sy < 0.0 && app.home_page + 1 < pages { want_page = Some(app.home_page + 1); }
                    else if sy > 0.0 && app.home_page > 0 { want_page = Some(app.home_page - 1); }
                }
            }
        }
    }
    if let Some(pg) = want_page {
        // 安卓翻頁方向落盤：甩手後 home_swipe 會被清空，Cube/Stack/CoverFlow 的
        // 方向必須靠它，否則動畫落地階段永遠正轉（原本 cube_dir 的 bug）。
        app.home_flip_dir = if pg > app.home_page { -1.0 } else { 1.0 };
        app.home_page = pg;
        ui.ctx().request_repaint();
    }

    // 左右邊緣貼邊自動翻頁熱區已徹底移除：拖磚／盒子到邊緣不再停留翻頁，
    // 邊緣地帶可自由放置；翻頁僅走手勢滑動、滾輪與底部頁碼點。

    // w11 盒子背景層：展開盒＝大圓角磨砂面板包住成員磚，頂部標題帶；折疊盒＝單槽膠囊。
    // 面板畫在磚之下（先於磚循環）；互動矩形存入 box_titles，循環後再接點擊／拖拽。
    let mut box_titles: Vec<(String, Rect, bool, usize)> = Vec::new();
    // 盒塊集中幾何：面板矩形、每成員磚矩形（coldata 成員索引 → Rect），面板層與磚循環共用。
    let mut box_panels: Vec<(String, Rect)> = Vec::new();
    // 盒子的整塊矩形（展開面板＝整個面板；折疊＝膠囊）：拖收藏夾放到盒面任意處都算進盒，
    // 不再只有標題帶一條能接。
    let mut box_drop: Vec<(String, Rect)> = Vec::new();
    let mut box_member_rect: std::collections::HashMap<usize, Rect> = std::collections::HashMap::new();
    let mut box_member_hidden: std::collections::HashSet<usize> = std::collections::HashSet::new();
    {
        const BOX_PAD: f32 = 14.0;
        const BOX_TITLE_H: f32 = 26.0;
        const BOX_ROUND: f32 = 16.0;
        let box_min_w = tw + 2.0 * BOX_PAD;
        let box_min_h = BOX_TITLE_H + th + 2.0 * BOX_PAD;
        for (ui_idx, u) in units.iter().enumerate() {
            if u.group.is_empty() { continue; }
            let rgb = box_color[ui_idx];
            let fill = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 46);
            let line = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 120);
            let label = crate::opencc::to_traditional(&u.group);
            if u.collapsed {
                // 折疊膠囊：佔 1 槽，標題＋成員數居中；記過位置的盒收在自己那一頁、那個位置上。
                let bpg = app.box_page_get(&u.group).unwrap_or(0);
                let mut r0 = slot_rect(u.slot);
                if let Some((px, py)) = app.box_pos_get(&u.group) {
                    if px.is_finite() && py.is_finite() {
                        r0 = Rect::from_min_size(
                            Pos2::new(area.min.x + px + bpg as f32 * page_w - shift, area.min.y + py),
                            r0.size());
                    }
                }
                // 拖曳中：整塊膠囊貼著指標走（翻頁動畫期間也不掉隊）。
                if let Some((dg, offx, offy)) = app.home_box_drag.clone() {
                    if dg == u.group && ui.ctx().input(|i| i.pointer.primary_down()) {
                        if let Some(q) = ui.ctx().pointer_latest_pos() {
                            r0 = Rect::from_min_size(Pos2::new(q.x - offx, q.y - offy), r0.size());
                        }
                    }
                }
                // 選單／命名框／拖曳期間跳過抓屏：同步讀回在連續重繪時會卡死主執行緒。
                if app.cfg.glass_on && !box_busy {
                    crate::glass::paint_glass(ui, &app.glass, r0,
                        app.cfg.glass_radius, app.cfg.glass_tint, 12.0,
                        [fill.r() as f32 / 255.0, fill.g() as f32 / 255.0, fill.b() as f32 / 255.0]);
                }
                ui.painter().rect_filled(r0, 12.0, fill);
                ui.painter().rect_stroke(r0, 12.0, Stroke::new(1.0_f32, line));
                ui.painter().text(r0.center(), Align2::CENTER_CENTER,
                    fit_text(&format!("{} · {}", label, u.members.len()), 11.5, r0.width() - 16.0),
                    FontId::proportional(11.5), rc.weak);
                box_drop.push((u.group.clone(), r0));
                box_titles.push((u.group.clone(), r0, true, u.members.len()));
            } else {
                let nmem = u.members.len();
                // 錨點 x＝首成員單行槽位 x（跟隨翻頁位移）；面板頂＝磚行頂上擴標題帶。
                let anchor_x = slot_rect(u.slot).min.x;
                let save = app.box_size_get(&u.group);
                // 面板寬上限＝頁面可用寬；預設貼合單行，但一行排不下時收窄到可用寬，
                // 成員自動換行、面板隨列數變高（磚尺寸不變，框內按寬重排）。
                let max_w = (avail_w - 26.0).max(box_min_w);
                let grid_one_w = nmem as f32 * (tw + gap) - gap + 2.0 * BOX_PAD;
                let panel_w = match save {
                    Some((sw, _)) if sw > 0.0 => sw.clamp(box_min_w, max_w),
                    _ => grid_one_w.clamp(box_min_w, max_w),
                };
                // 面板內列數：依面板寬換行；至少 1 列，至多成員數。
                let cols = if nmem == 0 { 1 } else {
                    ((panel_w - 2.0 * BOX_PAD + gap) / (tw + gap)).floor()
                        .clamp(1.0, nmem as f32) as usize
                };
                let rows = if nmem == 0 { 1 } else { (nmem + cols - 1) / cols };
                let grid_h = rows as f32 * (th + gap) - gap;
                let grid_panel_h = BOX_TITLE_H + BOX_PAD + grid_h + BOX_PAD;
                // 尺寸一經定下就凍結：首次出現時把當下尺寸寫進 home_box_size，之後增刪成員磚
                // 都不再改盒子大小（只有四邊四角手柄可手動改，且同樣持久化）。
                let panel_h = match save {
                    Some((_, sh)) if sh > 0.0 => sh.clamp(box_min_h, (area.height() - 20.0).max(box_min_h)),
                    _ => grid_panel_h,
                };
                if save.is_none() {
                    app.box_size_set(&u.group, panel_w, panel_h);
                }
                // 多行面板整塊上抬，讓面板底不超出內容下沿；單行維持貼底錨點不變。
                let panel_top_y = (row_top - BOX_TITLE_H)
                    .min(area.max.y - bottom_pad - panel_h);
                // 自由擺放：拖過／記過位置的盒以畫布座標落位（與磚 home_pos 同口徑），
                // 沒記過才走上面的槽位流式落位。
                let bpg = app.box_page_get(&u.group).unwrap_or(0);
                let mut panel_min = Pos2::new(anchor_x - BOX_PAD, panel_top_y);
                if let Some((px, py)) = app.box_pos_get(&u.group) {
                    if px.is_finite() && py.is_finite() {
                        panel_min = Pos2::new(
                            area.min.x + px + bpg as f32 * page_w - shift, area.min.y + py);
                    }
                }
                // 拖曳中：整盒貼著指標走——翻頁動畫期間盒子也不會被甩到畫面外、
                // 不會跟手脫節（放手後座標就是新頁的頁內座標）。
                if let Some((dg, offx, offy)) = app.home_box_drag.clone() {
                    if dg == u.group && ui.ctx().input(|i| i.pointer.primary_down()) {
                        if let Some(q) = ui.ctx().pointer_latest_pos() {
                            panel_min = Pos2::new(q.x - offx, q.y - offy);
                        }
                    }
                }
                let panel = Rect::from_min_size(panel_min, Vec2::new(panel_w, panel_h));
                // 同上：盒子管理選單／命名框開著時退化成普通半透明，不抓屏。
                if app.cfg.glass_on && !box_busy {
                    crate::glass::paint_glass(ui, &app.glass, panel,
                        app.cfg.glass_radius, app.cfg.glass_tint, BOX_ROUND,
                        [fill.r() as f32 / 255.0, fill.g() as f32 / 255.0, fill.b() as f32 / 255.0]);
                }
                ui.painter().rect_filled(panel, BOX_ROUND, fill);
                ui.painter().rect_stroke(panel, BOX_ROUND, Stroke::new(1.0_f32, line));
                let title_rect = Rect::from_min_max(
                    panel.min, Pos2::new(panel.max.x, panel.min.y + BOX_TITLE_H));
                ui.painter().text(title_rect.center(), Align2::CENTER_CENTER,
                    fit_text(&label, 12.0, title_rect.width() - 24.0),
                    FontId::proportional(12.0), rc.weak);
                // 成員磚在面板內網格定位；磚尺寸不隨面板縮放。面板尺寸已凍結，
                // 放不進框內的成員不往外溢（框外會壓到別的磚），改為不繪製。
                for (k, &mi) in u.members.iter().enumerate() {
                    let c = k % cols;
                    let r = k / cols;
                    let bx = panel.min.x + BOX_PAD + c as f32 * (tw + gap);
                    let by = panel.min.y + BOX_TITLE_H + BOX_PAD + r as f32 * (th + gap);
                    if by + th > panel.max.y - BOX_PAD + 0.5 {
                        box_member_hidden.insert(mi);
                    }
                    box_member_rect.insert(mi, Rect::from_min_size(Pos2::new(bx, by), Vec2::splat(th)));
                }
                box_panels.push((u.group.clone(), panel));
                box_drop.push((u.group.clone(), panel));
                box_titles.push((u.group.clone(), title_rect, false, nmem));
            }
        }
    }

    // 寫回本幀盒子命中矩形，供下一幀 peek 懸停判定（折疊膠囊／展開面板都以整塊為命中）。
    app.home_box_hit_prev = box_drop.iter()
        .map(|(g, r)| (g.clone(), r.min.x, r.min.y, r.max.x, r.max.y)).collect();

    // 盒面拖拽：跟 DeskBox 格子一樣，按住盒子表面（標題帶、內距、磚與磚之間的空隙）
    // 就整格跟手移動；成員磚本身後登記、優先命中，磚的點擊／拖曳不受影響。
    // 夾取一律用「整塊面板」的尺寸，盒不會被推到只剩標題露在畫面外，貼底後仍拖得回來。
    // 折疊膠囊：拖動位移超過 6px 視為拖盒，純點一下才展開。
    for (g, tr, collapsed, _nmem) in box_titles.clone() {
        let panel_r = box_drop.iter().find(|(gg, _)| gg == &g).map(|(_, r)| *r).unwrap_or(tr);
        let resp = ui.interact(panel_r, egui::Id::new(("home_box_title", &g)), Sense::click_and_drag());
        // 位置鎖定（WitchDrawer）：鎖住的盒子不給拖整盒；单击展開／右鍵選單照常。
        if !app.box_is_locked(&g) && resp.drag_started() {
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                app.home_box_drag = Some((g.clone(), q.x - panel_r.min.x, q.y - panel_r.min.y));
            }
        }
        // 拖動期間不看 resp.dragged()：翻頁動畫／命中矩形換位會讓它斷掉，
        // 改成「拖曳狀態 ＋ 指標仍按著」驅動，盒子全程跟手，跨頁也不脫節。
        if let Some((dg, offx, offy)) = app.home_box_drag.clone() {
            if dg == g && ui.ctx().input(|i| i.pointer.primary_down()) {
                if let Some(q) = ui.ctx().pointer_latest_pos() {
                    let w = panel_r.width();
                    let h = panel_r.height();
                    // 照 DeskBox 格子：拖動中用「邊對邊吸附」（相鄰留 5px、8px 進入／12px 釋放滯回），
                    // 其他盒與畫面可視範圍都算吸附目標；最後再夾在可見範圍內，整塊面板不會被推出去。
                    let vis = area.intersect(ui.ctx().screen_rect());
                    let mut proposed = Rect::from_min_size(Pos2::new(q.x - offx, q.y - offy), Vec2::new(w, h));
                    proposed = proposed.intersect(Rect::from_min_max(area.min, vis.max));
                    let targets: Vec<Rect> = box_drop.iter().filter(|(gg, _)| gg != &g).map(|(_, r)| *r).collect();
                    let (snapped, sh, sv) = crate::app::resolve_move(
                        proposed, &targets, Some(vis),
                        crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE, crate::app::SNAP_RELEASE,
                        app.box_snap_h, app.box_snap_v);
                    app.box_snap_h = sh;
                    app.box_snap_v = sv;
                    let nx = snapped.min.x.clamp(vis.min.x, (vis.max.x - w).max(vis.min.x)) - area.min.x;
                    let ny = snapped.min.y.clamp(vis.min.y, (vis.max.y - h - 6.0).max(vis.min.y)) - area.min.y;
                    let old = app.box_pos_get(&g).unwrap_or((-9999.0, -9999.0));
                    if (old.0 - nx).abs() > 0.5 || (old.1 - ny).abs() > 0.5 {
                        app.box_pos_set(&g, nx, ny);
                    }
                    // 座標＝「當前這一頁」的頁內座標；頁號同時記，盒子就住在放手的那一頁。
                    if app.box_page_get(&g) != Some(app.home_page) {
                        app.box_page_set(&g, app.home_page);
                    }
                    ui.ctx().request_repaint();
                }
            }
        }
        if resp.clicked() && collapsed { app.box_toggle(&g); }
        // ZSDesk 雙擊固定：雙擊折疊盒＝永久展開（第一下的 click 已展開，第二下 0.4s 內不再收起）；
        // 雙擊已展開盒＝折疊回去。toggle_at 只擋「同一盒 0.4s 內的第二次切換」。
        if resp.double_clicked() {
            let fresh = app.home_box_toggle_at.as_ref()
                .map_or(false, |(n, t)| n == &g && box_now - *t < 0.4);
            if !fresh {
                app.box_toggle(&g);
                app.home_box_toggle_at = Some((g.clone(), box_now));
                app.home_box_roll = None; // 固定展開後清 peek，不再隨滑鼠收起
            }
        } else if collapsed {
            app.home_box_toggle_at = Some((g.clone(), box_now));
        }
        // 盒子標題帶右鍵：開管理選單（重新命名／折疊／解散）。只有指標真的落在標題帶
        // （或折疊膠囊）上才開，避免在盒內空白／磚上右鍵誤觸。
        if resp.secondary_clicked() && !app.gest_consumed {
            if let Some(q) = resp.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos()) {
                if tr.contains(q) {
                    app.home_bg_menu = None; // 彈層互斥：盒子選單優先於空白選單
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_ctx_claimed"), box_now));
                    app.box_menu = Some((g.clone(), q));
                }
            }
        }
    }
    // 盒子跨頁：拖到內容區左右邊緣停留 0.35 秒就翻到前一頁／下一頁，盒子跟手繼續拖；
    // 放手落在哪一頁，整盒（連同成員）就住在那一頁。底部頁碼點不參與盒子的搬頁。
    if let Some((dg, _offx, _offy)) = app.home_box_drag.clone() {
        if let Some(q) = ui.ctx().pointer_latest_pos() {
            const EDGE_W: f32 = 34.0;
            let dir: i8 = if q.x <= area.min.x + EDGE_W { -1 }
                else if q.x >= area.max.x - EDGE_W { 1 } else { 0 };
            if dir == 0 {
                app.box_edge_hold = None;
            } else {
                let now = ui.ctx().input(|i| i.time);
                // pg == usize::MAX 表示「這一邊剛翻過，鎖住」：指標不離開邊緣就不會再翻。
                let (since, locked) = match app.box_edge_hold {
                    Some((pg, t, d)) if d == dir && pg == app.home_page => (t, false),
                    Some((usize::MAX, t, d)) if d == dir => (t, true),
                    _ => (now, false),
                };
                app.box_edge_hold = Some((if locked { usize::MAX } else { app.home_page }, since, dir));
                if !locked && now - since >= 0.35 {
                    let np = if dir < 0 { app.home_page.checked_sub(1) } else {
                        Some(app.home_page + 1).filter(|p| *p <= pages)
                    };
                    if let Some(np) = np {
                        app.home_page = np;
                        app.box_page_set(&dg, np);
                        // 翻過一次就鎖住，直到指標離開邊緣才重新計時——
                        // 否則指著邊緣不放會一頁接一頁連翻，盒子被甩到很遠的頁。
                        app.box_edge_hold = Some((usize::MAX, now, dir));
                    }
                }
                ui.ctx().request_repaint();
            }
        }
    }
    if app.home_box_drag.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
        app.home_box_drag = None;
        app.box_edge_hold = None;
    }

    // 磚（H1：磚本體＝圖片；H2：名稱在圖內底部漸層）
    // 安卓 15 檔翻頁變換：拖曳期用即時手勢方向，甩手／滾輪／頁碼點用落盤方向。
    let cube_dir = if app.home_swipe.is_some() && drag_dx.abs() > 1.0 {
        if drag_dx >= 0.0 { 1.0 } else { -1.0 }
    } else { app.home_flip_dir };
    let cube_theta = crate::pagefx::cube_angle(fx_t, cube_dir);
    let page_cx = area.center().x;
    // 安卓 Workspace：自由擺放要能把磚放到壁紙區任意位置，裁剪上緣放到工作區頂，
    // 不再卡在 row_top - 26（那是網格行的上緣；卡住會讓拖到壁紙區的磚「消失」）。
    let clip = Rect::from_min_max(
        Pos2::new(area.min.x - 40.0, area.min.y - 26.0),
        Pos2::new(area.max.x + 40.0, area.max.y + 40.0));
    let mut rects: Vec<(Rect, u64, bool)> = Vec::new();
    for (i, d) in coldata.iter().enumerate() {
        let nd_id = d.0;
        let mut r: Rect;
        let pg: usize;
        // 折疊盒成員不佔槽、不繪製；可見磚按所屬槽位落位。
        // 盒子尺寸已凍結，放不進框內的成員不往外溢（見 box_member_hidden）。
        let Some(&sl) = brick_slot.get(&i) else { continue; };
        if box_member_hidden.contains(&i) { continue; }
        pg = sl / cap;
        if let Some(&mr) = box_member_rect.get(&i) {
            // 盒內成員：用面板網格算出的矩形（已含翻頁位移）。
            r = mr;
        } else {
            let col = sl % cap;
            let kslot = total_slots.saturating_sub(pg * cap).min(cap);
            let px0 = (area.center().x - rows_w(kslot) / 2.0).max(area.min.x + 26.0);
            let bx = px0 + col as f32 * (tw + gap) + pg as f32 * page_w - shift;
            r = Rect::from_min_size(Pos2::new(bx, row_top), Vec2::splat(th));
        }
        // 自由擺放：記過 `home_pos` 虛擬畫布座標的磚留在自由位置，
        // 跟著翻頁位移 shift 一起走；沒記過才照上面的槽位排。
        // 盒內成員一律以面板網格為準，不吃磚的自由位置（否則整盒拖動時成員會掉隊）。
        if !box_member_rect.contains_key(&i) {
            if let Some((px_, py_)) = app.home_pos_get(nd_id) {
                if px_.is_finite() && py_.is_finite() {
                    r = Rect::from_min_size(
                        Pos2::new(area.min.x + px_ - shift, area.min.y + py_), r.size());
                }
            }
        }
        // 先裁掉離屏磚：不註冊命中、不跑 hover／press／zoom 動畫狀態，避免大量後頁磚拖慢主頁。
        if r.max.x < clip.min.x || r.min.x > clip.max.x || r.max.y < clip.min.y || r.min.y > clip.max.y { continue; }
        let col_idx = col_index.get(&nd_id).copied();
        let is_cont = col_idx.map(|i| !app.cfg.cols[i].no_container).unwrap_or(true);
        let resp = ui.interact(r, egui::Id::new(("home_tile", nd_id)), Sense::click_and_drag());
        let pressed = resp.is_pointer_button_down_on();
        // 安卓手感時長：press 90ms／lift 200ms／spring 320ms；緩動一律 ease-out 或 spring，不用線性。
        const PRESS_MS: f32 = 0.09;
        const LIFT_MS: f32 = 0.20;
        const SPRING_MS: f32 = 0.32;
        const BOUNCE_MS: f32 = 0.180;
        const DRAG_SLOP: f32 = 6.0;
        let tid = egui::Id::new(("home_tile", nd_id));
        let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false);
        let pointer = ui.ctx().pointer_interact_pos();
        // 落點以基礎槽位判定（視覺放大不影響命中）；全畫面同時只一顆 contain。
        let drag_on = dragging && pointer.map(|q| r.contains(q)).unwrap_or(false);
        let hv = ui.ctx().animate_bool_with_time(tid.with("hv"), resp.hovered() && !pressed && !drag_on, 0.16);
        let pv = ui.ctx().animate_bool_with_time_and_easing(tid.with("pv"), pressed, PRESS_MS, egui::emath::easing::cubic_out);
        let ent = ui.ctx().animate_bool_with_time(tid.with("ent"), true, 0.16);
        // 按住即記錄（桌面無長按等待）；位移 >6px 立刻接拖曳，不先回 1.0。
        let now_t = ui.ctx().input(|i| i.time);
        if resp.is_pointer_button_down_on() && app.col_drag.is_none() && app.col_hold.is_none() {
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                app.col_hold = Some(crate::app::ColHold { id: nd_id, origin: q, rect: r });
            }
        }
        let mut holding = false;
        if let Some(h) = app.col_hold.as_ref() {
            if h.id == nd_id {
                if let Some(q) = ui.ctx().pointer_latest_pos() {
                    if (q - h.origin).length() >= DRAG_SLOP {
                        app.col_drag = Some(nd_id);
                        app.home_merge = None;
                        app.col_drag_off = Some((q.x - h.rect.min.x, q.y - h.rect.min.y));
                        // 安卓 DragLayer：記住起拖時的原槽，拖曳期間原槽只留虛線佔位。
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_drag_src"),
                            [h.rect.min.x, h.rect.min.y, h.rect.max.x, h.rect.max.y]));
                        app.col_hold = None;
                    } else if ui.ctx().input(|i| i.pointer.primary_down()) {
                        // 抑制標記只在「仍按住」時寫；放開那一幀不再寫，
                        // 否則 was_hold 會把普通單擊也吞掉（收藏夾容器點不開）。
                        holding = true;
                        ui.ctx().data_mut(|d| d.insert_temp(tid.with("hold_click"), now_t));
                    }
                }
            }
        }
        // 抬起進度：1.0→1.08，200ms cubic_out（不再是 1.06／400ms 長按）。
        let hold_k = ui.ctx().animate_bool_with_time_and_easing(tid.with("hold"), holding, LIFT_MS, egui::emath::easing::cubic_out);
        let lift = -2.0 * hv;
        let mut body = r.translate(Vec2::new(0.0, lift));
        // 主頁自由擺放：拖曳中的磚跟著游標走（抓住的那一點不跳），放手才落位。
        if app.col_drag == Some(nd_id) {
            if let (Some(q), Some(off)) = (ui.ctx().pointer_latest_pos(), app.col_drag_off) {
                body = Rect::from_min_size(Pos2::new(q.x - off.0, q.y - off.1), r.size());
            }
        }
        if pv > 0.0 {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * (1.0 - 0.06 * pv));
        }
        // 安卓張開動效：這顆磚正在被「打開」時，圖示自己放大並淡出，交給面板接手。
        let openk = ui.ctx().animate_bool_with_time_and_easing(tid.with("open"), app.home_exp == Some(nd_id), 0.30, egui::emath::easing::cubic_out);
        if openk > 0.0 {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * (1.0 + 0.10 * openk));
        }
        if hold_k > 0.0 {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * (1.0 + 0.08 * hold_k));
        }
        // 落點目標：spring 1.12，back_out 320ms（彈性曲線，不線性）。
        let zb = ui.ctx().animate_bool_with_time_and_easing(tid.with("zoom"), drag_on, SPRING_MS, egui::emath::easing::back_out);
        if zb > 0.0 {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * (1.0 + 0.12 * zb));
        }
        // 放手落在目標上：0.9→1.0 彈跳 180ms，back_out；跑完自清。
        let bounce_e = app.col_drop_bounce
            .filter(|b| b.id == nd_id)
            .map(|b| ((now_t - b.t0) / BOUNCE_MS as f64).clamp(0.0, 1.0) as f32);
        if let Some(e) = bounce_e {
            if e >= 1.0 { app.col_drop_bounce = None; }
            let s = 0.9 + 0.10 * egui::emath::easing::back_out(e);
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * s);
        }
        // 拖曳中非目標磁貼整體縮到 0.94（被拖磚本身走拖影、落點目標已放大，都不在此列）。
        let any_drag = app.col_drag.is_some() || dragging;
        let other_in_drag = any_drag && app.col_drag != Some(nd_id) && !drag_on;
        if other_in_drag {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * 0.94);
        }
        if ent < 1.0 {
            let c = body.center();
            body = Rect::from_center_size(c, body.size() * (0.82 + 0.18 * ent));
        }
        // 安卓 15 檔統一走 page_transform：presence 把「拖曳期到來的相鄰頁」與
        // 「甩手後到來的目前頁」換算成同一條曲線，舊頁自動走反向。
        let role: i32 = if pg == app.home_page { 0 }
            else if (pg as i32 - app.home_page as i32).abs() == 1 { 1 } else { -1 };
        let tr = crate::pagefx::page_transform(fx_kind, fx_t, role, page_w, area.height());
        if tr.scale_x != 1.0 || tr.scale_y != 1.0 || tr.x != 0.0 || tr.y != 0.0 {
            let c = body.center();
            body = Rect::from_center_size(
                c, Vec2::new(body.width() * tr.scale_x, body.height() * tr.scale_y))
                .translate(Vec2::new(tr.x, tr.y));
        }
        // Cube：水平透視 + 垂直梯形收縮（cube_vscale 先前只活在測試裡，這裡真正接上）。
        if fx_kind == crate::pagefx::Fx::Cube && role >= 0 {
            let cc = body.center();
            let xn = (cc.x - page_cx) / page_w;
            let proj = crate::pagefx::cube_project(cube_theta, xn);
            let new_cx = page_cx + proj * page_w;
            let sx = if xn.abs() > 1e-4 { (proj / xn).abs().clamp(0.3, 1.3) } else { 1.0 };
            let sy = crate::pagefx::cube_vscale(cube_theta, xn).clamp(0.3, 1.3);
            body = Rect::from_center_size(Pos2::new(new_cx, cc.y),
                Vec2::new(body.width() * sx, body.height() * sy));
        }
        let mut painter = ui.painter().with_clip_rect(clip);
        // Depth／Stack／Popup 等檔的透明度現在真的生效（先前 alpha_in/out 沒被讀取）。
        let alpha = tr.alpha.clamp(0.0, 1.0) * (1.0 - 0.85 * openk);
        if alpha < 0.999 { painter.set_opacity(alpha); }
        let sel = app.col_sel == Some(nd_id);
        // w11 容器卡片保留圓角；w10 傳統磁貼一律扁平直角（含陰影／描邊／漣漪）。
        // 容器＝圓角＋描邊＋上半高光；只讀磚＝直角正方形扁平（形制統一由 ui::ficon 出）。
        let tile_r: f32 = if is_cont { crate::ui::ficon_cont_radius(body) } else { 0.0 };
        let tile_rnd = crate::ui::ficon_rnd(body, is_cont);
        // 按住抬起：原槽留 1px 絹鼠虛線框（尺寸同磚、不填色）。
        if holding {
            if let Some(h) = app.col_hold.as_ref() {
                dash_rect(&painter, h.rect, crate::theme::F60_LINE);
            }
        }
        // 安卓 DragLayer：拖曳中的磚本體化身實體 DragView 跟著手指走（不是只剩虛線框），
        // 起拖时的原槽留 1px 虛線佔位；用 ui.painter() 不裁剪，拖到左右邊緣翻頁也看得見。
        if app.col_drag == Some(nd_id) || app.home_multi.contains(&nd_id) && app.col_drag.is_some() {
            let src: Option<Rect> = ui.ctx().data(|d| d.get_temp::<[f32; 4]>(egui::Id::new("home_drag_src")))
                .map(|a| Rect::from_min_max(Pos2::new(a[0], a[1]), Pos2::new(a[2], a[3])));
            dash_rect(&painter, src.unwrap_or(r), crate::theme::F60_LINE);
            let dp = ui.painter();
            let c0 = body.center();
            let dv = Rect::from_center_size(c0, body.size() * 1.06);
            // 抬升陰影：層級高於一般 hover（android elevation 6dp 的等效）。
            crate::theme::css_box_shadow(&dp, dv, 12.0, 18.0, 18.0, 0.42);
            let dv_rgb = crate::wairo::assigned(&format!("col:{nd_id}"))
                .unwrap_or_else(|| crate::wairo::alloc_top(&format!("col:{nd_id}"), &[]));
            let dv_color = Color32::from_rgb(dv_rgb[0], dv_rgb[1], dv_rgb[2]);
            dp.rect_filled(dv, tile_rnd, dv_color);
            dp.rect_stroke(dv.expand(1.0), tile_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
            dp.text(Pos2::new(dv.min.x + 9.0, dv.max.y - 10.0), Align2::LEFT_BOTTOM,
                fit_text(&d.1, 12.5, dv.width() - 18.0),
                FontId::proportional(12.5), crate::theme::F60_WHITE);
            dp.text(Pos2::new(dv.max.x - 8.0, dv.min.y + 7.0), Align2::RIGHT_TOP,
                d.2.to_string(), FontId::proportional(11.0), crate::theme::F60_WHITE);
            app.col_rects.push(app.col_target(nd_id, body,
                &app.cfg.cols.iter().find(|c| c.id == nd_id)
                    .map(|c| c.group.clone()).unwrap_or_default()));
            rects.push((body, nd_id, pg == app.home_page));
            continue;
        }
        // 一般 hover／選中 → 0 6 16 柔和落影；落點／抬起 → 加重落影。
        if hv > 0.0 || sel || hold_k > 0.0 {
            painter.rect_filled(body.translate(Vec2::new(0.0, 3.0)).expand(1.0), tile_rnd, Color32::from_black_alpha(18));
            painter.rect_filled(body.translate(Vec2::new(0.0, 5.0)), tile_rnd, Color32::from_black_alpha(22));
            painter.rect_filled(body.translate(Vec2::new(0.0, 7.0)), tile_rnd, Color32::from_black_alpha(14));
        }
        if hold_k > 0.0 {
            // 抬起態陰影加深（對齊安卓 drag elevation 層級）。
            crate::theme::css_box_shadow(&painter, body, 8.0, 12.0, 12.0, 0.30);
        }
        if drag_on {
            crate::theme::css_box_shadow(&painter, body, 10.0, 14.0, 14.0, 0.34);
        }
        let nm = d.1.clone();
        let first_photo = d.3.as_ref();
        // 使用者指定磚色優先（內建和色色板原色直填，不改明度／色相）；否則取傳統色分配。
        let tint_i = col_idx.map(|i| app.cfg.cols[i].tint).unwrap_or(0) as usize;
        let rgb: [u8; 3] = if tint_i >= 1 && tint_i <= crate::wairo::TILE_TINT_N {
            crate::wairo::TILE_TINT_RGB[tint_i - 1]
        } else {
            // 兩模式皆取日本傳統色全表原色直填（見上方 tile_colors 分配），不重設明度／彩度。
            tile_colors[i]
        };
        // 主頁深紫牆：名字落在牆上（無底色方框），統一走白字保證對比。
        let ink = crate::theme::F60_WHITE;
        // 舊 Office 資料夾外形（蓋片／折角／黑描邊）已全面淘汰：
        // 磚面不畫底色方框，圖標一律山巒卡；容器圓角、普通資料夾直角。
        let _ = tile_rnd;
        if let Some(pp) = first_photo {
            let ext = pp.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !ext.is_empty() { app.want_thumb(pp, &ext, 256, 1); }
        }
        // 山巒卡圖標（使用者定案：所有資料夾／收藏夾一律此效果，關鍵字例外）。
        let icon_r = crate::ui::ficon_scene(&painter, body, rgb, is_cont);
        // 檔名放在圖標下方。
        let label_y = icon_r.max.y + (body.max.y - icon_r.max.y) * 0.52;
        painter.text(Pos2::new(body.center().x, label_y), Align2::CENTER_CENTER,
            fit_text(&nm, 12.0, body.width() - 12.0),
            FontId::proportional(12.0), ink);
        // 安卓水波：按下的瞬間從指尖擴散（白色、淡）
        touch_ripple(ui, tid, body, pressed, tile_r);
        // 身分標誌（左上角；右上角留給張數／釘選）。
        // 身分標記（愛心／星星／色點／zip）已移除：容器與只讀磚只靠形狀材質區分。
        if drag_on {
            painter.rect_stroke(body.expand(2.0), tile_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
        }
        if sel {
            painter.rect_stroke(body.expand(1.0), tile_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
            // H5：選中右下 ✓
            let ck = Rect::from_center_size(Pos2::new(body.max.x - 12.0, body.max.y - 12.0), Vec2::splat(18.0));
            painter.circle_filled(ck.center(), 9.0, crate::theme::F60_ACCENT);
            painter.text(ck.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(12.0), Color32::WHITE);
        }
        if app.home_multi.contains(&nd_id) {
            painter.rect_stroke(body.expand(2.0), tile_rnd, Stroke::new(2.5_f32, crate::theme::F60_ACCENT));
        }
        if app.col_drag == Some(nd_id) {
            painter.rect_stroke(body.expand(2.0), 10.0, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
        }
        let resp = resp.on_hover_text(if is_cont {
            "收藏夾：可以拖資料夾進來收著"
        } else {
            "引用：只是指向這個資料夾，自己不收東西（拖上來會失敗）"
        });
        let hold_click: Option<f64> = ui.ctx().data(|d| d.get_temp(tid.with("hold_click")));
        let was_hold = hold_click.is_some();
        ui.ctx().data_mut(|d| d.remove_temp::<f64>(tid.with("hold_click")));
        let now_t = ui.ctx().input(|i| i.time);
        // 全軟件統一：所有收藏磚（容器＋只讀）單擊只選中，雙擊才開啟／展開。
        // 拖曳中／改名框有焦點時，雙擊也不動作；改名框只擋「正在改名的那一顆」。
        let edit_block = app.col_drag.is_some()
            || app.col_rename.as_ref().map(|(rid, _)| *rid == nd_id).unwrap_or(false);
        // 只讀磚按構造語義判定（ro_brick_decision），不用即時 is_dir() 反推：
        // 資料夾被改名／移動／磁碟離線後 is_dir() 回 false，會把資料夾引用誤判成檔案，
        // 雙擊就開到它的 parent——正是使用者看到的「平級目錄」bug。
        let ro_items: Vec<String> = col_idx
            .map(|i| app.cfg.cols[i].items.iter().map(|it| it.path.clone()).collect())
            .unwrap_or_default();
        if resp.clicked() && !resp.double_clicked() && !was_hold {
            let shift = ui.ctx().input(|i| i.modifiers.shift);
            let ctrl = ui.ctx().input(|i| i.modifiers.ctrl);
            let anchor = app.col_sel;
            app.col_touch(nd_id);
            app.col_sel = Some(nd_id);
            if shift {
                // Shift 區間連選：以最後點選為錨點，按顯示序取整段區間作為多選。
                let range = anchor.map(|a| app.col_range_between(a, nd_id)).unwrap_or_else(|| vec![nd_id]);
                app.home_multi = range;
                app.home_exp = None;
                app.pending_drop = None;
            } else if ctrl {
                // Ctrl+點＝多選；已選再點一次取消
                if app.home_multi.contains(&nd_id) { app.home_multi.retain(|x| *x != nd_id); }
                else { app.home_multi.push(nd_id); }
                app.home_exp = None;
                app.pending_drop = None;
            } else {
                // 單擊＝只選中：不張開容器、不進只讀磚的目標，也不跳轉縮圖區。
                // 雙擊才走下面的 ro_brick_decision（構造語義）動作。
                app.home_multi.clear();
                app.home_exp = None;
                app.pending_drop = None;
                app.drop_open = None;
                app.drop_layer = None;
            }
        }
        if resp.double_clicked() && !edit_block {
            if is_cont {
                // 雙擊張開仍可用（同效）；不做 toggle。
                app.pending_drop = None;
                app.drop_open = None;
                app.drop_layer = None;
                app.home_exp_a = r;
                app.home_exp = Some(nd_id);
                app.home_exp_close = None;
                app.home_exp_pg = 0;
                app.home_exp_t = now_t;
            } else {
                match crate::app::ro_brick_decision(false, false, &ro_items) {
                    crate::app::BrickClick::OpenFolder(dir) => {
                        // 只讀磚：雙擊＝在縮圖區直接開這個資料夾（路徑失效也開它自己，不掉 parent）。
                        acts.push(Act::Open(crate::app::Source::Folder(dir)));
                    }
                    crate::app::BrickClick::OpenFile(file) => {
                        // W：雙擊檔案磚同效，直接進入第一個檔案。
                        app.focus = Some(file.clone());
                        app.sel.clear();
                        app.sel.insert(file.clone());
                        app.home = false;
                        app.bm_note_open_keep_tab();
                        if let Some(par) = file.parent() {
                            acts.push(Act::Open(crate::app::Source::Folder(par.to_path_buf())));
                        }
                    }
                    _ => {}
                }
            }
        }
        if resp.secondary_clicked() && !app.gest_consumed { app.col_menu = Some((nd_id, r.left_bottom() + Vec2::new(0.0, 4.0))); }
        if resp.drag_started() {
            app.col_drag = Some(nd_id); app.home_merge = None;
            app.col_hold = None;
            if let Some(q) = ui.ctx().pointer_latest_pos() {
                app.col_drag_off = Some((q.x - r.min.x, q.y - r.min.y));
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_drag_src"),
                    [r.min.x, r.min.y, r.max.x, r.max.y]));
            }
        }
        // L27：拖 A 夾到 B 夾上停留 0.6 秒 → B 高亮並顯示「松手合併」
        if let Some(dg) = app.col_drag {
            let over_body = ui.ctx().pointer_hover_pos().map(|q| body.contains(q)).unwrap_or(false);
            if nd_id != dg && over_body {
                let key = egui::Id::new(("home_merge_dwell", dg, nd_id));
                let now = ui.ctx().input(|i| i.time);
                let t0: Option<f64> = ui.ctx().data(|d| d.get_temp(key));
                let since = match t0 { Some(v) => v, None => { ui.ctx().data_mut(|d| d.insert_temp(key, now)); now } };
                let wait = 0.6 - (now - since);
                if wait <= 0.0 {
                    app.home_merge = Some(nd_id);
                    let hp = ui.painter().with_clip_rect(clip);
                    hp.rect_stroke(body.expand(3.0), 12.0, Stroke::new(3.0_f32, p.accent));
                    let lab = Rect::from_center_size(Pos2::new(body.center().x, body.min.y - 14.0), Vec2::new(96.0, 22.0));
                    hp.rect_filled(lab, 11.0, Color32::from_rgba_unmultiplied(24, 28, 36, 220));
                    hp.text(lab.center(), Align2::CENTER_CENTER, "松手合併", FontId::proportional(11.0), Color32::WHITE);
                } else {
                    // 即時槽位回饋：一懸停就先亮淡邊，0.6s 後才轉成「松手合併」強高亮。
                    let hp = ui.painter().with_clip_rect(clip);
                    hp.rect_stroke(body.expand(2.0), 12.0, Stroke::new(1.5_f32,
                        Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 150)));
                    if app.home_merge == Some(nd_id) { app.home_merge = None; }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis((wait * 1000.0) as u64 + 8));
                }
            } else {
                if app.home_merge == Some(nd_id) { app.home_merge = None; }
                ui.ctx().data_mut(|d| d.remove_temp::<f64>(egui::Id::new(("home_merge_dwell", dg, nd_id))));
            }
        }
        // F-47：主頁磚落點同時接受檔案與資料夾（資料夾＝收藏對象，一夾一條）。
        let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
            .filter(|v| !v.is_empty())
            .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
        if let Some(fs) = drop_paths {
            // 拖曳中來源元件抓著指標，resp.hovered() 會是 false → 放手沒反應。
            let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            let hit = q.map(|q| body.contains(q)).unwrap_or(false);
            if ui.ctx().input(|i| i.pointer.any_released()) && hit {
                let (dirs, files) = crate::app::split_drop_dirs(&fs);
                if !dirs.is_empty() {
                    let k = app.col_add(nd_id, &dirs);
                    app.col_touch(nd_id);
                    app.col_drop_bounce = Some(crate::app::ColDropBounce {
                        id: nd_id, t0: ui.ctx().input(|i| i.time),
                    });
                    app.toast = Some((format!("已放入「{}」· {} 個資料夾", nm, k), 0.0));
                }
                if !files.is_empty() {
                    app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                }
                app.drag_files = None;
                app.drag_dir = None;
            }
        }
        rects.push((body, nd_id, pg == app.home_page));
    }

    // #46 擠位預覽（w10 網格）：拖到別的磚上時，模擬插序後重跑裝箱，格位變動的磚
    // 在新格位畫半透明 accent 輪廓，放手前先看到誰會被擠開；自由擺放／多選不模擬。

    // 組標題條（w10）／盒標題與折疊膠囊（w11）：可拖拽整組；w11 點標題切換折疊。
    let drop_rects: Vec<(String, Rect)> = Vec::new();
    // 整組拖拽釋放：落到另一組標題／盒標題上＝整組插到該組前（上半）／後（下半）。
    // （w11 盒子已改整盒自由擺放，逐幀寫位置，不進這條換序投放。）
    if app.home_box_drag.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
        app.home_box_drag = None;
        app.box_snap_h = None;
        app.box_snap_v = None;
    }

    // 盒面板縮放（照 DeskBox 格子的四邊／四角拖拽）：上 4px、左右下 8px 命中帶，
    // 拖哪條邊就只動那條邊，另一條邊固定；尺寸同樣吃 8px 吸附，放手寫回 home_box_size。
    const BOX_RESIZE_MIN_W: f32 = 140.0;
    const BOX_RESIZE_MIN_H: f32 = 90.0;
    for (g, panel) in box_panels.iter().cloned() {
        let vis = area.intersect(ui.ctx().screen_rect());
        if app.home_box_resize.clone().map(|(dg, _, _, _, _, _)| dg) == Some(g.clone()) {
            if let (Some((_, code, sx, sy, sw, sh)), Some(q)) =
                (app.home_box_resize.clone(), ui.ctx().pointer_latest_pos())
            {
                let origin: [f32; 2] = ui.ctx().data(|d| d.get_temp(egui::Id::new(("box_resize_min", &g))))
                    .unwrap_or([panel.min.x, panel.min.y]);
                let (x0, y0) = (origin[0], origin[1]);
                let (right_edge, bottom_edge) = (x0 + sw, y0 + sh);
                let (mut x, mut y, mut w, mut h) = crate::app::App::box_resize_geometry(
                    code, origin, Pos2::new(sx, sy), q, sw, sh, BOX_RESIZE_MIN_W, BOX_RESIZE_MIN_H);
                let targets: Vec<Rect> = box_drop.iter().filter(|(gg, _)| gg != &g).map(|(_, r)| *r).collect();
                let cur = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
                if matches!(code, 3 | 5 | 7) {
                    if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Right, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                        w = (m.coordinate - x).max(BOX_RESIZE_MIN_W);
                    }
                }
                if matches!(code, 2 | 4 | 6) {
                    if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Left, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                        x = m.coordinate;
                        w = (right_edge - x).max(BOX_RESIZE_MIN_W);
                    }
                }
                if matches!(code, 1 | 6 | 7) {
                    if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Bottom, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                        h = (m.coordinate - y).max(BOX_RESIZE_MIN_H);
                    }
                }
                if matches!(code, 0 | 4 | 5) {
                    if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Top, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                        y = m.coordinate;
                        h = (bottom_edge - y).max(BOX_RESIZE_MIN_H);
                    }
                }
                // 夾在可見範圍：整塊面板連標題永遠留在畫面裡。
                let nx = x.clamp(vis.min.x, (vis.max.x - w).max(vis.min.x));
                let ny = y.clamp(vis.min.y, (vis.max.y - h - 6.0).max(vis.min.y));
                app.box_pos_set(&g, nx - area.min.x, ny - area.min.y);
                app.box_size_set(&g, w, h);
                ui.ctx().request_repaint();
                continue;
            }
        }
        // 起拖：只吃板面「邊框細條」（上 4px／下左右 8px），面板內側不動，成員磚照常可點可拖。
        let strips = [
            Rect::from_min_max(Pos2::new(panel.min.x - 8.0, panel.min.y - 4.0), Pos2::new(panel.max.x + 8.0, panel.min.y + 4.0)),
            Rect::from_min_max(Pos2::new(panel.min.x - 8.0, panel.max.y - 8.0), Pos2::new(panel.max.x + 8.0, panel.max.y + 8.0)),
            Rect::from_min_max(Pos2::new(panel.min.x - 8.0, panel.min.y - 4.0), Pos2::new(panel.min.x + 8.0, panel.max.y + 8.0)),
            Rect::from_min_max(Pos2::new(panel.max.x - 8.0, panel.min.y - 4.0), Pos2::new(panel.max.x + 8.0, panel.max.y + 8.0)),
        ];
        for (k, strip) in strips.iter().enumerate() {
            let resp = ui.interact(*strip, egui::Id::new(("home_box_edge", &g, k)), Sense::click_and_drag());
            if !app.box_is_locked(&g) && resp.is_pointer_button_down_on() && app.home_box_resize.is_none() && app.home_box_drag.is_none() {
                if let Some(q) = ui.ctx().pointer_latest_pos() {
                    let edge = if (q.y - panel.min.y).abs() <= 4.0 { 4.0 } else { 8.0 };
                    if let Some(code) = hit_box_edge(panel, q, edge) {
                        app.home_box_resize = Some((g.clone(), code, q.x, q.y, panel.width(), panel.height()));
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("box_resize_min", &g)), [panel.min.x, panel.min.y]));
                    }
                }
            }
        }
    }
    if app.home_box_resize.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
        app.home_box_resize = None;
    }
    if let Some(src) = app.home_group_drag.clone() {
        if ui.ctx().input(|i| i.pointer.any_released()) {
            app.home_group_drag = None;
            let q = ui.ctx().pointer_interact_pos();
            let qq = q.unwrap_or(Pos2::new(-1.0, -1.0));
            let dst = drop_rects.iter().find(|(_, r)| r.contains(qq))
                .or_else(|| box_drop.iter().find(|(_, r)| r.contains(qq)))
                .map(|(s, _)| s.clone());
            if let (Some(dst), Some(q)) = (dst, q) {
                if dst != src {
                    let after = drop_rects.iter().find(|(s, _)| s == &dst)
                        .map(|(_, r)| q.y > r.center().y).unwrap_or(false);
                    app.col_move_group(&src, &dst, after);
                    app.toast = Some((format!("已移動組「{}」", src), 0.0));
                }
            }
        }
    }

    // 網格末尾固定「＋ 新建收藏夾」虛線格已移除：主頁新建只走空白右鍵選單，此處不畫、不接、不登記 rects。

    // 主頁背景右鍵選單：空白處（不在磚上、不在盒面上、不在停駐帶上）開「新建收藏夾／貼上」。
    // 盒標題的右鍵在前面已設 box_menu；這裡必須讓開，否則背景選單會把它頂掉。
    let ctx_claimed = ui.ctx().data(|d| d.get_temp::<f64>(egui::Id::new("home_ctx_claimed")))
        .unwrap_or(-1.0) == box_now;
    if home_bg.secondary_clicked() && !app.gest_consumed && !ctx_claimed {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            if area.contains(pos) && !band.contains(pos)
                && !rects.iter().any(|(r, _, _)| r.contains(pos))
                && !box_drop.iter().any(|(_, r)| r.contains(pos)) {
                app.home_bg_menu = Some(pos);
            }
        }
    }

    // 段4 Cube：頁面中線 6% 暗部漸層當轉面陰影（只在 Cube 檔、翻頁進行中畫）。
    if fx_kind == crate::pagefx::Fx::Cube && fx_t > 0.01 {
        let band_w = 0.06 * page_w;
        let cx = area.center().x;
        let top = row_top - 26.0;
        let bot = area.max.y - 26.0;
        let bands = 12;
        for k in 0..bands {
            let f = k as f32 / bands as f32; // 0=中線 → 1=邊緣
            let alpha = (96.0 * (1.0 - f)).round() as u8;
            let bw = band_w / bands as f32;
            let hl = Rect::from_min_size(Pos2::new(cx - band_w / 2.0 + f * bw, top), Vec2::new(bw, bot - top));
            let hr = Rect::from_min_size(Pos2::new(cx + band_w / 2.0 - (f + 1.0) * bw, top), Vec2::new(bw, bot - top));
            let sh = Color32::from_black_alpha(alpha);
            ui.painter().rect_filled(hl, 0.0, sh);
            ui.painter().rect_filled(hr, 0.0, sh);
        }
    }

    // v1.200.1：拖影跟手（半透明 0.94×＋陰影，不參與佈局）＋ 落點 2px accent 豎線（不占行高）。
    if let Some(dg) = app.col_drag {
        if let Some(q) = ui.ctx().pointer_latest_pos() {
            // 落點線：指針懸停在哪個槽前/後（插入槽索引與放手判定共用 slot_insert_index）。
            let mut slots: Vec<&Rect> = rects.iter().filter(|(_, _, c)| *c).map(|(r, _, _)| r).collect();
            slots.sort_by(|a, b| a.min.x.partial_cmp(&b.min.x).unwrap_or(std::cmp::Ordering::Equal));
            let ins = slot_insert_index(&slots, q.x);
            let line_x = slots.get(ins).map(|s| s.min.x)
                .or_else(|| slots.last().map(|s| s.max.x));
            if let Some(lx) = line_x {
                let lp = ui.painter().with_clip_rect(clip);
                lp.rect_filled(Rect::from_min_max(Pos2::new(lx - 1.0, row_top - 4.0), Pos2::new(lx + 1.0, row_top + th + 4.0)), 1.0, p.accent);
            }
            // 拖影浮層：不擠動其它卡片、不參與命中；左上＝指針−抓握偏移（F-85）。
            if let Some(d) = coldata.iter().find(|(id, _, _, _)| *id == dg) {
                let off = app.col_drag_off.unwrap_or((0.0, 0.0));
                let ghost = Rect::from_min_size(Pos2::new(q.x - off.0, q.y - off.1), Vec2::splat(th * 0.94));
                let gp = ui.painter().with_clip_rect(area);
                gp.rect_filled(ghost.translate(Vec2::new(0.0, 5.0)).expand(1.0), 11.0, Color32::from_black_alpha(28));
                // 安卓 DragView：被拖磁貼整體 alpha 0.8（貼游標、保留抓取偏移）。
                gp.rect_filled(ghost, 10.0, Color32::from_rgba_unmultiplied(224, 228, 234, 204));
                gp.text(ghost.center(), Align2::CENTER_CENTER,
                    fit_text(&d.1, 11.0, ghost.width() - 16.0),
                    FontId::proportional(11.0),
                    Color32::from_rgba_unmultiplied(rc.ink.r(), rc.ink.g(), rc.ink.b(), 204));
            }
        }
    }

    // F-83：無效放手的返回動畫——從放手點回原槽，200ms 一次設定，跑完清掉（不寫盤）。
    if let Some(ret) = app.col_return {
        let now = ui.ctx().input(|i| i.time);
        let e = ((now - ret.t0) / 0.200).clamp(0.0, 1.0);
        if e >= 1.0 {
            app.col_return = None;
        } else {
            let ease = (1.0 - (1.0 - e).powi(3)) as f32;
            let fc = ret.from.center();
            let tc = ret.to.center();
            let c = Pos2::new(fc.x + (tc.x - fc.x) * ease, fc.y + (tc.y - fc.y) * ease);
            let ghost = Rect::from_center_size(c, ret.to.size() * 0.94);
            let gp = ui.painter().with_clip_rect(area);
            gp.rect_filled(ghost.translate(Vec2::new(0.0, 5.0)).expand(1.0), 11.0, Color32::from_black_alpha(28));
            gp.rect_filled(ghost, 10.0, Color32::from_rgba_unmultiplied(224, 228, 234, 190));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(32));
        }
    }

    // 容器磚展開＝單層安卓式面板（draw_col_expand）；舊版磚旁單行預覽小條已移除。

    // ③ 框選入選（rects 已就緒）＋橡皮筋框繪製。
    if let Some((s, pos)) = app.home_marq {
        let r = Rect::from_two_pos(s, pos);
        let mut next: std::collections::HashSet<u64> = app.home_marq_base.iter().cloned().collect();
        for (cr, id, c) in &rects {
            if *c && cr.intersects(r) { next.insert(*id); }
        }
        app.home_multi = next.into_iter().collect();
        ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 26));
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0_f32, p.accent));
    }

    // 放手三層判定（F-83）：落到磚上＝合併／插序；同頁空白＝推最近槽；
    // 頁外／側欄／窗外／跨頁＝回原位 200ms 回彈，不寫盤。全程零 toast，撤銷條照留。
    if ui.ctx().input(|i| i.pointer.any_released()) {
        ui.ctx().data_mut(|d| d.remove_temp::<[f32; 4]>(egui::Id::new("home_drag_src")));
        // F-84：長按抬起態放手＝清態，不選取、不開選單、不 toast。
        if app.col_hold.is_some() { app.col_hold = None; }
        // 關鍵修復：egui 在「放手那一幀」interact_pos() 常回 None（指標已離開任何
        // widget），若用它當條件，整段落點寫入會被跳過 → 磚回到舊位／跑出畫面。
        // 改用 latest_pos() 兜底，拖曳全程都握著最新的螢座標。
        let release_q = ui.ctx().input(|i| i.pointer.interact_pos()
            .or_else(|| i.pointer.latest_pos()));
        if let (Some(dg), Some(q)) = (app.col_drag.take(), release_q) {
            let tgt = rects.iter().find(|(r, id, c)| *c && *id != dg && r.expand(4.0).contains(q)).map(|x| x.1);
            let multi = app.home_multi.len() > 1;
            // H8⑥：放鬆在頁籤條上＝把拖曳集合合併為新資料夾（複用 col_merge_new，與多選選單同一條）。
            let over_strip = app.home_tab_strip.map(|s| s.contains(q)).unwrap_or(false);
            if over_strip {
                let group: Vec<u64> = if multi { app.home_multi.clone() } else { vec![dg] };
                if group.len() >= 2 {
                    let nid = app.col_merge_new(&group, "新資料夾");
                    app.home_multi.clear();
                    if nid != 0 {
                        app.col_rename = Some((nid, "新資料夾".to_string()));
                    }
                } else {
                    // 單卡落頁籤條：col_merge_new 不收單卡，回落搬到末尾（此備援保留不動）。
                    let _ = app.col_move_to_end(dg);
                }
            } else if let Some(t) = tgt {
                let src_readonly = app.cfg.cols.iter().find(|c| c.id == dg).map(|c| c.no_container).unwrap_or(false);
                let dst_container = app.cfg.cols.iter().find(|c| c.id == t).map(|c| !c.no_container).unwrap_or(false);
                if !multi && src_readonly && dst_container {
                    let dst_name = app.cfg.cols.iter().find(|c| c.id == t).map(|c| c.name.clone()).unwrap_or_default();
                    let added = app.col_absorb_readonly(dg, t);
                    app.home_multi.clear();
                    if added > 0 {
                        app.col_drop_bounce = Some(crate::app::ColDropBounce {
                            id: t, t0: ui.ctx().input(|i| i.time),
                        });
                        app.toast = Some((format!("已放入收藏夾「{}」", crate::opencc::to_traditional(&dst_name)), 0.0));
                    } else {
                        let _ = app.col_move_to(dg, t);
                    }
                } else {
                // 跟 DeskBox 格子一致：磚放到另一個盒的成員磚上＝收進那個盒；
                // 放回同一個盒的成員磚上才走排序。
                let tgroup = app.cfg.cols.iter().find(|c| c.id == t).map(|c| c.group.clone()).unwrap_or_default();
                let dgroup = app.cfg.cols.iter().find(|c| c.id == dg).map(|c| c.group.clone()).unwrap_or_default();
                if !tgroup.is_empty() && tgroup != dgroup {
                    let group: Vec<u64> = if multi { app.home_multi.clone() } else { vec![dg] };
                    for gid in &group {
                        app.home_pos_clear(*gid);
                        app.col_set_group(*gid, &tgroup);
                    }
                    app.home_multi.clear();
                    app.toast = Some((format!("已放入盒「{}」", crate::opencc::to_traditional(&tgroup)), 0.0));
                } else {

                    // 落在別的磚上＝回到安卓網格做合併／插序，取消這顆磚上一次的自由座標。
                    app.home_pos_clear(dg);
                    // 放手落在目標磚：目標先 0.9→1.0 彈跳 180ms，再接合併／插序。
                    app.col_drop_bounce = Some(crate::app::ColDropBounce {
                        id: t, t0: ui.ctx().input(|i| i.time),
                    });
                    if app.home_merge == Some(t) && !multi {
                        let _ = app.col_merge_into(dg, t);
                    } else {
                        // 移動：單卡＝單卡；多選＝整組跨頁，組內相對順序不變。
                        let group: Vec<u64> = if multi { app.home_multi.clone() } else { vec![dg] };
                        let mut moved = false;
                        for gid in &group {
                            if app.col_move_to(*gid, t) { moved = true; }
                        }
                        if moved {
                            // 原頁被拖空 → 記 10 秒撤銷（復用 col_undo 棧，還原到原頁原槽）。
                            let now = ui.ctx().input(|i| i.time);
                            app.toast_undo = Some(crate::app::ToastUndo {
                                label: "已刪除空葉·撤銷".into(), deadline: now + 10.0,
                            });
                        }
                    }
                }
                }
            } else if let Some((bg, _)) = box_drop.iter().find(|(_, r)| r.contains(q)) {
                // 落到盒面板（標題帶、內距、成員磚之間的空隙）＝收進這個盒；
                // 桌面收納邏輯：整個盒面都是放得進去的落點，不必對準標題那一條。
                let group: Vec<u64> = if multi { app.home_multi.clone() } else { vec![dg] };
                for gid in &group {
                    app.home_pos_clear(*gid);
                    app.col_set_group(*gid, bg);
                }
                app.home_multi.clear();
                app.toast = Some((format!("已放入盒「{}」", crate::opencc::to_traditional(bg)), 0.0));
            } else if area.contains(q) {
                // 自由擺放（w10／w11 通用）：放開在頁內空白，就把落點記成「當前頁虛擬座標」；
                // 下一幀起磚留在手指放開的位置，跨頁時跟著頁一起移动（已含 target 頁偏移）。
                if let Some(off) = app.col_drag_off {
                    // 禁重疊：擬放矩形以被拖磚原大小套到落點；與本頁其他常駐磚相交、
                    // 或溢出工作區 → 不寫自由座標，清掉舊自由位回網格原位。
                    let sz = rects.iter().find(|(_, id, _)| *id == dg).map(|(r, _, _)| r.size());
                    let blocked = match sz {
                        Some(sz) => {
                            let cand = Rect::from_min_size(Pos2::new(q.x - off.0, q.y - off.1), sz);
                            !(area.contains(cand.min) && area.contains(cand.max)) || rects.iter().any(|(r, id, c)| {
                                *c && *id != dg && !app.home_multi.contains(id)
                                    && r.expand(2.0).intersects(cand)
                            })
                        }
                        None => true,
                    };
                    if blocked {
                        app.home_pos_clear(dg);
                    } else {
                        let hx = (q.x - off.0 - area.min.x + target).max(0.0);
                        let hy = (q.y - off.1 - area.min.y).max(0.0);
                        app.home_pos_set(dg, hx, hy);
                    }
                    // 落位弹跳：0.9→1.0 back_out 180ms，給自由位置的「放到位」一個觸感回饋。
                    app.col_drop_bounce = Some(crate::app::ColDropBounce {
                        id: dg, t0: ui.ctx().input(|i| i.time),
                    });
                }
                // 鐵律：主頁自由擺放只寫 home_pos，绝不碰 Col.order / Col.pos。
                // 原本這裡會 col_move_to_index 重排共享 order，等於把主頁位置偷偷
                // 同步給 Ribbon 收藏帶，破壞「兩邊不互通」的原則；磚也可能因頁歸屬
                // 跳到別頁後被裁剪掉。自由擺放純粹是主頁自己的事，不改網格順序。
            } else {
                // 頁外／側欄／窗外／跨頁：回原位 200ms 回彈，不搬檔。
                let home = rects.iter().find(|(_, id, _)| *id == dg).map(|(r, _, _)| *r);
                if let Some(home) = home {
                    let from = Rect::from_center_size(q, Vec2::splat(th * 0.94));
                    app.col_return = Some(crate::app::ColReturn {
                        from, to: home, t0: ui.ctx().input(|i| i.time),
                    });
                }
            }
        }
    }

    // 左右翻葉箭頭膠囊已移除：翻頁僅走手勢滑動與底部頁碼點；左右邊緣不再為箭頭預留位置。

    // 叶點（Android 桌面小圓點）——L2／L4：貼底後行下沒空間，點移到行上方 26 px
    if pages > 1 {
        let cy = row_top - 26.0;
        let total = pages as f32 * 20.0;
        let mut x = area.center().x - total / 2.0 + 10.0;
        let omitted = pages > 8;
        for pg in 0..pages {
            let keep = !omitted || pg == 0 || pg == pages - 1
                || pg == app.home_page || pg == app.home_page.saturating_sub(1) || pg == app.home_page + 1;
            if !keep { x += 20.0; continue; }
            let act = pg == app.home_page;
            let r = Rect::from_center_size(Pos2::new(x, cy), Vec2::new(if act { 16.0 } else { 8.0 }, 8.0));
            let resp = ui.interact(r, egui::Id::new(("home_dot2", pg)), Sense::click());
            ui.painter().rect_filled(r, 4.0,
                if act { Color32::from_rgb(0x2F,0x6F,0xE0) } else if resp.hovered() { Color32::from_rgb(0x8A,0x93,0xA6) } else { Color32::from_black_alpha(60) });
            if resp.clicked() {
                // 點頁碼點也要有方向，Cube／Stack／CoverFlow 才會朝正確那一側翻。
                app.home_flip_dir = if pg > app.home_page { -1.0 } else { 1.0 };
                app.home_page = pg;
            }
            x += 20.0;
        }
    }

    // 空狀態
    if n == 0 {
        let card = Rect::from_min_size(Pos2::new(row_x0, row_top), Vec2::new(tw, th));
        {
            let dash = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 170));
            let q = card;
            let mut x = q.min.x;
            while x < q.max.x { ui.painter().line_segment([Pos2::new(x, q.min.y), Pos2::new((x + 8.0).min(q.max.x), q.min.y)], dash); x += 13.0; }
            let mut x = q.min.x;
            while x < q.max.x { ui.painter().line_segment([Pos2::new(x, q.max.y), Pos2::new((x + 8.0).min(q.max.x), q.max.y)], dash); x += 13.0; }
            let mut y = q.min.y;
            while y < q.max.y { ui.painter().line_segment([Pos2::new(q.min.x, y), Pos2::new(q.min.x, (y + 8.0).min(q.max.y))], dash); y += 13.0; }
            let mut y = q.min.y;
            while y < q.max.y { ui.painter().line_segment([Pos2::new(q.max.x, y), Pos2::new(q.max.x, (y + 8.0).min(q.max.y))], dash); y += 13.0; }
            ui.painter().text(card.center(), Align2::CENTER_CENTER, "＋", FontId::proportional(24.0), Color32::from_white_alpha(220));
        }
        let tx = card.max.x + 26.0;
        let card_resp = ui.interact(card, egui::Id::new("home_empty_drop"), Sense::hover());
        card_resp.on_hover_text("把資料夾拖進來，或先把目前的資料夾收進來");
        ui.painter().text(Pos2::new(tx, row_top + 22.0), Align2::LEFT_CENTER,
            "還沒有收藏", FontId::proportional(15.0), rc.ink);
    }

    // 壁紙／疊印設定已全數收進設定窗「主頁」羣組，主葉右下「疊印」浮層與按鈕已移除。
    // Bing 的「換一批／下一張」仍是操作，保留在空白右鍵選單。

    // ── 主頁收藏建立入口：多欄瀏覽器（不進 ribbon）。距右／距下 16，無框純文字。──
    // 批量拖資料夾到主頁空白／收藏磚＝建立主頁收藏（寫 cfg.cols／pin）。
    {
        {
            let lab = "多欄瀏覽器";
            let bg = ui.painter().layout_no_wrap(lab.to_string(), FontId::proportional(11.0), rc.ink);
            const FAB_MARGIN: f32 = 16.0;
            let br = Rect::from_min_size(
                Pos2::new(area.max.x - FAB_MARGIN - bg.size().x, area.max.y - FAB_MARGIN - bg.size().y), bg.size());
            let bhit = br.expand(6.0);
            let bresp = ui.interact(bhit, egui::Id::new("home_browse_fab"), Sense::click());
            crate::ui::first_hint(ui.ctx(), bresp.clone(), "home_browse_fab",
                "多欄瀏覽器：拖資料夾到主葉即建主葉收藏（門口展示桌）",
                "第一次用：點一下只挑目標，拖出去才會擺到展示桌。");
            let bcol = if bresp.hovered() { p.accent } else { rc.ink };
            ui.painter().rect_filled(br.expand(2.0), 3.0, Color32::from_white_alpha(60));
            let bg2 = ui.painter().layout_no_wrap(lab.to_string(), FontId::proportional(11.0), bcol);
            ui.painter().galley(br.min, bg2, bcol);
            if bresp.clicked() { app.path_browse.open_from_home(); }
        }
    }

    // v1.153：主葉全域快捷鍵（F2 改名／Del 刪除），只在有選取的收藏磚、且沒有任何浮層時生效
    if !ui.ctx().wants_keyboard_input()
        && app.col_menu.is_none() && app.col_rename.is_none()
    {
        if let Some(id) = app.col_sel {
            if let Some(c) = app.cfg.cols.iter().find(|c| c.id == id) {
                let nm = c.name.clone(); let is_def = c.is_default;
                if ui.ctx().input(|i| i.key_pressed(egui::Key::F2)) {
                    app.col_rename = Some((id, nm.clone()));
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("colrn_focus"), true));
                    app.col_menu = None;
                }
                if ui.ctx().input(|i| i.key_pressed(egui::Key::Delete)) {
                    if is_def {
                        app.toast = Some(("預設收藏夾不能刪除".into(), 0.0));
                    } else {
                        app.col_delete(id);
                        if app.col_sel == Some(id) { app.col_sel = None; app.col_open = false; }
                        app.toast = Some((format!("已刪除收藏夾「{}」", nm), 0.0));
                    }
                }
            }
        }
    }
    // 自由擺放的落點已在上方的「放手三層判定」寫入 Config.home_pos；
    // 這裡只清殘態，避免別的面板延遲幀又讀到舊的拖曳起點。
    if app.col_drag.is_some() && !ui.ctx().input(|i| i.pointer.primary_down()) {
        app.col_drag = None;
        app.col_drag_off = None;
        app.col_hold = None;
    }
    // 3a：容器磚懸停下拉（仲裁＋兩形態＋第二層）；磚本體單擊只選中。
    draw_col_dropdown(ui.ctx(), app, p, acts);
}

// ================= v1.146 關鍵字三模式面板（與舊版關鍵字互通，舊面板全部保留）=================
// 資料一律走舊系統：清單＝meta.keywords／cfg.tags／cfg.keywords，篩選＝Source::Keyword，
// 打標／取消＝Act::TagBatch（單次 recompute）——所以舊關鍵字樹、查看器、管理員看到的都是同一份。
fn kw3_names(app: &App) -> Vec<(String, usize)> {
    use std::collections::{HashMap, HashSet};
    let mut cnt: HashMap<String, usize> = HashMap::new();
    for it in app.items() {
        if let Some(m) = &it.meta {
            for k in &m.keywords {
                if k.trim().is_empty() { continue; }
                *cnt.entry(k.clone()).or_insert(0) += 1;
            }
        }
    }
    for t in &app.cfg.tags { cnt.entry(t.clone()).or_insert(0); }
    let all: Vec<String> = cnt.keys().cloned().collect();
    let parents: HashSet<String> = all.iter().filter(|k| {
        all.iter().any(|o| o.len() > k.len()
            && o.strip_prefix(k.as_str()).map(|r| r.starts_with('|')).unwrap_or(false))
    }).cloned().collect();
    // v1.146：這裡不能用 kw_leaves——它靠 HashSet 走訪決定「同層留哪一個」，
    // 每一幀挑到的葉子都不同（面板會每幀換一批關鍵字，勾選狀態也就對不上）。
    // 三模式面板只要「非父級」的穩定集合：排序固定＝張數多→名字。
    let mut out: Vec<(String, usize)> = all.iter()
        .filter(|k| !parents.contains(*k))
        .map(|k| { let c = *cnt.get(k).unwrap_or(&0); (k.clone(), c) }).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out.dedup_by(|a, b| a.0 == b.0);
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// 推薦：把目前選取照片身上的關鍵字按出現次數排序（沒有選取就用焦點那張）
fn kw3_reco(app: &App, cap: usize) -> Vec<(String, usize)> {
    use std::collections::HashMap;
    let mut cnt: HashMap<String, usize> = HashMap::new();
    let mut any = false;
    for it in app.items() {
        if !app.sel.contains(&it.path) { continue; }
        any = true;
        if let Some(m) = &it.meta {
            for k in &m.keywords { *cnt.entry(k.clone()).or_insert(0) += 1; }
        }
    }
    if !any {
        if let Some(f) = &app.focus {
            if let Some(it) = app.item_by_path(f) {
                if let Some(m) = &it.meta { for k in &m.keywords { *cnt.entry(k.clone()).or_insert(0) += 1; } }
            }
        }
    }
    let mut v: Vec<(String, usize)> = cnt.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(cap);
    v
}

fn kw3_leaf(k: &str) -> String {
    let s = k.rsplit('|').next().unwrap_or(k).trim();
    crate::opencc::to_traditional(s)
}

fn kw3_enter_check(app: &mut App, names: &[(String, usize)]) {
    if app.sel.is_empty() {
        app.toast = Some(("先選照片，再切到「勾選」模式".into(), 0.0));
        return;
    }
    let paths: Vec<PathBuf> = app.sel.iter().cloned().collect();
    let n = paths.len();
    let mut st: std::collections::HashMap<String, u8> = std::collections::HashMap::new();
    for (k, _) in names {
        let mut c = 0usize;
        for p in &paths {
            let m = crate::meta::read_meta(p);
            if m.keywords.iter().any(|x| x == k) { c += 1; }
        }
        st.insert(k.clone(), if c == 0 { 0 } else if c >= n { 2 } else { 1 });
    }
    app.kw3_init = st.clone();
    app.kw3_check = st;
    app.kw3_mode = 2;
    app.kw3_h = 2;
}

fn kw3_panel(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let rc = rib_colors(p);
    // T：選了照片就進勾選模式（施工圖的鍵盤入口）
    if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::T)) && !app.sel.is_empty() {
        let names = kw3_names(app);
        app.kw3_open = true;
        kw3_enter_check(app, &names);
    }
    // 拖照片時自動升成拖曳模式（不算插斷，放手就退回瀏覽）
    let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false);
    if dragging {
        if let Some(f) = app.drag_files.clone() { app.kw3_paths = f; }
        // 拖到收藏夾那一側時，關鍵字面板收起（讓收藏夾帶接手），不要每幀把高度搶回來
        if app.kw3_mode != 1 {
            app.kw3_mode = 1; app.kw3_open = true;
            if app.kw3_h == 0 { app.kw3_h = 1; }
        }
    }
    // v2.1.4：使用者要求「徹底刪除此面板」——這塊帶搜尋框／瀏覽拖曳勾選／編號空磚的面板整塊停用。
    // Ribbon 的「關鍵字」籤與其工作區不受影響，仍照常運作。
    if true { return; }
    #[allow(unreachable_code)]
    let _ = &app.kw3_open;
    // 主葉／收藏葉不是「圖片區」，不壓抽屜（維持原本整片版面）
    if app.home || ribbon_tab(app) == "fav" { return; }
    let pane = app.pane_rect;
    if pane.height() < 120.0 { return; }
    let names = kw3_names(app);
    let tall = (pane.height() * 0.70).max(240.0);
    let want = match app.kw3_h { 0 => 40.0, 1 => 240.0, _ => tall };
    let live = app.kw3_drag_h.unwrap_or(want);
    let h = ctx.animate_value_with_time(egui::Id::new("kw3_h_anim"), live, 0.25) as f32;
    if (h - live).abs() > 0.5 { ctx.request_repaint(); }
    let top = pane.max.y - h;
    let r = Rect::from_min_max(Pos2::new(pane.min.x, top), pane.max);
    let accent = p.accent;

    egui::Area::new(egui::Id::new("kw3_area"))
        .order(egui::Order::Tooltip)
        .fixed_pos(r.min)
        .show(ctx, |ui| {
            ui.set_clip_rect(r.expand2(Vec2::new(0.0, 12.0)));
            let painter = ui.painter().with_clip_rect(r.expand2(Vec2::new(0.0, 12.0)));
            // v1.150：底下的圖片區會先用掉點擊，面板內改用原始指標命中（磁貼／葉籤／推薦／撤銷）
            let raw_click = ctx.input(|i| i.pointer.primary_clicked());
            let ptr_now = ctx.pointer_latest_pos();
            let hit = |q: Rect| raw_click && ptr_now.map(|c| q.contains(c)).unwrap_or(false);
            // 面板底＋上緣（升起時上方一條柔和陰影）
            painter.rect_filled(Rect::from_min_max(Pos2::new(r.min.x, r.min.y + 2.0), r.max),
                egui::Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 }, rc.body);
            painter.rect_filled(Rect::from_min_max(Pos2::new(r.min.x + 6.0, r.min.y - 1.0),
                Pos2::new(r.max.x - 6.0, r.min.y + 1.0)), 3.0, rc.line);
            painter.rect_stroke(Rect::from_min_max(Pos2::new(r.min.x, r.min.y + 2.0), r.max),
                egui::Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 }, Stroke::new(1.0_f32, rc.line));

            // ── 標頭 36px：把手／標題／三模式／關閉 ──
            let hdr = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + 36.0));
            let grip = Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 8.0), Vec2::new(46.0, 5.0));
            painter.rect_filled(grip, 2.5, rc.weak);
            let hresp = ui.interact(Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 12.0),
                Vec2::new(70.0, 18.0)), egui::Id::new("kw3_handle"), Sense::click_and_drag());
            if hresp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical); }
            if hresp.drag_started() { app.kw3_drag_h = Some(h); }
            if hresp.dragged() {
                if let Some(mut v) = app.kw3_drag_h {
                    v -= ui.ctx().input(|i| i.pointer.delta().y);
                    app.kw3_drag_h = Some(v.clamp(36.0, tall));
                }
            }
            if hresp.drag_stopped() {
                let v = app.kw3_drag_h.take().unwrap_or(h);
                app.kw3_h = if v < 130.0 { 0 } else if v < tall * 0.55 { 1 } else { 2 };
            } else if hresp.clicked() {
                app.kw3_h = if app.kw3_h == 0 { 1 } else { 0 };
            }
            painter.text(Pos2::new(r.min.x + 16.0, hdr.center().y), Align2::LEFT_CENTER,
                "關鍵字", FontId::proportional(13.5), rc.ink);
            let total = names.len();
            painter.text(Pos2::new(r.min.x + 78.0, hdr.center().y), Align2::LEFT_CENTER,
                format!("{}", total), FontId::proportional(11.0), rc.weak);
            // v1.150：套用後 8 秒撤銷（面板內可見、可點）
            let nowt = ctx.input(|i| i.time);
            if let Some((msg, until, inv)) = app.kw3_undo.clone() {
                if nowt > until {
                    app.kw3_undo = None;
                } else {
                    let msg_r = Rect::from_min_size(Pos2::new(r.min.x + 108.0, hdr.center().y - 10.0),
                        Vec2::new(210.0_f32.min(r.width() * 0.32), 20.0));
                    painter.rect_filled(msg_r, 6.0, mix(rc.body, accent, 0.10));
                    painter.text(Pos2::new(msg_r.min.x + 8.0, msg_r.center().y), Align2::LEFT_CENTER,
                        fit_text(&msg, 10.0, msg_r.width() - 62.0), FontId::proportional(10.0), rc.ink);
                    let un_r = Rect::from_min_size(Pos2::new(msg_r.max.x - 50.0, msg_r.center().y - 9.0),
                        Vec2::new(46.0, 18.0));
                    let ure = ui.interact(un_r, egui::Id::new("kw3undo"), Sense::click());
                    painter.rect_filled(un_r, 5.0, if ure.hovered() { accent } else { rc.white });
                    painter.text(un_r.center(), Align2::CENTER_CENTER, "↶ 撤銷", FontId::proportional(9.5),
                        if ure.hovered() { Color32::WHITE } else { rc.ink });
                    if hit(un_r) || ure.clicked() {
                        let ops = inv.clone();
                        acts.push(Act::TagBatch(ops));
                        app.toast = Some(("已撤銷剛剛的套用".into(), 0.0));
                        app.kw3_undo = None;
                    }
                }
            }

            // 三模式分段（右側）＋關閉
            let close = Rect::from_center_size(Pos2::new(r.max.x - 18.0, hdr.center().y), Vec2::new(22.0, 22.0));
            painter.text(close.center(), Align2::CENTER_CENTER, "×", FontId::proportional(14.0), rc.weak);
            let cresp = ui.interact(close, egui::Id::new("kw3_close"), Sense::click());
            if cresp.clicked() { app.kw3_open = false; }

            let labels = ["瀏覽", "拖曳", "勾選"];
            let mut px = r.max.x - 34.0 - 3.0 * 56.0 - 2.0 * 6.0;
            for (i, lb) in labels.iter().enumerate() {
                let pr = Rect::from_min_size(Pos2::new(px, hdr.center().y - 11.0), Vec2::new(56.0, 22.0));
                let resp = ui.interact(pr, egui::Id::new(("kw3mode", i)), Sense::click());
                let on = app.kw3_mode as usize == i;
                painter.rect_filled(pr, 6.0, if on { accent } else if resp.hovered() { rc.hover } else { rc.white });
                painter.rect_stroke(pr, 6.0, Stroke::new(1.0_f32, if on { accent } else { rc.line }));
                painter.text(pr.center(), Align2::CENTER_CENTER, *lb, FontId::proportional(11.5),
                    if on { Color32::WHITE } else { rc.ink });
                if resp.clicked() {
                    match i {
                        0 => { app.kw3_mode = 0; app.kw3_h = 1; }
                        1 => { app.kw3_mode = 1; app.kw3_h = 1; app.toast = Some(("拖照片到下面的關鍵字上放手即打標".into(), 0.0)); }
                        _ => { kw3_enter_check(app, &names); }
                    }
                }
                px += 56.0 + 6.0;
            }

            // ── 內容 ──
            let content = Rect::from_min_max(Pos2::new(r.min.x + 14.0, r.min.y + 38.0),
                Pos2::new(r.max.x - 14.0, r.max.y - 6.0));
            if content.height() < 20.0 { return; }
            let q = app.kw3_query.to_lowercase();
            let mut shown: Vec<(String, usize)> = names.iter().filter(|(k, _)| {
                if q.is_empty() { return true; }
                kw3_leaf(k).to_lowercase().contains(&q) || k.to_lowercase().contains(&q)
            }).cloned().collect();
            // v1.150：分類葉籤（同一個一級分類＝一群，最終仍以關鍵字本身篩選）
            if !app.kw3_cat.is_empty() {
                let pre = format!("{}|", app.kw3_cat);
                shown.retain(|(k, _)| k == &app.kw3_cat || k.starts_with(&pre));
            }

            match app.kw3_mode {
                // ---- 瀏覽 ----
                0 => {
                    let srect = Rect::from_min_size(content.min, Vec2::new(300.0_f32.min(content.width() - 8.0), 26.0));
                    painter.rect_filled(srect, 6.0, rc.white);
                    painter.rect_stroke(srect, 6.0, Stroke::new(1.0_f32, rc.line));
                    painter.text(Pos2::new(srect.min.x + 9.0, srect.center().y), Align2::LEFT_CENTER,
                        "⌕", FontId::proportional(13.0), rc.weak);
                    let mut qbuf = app.kw3_query.clone();
                    let inner = Rect::from_min_max(Pos2::new(srect.min.x + 26.0, srect.min.y + 3.0),
                        Pos2::new(srect.max.x - 8.0, srect.max.y - 3.0));
                    let te = egui::TextEdit::singleline(&mut qbuf).frame(false)
                        .hint_text("搜尋關鍵字（可打分類或名字）")
                        .font(egui::FontId::proportional(12.0))
                        .text_color(rc.ink);
                    let tr = ui.put(inner, te);
                    if tr.changed() { app.kw3_query = qbuf; }
                    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !app.kw3_query.is_empty() { app.kw3_query.clear(); }

                    // 分類葉籤（全部＋每個一級分類）
                    let mut cats: Vec<String> = names.iter()
                        .filter_map(|(k, _)| k.split('|').next().map(|s| s.to_string()))
                        .filter(|c| !c.is_empty()).collect();
                    cats.sort(); cats.dedup();
                    let mut tx = content.min.x;
                    {
                        let all_r = Rect::from_min_size(Pos2::new(tx, srect.max.y + 4.0), Vec2::new(46.0, 21.0));
                        let _resp = ui.interact(all_r, egui::Id::new("kw3cat_all"), Sense::click());
                        let on = app.kw3_cat.is_empty();
                        painter.rect_filled(all_r, 6.0, if on { accent } else { rc.white });
                        painter.rect_stroke(all_r, 6.0, Stroke::new(1.0_f32, rc.line));
                        painter.text(all_r.center(), Align2::CENTER_CENTER, "全部", FontId::proportional(10.5),
                            if on { Color32::WHITE } else { rc.ink });
                        if hit(all_r) { app.kw3_cat.clear(); }
                        tx += 52.0;
                        for (ci, c) in cats.iter().enumerate() {
                            if c.contains("|") { continue; }
                            let w = (crate::opencc::to_traditional(c).chars().count() as f32 * 11.0 + 16.0).max(42.0);
                            if tx + w > content.max.x - 120.0 { break; }
                            let r = Rect::from_min_size(Pos2::new(tx, srect.max.y + 4.0), Vec2::new(w, 21.0));
                            let resp = ui.interact(r, egui::Id::new(("kw3cat", ci)), Sense::click());
                            let on = app.kw3_cat == *c;
                            painter.rect_filled(r, 6.0, if on { accent } else if resp.hovered() { rc.hover } else { rc.white });
                            painter.rect_stroke(r, 6.0, Stroke::new(1.0_f32, rc.line));
                            painter.text(r.center(), Align2::CENTER_CENTER, crate::opencc::to_traditional(c),
                                FontId::proportional(10.5), if on { Color32::WHITE } else { rc.ink });
                            if hit(r) { app.kw3_cat = if on { String::new() } else { c.clone() }; }
                            tx += w + 6.0;
                        }
                    }
                    // 一句話回顯（現在在篩什麼）
                    if let Source::Keyword(k) = &app.tab().source {
                        painter.text(Pos2::new(content.max.x, srect.max.y + 14.0), Align2::RIGHT_CENTER,
                            format!("篩選：{}（點磁貼切換，再點一次取消）", k.replace('|', " › ")),
                            FontId::proportional(10.0), rc.weak);
                    } else if !app.kw3_cat.is_empty() {
                        painter.text(Pos2::new(content.max.x, srect.max.y + 14.0), Align2::RIGHT_CENTER,
                            format!("分類：{}", crate::opencc::to_traditional(&app.kw3_cat)),
                            FontId::proportional(10.0), rc.weak);
                    }

                    let rail_w = if content.width() > 620.0 && content.height() > 150.0 { 156.0 } else { 0.0 };
                    let area = Rect::from_min_max(Pos2::new(content.min.x, srect.max.y + 34.0),
                        Pos2::new(content.max.x - rail_w, content.max.y - 16.0));
                    // 卡格層專用裁剪畫家：所有卡底/邊框/文字只畫在 area 內，滾動出界不再洩到接縫（spec-關鍵字卡行 A）
                    let gp = painter.with_clip_rect(area);
                    let pitch = crate::dp::TILE_SMALL + crate::dp::TILE_GAP;
                    let cols = ((area.width() + crate::dp::TILE_GAP) / pitch).floor().max(1.0) as usize;
                    let rows = (shown.len() + cols - 1) / cols.max(1);
                    let total_h = rows as f32 * pitch;
                    let offid = egui::Id::new("kw3_off");
                    let mut off: f32 = ctx.data(|d| d.get_temp(offid)).unwrap_or(0.0);
                    if area.contains(ctx.pointer_hover_pos().unwrap_or(Pos2::new(-1.0, -1.0))) {
                        let dy = ctx.input(|i| i.raw_scroll_delta.y);
                        if dy.abs() > 0.1 { off = (off - dy).max(0.0); }
                    }
                    let max_off = (total_h - area.height()).max(0.0);
                    off = off.min(max_off);
                    ctx.data_mut(|d| d.insert_temp(offid, off));

                    let active = if let Source::Keyword(k) = &app.tab().source { Some(k.clone()) } else { None };
                    for (i, (k, cnt)) in shown.iter().enumerate() {
                        let col = i % cols; let row = i / cols;
                        let tl = Pos2::new(area.min.x + col as f32 * pitch, area.min.y + row as f32 * pitch - off);
                        let tile = Rect::from_min_size(tl, Vec2::splat(crate::dp::TILE_SMALL));
                        if tile.max.y < area.min.y - 2.0 || tile.max.y > area.max.y + 1.0 { continue; }
                        let on = active.as_deref() == Some(k.as_str());
                        let resp = ui.interact(tile, egui::Id::new(("kw3t", i, &k)), Sense::click());
                        let bg = if on { accent } else if resp.hovered() { rc.hover } else { rc.white };
                        gp.rect_filled(tile, egui::Rounding::same(10.0), bg);
                        gp.rect_stroke(tile, egui::Rounding::same(10.0), Stroke::new(1.0_f32, if on { accent } else { rc.line }));
                        // 釘選序（瀏覽時可看到前 12 個常用）
                        if i < 12 {
                            gp.text(Pos2::new(tile.min.x + 8.0, tile.min.y + 8.0), Align2::LEFT_CENTER,
                                format!("{}", i + 1), FontId::proportional(9.0), if on { Color32::WHITE } else { rc.weak });
                        }
                        let nm = kw3_leaf(k);
                        let (n1, n2) = fit_text_two(&nm, 11.5, 82.0);
                        gp.text(Pos2::new(tile.center().x, tile.center().y - 7.0), Align2::CENTER_CENTER,
                            n1, FontId::proportional(11.5), if on { Color32::WHITE } else { rc.ink });
                        if !n2.is_empty() {
                            gp.text(Pos2::new(tile.center().x, tile.center().y + 6.0), Align2::CENTER_CENTER,
                                n2, FontId::proportional(11.5), if on { Color32::WHITE } else { rc.ink });
                        }
                        let resp = resp.on_hover_text(nm.clone());
                        gp.text(Pos2::new(tile.center().x, tile.max.y - 14.0), Align2::CENTER_CENTER,
                            format!("{} 張", cnt), FontId::proportional(9.5),
                            if on { Color32::from_white_alpha(210) } else { rc.weak });
                        if k.contains('|') {
                            let cat = k.split('|').next().unwrap_or("");
                            gp.text(Pos2::new(tile.center().x, tile.min.y + 12.0), Align2::CENTER_CENTER,
                                fit_text(&crate::opencc::to_traditional(cat), 9.0, 82.0),
                                FontId::proportional(9.0),
                                if on { Color32::from_white_alpha(200) } else { rc.weak });
                        }
                        if hit(tile) || resp.clicked() { acts.push(Act::Open(Source::Keyword(k.clone()))); }
                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                    }
                    edge_fade_v(&gp, area, off, total_h, rc.body);
                    if content.height() > 60.0 {
                        painter.text(Pos2::new(content.min.x, content.max.y - 2.0), Align2::LEFT_BOTTOM,
                            format!("全部關鍵字 ({})", names.len()), FontId::proportional(10.0), rc.weak);
                        painter.text(Pos2::new(content.max.x, content.max.y - 2.0), Align2::RIGHT_BOTTOM,
                            "選圖按 T 勾選打標 · 拖圖到關鍵字打標", FontId::proportional(10.0), rc.weak);
                    }
                    // 右側推薦豎列：以「目前選取的照片」現有關鍵字按出現次數排序
                    if rail_w > 0.0 {
                        let rail = Rect::from_min_max(Pos2::new(content.max.x - rail_w + 8.0, area.min.y),
                            Pos2::new(content.max.x, content.max.y - 16.0));
                        painter.rect_filled(rail, 10.0, rc.white);
                        painter.rect_stroke(rail, 10.0, Stroke::new(1.0_f32, rc.line));
                        painter.text(Pos2::new(rail.min.x + 10.0, rail.min.y + 12.0), Align2::LEFT_CENTER,
                            "推薦（來自選取的照片）", FontId::proportional(10.0), rc.weak);
                        let reco = kw3_reco(app, 10);
                        if reco.is_empty() {
                            painter.text(rail.center(), Align2::CENTER_CENTER, "先選一張照片",
                                FontId::proportional(10.5), rc.weak);
                        }
                        let active_kw = if let Source::Keyword(k) = &app.tab().source { Some(k.clone()) } else { None };
                        for (i, (k, cnt)) in reco.iter().enumerate() {
                            let r = Rect::from_min_size(Pos2::new(rail.min.x + 8.0, rail.min.y + 26.0 + i as f32 * 30.0),
                                Vec2::new(rail.width() - 16.0, 26.0));
                            if r.max.y > rail.max.y - 4.0 { break; }
                            let resp = ui.interact(r, egui::Id::new(("kw3reco", i)), Sense::click());
                            let on = active_kw.as_deref() == Some(k.as_str());
                            painter.rect_filled(r, 6.0, if on { accent } else if resp.hovered() { rc.hover } else { rc.hover.gamma_multiply(0.6) });
                            painter.text(Pos2::new(r.min.x + 6.0, r.center().y), Align2::LEFT_CENTER,
                                fit_text(&kw3_leaf(k), 10.5, r.width() - 34.0), FontId::proportional(10.5),
                                if on { Color32::WHITE } else { rc.ink });
                            painter.text(Pos2::new(r.max.x - 6.0, r.center().y), Align2::RIGHT_CENTER,
                                format!("{}", cnt), FontId::proportional(9.0),
                                if on { Color32::from_white_alpha(200) } else { rc.weak });
                            if hit(r) || resp.clicked() { acts.push(Act::Open(Source::Keyword(k.clone()))); }
                        }
                    }
                }
                // ---- 勾選（三態）----
                2 => {
                    let area = Rect::from_min_max(content.min, Pos2::new(content.max.x, content.max.y - 34.0));
                    let gp = painter.with_clip_rect(area);
                    let pitch_x = 108.0 + crate::dp::TILE_GAP;
                    let pitch_y = 44.0 + crate::dp::TILE_GAP;
                    let cols = ((area.width() + crate::dp::TILE_GAP) / pitch_x).floor().max(1.0) as usize;
                    let rows = (shown.len() + cols - 1) / cols.max(1);
                    let total_h = rows as f32 * pitch_y;
                    let offid = egui::Id::new("kw3_off2");
                    let mut off: f32 = ctx.data(|d| d.get_temp(offid)).unwrap_or(0.0);
                    if area.contains(ctx.pointer_hover_pos().unwrap_or(Pos2::new(-1.0, -1.0))) {
                        let dy = ctx.input(|i| i.raw_scroll_delta.y);
                        if dy.abs() > 0.1 { off = (off - dy).max(0.0); }
                    }
                    let max_off = (total_h - area.height()).max(0.0);
                    off = off.min(max_off);
                    ctx.data_mut(|d| d.insert_temp(offid, off));
                    for (i, (k, _)) in shown.iter().enumerate() {
                        let col = i % cols; let row = i / cols;
                        let tl = Pos2::new(area.min.x + col as f32 * pitch_x, area.min.y + row as f32 * pitch_y - off);
                        let card = Rect::from_min_size(tl, Vec2::new(108.0, 44.0));
                        if card.max.y < area.min.y - 2.0 || card.min.y > area.max.y + 2.0 { continue; }
                        let st = *app.kw3_check.get(k).unwrap_or(&0);
                        let resp = ui.interact(card, egui::Id::new(("kw3c", i, &k)), Sense::click());
                        gp.rect_filled(card, 7.0, if resp.hovered() { rc.hover } else { rc.white });
                        gp.rect_stroke(card, 7.0, Stroke::new(1.0_f32, if st == 2 { accent } else { rc.line }));
                        // 三態方塊
                        let bx = Rect::from_center_size(Pos2::new(card.min.x + 16.0, card.center().y), Vec2::new(14.0, 14.0));
                        gp.rect_filled(bx, 3.0, if st == 2 { accent } else if st == 1 { rc.hover } else { rc.white });
                        gp.rect_stroke(bx, 3.0, Stroke::new(1.0_f32, rc.line));
                        if st == 1 { gp.text(bx.center(), Align2::CENTER_CENTER, "–", FontId::proportional(10.0), rc.ink); }
                        if st == 2 { gp.text(bx.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(10.0), Color32::WHITE); }
                        gp.text(Pos2::new(card.min.x + 30.0, card.center().y), Align2::LEFT_CENTER,
                            fit_text(&kw3_leaf(k), 11.5, 68.0), FontId::proportional(11.5), rc.ink);
                        let resp = resp.on_hover_text(kw3_leaf(k));
                        if resp.clicked() {
                            let cur = *app.kw3_check.get(k).unwrap_or(&0);
                            app.kw3_check.insert(k.clone(), if cur == 2 { 0 } else { 2 });
                        }
                    }
                    edge_fade_v(&gp, area, off, total_h, rc.body);
                    // 底部套用列
                    let bar = Rect::from_min_max(Pos2::new(content.min.x, content.max.y - 28.0), content.max);
                    let sel_n = app.sel.len();
                    let changed = names.iter().filter(|(k, _)| {
                        *app.kw3_check.get(k).unwrap_or(&0) != *app.kw3_init.get(k).unwrap_or(&0)
                    }).count();
                    painter.text(Pos2::new(bar.min.x, bar.center().y), Align2::LEFT_CENTER,
                        format!("已選 {} 張 · 變更 {} 個關鍵字", sel_n, changed),
                        FontId::proportional(11.0), rc.ink);
                    let apply_r = Rect::from_min_size(Pos2::new(bar.max.x - 156.0, bar.center().y - 13.0), Vec2::new(78.0, 26.0));
                    let cancel_r = Rect::from_min_size(Pos2::new(bar.max.x - 74.0, bar.center().y - 13.0), Vec2::new(64.0, 26.0));
                    let ar = ui.interact(apply_r, egui::Id::new("kw3_apply"), Sense::click());
                    painter.rect_filled(apply_r, 7.0, if changed > 0 { accent } else { rc.hover });
                    painter.text(apply_r.center(), Align2::CENTER_CENTER, "套用",
                        FontId::proportional(12.0), if changed > 0 { Color32::WHITE } else { rc.weak });
                    let cr = ui.interact(cancel_r, egui::Id::new("kw3_cancel"), Sense::click());
                    painter.rect_filled(cancel_r, 7.0, rc.white);
                    painter.rect_stroke(cancel_r, 7.0, Stroke::new(1.0_f32, rc.line));
                    painter.text(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::proportional(12.0), rc.ink);
                    if cr.clicked() { app.kw3_mode = 0; app.kw3_h = 1; app.kw3_check.clear(); app.kw3_init.clear(); }
                    if ar.clicked() && changed > 0 {
                        let mut ops: Vec<(String, PathBuf, bool)> = Vec::new();
                        let selv: Vec<PathBuf> = app.sel.iter().cloned().collect();
                        for (k, _) in names.iter() {
                            let st = *app.kw3_check.get(k).unwrap_or(&0);
                            let ini = *app.kw3_init.get(k).unwrap_or(&0);
                            if st == 2 && ini < 2 {
                                for pth in &selv { ops.push((k.clone(), pth.clone(), true)); }
                            } else if st == 0 && ini > 0 {
                                for pth in &selv { ops.push((k.clone(), pth.clone(), false)); }
                            }
                        }
                        if !ops.is_empty() {
                            let nk = names.iter().filter(|(k, _)| {
                                *app.kw3_check.get(k).unwrap_or(&0) != *app.kw3_init.get(k).unwrap_or(&0)
                            }).count();
                            // 反向操作留著，8 秒內可按「撤銷」原樣還原
                            let inv: Vec<(String, PathBuf, bool)> = ops.iter()
                                .map(|(k, pth, on)| (k.clone(), pth.clone(), !*on)).collect();
                            let until = ctx.input(|i| i.time) + 8.0;
                            app.kw3_undo = Some((format!("已套用 {} 張 · {} 個關鍵字", sel_n, nk), until, inv));
                            acts.push(Act::TagBatch(ops));
                        }
                        app.kw3_mode = 0; app.kw3_h = 1;
                        app.kw3_check.clear(); app.kw3_init.clear();
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        app.kw3_mode = 0; app.kw3_h = 1; app.kw3_check.clear(); app.kw3_init.clear();
                    }
                }
                // ---- 拖曳 ----
                _ => {
                    let drag_n = app.kw3_paths.len();
                    let area = Rect::from_min_max(content.min, content.max);
                    let cols = ((area.width() + 10.0) / 78.0).floor().max(1.0) as usize;
                    let rows = (shown.len() + cols - 1) / cols.max(1);
                    let total_h = rows as f32 * 76.0;
                    let offid = egui::Id::new("kw3_off3");
                    let mut off: f32 = ctx.data(|d| d.get_temp(offid)).unwrap_or(0.0);
                    if area.contains(ctx.pointer_hover_pos().unwrap_or(Pos2::new(-1.0, -1.0))) {
                        let dy = ctx.input(|i| i.raw_scroll_delta.y);
                        if dy.abs() > 0.1 { off = (off - dy).max(0.0); }
                    }
                    let max_off = (total_h - area.height()).max(0.0);
                    off = off.min(max_off);
                    ctx.data_mut(|d| d.insert_temp(offid, off));
                    let mut drop: Option<String> = None;
                    let pointer = ctx.pointer_hover_pos();
                    for (i, (k, _)) in shown.iter().enumerate() {
                        let col = i % cols; let row = i / cols;
                        let tl = Pos2::new(area.min.x + col as f32 * 78.0, area.min.y + row as f32 * 76.0 - off);
                        let tile = Rect::from_min_size(tl, Vec2::new(68.0, 68.0));
                        if tile.max.y < area.min.y - 2.0 || tile.min.y > area.max.y + 2.0 { continue; }
                        let hit = dragging && pointer.map(|q| tile.expand(8.0).contains(q)).unwrap_or(false);
                        let resp = ui.interact(tile, egui::Id::new(("kw3d", i, &k)), Sense::click());
                        painter.rect_filled(tile, 8.0, if hit { accent } else if resp.hovered() { rc.hover } else { rc.white });
                        painter.rect_stroke(tile, 8.0, Stroke::new(1.0_f32, if hit { accent } else { rc.line }));
                        painter.text(tile.center(), Align2::CENTER_CENTER, fit_text(&kw3_leaf(k), 11.0, 58.0),
                            FontId::proportional(11.0), if hit { Color32::WHITE } else { rc.ink });
                        if hit { drop = Some(k.clone()); }
                    }
                    if drag_n > 0 {
                        painter.text(Pos2::new(area.min.x, area.max.y - 2.0), Align2::LEFT_BOTTOM,
                            format!("正拖著 {} 張照片，放手即打標", drag_n), FontId::proportional(10.5), accent);
                    } else {
                        painter.text(Pos2::new(area.min.x, area.max.y - 2.0), Align2::LEFT_BOTTOM,
                            "把照片拖到下面的關鍵字上，放手即打標（Esc 退回瀏覽）", FontId::proportional(10.5), rc.weak);
                    }
                    let released = ctx.input(|i| i.pointer.any_released());
                    if released {
                        if let (Some(k), false) = (drop.clone(), app.kw3_paths.is_empty()) {
                            let ops: Vec<(String, PathBuf, bool)> = app.kw3_paths.iter()
                                .map(|q| (k.clone(), q.clone(), true)).collect();
                            let n = ops.len();
                            if !ops.is_empty() { acts.push(Act::TagBatch(ops)); }
                            app.toast = Some((format!("已把「{}」貼到 {} 張照片", kw3_leaf(&k), n), 0.0));
                        }
                        app.kw3_paths.clear();
                        app.kw3_mode = 0;
                        if app.kw3_h == 1 { app.kw3_h = 1; }
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.kw3_mode = 0; }
                }
            }
        });
}

// ================= v1.148 收藏夾面板（方案版：兩層、只存引用、拖曳為主）=================
fn col_targets(app: &App) -> Vec<PathBuf> {
    if !app.sel.is_empty() { return app.sel.iter().cloned().collect(); }
    app.focus.clone().into_iter().collect()
}

fn col_panel(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, area: Rect) {
    let rc = rib_colors(p);
    // 底板
    let painter = ui.painter().with_clip_rect(area);
    crate::theme::vgrad_round(ui.painter(), area, if crate::theme::retro(p) { 0.0 } else { crate::theme::R_WINDOW }, p.card, p.card2);

    let header = Rect::from_min_max(area.min, Pos2::new(area.max.x, area.min.y + 52.0));
    painter.text(Pos2::new(header.min.x + 22.0, header.center().y), Align2::LEFT_CENTER,
        "收藏夾", FontId::proportional(18.0), rc.ink);
    let total: usize = app.cfg.cols.iter().map(|c| c.items.len()).sum();
    painter.text(Pos2::new(header.min.x + 84.0, header.center().y), Align2::LEFT_CENTER,
        format!("{} 個收藏夾 · {} 張照片 · 兩層結構，只存引用", app.cfg.cols.len(), total),
        FontId::proportional(11.5), rc.weak);

    // 右上：＋收藏夾 / 收藏目前選取（右端預留窗鈕安全區 WIN_CTRL_W，不畫到控制按鈕底下）
    let ctrl_x = header.max.x - WIN_CTRL_W;
    let add_r = Rect::from_min_size(Pos2::new(ctrl_x - 132.0 - 8.0 - 96.0, header.center().y - 14.0), Vec2::new(96.0, 28.0));
    let slc = col_targets(app).len();
    let sel_r = Rect::from_min_size(Pos2::new(ctrl_x - 132.0, header.center().y - 14.0), Vec2::new(132.0, 28.0));
    let ar = ui.interact(add_r, egui::Id::new("col_add"), Sense::click());
    painter.rect_filled(add_r, 7.0, if ar.hovered() { rc.hover } else { rc.white });
    painter.rect_stroke(add_r, 7.0, Stroke::new(1.0_f32, rc.line));
    // 前綴山巒卡圖標：板色取和色表「茜色」原色（層級配色入口），與所有收藏夾一致。
    let add_rgb = crate::wairo::find("茜色").map(|(_, w)| w.rgb).unwrap_or([183, 40, 46]);
    let tile = Rect::from_min_size(
        Pos2::new(add_r.min.x + 8.0, add_r.center().y - 7.5),
        Vec2::new(15.0, 15.0));
    crate::ui::ficon_scene_icon(&painter, tile, add_rgb, true);
    painter.text(Pos2::new(tile.max.x + 6.0, add_r.center().y), Align2::LEFT_CENTER,
        "＋ 收藏夾", FontId::proportional(12.0), rc.ink);
    if ar.clicked() {
        let id = app.col_create_in("新收藏夾", &app.ws_key());
        app.col_sel = Some(id);
        app.toast = Some(("已建立收藏夾（雙擊可進去看照片）".into(), 0.0));
    }
    let sr = ui.interact(sel_r, egui::Id::new("col_sel_add"), Sense::click());
    painter.rect_filled(sel_r, 7.0, if sel_r_none(slc) { rc.hover } else { p.accent });
    painter.text(sel_r.center(), Align2::CENTER_CENTER,
        if slc > 0 { format!("收藏選取（{}）", slc) } else { "收藏目前照片".into() },
        FontId::proportional(12.0), if slc > 0 { Color32::WHITE } else { rc.weak });
    if sr.clicked() && slc > 0 {
        let id = app.col_default_id();
        let n = app.col_add(id, &col_targets(app));
        app.toast = Some((format!("已收藏 {} 張到「我的收藏」", n), 0.0));
    }

    // 正文可見區：header 之下、右側窗鈕安全區以內
    let content = Rect::from_min_max(
        Pos2::new(area.min.x + 22.0, header.max.y + 12.0),
        Pos2::new(area.max.x - WIN_CTRL_W, area.max.y - 18.0));
    // 滾輪：指標在正文區才滾動（內容超出才有效）
    {
        let hover = ui.ctx().pointer_hover_pos().map(|q| content.contains(q)).unwrap_or(false);
        if hover {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy.abs() > 0.0 { app.col_scroll = (app.col_scroll - dy * 0.7).max(0.0); }
        }
    }
    // 磚牆：欄數依可用寬自適應（桌面 4–6、窄窗 2–3、手機 2）；行多走 col_scroll 滾動，不撐破容器
    let top = content.min.y - app.col_scroll;
    let gap = crate::dp::GAP_BETWEEN;
    let avail_w = content.width();
    let cols_n = if avail_w >= 900.0 { 6 }
        else if avail_w >= 620.0 { 5 }
        else if avail_w >= 420.0 { 4 }
        else if avail_w >= 260.0 { 3 } else { 2 };
    let tw = ((avail_w - gap * (cols_n as f32 - 1.0)) / cols_n as f32).min(240.0).max(96.0);
    let cover_h = tw * 0.66;
    let th = cover_h + 58.0;
    // v1.156：依「組」分段（未分組先、組 1…組 6 依序），每段一段標題列
    // 版位先排好（(矩形, id)），再逐磚繪製；隔組換行、不與上組同排。
    let ids: Vec<u64> = app.cols_top_level_scope();
    let mut tiles: Vec<(Rect, u64)> = Vec::new();
    let mut titles: Vec<(Rect, String, usize)> = Vec::new();
    let mut y = top;
    {
        let mut group_keys: Vec<String> = Vec::new();
        for id in ids.iter() {
            let g = app.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.group.clone()).unwrap_or_default();
            if !group_keys.contains(&g) { group_keys.push(g); }
        }
        group_keys.sort_by(|a, b| {
            let rank = |s: &str| if s.is_empty() { -1.0 } else {
                s.replace("組 ", "").trim().parse::<f32>().unwrap_or(99.0)
            };
            rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        for g in group_keys {
            let gids: Vec<u64> = ids.iter().cloned().filter(|id| {
                app.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.group == g).unwrap_or(false)
            }).collect();
            if gids.is_empty() { continue; }
            let grouped = !g.is_empty();
            if grouped {
                let cnt: usize = gids.iter().map(|id| app.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.items.len()).unwrap_or(0)).sum();
                let tr = Rect::from_min_size(Pos2::new(content.min.x, y), Vec2::new(avail_w, 24.0));
                if tr.intersects(content) { titles.push((tr, g.clone(), cnt)); }
                y += 26.0;
            }
            for (k, id) in gids.iter().enumerate() {
                let cx = k % cols_n; let cy = k / cols_n;
                let tile = Rect::from_min_size(
                    Pos2::new(content.min.x + cx as f32 * (tw + gap), y + cy as f32 * (th + gap)),
                    Vec2::new(tw, th));
                // 不 break 丟行：離開可見區的磚照舊參與排版（滾動後可見），只有落在可見區內的才進命中/繪製表
                if tile.intersects(content) { tiles.push((tile, *id)); }
            }
            let rowsn = ((gids.len() + cols_n - 1) / cols_n) as f32;
            y += rowsn * (th + gap) + if grouped { 4.0 } else { 0.0 };
        }
    }
    let maxs = (y - content.max.y).max(0.0);
    app.col_scroll = app.col_scroll.clamp(0.0, maxs);
    // 組標題（裁剪到正文可見區，滾出上方不畫進 header）
    let hp = ui.painter().with_clip_rect(content);
    for (tr, g, cnt) in &titles {
        hp.rect_filled(Rect::from_min_size(Pos2::new(tr.min.x, tr.min.y + 5.0), Vec2::new(3.0, 14.0)), 1.5, p.accent);
        hp.text(Pos2::new(tr.min.x + 11.0, tr.min.y + 12.0), Align2::LEFT_CENTER,
            format!("{} · {} 個收藏夾 · {} 張", g, app.cfg.cols.iter().filter(|c| c.group == *g).count(), cnt),
            FontId::proportional(11.5), rc.ink);
    }
    let delete_id: Option<u64> = None;
    let mut open_id: Option<u64> = None;
    for (tile, id) in tiles.clone() {
        let id = &id;
        let (name, is_def, cnt, is_cont, grp) = {
            let c = app.cfg.cols.iter().find(|c| c.id == *id).unwrap();
            (c.name.clone(), c.is_default, c.items.len(), !c.no_container, c.group.clone())
        };
        let resp = ui.interact(tile, egui::Id::new(("coltile", id)), Sense::click());
        let sel = app.col_sel == Some(*id);
        let lift = if resp.hovered() || sel { -2.0 } else { 0.0 };
        let r2 = tile.translate(Vec2::new(0.0, lift));
        if resp.hovered() || sel {
            frame_outline_shadow(&painter, r2, 8.0);
        }
        painter.rect_filled(r2, 12.0, rc.white);
        painter.rect_stroke(r2, 12.0, Stroke::new(1.0_f32, if sel { p.accent } else { rc.line }));
        // 封面：依 cover_mode（mosaic 拼貼／custom 單張／count 張數）
        let cv = Rect::from_min_size(Pos2::new(r2.min.x + 8.0, r2.min.y + 8.0), Vec2::new(r2.width() - 16.0, cover_h));
        painter.rect_filled(cv, 9.0, rc.hover);
        let (cmode, cpath) = { let c = app.cfg.cols.iter().find(|c| c.id == *id).unwrap(); (c.cover_mode.clone(), c.cover_path.clone()) };
        if cmode == "custom" && !cpath.is_empty() {
            let ph = PathBuf::from(&cpath);
            if let Some(tex) = fav2_thumb(app, &ph, cv.width().max(96.0)) {
                ui.painter().with_clip_rect(cv.intersect(area)).image(tex, cv,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                painter.text(cv.center(), Align2::CENTER_CENTER, "封面照片找不到", FontId::proportional(11.0), rc.weak);
            }
        } else if cmode == "count" {
            painter.text(cv.center() - Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, cnt.to_string(), FontId::proportional(34.0), rc.ink);
            painter.text(cv.center() + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, "張", FontId::proportional(11.0), rc.weak);
        } else {
        let photos = {
            let c = app.cfg.cols.iter().find(|c| c.id == *id).unwrap();
            let mut v: Vec<PathBuf> = c.items.iter().rev().take(4).map(|i| PathBuf::from(&i.path)).collect();
            v.reverse(); v
        };
        if photos.is_empty() {
            painter.text(cv.center(), Align2::CENTER_CENTER, "空收藏夾", FontId::proportional(11.0), rc.weak);
        } else {
            // 封面排法：1 張鋪滿、2 張左右各半、3~4 張 2×2（都填滿，不留灰塊）
            let n = photos.len();
            let cells: Vec<Rect> = if n == 1 {
                vec![cv]
            } else if n == 2 {
                let half = (cv.width() - 4.0) / 2.0;
                vec![Rect::from_min_size(cv.min, Vec2::new(half, cv.height())),
                     Rect::from_min_size(Pos2::new(cv.min.x + half + 4.0, cv.min.y), Vec2::new(half, cv.height()))]
            } else {
                let hw = (cv.width() - 4.0) / 2.0; let hh = (cv.height() - 4.0) / 2.0;
                [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(cx, cy)| {
                    Rect::from_min_size(Pos2::new(cv.min.x + *cx as f32 * (hw + 4.0), cv.min.y + *cy as f32 * (hh + 4.0)),
                        Vec2::new(hw, hh))
                }).collect()
            };
            let filler = photos.last().cloned();
            for k in 0..cells.len() {
                let ph = photos.get(k).or(filler.as_ref());
                let Some(ph) = ph else { continue };
                if let Some(tex) = fav2_thumb(app, ph, cells[k].width().max(64.0)) {
                    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                    ui.painter().with_clip_rect(cv.intersect(area)).image(tex, cells[k], uv, Color32::WHITE);
                }
            }
        }
        }
        // 名字＋張數
        painter.text(Pos2::new(r2.min.x + 10.0, r2.max.y - 22.0), Align2::LEFT_CENTER,
            fit_text(&name, 12.5, r2.width() - 58.0), FontId::proportional(12.5), rc.ink);
        if is_def {
            painter.text(Pos2::new(r2.max.x - 74.0, r2.max.y - 22.0), Align2::CENTER_CENTER,
                "★", FontId::proportional(11.0), Color32::from_rgb(0xE8, 0xA2, 0x3C));
        }
        let badge = Rect::from_min_size(Pos2::new(r2.max.x - 40.0, r2.max.y - 30.0), Vec2::new(30.0, 18.0));
        painter.rect_filled(badge, 9.0, rc.hover);
        painter.text(badge.center(), Align2::CENTER_CENTER, format!("{}", cnt), FontId::proportional(10.5), rc.ink);
        app.col_rects.push(app.col_target(*id, r2, &grp));
        // 收藏頁白卡＝收藏落點：拖縮圖／拖資料夾到卡片上放手就進該夾
        {
            let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
                .filter(|v| !v.is_empty())
                .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
            if let Some(fs) = drop_paths {
                let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
                if ui.ctx().input(|i| i.pointer.any_released()) && q.map(|q| r2.contains(q)).unwrap_or(false) {
                    let (dirs, files) = crate::app::split_drop_dirs(&fs);
                    if !dirs.is_empty() {
                        let k = app.col_add(*id, &dirs);
                        app.col_touch(*id);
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
        // 全軟件統一：收藏頁白卡也是收藏磚——單擊只選中，雙擊才開啟。
        // 容器雙擊照原路徑開詳細面板；只讀磚雙擊直接進它引用的目標。
        if resp.double_clicked() {
            app.col_sel = Some(*id);
            if is_cont {
                open_id = Some(*id);
            } else {
                let ro_items: Vec<String> = app.cfg.cols.iter().find(|c| c.id == *id)
                    .map(|c| c.items.iter().map(|i| i.path.clone()).collect())
                    .unwrap_or_default();
                match crate::app::ro_brick_decision(false, false, &ro_items) {
                    crate::app::BrickClick::OpenFolder(dir) => {
                        acts.push(Act::Open(crate::app::Source::Folder(dir)));
                    }
                    crate::app::BrickClick::OpenFile(file) => {
                        app.focus = Some(file.clone());
                        app.sel.clear();
                        app.sel.insert(file.clone());
                        app.home = false;
                        app.bm_note_open_keep_tab();
                        if let Some(par) = file.parent() {
                            acts.push(Act::Open(crate::app::Source::Folder(par.to_path_buf())));
                        }
                    }
                    _ => {}
                }
            }
        } else if resp.clicked() {
            app.col_sel = Some(*id);
        }
        // v1.151：右鍵走統一編輯菜單（改名／釘選／刪除）
        // v1.191 層間互斥：開夾菜單先收詳細浮層與下拉
        if resp.secondary_clicked() && !app.gest_consumed {
            app.col_open = false;
            app.col_dd = false;
            app.col_menu = Some((*id, r2.left_bottom() + Vec2::new(0.0, 4.0)));
        }
    }
    if let Some(id) = delete_id {
        let nm = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
        if app.col_delete(id) { app.toast = Some((format!("已刪除收藏夾「{}」（照片還在原資料夾）", nm), 0.0)); }
    }
    if let Some(id) = open_id {
        app.col_open = true;
        app.col_edit = None;
        app.col_sel = Some(id);
        // v1.191 層間互斥：詳細浮層打開即收掉夾菜單／下拉／頁籤右鍵浮層，同一時刻只一個浮層
        app.col_menu = None;
        app.col_dd = false;
        app.col_dd_hover = None;
        ui.ctx().data_mut(|d| d.remove_temp::<(usize, Pos2)>(egui::Id::new("tab_ctx")));
    }

    // 空白處＝落點：拖縮圖／拖檔案到收藏頁任何空白處放手，收進「目前這個收藏夾」
    // （已選中的夾，沒有就預設夾）。卡片／磚／列在各自分支先吃，這裡只收剩下的空白。
    {
        let cur = app.col_sel.filter(|id| app.cfg.cols.iter().any(|c| c.id == *id))
            .unwrap_or_else(|| app.col_default_id());
        if cur > 0 {
            let blank = Rect::from_min_max(Pos2::new(area.min.x, header.max.y + 2.0), area.max);
            app.col_rects.push(app.col_target(cur, blank,
                &app.cfg.cols.iter().find(|c| c.id == cur)
                    .map(|c| c.group.clone()).unwrap_or_default()));
            let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
                .filter(|v| !v.is_empty())
                .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
            if let Some(fs) = drop_paths {
                let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
                if ui.ctx().input(|i| i.pointer.any_released()) && q.map(|q| blank.contains(q)).unwrap_or(false) {
                    let (dirs, files) = crate::app::split_drop_dirs(&fs);
                    if !dirs.is_empty() {
                        let k = app.col_add(cur, &dirs);
                        app.col_touch(cur);
                        let nm = app.cfg.cols.iter().find(|c| c.id == cur).map(|c| c.name.clone()).unwrap_or_default();
                        app.toast = Some((format!("已放入「{}」· {} 個資料夾", nm, k), 0.0));
                    }
                    if !files.is_empty() {
                        app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                    }
                    app.drag_files = None;
                    app.drag_dir = None;
                }
            }
        }
    }
    if app.cfg.cols.is_empty() {
        painter.text(area.center(), Align2::CENTER_CENTER, "還沒有收藏夾，按右上「＋ 收藏夾」開始",
            FontId::proportional(13.0), rc.weak);
    }

    // 空白區＝收納區（使用者定案）：拖檔案進來→收進目前收藏夾（只存引用，檔案不動）；
    // 拖資料夾進來→每個資料夾直接長成一顆新磚（一夾一磚）並放進它的照片。
    if !app.cfg.cols.is_empty() || !col_targets(app).is_empty() {
        let blank = Rect::from_min_max(Pos2::new(area.min.x + 12.0, header.max.y + 6.0),
            Pos2::new(area.max.x - 12.0, area.max.y - 8.0));
        app.col_blank.push(app.col_target(0, blank, ""));
        let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
            .filter(|v| !v.is_empty())
            .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
        if let Some(fs) = drop_paths {
            let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            let hit = q.map(|q| blank.contains(q)).unwrap_or(false);
            if ui.ctx().input(|i| i.pointer.any_released()) && hit {
                let (dirs, files) = crate::app::split_drop_dirs(&fs);
                let mut made = 0usize;
                for d in &dirs {
                    let nm = d.file_name().map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "收藏夾".into());
                    let nid = app.col_create_in(&nm, &app.ws_key());
                    let k = app.col_add(nid, std::slice::from_ref(d));
                    app.col_touch(nid);
                    app.col_sel = Some(nid);
                    made += k;
                }
                if !files.is_empty() {
                    app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                } else if made > 0 {
                    app.toast = Some((format!("已收下 {} 個資料夾", made), 0.0));
                }
                app.drag_files = None;
                app.drag_dir = None;
            }
        }
    }

    // 詳細浮層
    if app.col_open {
        if let Some(id) = app.col_sel { col_overlay(ui, app, p, acts, area, id); } else { app.col_open = false; }
    }
    let _ = acts;
}

fn sel_r_none(n: usize) -> bool { n == 0 }

fn fit_square(cell: Rect) -> Rect {
    let s = cell.width().min(cell.height());
    Rect::from_center_size(cell.center(), Vec2::new(s, s))
}

/// v1.191：詳細浮層卡片矩形，尺寸只由可用區推導（寬 clamp 320–1100、高＝可用高減雙邊距）；
/// 裝不下時退到底部 sheet（全寬、高 70%）。純函數，便於斷言 card_rect.intersect(area) == card_rect。
fn col_card_rect(area: Rect) -> Rect {
    let narrow = area.width() < 600.0;
    let margin = if narrow { crate::dp::MARGIN_NARROW } else { crate::dp::MARGIN_DESKTOP };
    let w = (area.width() - 2.0 * margin).clamp(320.0, 1100.0);
    let h_full = area.height() - 2.0 * margin;
    if h_full < crate::dp::CELL_MIN_H || area.width() < 360.0 {
        let h = area.height() * crate::dp::SHEET_H_RATIO;
        Rect::from_min_max(Pos2::new(area.min.x, area.max.y - h), Pos2::new(area.max.x, area.max.y))
    } else {
        Rect::from_center_size(area.center(), Vec2::new(w, h_full))
    }
}

fn col_overlay(ui: &mut Ui, app: &mut App, p: &Pal, _acts: &mut Vec<Act>, area: Rect, id: u64) {
    let rc = rib_colors(p);
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, Color32::from_black_alpha(90));
    let card = col_card_rect(area);
    painter.rect_filled(card, crate::dp::R_CARD, rc.body);
    painter.rect_stroke(card, crate::dp::R_CARD, Stroke::new(1.0_f32, rc.line));
    let (name, is_def, items) = {
        let c = match app.cfg.cols.iter().find(|c| c.id == id) { Some(c) => c, None => { app.col_open = false; return; } };
        (c.name.clone(), c.is_default, c.items.clone())
    };
    let head = Rect::from_min_max(card.min, Pos2::new(card.max.x, card.min.y + 44.0));
    let shown_name = fit_text(&name, 15.0, card.width() - 220.0);
    let name_w = painter.layout_no_wrap(shown_name.clone(), FontId::proportional(15.0), rc.ink).size().x;
    painter.text(Pos2::new(head.min.x + 16.0, head.center().y), Align2::LEFT_CENTER,
        shown_name, FontId::proportional(15.0), rc.ink);
    painter.text(Pos2::new(head.min.x + 16.0 + name_w + 10.0, head.center().y),
        Align2::LEFT_CENTER, format!("{} 張", items.len()), FontId::proportional(11.0), rc.weak);
    let close = Rect::from_center_size(Pos2::new(card.max.x - 22.0, head.center().y), Vec2::new(24.0, 24.0));
    painter.text(close.center(), Align2::CENTER_CENTER, "×", FontId::proportional(15.0), rc.weak);
    if ui.interact(close, egui::Id::new("colclo"), Sense::click()).clicked() { app.col_open = false; }
    // 改名（直接編輯）
    let name_r = Rect::from_min_size(Pos2::new(head.max.x - 300.0, head.center().y - 12.0), Vec2::new(160.0, 24.0));
    painter.rect_filled(name_r, crate::dp::R_CHIP, rc.white);
    painter.rect_stroke(name_r, crate::dp::R_CHIP, Stroke::new(1.0_f32, rc.line));
    let mut nm = name.clone();
    let te = egui::TextEdit::singleline(&mut nm).frame(false).font(egui::FontId::proportional(11.5)).text_color(rc.ink);
    let tr = ui.put(name_r.shrink2(Vec2::new(6.0, 3.0)), te);
    if tr.changed() {
        if let Some(c) = app.cfg.cols.iter_mut().find(|c| c.id == id) { c.name = nm; }
        app.mark_cfg_dirty();
    }
    // 照片格：欄數依格寬自適應（桌面 4–6、窄窗 2–3、手機 2）；格高等比、最小 88；超出走滾動，不 break 丟行
    let grid = Rect::from_min_max(Pos2::new(card.min.x + 14.0, head.max.y + 8.0), Pos2::new(card.max.x - 14.0, card.max.y - 48.0));
    let gap = crate::dp::GAP_BETWEEN;
    let cols = if grid.width() >= 900.0 { 6 }
        else if grid.width() >= 600.0 { 4 }
        else if grid.width() >= 380.0 { 3 } else { 2 };
    let cell_w = ((grid.width() - gap * (cols as f32 - 1.0)) / cols as f32).max(72.0);
    let cell_h = (cell_w * 1.05).max(crate::dp::CELL_MIN_H);
    let text_h = 14.0;
    // 滾輪：指標在格內才滾
    let mut scroll = app.col_open_scroll.max(0.0);
    if let Some(q) = ui.ctx().pointer_hover_pos() {
        if grid.contains(q) {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy.abs() > 0.0 { scroll = (scroll - dy).max(0.0); }
        }
    }
    let pitch = cell_h + gap;
    let rows_all = (items.len() as f32 / cols as f32).ceil();
    let content_h = rows_all * pitch;
    let maxs = (content_h - grid.height()).max(0.0);
    scroll = scroll.clamp(0.0, maxs);
    app.col_open_scroll = scroll;
    let top = grid.min.y - scroll;
    for (i, it) in items.iter().enumerate() {
        let cx = i % cols; let cy = i / cols;
        let cell = Rect::from_min_size(Pos2::new(grid.min.x + cx as f32 * (cell_w + gap), top + cy as f32 * pitch), Vec2::new(cell_w, cell_h));
        // 不 break：離開格區的照片照舊參與排版（滾動後可見），只有落在格區內的才進命中/繪製
        if !cell.intersects(grid) { continue; }
        let ph = PathBuf::from(&it.path);
        let r = ui.interact(cell, egui::Id::new(("colph", id, &it.path)), Sense::click());
        let img = Rect::from_min_max(cell.min, Pos2::new(cell.max.x, cell.max.y - text_h));
        if let Some(tex) = fav2_thumb(app, &ph, 128.0) {
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(tex, fit_square(img), uv, Color32::WHITE);
        }
        painter.text(Pos2::new(cell.center().x, cell.max.y - text_h / 2.0), Align2::CENTER_CENTER,
            fit_text(ph.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default().as_str(), 10.0, cell_w - 6.0),
            FontId::proportional(10.0), rc.ink);
        if r.hovered() {
            let x = Rect::from_center_size(Pos2::new(cell.max.x - 12.0, cell.min.y + 12.0), Vec2::new(18.0, 18.0));
            painter.circle_filled(x.center(), 9.0, Color32::from_black_alpha(150));
            painter.text(x.center(), Align2::CENTER_CENTER, "×", FontId::proportional(11.0), Color32::WHITE);
        }
        if r.secondary_clicked() {
            let q = ui.ctx().pointer_interact_pos().unwrap_or(cell.center());
            app.col_ph_menu = Some((id, it.path.clone(), q));
        }
    }
    // 底部動作
    let bar = Rect::from_min_max(Pos2::new(card.min.x + 16.0, card.max.y - 40.0), Pos2::new(card.max.x - 16.0, card.max.y - 10.0));
    let sel_n = col_targets(app).len();
    let add_r = Rect::from_min_size(Pos2::new(bar.min.x, bar.min.y), Vec2::new(150.0, 28.0));
    let ar = ui.interact(add_r, egui::Id::new("colov_add"), Sense::click());
    painter.rect_filled(add_r, crate::dp::R_CHIP, if sel_n > 0 { p.accent } else { rc.hover });
    painter.text(add_r.center(), Align2::CENTER_CENTER,
        if sel_n > 0 { format!("加入目前選取（{}）", sel_n) } else { "先在主畫面選照片".into() },
        FontId::proportional(11.5), if sel_n > 0 { Color32::WHITE } else { rc.weak });
    if ar.clicked() && sel_n > 0 {
        let n = app.col_add(id, &col_targets(app));
        app.toast = Some((format!("已加入 {} 張", n), 0.0));
    }
    if !is_def {
        let del_r = Rect::from_min_size(Pos2::new(bar.max.x - 120.0, bar.min.y), Vec2::new(120.0, 28.0));
        let dr = ui.interact(del_r, egui::Id::new("colov_del"), Sense::click());
        painter.rect_filled(del_r, crate::dp::R_CHIP, if dr.hovered() { rc.hover } else { rc.white });
        painter.rect_stroke(del_r, crate::dp::R_CHIP, Stroke::new(1.0_f32, rc.line));
        painter.text(del_r.center(), Align2::CENTER_CENTER, "刪除收藏夾", FontId::proportional(11.5), rc.ink);
        if dr.clicked() { app.col_delete(id); app.col_open = false; app.toast = Some(("已刪除收藏夾（照片還在原資料夾）".into(), 0.0)); }
    }
    painter.text(Pos2::new(bar.max.x - (if is_def { 12.0 } else { 132.0 }), bar.center().y), Align2::RIGHT_CENTER,
        "右鍵照片＝從此夾移除（不刪檔、不動關鍵字）", FontId::proportional(10.0), rc.weak);
}


/// v1.150：Ribbon 收藏葉「全部 N ›」下拉（Office 式：hover 即時預覽 + 緊湊行）
fn col_dropdown(ctx: &egui::Context, app: &mut App, p: &Pal, _acts: &mut Vec<Act>) {
    if !app.col_dd { return; }
    let rc = rib_colors(p);
    let ids = app.cols_top_level_scope();
    if ids.is_empty() { app.col_dd = false; return; }
    let n = ids.len();
    let now_ptr = ctx.pointer_latest_pos();
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.col_dd = false; app.col_dd_hover = None; return;
    }
    let t0: f64 = ctx.data(|d| d.get_temp(egui::Id::new("col_dd_t"))).unwrap_or(-1.0);
    let fresh = ctx.input(|i| i.time) - t0 < 0.25;
    let screen = ctx.screen_rect();
    let w = 360.0_f32;
    let row_h = 36.0_f32;
    let pref_n = app.cfg.cols.iter().filter(|c| c.is_default).count();
    let groups = if pref_n > 0 { 2 } else { 1 };
    let mut h = 96.0 + 24.0 + groups as f32 * 22.0 + n as f32 * row_h + 44.0;
    // v1.159：清單長到超出螢幕時，先把高度收進螢幕內（底部「新建／面板中開啟」一定要看得到），
    // 收不下來的部分交給清單內的滾動
    h = h.min(screen.height() - 46.0);
    let mut pos = app.col_dd_pos.unwrap_or(Pos2::new(screen.min.x + 60.0, screen.min.y + 120.0));
    if pos.x + w > screen.max.x - 8.0 { pos.x = (screen.max.x - 8.0 - w).max(screen.min.x + 8.0); }
    if pos.y + h > screen.max.y - 6.0 { pos.y = (pos.y - h - 18.0).max(screen.min.y + 34.0); }
    let r = Rect::from_min_size(pos, Vec2::new(w, h));

    // v1.159：改用 layer_painter 直接畫（Area 在這一幀的尺寸不穩，會被裁成看不見）；
    // 這個下拉所有互動本來就是手動命中測試，不需要 Area 的 ui。
    {
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("col_dd_layer"));
        let lp = ctx.layer_painter(layer);
        let painter = lp.with_clip_rect(r.expand(2.0));
            painter.rect_filled(r.translate(Vec2::new(0.0, 5.0)), 10.0, Color32::from_black_alpha(45));
            painter.rect_filled(r, 10.0, rc.body);
            painter.rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));

            // ── 頂部預覽 ──
            let hov = app.col_dd_hover.filter(|id| ids.contains(id)).or_else(|| ids.first().copied());
            let (hname, hcnt, hphotos, hpin) = hov.and_then(|id| app.cfg.cols.iter().find(|c| c.id == id))
                .map(|c| (c.name.clone(), c.items.len(), c.photos(), c.is_default))
                .unwrap_or(("（沒有收藏夾）".into(), 0, Vec::new(), false));
            let top = Rect::from_min_size(r.min, Vec2::new(w, 96.0));
            painter.rect_filled(top.shrink(1.0), 10.0, rc.white);
            let mut phs = hphotos.clone(); phs.truncate(8);
            for k in 0..8 {
                let cx = (k % 4) as f32; let cy = (k / 4) as f32;
                let cr = Rect::from_min_size(Pos2::new(r.min.x + 12.0 + cx * 41.0, r.min.y + 12.0 + cy * 41.0),
                    Vec2::new(38.0, 38.0));
                if let Some(pth) = phs.get(k) {
                    if let Some(tex) = fav2_thumb(app, pth, 96.0) {
                        painter.image(tex, cr, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
                    } else { painter.rect_filled(cr, 3.0, rc.hover); }
                } else { painter.rect_filled(cr, 3.0, rc.hover); }
            }
            let tx = r.min.x + 12.0 + 4.0 * 41.0 + 10.0;
            painter.text(Pos2::new(tx, r.min.y + 14.0), Align2::LEFT_TOP,
                fit_text(&crate::opencc::to_traditional(&hname), 13.0, w - 190.0), FontId::proportional(13.0), rc.ink);
            painter.text(Pos2::new(tx, r.min.y + 36.0), Align2::LEFT_TOP,
                format!("{} 張 · 最近使用", hcnt), FontId::proportional(9.0), rc.weak);
            if hpin {
                let pr = Rect::from_min_size(Pos2::new(tx, r.min.y + 52.0), Vec2::new(52.0, 16.0));
                painter.rect_filled(pr, 8.0, p.accent);
                painter.text(pr.center(), Align2::CENTER_CENTER, "◎ 預設夾", FontId::proportional(8.5), Color32::WHITE);
            }
            painter.text(Pos2::new(tx, r.min.y + 72.0), Align2::LEFT_TOP,
                "移到哪一行，就先看那一夾的八張", FontId::proportional(8.0), rc.weak);

            // ── 清單（固定步進，先預設後最近）──
            // v1.159：這一段可滾（原本裝不下就 break，後面的收藏夾永遠看不到）
            let foot_y = r.max.y - 44.0;
            let list_top = r.min.y + 96.0;
            let list_bot = foot_y - 2.0;
            let list_rect = Rect::from_min_max(Pos2::new(r.min.x + 2.0, list_top), Pos2::new(r.max.x - 2.0, list_bot));
            let mut scroll = app.col_dd_scroll.max(0.0);
            if let Some(q) = now_ptr {
                if list_rect.contains(q) {
                    let d = ctx.input(|i| i.raw_scroll_delta.y);
                    if d.abs() > 0.0 { scroll = (scroll - d).clamp(0.0, 4000.0); }
                }
            }
            let rows_painter = lp.with_clip_rect(list_rect);
            let mut y = list_top - scroll;
            let mut hover_id: Option<u64> = None;
            let mut click_id: Option<u64> = None;
            let mut first = true;
            let mut prev_pin: Option<bool> = None;
            for id in ids.iter() {
                let painter = &rows_painter;
                let (nm, cnt, photos, pin) = match app.cfg.cols.iter().find(|c| c.id == *id) {
                    Some(c) => (c.name.clone(), c.items.len(), c.photos(), c.is_default),
                    None => continue,
                };
                if first || prev_pin != Some(pin) {
                    let lab = if pin { "預設" } else { "最近使用 · 依 last_used" };
                    if y >= list_top {
                        painter.text(Pos2::new(r.min.x + 14.0, y), Align2::LEFT_TOP,
                            lab, FontId::proportional(9.5), rc.weak);
                        painter.line_segment([Pos2::new(r.min.x + 14.0, y + 16.0), Pos2::new(r.max.x - 14.0, y + 16.0)],
                            Stroke::new(1.0_f32, rc.line));
                    }
                    y += 22.0;
                    first = false;
                    prev_pin = Some(pin);
                }
                let row = Rect::from_min_size(Pos2::new(r.min.x + 6.0, y), Vec2::new(w - 12.0, row_h));
                if row.max.y < list_top { y += row_h; continue; }
                if row.max.y > list_bot { break; }
                let over = now_ptr.map(|q| row.contains(q)).unwrap_or(false);
                let sel = hov == Some(*id);
                if over || sel {
                    painter.rect_filled(row, 5.0, if over { mix(rc.body, p.accent, 0.14) } else { mix(rc.body, p.accent, 0.06) });
                    painter.rect_filled(Rect::from_min_size(row.min, Vec2::new(2.0, row.height())), 1.0, p.accent);
                }
                let mc = Rect::from_min_size(Pos2::new(row.min.x + 8.0, row.center().y - 13.0), Vec2::new(40.0, 26.0));
                for k in 0..4 {
                    let cx = (k % 2) as f32; let cy = (k / 2) as f32;
                    let cr = Rect::from_min_size(Pos2::new(mc.min.x + cx * 20.0, mc.min.y + cy * 13.0), Vec2::new(19.0, 12.0));
                    if let Some(pth) = photos.get(k).or_else(|| photos.last()) {
                        if let Some(tex) = fav2_thumb(app, pth, 48.0) {
                            painter.image(tex, cr, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else { painter.rect_filled(cr, 2.0, rc.hover); }
                    } else { painter.rect_filled(cr, 2.0, rc.hover); }
                }
                painter.text(Pos2::new(mc.max.x + 10.0, row.center().y - 7.0), Align2::LEFT_CENTER,
                    fit_text(&crate::opencc::to_traditional(&nm), 10.5, w - 200.0), FontId::proportional(10.5), rc.ink);
                painter.text(Pos2::new(mc.max.x + 10.0, row.center().y + 7.0), Align2::LEFT_CENTER,
                    format!("{} 張", cnt), FontId::proportional(8.0), rc.weak);
                if pin {
                    let pr = Rect::from_min_size(Pos2::new(row.max.x - 78.0, row.center().y - 7.0), Vec2::new(28.0, 14.0));
                    painter.rect_filled(pr, 3.0, mix(rc.body, p.accent, 0.18));
                    painter.text(pr.center(), Align2::CENTER_CENTER, "◎", FontId::proportional(8.5), p.accent);
                }
                painter.text(Pos2::new(row.max.x - 12.0, row.center().y), Align2::RIGHT_CENTER, "›",
                    FontId::proportional(11.0), rc.weak);
                app.col_rects.push(app.col_target(*id, row, &app.cfg.cols.iter()
                    .find(|c| c.id == *id).map(|c| c.group.clone()).unwrap_or_default()));
                if over { hover_id = Some(*id); }
                if clk && !fresh && now_ptr.map(|q| row.contains(q)).unwrap_or(false) { click_id = Some(*id); }
                if ctx.input(|i| i.pointer.secondary_clicked()) && !app.gest_consumed && now_ptr.map(|q| row.contains(q)).unwrap_or(false) {
                    app.col_menu = Some((*id, row.left_bottom() + Vec2::new(0.0, 4.0)));
                    app.col_dd = false;
                }
                // v1.151：拖圖／拖資料夾放到行上＝放進該夾（F-47：資料夾也是收藏對象）
                let drop_paths: Option<Vec<std::path::PathBuf>> = app.drag_files.clone()
                    .filter(|v| !v.is_empty())
                    .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
                if let Some(fs) = drop_paths {
                    if ctx.input(|i| i.pointer.any_released())
                        && now_ptr.map(|q| row.contains(q)).unwrap_or(false) {
                    let (dirs, files) = crate::app::split_drop_dirs(&fs);
                    if !dirs.is_empty() {
                        let k = app.col_add(*id, &dirs);
                        app.col_touch(*id);
                        app.toast = Some((format!("已放入「{}」· {} 個資料夾", nm, k), 0.0));
                    }
                    if !files.is_empty() {
                        app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                    }
                    app.drag_files = None;
                    app.drag_dir = None;
                    app.col_dd = false;
                }
                }
                y += row_h;
            }
            let total_h = (y + scroll) - list_top;
            let view_h = (list_bot - list_top).max(1.0);
            app.col_dd_scroll = scroll.clamp(0.0, (total_h - view_h).max(0.0));
            if total_h > view_h {
                let bar_h = (view_h * view_h / total_h).max(28.0);
                let bar_y = list_top + (view_h - bar_h) * (app.col_dd_scroll / (total_h - view_h).max(1.0));
                lp.rect_filled(Rect::from_min_size(Pos2::new(r.max.x - 6.0, bar_y), Vec2::new(3.0, bar_h)), 1.5, mix(rc.line, rc.body, 0.4));
            }

            // ── 底部固定 ──
            let foot = Rect::from_min_size(Pos2::new(r.min.x, foot_y), Vec2::new(w, 44.0));
            painter.line_segment([foot.min, Pos2::new(foot.max.x, foot.min.y)], Stroke::new(1.0_f32, rc.line));
            let nb = Rect::from_min_size(Pos2::new(foot.min.x + 12.0, foot.center().y - 12.0), Vec2::new(104.0, 24.0));
            // Q3 兩態：開面板時現算能否新建（量寬＋結構守衛）；不可用時整顆變灰，
            // 不吃 hover／點擊／toast，不寫 cfg，游標不變手型。色只取既有 rc 原色混合。
            let gg_new = painter.layout_no_wrap("新收藏夾".to_string(), FontId::proportional(9.5), rc.ink);
            let cap_rows = ((list_bot - list_top) / row_h).floor() as usize;
            let create_ok = crate::app::col_create_allowed(&app.cfg, None, w - 24.0, 0.0, gg_new.size().x, 8.0, 104.0, n, cap_rows);
            let (nb_fill, nb_line, nb_text) = if create_ok {
                (rc.white, rc.line, rc.ink)
            } else {
                (mix(rc.white, rc.body, 0.5), mix(rc.line, rc.body, 0.5), rc.weak)
            };
            painter.rect_filled(nb, 5.0, nb_fill);
            painter.rect_stroke(nb, 5.0, Stroke::new(1.0_f32, nb_line));
            painter.text(nb.center(), Align2::CENTER_CENTER, "＋ 新建收藏夾", FontId::proportional(9.5), nb_text);
            let op = Rect::from_min_size(Pos2::new(foot.max.x - 122.0, foot.center().y - 12.0), Vec2::new(110.0, 24.0));
            painter.text(op.center(), Align2::CENTER_CENTER, "在面板中開啟 ›", FontId::proportional(10.5), p.accent);

            if clk && !fresh {
                let q = now_ptr.unwrap_or(Pos2::new(-1.0, -1.0));
                if nb.contains(q) {
                    if create_ok {
                        let id = app.col_create_in("新收藏夾", &app.ws_key());
                        app.col_sel = Some(id); app.col_dd = false;
                    }
                } else if op.contains(q) {
                    if let Some(id) = hov { app.col_sel = Some(id); }
                    app.col_open = true; app.col_dd = false;
                } else if let Some(id) = click_id {
                    app.col_touch(id); app.col_sel = Some(id); app.col_open = true; app.col_dd = false;
                } else if !r.contains(q) && !fresh {
                    app.col_dd = false;
                }
            }
            if hover_id.is_some() { app.col_dd_hover = hover_id; }
            if !app.col_dd { return; }
            let (up, dn, ent) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::Enter)));
            if up || dn {
                let cur = app.col_dd_hover.and_then(|id| ids.iter().position(|x| *x == id)).unwrap_or(0);
                let nx = if dn { (cur + 1).min(n - 1) } else { cur.saturating_sub(1) };
                app.col_dd_hover = Some(ids[nx]);
            }
            if ent {
                if let Some(id) = app.col_dd_hover.or_else(|| ids.first().copied()) {
                    app.col_touch(id); app.col_sel = Some(id); app.col_open = true; app.col_dd = false;
                }
            }
    }
    if app.col_dd { ctx.request_repaint(); }
}

/// v1.151：收藏編輯內核（四個入口共用一套菜單與改名）
/// v1.153：收藏的「無選單」全域快捷鍵（F2 改名／Del 刪除）——主葉與收藏葉共用
fn col_hotkeys(ctx: &egui::Context, app: &mut App) {
    if ctx.wants_keyboard_input() || app.col_menu.is_some() || app.col_rename.is_some() { return; }
    let Some(id) = app.col_sel else { return };
    let Some(c) = app.cfg.cols.iter().find(|c| c.id == id) else { return };
    let nm = c.name.clone(); let is_def = c.is_default;
    if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
        // 資料夾磚只引用磁碟上的資料夾，改名會造成誤解；只允許收藏夾改名。
        if c.no_container {
            app.toast = Some(("文件夾不可改名（只引用磁碟上的資料夾）".into(), 0.0));
            app.col_menu = None;
            return;
        }
        app.col_rename = Some((id, nm.clone()));
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("colrn_focus"), true));
        app.col_menu = None;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
        if is_def {
            app.toast = Some(("預設收藏夾不能刪除".into(), 0.0));
        } else {
            app.col_delete(id);
            app.col_sel = None; app.col_open = false;
            app.toast = Some((format!("已刪除收藏夾「{}」", nm), 0.0));
        }
    }
}

/// 主頁背景右鍵選單（新建收藏夾／貼上），純滑鼠；點別處或 Esc 收起。
fn home_bg_menu_panel(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(pos) = app.home_bg_menu else { return };
    // 單一彈層仲裁：同幀已被別的宿主佔用 → 本幀不繪，但保留狀態。
    // 清掉會讓下一次幀也沒有選單，正是「右鍵有時不出」的來源。
    let owns = app.show_one_popup(crate::menu_hit::PopupId::BgCtx, None);
    if !owns { ctx.request_repaint(); return; }
    let rc = rib_colors(p);
    let paste_ok = app.cur_dir().is_some() && !crate::dragout::get_files(app.hwnd).is_empty();
    // 編輯模式入口僅此一列（空白右鍵選單）；無浮層、無按鈕，ribbon 收藏帶不另開選單。
    // 磁貼模式已整項刪除，主頁只有一種磚外觀，選單不再有模式切換。
    // 固定順序：新建收藏夾／新建文件夾／新建盒子／貼上／採集網圖…／文件模式／設置。
    let items: Vec<(String, &'static str, bool)> = vec![
        ("新建收藏夾".to_string(), "folder", true),
        ("新建文件夾".to_string(), "brick", true),
        ("新建盒子".to_string(), "newbox", true),
        ("貼上".to_string(), "paste", paste_ok),
        ("採集網圖…".to_string(), "collect", true),
        ("更新 Bing 壁紙（隨機 5 張）".to_string(), "bing_refresh", true),
        ("下一張 Bing 壁紙".to_string(), "bing_next", app.cfg.bing_wall_on && !app.cfg.bing_wall_paths.is_empty()),
        ("文件模式（獨立程式）".to_string(), "doc", true),
        ("設置".to_string(), "set", true),
    ];
    let w = 208.0_f32;
    let mut picked: Option<&'static str> = None;
    let mut close = false;
    let mut rr = Rect::from_min_size(pos, Vec2::new(w, 24.0 * items.len() as f32 + 12.0));
    if rr.max.x > ctx.screen_rect().max.x - 8.0 { rr = rr.translate(Vec2::new(-w, 0.0)); }
    if rr.max.y > ctx.screen_rect().max.y - 8.0 { rr = rr.translate(Vec2::new(0.0, -rr.height())); }
    let ptr = ctx.pointer_latest_pos();
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    egui::Area::new(egui::Id::new("home_bg_menu")).order(egui::Order::Tooltip).fixed_pos(rr.min).show(ctx, |ui| {
        egui::Frame::popup(&ctx.style()).fill(Color32::from_rgb(0xFB, 0xFA, 0xF6))
            .rounding(egui::Rounding::same(8.0)).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
                ui.set_width(w - 12.0);
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                for (lab, k, en) in items {
                    let b = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 24.0))
                        .fill(Color32::from_rgb(0xF8, 0xF6, 0xF0)).rounding(egui::Rounding::same(5.0)));
                    ui.painter().text(Pos2::new(b.rect.min.x + 8.0, b.rect.center().y), Align2::LEFT_CENTER,
                        lab, FontId::proportional(11.0), if en { rc.ink } else { Color32::from_gray(0xB0) });
                    if b.clicked() && en { picked = Some(k); }
                }
                let r2 = ui.min_rect().expand(6.0);
                if clk && !r2.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))) { close = true; }
            });
    });
    // 三條新建同一條資料層流程：立即釘選、進入改名；不建磁碟目錄、不彈選框。
    // O：主頁維持分頁，不再拒收；當前頁滿時新磚落到下一頁並自動切過去，確保建完看得見。
    let ws = app.ws_key();
    let spawn = |app: &mut App, kind: &str| {
        let (nm, no_container) = match kind {
            "brick" => ("新文件夾", true),
            _ => ("新收藏夾", false),
        };
        let id = app.col_create_with(crate::app::ColNew {
            name: nm.to_string(), group: ws.clone(), no_container, pin: true,
        });
        app.col_sel = Some(id);
        app.col_rename = Some((id, nm.to_string()));
        // 新磚在末位：算它落在哪一頁，自動切到該頁。
        let n = app.cols_top_level_scope().len();
        let cap = app.home_cap.max(1);
        app.home_page = n.saturating_sub(1) / cap;
    };
    match picked {
        Some("folder") => { spawn(app, "folder"); app.home_bg_menu = None; }
        Some("brick") => { spawn(app, "brick"); app.home_bg_menu = None; }
        Some("newbox") => { app.box_new_edit = Some(String::new()); app.home_bg_menu = None; }
        Some("paste") => { acts.push(Act::FilePaste); app.home_bg_menu = None; }
        Some("collect") => { acts.push(Act::Dialog(crate::app::Dialog::Collect)); app.home_bg_menu = None; }
        Some("bing_refresh") => {
            let t = ctx.input(|i| i.time);
            app.bing_wall_request(t);
            app.home_bg_menu = None;
        }
        Some("bing_next") => { app.bing_wall_step(1); app.home_bg_menu = None; }
        Some("doc") => {
            app.toast = Some(("請開啟「文件模式」獨立程式".into(), app.tick as f64));
            app.home_bg_menu = None;
        }
        Some("set") => {
            // 主葉所有設定已整合進全域設定窗「主頁」羣組，這裡直接開過去。
            app.home_bg_menu = None;
            app.set_page = 14;
            acts.push(Act::Dialog(crate::app::Dialog::Settings));
        }
        _ => { if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.home_bg_menu = None; } }
    }
    if app.home_bg_menu.is_some() { ctx.request_repaint(); }
}

/// 跨盒快捷搜索浮層（WitchDrawer 快捷面板）：Ctrl+Alt+W 開，跨所有主頁盒子按
/// 名稱／路徑／盒名即時篩選（純函式 quick_find，只讀 cfg 的路徑引用，不碰檔案）。
/// 上限 300 筆；單擊複製路徑、雙擊切到對應主葉；Esc 收起。
pub fn quick_find_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.quick_find_open { return; }
    let screen = ctx.screen_rect();
    let size = egui::Vec2::new(560.0, 420.0);
    let center = screen.center();
    let min = egui::Pos2::new(
        center.x - size.x * 0.5,
        (screen.min.y + 80.0).min(center.y - size.y * 0.5),
    );
    let rect = egui::Rect::from_min_size(min, size);
    // 點外面或 Esc 收起。
    let outside = ctx.input(|i| i.pointer.primary_clicked())
        && ctx.pointer_hover_pos().map_or(false, |q| !rect.contains(q));
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.quick_find_open = false;
        app.quick_find_query.clear();
        return;
    }
    let hits = crate::app::quick_find(&app.cfg, &app.quick_find_query, 300);
    let mut picked: Option<(usize, bool)> = None; // (index, double_click)
    egui::Area::new(egui::Id::new("quick_find_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(egui::Color32::from_rgb(0xFB, 0xFA, 0xF6))
                .rounding(egui::Rounding::same(12.0))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(0xC8, 0xC8, 0xC4)))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.set_width(size.x - 24.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("跨盒搜索").size(14.0).color(p.text));
                        ui.label(egui::RichText::new(format!("{} 筆", hits.len())).size(11.0).color(p.weak));
                    });
                    ui.add_space(6.0);
                    let tid = egui::Id::new("quick_find_input");
                    if ui.memory(|m| m.focused().is_none()) {
                        ui.memory_mut(|m| m.request_focus(tid));
                    }
                    let response = ui.add(egui::TextEdit::singleline(&mut app.quick_find_query)
                        .id(tid).hint_text("名稱 / 路徑 / 盒名…").desired_width(size.x - 48.0));
                    if response.changed() { ctx.request_repaint(); }
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().max_height(size.y - 116.0).show(ui, |ui| {
                        for (i, hit) in hits.iter().enumerate() {
                            let row = ui.add(egui::Button::new(
                                egui::RichText::new(format!("{}  ·  {}", hit.name, hit.box_name)).size(12.0)
                            ).fill(egui::Color32::from_rgb(0xF4, 0xF2, 0xEC))
                             .rounding(egui::Rounding::same(6.0))
                             .min_size(egui::Vec2::new(size.x - 48.0, 30.0)));
                            let dbl = row.double_clicked();
                            if row.clicked() { picked = Some((i, false)); }
                            if dbl { picked = Some((i, true)); }
                        }
                    });
                });
        });
    if let Some((i, dbl)) = picked {
        if let Some(hit) = hits.get(i) {
            if dbl {
                if hit.is_image { app.home = true; } else { app.doc.home = true; }
                app.toast = Some((format!("已切到{}主葉：{}", if hit.is_image { "圖片" } else { "文件" }, hit.name), 0.0));
                app.quick_find_open = false;
            } else {
                ctx.output_mut(|o| o.copied_text = hit.path.clone());
                app.toast = Some((format!("已複製路徑：{}", hit.path), 0.0));
            }
        }
    }
    ctx.request_repaint();
}

/// Ribbon 收藏空白處右鍵選單：補齊該有的基本操作（新建收藏夾／新建文件夾／
/// 貼上／設置）；盒子／分組只在主頁支援， ribbon 不提供。純滑鼠操作，點別處或 Esc 收起。
fn rib_bg_menu_panel(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(pos) = app.rib_bg_menu else { return };
    let owns = app.show_one_popup(crate::menu_hit::PopupId::BgCtx, None);
    if !owns { ctx.request_repaint(); return; }
    let rc = rib_colors(p);
    let paste_ok = !crate::dragout::get_files(app.hwnd).is_empty();
    // 與主葉基本項同源，但盒子／分組不放進 ribbon（盒子只有主頁支援）；
    // 貼上依剪貼簿有無檔案灰顯。
    let items: Vec<(String, &'static str, bool)> = vec![
        ("新建收藏夾".to_string(), "folder", true),
        ("新建文件夾".to_string(), "brick", true),
        ("貼上".to_string(), "paste", paste_ok),
        ("採集網圖…".to_string(), "collect", true),
        ("設置".to_string(), "set", true),
    ];
    let w = 208.0_f32;
    let mut picked: Option<&'static str> = None;
    let mut close = false;
    let mut rr = Rect::from_min_size(pos, Vec2::new(w, 24.0 * items.len() as f32 + 12.0));
    if rr.max.x > ctx.screen_rect().max.x - 8.0 { rr = rr.translate(Vec2::new(-w, 0.0)); }
    if rr.max.y > ctx.screen_rect().max.y - 8.0 { rr = rr.translate(Vec2::new(0.0, -rr.height())); }
    let ptr = ctx.pointer_latest_pos();
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    egui::Area::new(egui::Id::new("rib_bg_menu")).order(egui::Order::Tooltip).fixed_pos(rr.min).show(ctx, |ui| {
        egui::Frame::popup(&ctx.style()).fill(Color32::from_rgb(0xFB, 0xFA, 0xF6))
            .rounding(egui::Rounding::same(8.0)).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
                ui.set_width(w - 12.0);
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                for (lab, k, en) in items {
                    let b = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 24.0))
                        .fill(Color32::from_rgb(0xF8, 0xF6, 0xF0)).rounding(egui::Rounding::same(5.0)));
                    ui.painter().text(Pos2::new(b.rect.min.x + 8.0, b.rect.center().y), Align2::LEFT_CENTER,
                        lab, FontId::proportional(11.0), if en { rc.ink } else { Color32::from_gray(0xB0) });
                    if b.clicked() && en { picked = Some(k); }
                }
                let r2 = ui.min_rect().expand(6.0);
                if clk && !r2.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))) { close = true; }
            });
    });
    // 新建走同一條資料層流程：立即釘選、進入改名；不建磁碟目錄、不彈選框。
    // 使用者定案：ribbon 收藏區「新建文件夾」＝新建容器，與「新建收藏夾」同義；
    // 絶不建 no_container 的空只讀磚——那種磚沒有路徑，雙擊沒有可用目標。
    let ws = app.ws_key();
    let spawn = |app: &mut App, kind: &str| {
        let nm = match kind {
            "brick" => "新文件夾",
            _ => "新收藏夾",
        };
        let id = app.col_create_with(crate::app::ColNew {
            name: nm.to_string(), group: ws.clone(), no_container: false, pin: true,
        });
        app.col_sel = Some(id);
        app.col_rename = Some((id, nm.to_string()));
        let n = app.cols_top_level_scope().len();
        let cap = app.home_cap.max(1);
        app.home_page = n.saturating_sub(1) / cap;
    };
    match picked {
        Some("folder") => { spawn(app, "folder"); app.rib_bg_menu = None; }
        Some("brick") => { spawn(app, "brick"); app.rib_bg_menu = None; }
        Some("paste") => { acts.push(Act::FilePaste); app.rib_bg_menu = None; }
        Some("collect") => { acts.push(Act::Dialog(crate::app::Dialog::Collect)); app.rib_bg_menu = None; }
        Some("set") => {
            // 同上：開全域設定窗「主頁」羣組，不再开主葉設置浮層。
            app.rib_bg_menu = None;
            app.set_page = 14;
            acts.push(Act::Dialog(crate::app::Dialog::Settings));
        }
        _ => { if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.rib_bg_menu = None; } }
    }
    if app.rib_bg_menu.is_some() { ctx.request_repaint(); }
}

// 盒子：新建／改名輸入框 + 標題右鍵管理選單（盒子即分組，不進左側收藏樹）
fn box_edit_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let rc = rib_colors(p);

    // ── 新建盒子輸入框（Windows 式原地：貼觸發位置，無遮罩）──
    if let Some(buf0) = app.box_new_edit.clone() {
        let r = crate::ui::pinned_edit_rect(ctx, "img_box_new", 320.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "img_box_new");
        let mut buf = buf0;
        let mut commit = false; let mut cancel = false;
        egui::Area::new(egui::Id::new("box_new_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                    "輸入盒子名稱", FontId::proportional(11.0), rc.weak);
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0), Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("boxnew_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                let ok = ui.interact(ok_r, egui::Id::new("boxnew_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.max.y - 14.0), Align2::LEFT_CENTER,
                    "Enter／✓ 確認 · Esc 取消", FontId::proportional(9.0), rc.weak);
                if focus_ready && (ctx.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus()) { commit = true; }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
            });
        app.box_new_edit = Some(buf.clone());
        if commit {
            let g = buf.trim().to_string();
            if g.is_empty() {
                app.toast = Some(("盒子名稱不能空白".into(), 0.0));
            } else if app.box_names().iter().any(|x| x == &g) {
                app.toast = Some((format!("已有同名盒子「{}」", g), 0.0));
            } else {
                app.box_add(&g);
                app.toast = Some((format!("已新建盒子「{}」", g), 0.0));
            }
            app.box_new_edit = None;
        } else if cancel { app.box_new_edit = None; }
        return;
    }

    // ── 盒子改名輸入框 ──
    if let Some((old0, buf0)) = app.box_rename_edit.clone() {
        let r = crate::ui::pinned_edit_rect(ctx, "img_box_ren", 320.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "img_box_ren");
        let mut buf = buf0;
        let mut commit = false; let mut cancel = false;
        egui::Area::new(egui::Id::new("box_rename_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                    "輸入新盒子名稱", FontId::proportional(11.0), rc.weak);
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0), Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("boxren_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                let ok = ui.interact(ok_r, egui::Id::new("boxren_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.max.y - 14.0), Align2::LEFT_CENTER,
                    "Enter／✓ 確認 · Esc 取消", FontId::proportional(9.0), rc.weak);
                if focus_ready && (ctx.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus()) { commit = true; }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
            });
        app.box_rename_edit = Some((old0.clone(), buf.clone()));
        if commit {
            let n = buf.trim().to_string();
            if n.is_empty() {
                app.toast = Some(("盒子名稱不能空白".into(), 0.0));
            } else if n != old0 && app.box_names().iter().any(|x| x == &n) {
                app.toast = Some((format!("已有同名盒子「{}」", n), 0.0));
            } else {
                app.box_rename(&old0, &n);
            }
            app.box_rename_edit = None;
        } else if cancel { app.box_rename_edit = None; }
        return;
    }

    // ── 盒子標題右鍵管理選單 ──
    if let Some((name, pos)) = app.box_menu.clone() {
        let owns = app.show_one_popup(crate::menu_hit::PopupId::BoxMenu, None);
        if !owns { ctx.request_repaint(); return; }
        let w = 208.0_f32;
        let collapsed = app.box_is_collapsed(&name);
        let locked = app.box_is_locked(&name);
        let items: [(&'static str, &'static str); 4] = [
            ("重新命名", "rename"),
            (if collapsed { "展開盒子" } else { "折疊盒子" }, "toggle"),
            (if locked { "解鎖位置" } else { "鎖定位置" }, "lock"),
            ("解散盒子", "dissolve"),
        ];
        let mut act: Option<&'static str> = None;
        let mut close = false;
        let ptr = ctx.pointer_latest_pos();
        let clk = ctx.input(|i| i.pointer.primary_clicked());
        let menu_h = 4.0 * 26.0 + 12.0;
        let mut rr = Rect::from_min_size(pos, Vec2::new(w, menu_h));
        if rr.max.x > ctx.screen_rect().max.x - 8.0 { rr = rr.translate(Vec2::new(-w, 0.0)); }
        if rr.max.y > ctx.screen_rect().max.y - 8.0 { rr = rr.translate(Vec2::new(0.0, -menu_h)); }
        egui::Area::new(egui::Id::new("box_menu")).order(egui::Order::Tooltip).fixed_pos(rr.min).show(ctx, |ui| {
            egui::Frame::popup(&ctx.style()).fill(Color32::from_rgb(0xFB, 0xFA, 0xF6))
                .rounding(egui::Rounding::same(8.0)).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
                    ui.set_width(w - 12.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                    for (lab, k) in items {
                        let b = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 24.0))
                            .fill(Color32::from_rgb(0xF8, 0xF6, 0xF0)).rounding(egui::Rounding::same(5.0)));
                        ui.painter().text(Pos2::new(b.rect.min.x + 8.0, b.rect.center().y), Align2::LEFT_CENTER,
                            lab, FontId::proportional(11.0),
                            if k == "dissolve" { Color32::from_rgb(0xC0, 0x3B, 0x30) } else { rc.ink });
                        if b.clicked() { act = Some(k); }
                    }
                    let r2 = ui.min_rect().expand(6.0);
                    if clk && !r2.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))) { close = true; }
                });
        });
        match act {
            Some("rename") => { app.box_rename_edit = Some((name.clone(), name.clone())); app.box_menu = None; }
            Some("toggle") => { app.box_toggle(&name); app.box_menu = None; }
            Some("lock") => {
                app.box_lock_toggle(&name);
                app.toast = Some((if app.box_is_locked(&name) { format!("盒子「{}」已鎖定位置", name) } else { format!("盒子「{}」已解鎖位置", name) }, 0.0));
                app.box_menu = None;
            }
            Some("dissolve") => { app.box_dissolve(&name); app.toast = Some((format!("已解散盒子「{}」", name), 0.0)); app.box_menu = None; }
            _ => { if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.box_menu = None; } }
        }
        if app.box_menu.is_some() { ctx.request_repaint(); }
    }
}

/// 刪夾確認彈窗：取消＝不動；確認＝col_dissolve（成員併回預設夾）。預設夾不進此彈窗。
fn col_del_confirm_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some(id) = app.col_del_confirm else { return };
    let Some(col) = app.cfg.cols.iter().find(|c| c.id == id).cloned() else {
        app.col_del_confirm = None; return;
    };
    let rc = rib_colors(p);
    let scr = ctx.screen_rect();
    let w = 320.0_f32;
    let r = Rect::from_center_size(scr.center(), Vec2::new(w, 132.0));
    let mut confirm = false;
    let mut cancel = false;
    egui::Area::new(egui::Id::new("col_del_mask")).order(egui::Order::Foreground)
        .fixed_pos(scr.min).show(ctx, |ui| {
            ui.painter().rect_filled(scr, 0.0, Color32::from_black_alpha(28));
            let mask = ui.interact(scr, egui::Id::new("coldel_block"), Sense::click());
            if mask.clicked() { cancel = true; }
        });
    egui::Area::new(egui::Id::new("col_del_area")).order(egui::Order::Foreground)
        .fixed_pos(r.min).show(ctx, |ui| {
            let _ = ui.allocate_exact_size(r.size(), Sense::hover());
            ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
            ui.painter().rect_filled(r, 10.0, rc.body);
            ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
            ui.painter().text(Pos2::new(r.min.x + 16.0, r.min.y + 18.0), Align2::LEFT_CENTER,
                "刪除收藏夾", FontId::proportional(13.0), rc.ink);
            let msg = if col.items.is_empty() {
                format!("刪除空收藏夾「{}」？", col.name)
            } else {
                format!("「{}」有 {} 張，刪除後成員會併回預設收藏夾。", col.name, col.items.len())
            };
            let gal = ui.painter().layout_no_wrap(msg, FontId::proportional(11.0), rc.weak);
            ui.painter().galley(Pos2::new(r.min.x + 16.0, r.min.y + 44.0), gal, rc.weak);
            let br = Rect::from_min_size(Pos2::new(r.max.x - 128.0, r.max.y - 38.0), Vec2::new(112.0, 26.0));
            let cnl = Rect::from_min_size(Pos2::new(r.min.x + 16.0, r.max.y - 38.0), Vec2::new(88.0, 26.0));
            let cnl_b = ui.interact(cnl, egui::Id::new("coldel_cancel"), Sense::click());
            ui.painter().rect_filled(cnl, 6.0, rc.white);
            ui.painter().rect_stroke(cnl, 6.0, Stroke::new(1.0_f32, rc.line));
            ui.painter().text(cnl.center(), Align2::CENTER_CENTER, "取消",
                FontId::proportional(11.0), rc.ink);
            if cnl_b.clicked() { cancel = true; }
            let ok_b = ui.interact(br, egui::Id::new("coldel_ok"), Sense::click());
            ui.painter().rect_filled(br, 6.0, Color32::from_rgb(0xC0, 0x3B, 0x30));
            ui.painter().text(br.center(), Align2::CENTER_CENTER, "刪除",
                FontId::proportional(11.0), Color32::WHITE);
            if ok_b.clicked() { confirm = true; }
        });
    if cancel { app.col_del_confirm = None; }
    if confirm {
        let n = app.col_dissolve(id);
        app.toast = Some((format!("已刪除收藏夾「{}」（{} 張，Ctrl+Z 可回退）", col.name, n), 0.0));
        app.col_open = false;
        app.col_del_confirm = None;
    }
}

fn col_menu_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let rc = rib_colors(p);
    // 夾內照片右鍵小選單：設為封面／從此夾移除（取代原本「右鍵即移除」）
    if let Some((pid, pth, ppos)) = app.col_ph_menu.clone() {
        let w = 208.0_f32;
        let items: [(&'static str, &'static str); 2] = [("設為封面（自訂單張）", "cv"), ("從此夾移除（不刪檔）", "rm")];
        let mut act: Option<&'static str> = None;
        let mut close = false;
        // ⑦ 單一彈層仲裁：同幀已被別的宿主佔用 → 本幀不繪，但保留狀態。
        let owns = app.show_one_popup(crate::menu_hit::PopupId::ColMenu, None);
        if !owns { ctx.request_repaint(); } else {
        let ptr = ctx.pointer_latest_pos();
        let clk = ctx.input(|i| i.pointer.primary_clicked());
        let mut rr = Rect::from_min_size(ppos, Vec2::new(w, 66.0));
        if rr.max.x > ctx.screen_rect().max.x - 8.0 { rr = rr.translate(Vec2::new(-w, 0.0)); }
        if rr.max.y > ctx.screen_rect().max.y - 8.0 { rr = rr.translate(Vec2::new(0.0, -66.0)); }
        if owns {
            egui::Area::new(egui::Id::new("col_ph_menu")).order(egui::Order::Tooltip).fixed_pos(rr.min).show(ctx, |ui| {
            egui::Frame::popup(&ctx.style()).fill(Color32::from_rgb(0xFB, 0xFA, 0xF6))
                .rounding(egui::Rounding::same(8.0)).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
                    ui.set_width(w - 12.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                    for (lab, k) in items {
                        let b = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 24.0))
                            .fill(Color32::from_rgb(0xF8, 0xF6, 0xF0)).rounding(egui::Rounding::same(5.0)));
                        ui.painter().text(Pos2::new(b.rect.min.x + 8.0, b.rect.center().y), Align2::LEFT_CENTER,
                            lab, FontId::proportional(11.0), if k == "rm" { Color32::from_rgb(0xC0, 0x3B, 0x30) } else { rc.ink });
                        if b.clicked() { act = Some(k); }
                    }
                    let r2 = ui.min_rect().expand(6.0);
                    if clk && !r2.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))) { close = true; }
                });
        });
        }
        match act {
            Some("cv") => { app.col_set_cover_path(pid, &pth); app.toast = Some(("已設為封面（自訂單張）".into(), 0.0)); app.col_ph_menu = None; }
            Some("rm") => { app.col_remove_photo(pid, &pth); app.toast = Some(("已從收藏移除（檔案還在）".into(), 0.0)); app.col_ph_menu = None; }
            _ => { if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.col_ph_menu = None; } }
        }
        if app.col_ph_menu.is_some() { ctx.request_repaint(); }
        }
    }
    // v1.153：收藏夾 Ctrl+Z 還原（不受 wants_keyboard_input 影響）
    if app.col_menu.is_none() && app.col_rename.is_none()
        && !app.addr_edit && app.rename_edit.is_none() && !app.tagbar_open
        && ctx.input(|i| i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z))
        && !app.col_undo.is_empty()
    {
        if app.col_undo_step() {
            app.toast = Some(("已復原上一個收藏夾改動".into(), 0.0));
            ctx.request_repaint();
        }
    }
    // v1.153：收藏葉正文／主葉（無浮層時）接全域 F2／Del
    if (app.home || (ribbon_tab(app) == "fav" && !app.col_open && !app.browsing)) && !ctx.wants_keyboard_input() {
        col_hotkeys(ctx, app);
    }
    // 只讀夾（自己拖進來、已帶來源路徑的資料夾）不能改名，只能移動：雙擊／右鍵／F2 三條入口都擋在這裡。
    // 新建的空「文件夾」磚（no_container 但無成員）不在此列，可改名。
    if let Some((id, _)) = app.col_rename.clone() {
        if app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.no_container && !c.items.is_empty()).unwrap_or(false) {
            let nmx = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
            app.col_rename = None;
            app.toast = Some((format!("「{}」是拖進來的只讀文件夾：不能改名，只能移動", nmx), 0.0));
        }
    }
    // Windows 式原地改名：貼著被改名磚的 rect 輸入，不再螢幕置中＋全屏遮罩。
    if let Some((id, buf0)) = app.col_rename.clone() {
        let anchor = app.col_rects.iter().find(|z| z.id == id).map(|z| z.rect);
        let r = crate::ui::pinned_edit_rect_at(ctx, "col_rename", anchor, 320.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "col_rename");
        let mut buf = buf0;
        let mut commit = false; let mut cancel = false;
        let mut first = false;
        egui::Area::new(egui::Id::new("col_rename_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                let nm = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                    format!("重新命名「{}」", nm), FontId::proportional(11.0), rc.weak);
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0), Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("colrn_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                if focus_ready && ctx.data(|d| d.get_temp::<bool>(egui::Id::new("colrn_focus")).unwrap_or(true)) {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("colrn_focus"), false));
                    let sid = resp.id;
                    if let Some(mut st) = egui::TextEdit::load_state(ctx, sid) {
                        let n = buf.chars().count();
                        let rng = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n));
                        st.cursor.set_char_range(Some(rng));
                        st.store(ctx, sid);
                    }
                    first = true;
                }
                // ✓ 確認鈕（純滑鼠）；Enter 為附帶快捷，Esc／點遮罩＝取消。
                let ok = ui.interact(ok_r, egui::Id::new("colrn_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓",
                    FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.max.y - 14.0), Align2::LEFT_CENTER,
                    "✓ 確認 · Esc 取消", FontId::proportional(9.0), rc.weak);
                if focus_ready && resp.lost_focus() { commit = true; }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
            });
        app.col_rename = Some((id, buf.clone()));
        if commit {
            app.col_set_name(id, &buf);
            app.col_rename = None; app.col_menu = None;
            app.toast = Some(("已改名（四個入口同幀更新）".into(), 0.0));
        } else if cancel {
            app.col_rename = None; app.col_menu = None;
        }
        let _ = first;
        return;
    }
    // Windows 式原地輸入新組名；提交寫 Col.group，空串＝未分組。
    if let Some((id, buf0)) = app.col_group_edit.clone() {
        let r = crate::ui::pinned_edit_rect(ctx, "col_group_edit", 320.0, 96.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "col_group_edit");
        let mut buf = buf0;
        let mut commit = false; let mut cancel = false;
        egui::Area::new(egui::Id::new("col_group_area")).order(egui::Order::Foreground)
            .fixed_pos(r.min).show(ctx, |ui| {
                let _ = ui.allocate_exact_size(r.size(), Sense::hover());
                ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
                ui.painter().rect_filled(r, 10.0, rc.body);
                ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, rc.line));
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                    "輸入新組名（留空＝未分組）", FontId::proportional(11.0), rc.weak);
                let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
                let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0), Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
                let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                    .id_salt("colgrp_te").font(FontId::proportional(13.0))
                    .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
                resp.request_focus();
                let ok = ui.interact(ok_r, egui::Id::new("colgrp_ok"), Sense::click());
                ui.painter().rect_filled(ok_r, 6.0, p.accent);
                ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓",
                    FontId::proportional(16.0), Color32::WHITE);
                if ok.clicked() { commit = true; }
                ui.painter().text(Pos2::new(r.min.x + 14.0, r.max.y - 14.0), Align2::LEFT_CENTER,
                    "✓ 確認 · Esc 取消", FontId::proportional(9.0), rc.weak);
                // 與新建／改名盒子同一套確認方式：Enter 和 ✓ 都能提交。
                if focus_ready && (ctx.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus()) { commit = true; }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
            });
        app.col_group_edit = Some((id, buf.clone()));
        if commit {
            let g = buf.trim().to_string();
            app.col_set_group(id, &g);
            app.col_group_edit = None; app.col_menu = None;
            app.toast = Some((if g.is_empty() { "已移出組別".into() } else { format!("已歸入「{}」", g) }, 0.0));
        } else if cancel {
            app.col_group_edit = None; app.col_menu = None;
        }
        return;
    }
    let mid = egui::Id::new("col_menu_t");
    let from_ribbon_id = egui::Id::new("col_menu_from_ribbon");
    if app.col_menu.is_some() {
        if ctx.data(|d| d.get_temp::<f64>(mid)).is_none() {
            let t = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(mid, t));
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("col_menu_sel"), 0usize));
        }
    } else {
        ctx.data_mut(|d| d.remove_temp::<f64>(mid));
        ctx.data_mut(|d| d.remove_temp::<bool>(from_ribbon_id));
    }
    let from_ribbon = ctx.data(|d| d.get_temp::<bool>(from_ribbon_id)).unwrap_or(false);
    let Some((id, pos)) = app.col_menu else { return };
    // ⑦ 單一彈層仲裁：同幀已被別的宿主佔用 → 本幀不繪，但保留狀態。
    if !app.show_one_popup(crate::menu_hit::PopupId::ColMenu, None) { ctx.request_repaint(); return; }
    let Some(col) = app.cfg.cols.iter().find(|c| c.id == id).cloned() else { app.col_menu = None; return; };
    let nm = col.name.clone(); let pinned = col.pinned_rank > 0; let is_def = col.is_default;
    let n_items = col.items.len();
    // 父子巢狀只對容器開放；只讀磚不進父子層級（守衛 ChildBrick）。候選＝通過 col_can_nest 的頂層容器。
    let is_container = !col.no_container;
    let move_cands: Vec<u64> = if is_container { app.col_parent_candidates(id) } else { Vec::new() };
    // 磚右鍵僅留四項：開啟／重新命名／釘選／刪除。其餘入口隨收藏系統收口退役；
    // 拖磚合併、投放進夾、全域 Ctrl+Z 撤銷等手勢／快捷路徑不走本選單，方法本體保留。
    type MI = (&'static str, &'static str, bool, &'static str, bool); // label, key, enabled, kind, danger
    let mut rows: Vec<MI> = Vec::new();
    rows.push(("開啟這個收藏", "Enter", true, "open", false));
    rows.push(("重新命名…", "F2", true, "rename", false));
    // 換磚色：1–6 走內建和色色板原色，0 回自動（取封面主色）；按一下換一色，繞一圈回自動。
    rows.push(("換磚色", "", true, "tint", false));
    // 移到收藏夾：僅容器；無合法父層時灰顯（守衛沿用 col_can_nest）。
    if is_container {
        rows.push(("移到收藏夾", "", !move_cands.is_empty(), "move", false));
    }
    // 歸入組別：主頁分塊歸屬；未分組＝空組。盒子／分組只有主頁支援， ribbon 入口不顯示。
    if !from_ribbon {
        rows.push(("歸入組別", "", true, "group", false));
    }
    rows.push((if pinned { "取消釘選" } else { "釘選到收藏欄" }, "", true, "pin", false));
    // 空夾直接刪；有成員則成員併回預設夾（同一 col_dissolve 路徑）。預設夾灰顯。
    rows.push(("刪除收藏夾", "Del", !is_def, "del", true));
    let w = 244.0_f32;
    let scr = ctx.screen_rect();
    let mut wpos = pos;
    if wpos.x + w + 8.0 > scr.max.x { wpos.x = (scr.max.x - w - 8.0).max(8.0); }
    wpos.y = wpos.y.min(scr.max.y - 420.0).max(8.0);
    let now = ctx.input(|i| i.time);
    let opened_at: f64 = ctx.data(|d| d.get_temp::<f64>(egui::Id::new("col_menu_t"))).unwrap_or(now);
    let mut picked: Option<&'static str> = None;
    let hh = 22.0 + rows.iter().map(|r| if r.3 == "sep" { 8.0 } else { 24.0 }).sum::<f32>() + 12.0;
    let menu_rect = Rect::from_min_size(wpos, Vec2::new(w, hh));
    let ptr = ctx.pointer_latest_pos();
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    let nav: Vec<(usize, &'static str, bool)> = rows.iter().enumerate()
        .filter(|(_, r)| r.3 != "sep" && r.3 != "shape" && r.3 != "move" && r.3 != "group").map(|(i, r)| (i, r.3, r.2)).collect();
    let sel_id = egui::Id::new("col_menu_sel");
    let mut sel: usize = ctx.data(|d| d.get_temp::<usize>(sel_id)).unwrap_or(0).min(nav.len().saturating_sub(1));
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) { sel = (sel + 1).min(nav.len().saturating_sub(1)); }
    if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) { sel = sel.saturating_sub(1); }
    ctx.data_mut(|d| d.insert_temp(sel_id, sel));
    let mut resp_rect = menu_rect;
    let mut move_row: Option<Rect> = None;
    let mut group_row: Option<Rect> = None;
    egui::Area::new(egui::Id::new("col_menu_area")).order(egui::Order::Tooltip)
        .fixed_pos(wpos).show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(Color32::from_rgb(0xFB, 0xFA, 0xF6))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.set_width(w - 12.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, -1.0);
                    {
                        let tb = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 18.0))
                            .fill(Color32::from_rgb(0xF1, 0xEE, 0xE6)).rounding(egui::Rounding::same(5.0)));
                        ui.painter().text(Pos2::new(tb.rect.min.x + 8.0, tb.rect.center().y), Align2::LEFT_CENTER,
                            fit_text(&format!("{}　{} 張", nm, n_items), 10.0, w - 34.0), FontId::proportional(10.0), rc.weak);
                    }
                    for (ri, (label, key, en, kind, danger)) in rows.iter().enumerate() {
                        if *kind == "sep" { ui.add(egui::Separator::default().spacing(3.0)); continue; }
                        let txt = if key.is_empty() { label.to_string() } else { format!("{}   {}", label, key) };
                        let _ = txt;
                        let ink = if !*en { Color32::from_gray(0xB0) }
                             else if *danger { Color32::from_rgb(0xC0, 0x3B, 0x30) } else { rc.ink };
                        let hot = nav.get(sel).map(|x| x.0 == ri).unwrap_or(false);
                        let bgc = if hot { Color32::from_rgb(0xE7, 0xE3, 0xD9) } else { Color32::from_rgb(0xF8, 0xF6, 0xF0) };
                        let b = ui.add(egui::Button::new("").min_size(Vec2::new(w - 16.0, 22.0))
                            .fill(bgc).rounding(egui::Rounding::same(5.0)));
                        let b = if !*en && is_def && *kind == "del" {
                            b.on_hover_text("預設收藏夾不可刪除（成員保留在預設夾）")
                        } else if !*en && *kind == "move" {
                            b.on_hover_text("沒有可移入的收藏夾")
                        } else { b };
                        ui.painter().text(Pos2::new(b.rect.min.x + 8.0, b.rect.center().y), Align2::LEFT_CENTER,
                            fit_text(label, 11.0, w - 74.0), FontId::proportional(11.0), ink);
                        if *kind == "move" {
                            move_row = Some(b.rect);
                            ui.painter().text(Pos2::new(b.rect.max.x - 9.0, b.rect.center().y), Align2::CENTER_CENTER,
                                "›", FontId::proportional(11.0), rc.weak);
                        } else if *kind == "group" {
                            group_row = Some(b.rect);
                            ui.painter().text(Pos2::new(b.rect.max.x - 9.0, b.rect.center().y), Align2::CENTER_CENTER,
                                "›", FontId::proportional(11.0), rc.weak);
                        } else if !key.is_empty() {
                            ui.painter().text(Pos2::new(b.rect.max.x - 8.0, b.rect.center().y), Align2::RIGHT_CENTER,
                                *key, FontId::proportional(9.5), Color32::from_gray(0x96));
                        }
                        if b.hovered() { if let Some(k) = nav.iter().position(|x| x.0 == ri) { sel = k; ctx.data_mut(|d| d.insert_temp(sel_id, sel)); } }
                        if b.clicked() && *en && *kind != "shape" && *kind != "move" && *kind != "group" { picked = Some(*kind); }
                    }
                    resp_rect = ui.min_rect().expand(6.0);
                });
        });
    // 移到收藏夾子選單：列通過 col_can_nest 的頂層容器候選；點擊 col_set_parent。
    let move_fly_id = egui::Id::new("col_menu_move_fly");
    let prev_move: Rect = ctx.data(|d| d.get_temp::<Option<Rect>>(move_fly_id)).unwrap_or(None).unwrap_or(Rect::NOTHING);
    let move_active = match (move_row, ptr) {
        (Some(mr), Some(q)) => !move_cands.is_empty() && (mr.contains(q) || prev_move.contains(q)),
        _ => false,
    };
    if let (Some(mr), true) = (move_row, move_active) {
        let mrows: Vec<(String, bool, bool)> = move_cands.iter().map(|&cid| {
            let nm = app.cfg.cols.iter().find(|c| c.id == cid).map(|c| c.name.clone()).unwrap_or_default();
            let ok = app.col_nest_check(id, cid).is_ok();
            (nm, true, !ok)
        }).collect();
        let (mclk, _, mrect) = ctx_fly_rows_disabled(ctx, "col_move_fly",
            Pos2::new(mr.max.x + 2.0, mr.min.y - 4.0), 180.0, p, &mrows);
        ctx.data_mut(|d| d.insert_temp(move_fly_id, Some(mrect)));
        if let Some(mi) = mclk {
            if let Some(&cid) = move_cands.get(mi) {
                // 容量閘門：目標層下拉面板寬放不下該名稱 → 拒收＋toast＋不寫 parent；守衛不動。
                let child_name = app.cfg.cols.iter().find(|c| c.id == id)
                    .map(|c| c.name.clone()).unwrap_or_default();
                let gal = ctx.fonts(|f| f.layout_no_wrap(child_name.clone(), FontId::proportional(12.0), rc.ink));
                let row_avail = 360.0_f32 - 24.0 - 16.0;
                if gal.size().x > row_avail {
                    app.toast = Some(("這一層已經放不下這顆收藏夾了".into(), 0.0));
                } else if app.col_nest_check(id, cid).is_err() {
                    // 守衛不過（已在該容器底下／不可收）：灰列不可點，這裡兜底拒絕。
                    app.toast = Some(("無法放入這個收藏夾".into(), 0.0));
                } else {
                    match app.col_set_parent(id, cid) {
                        Ok(par) => app.toast = Some((format!("已放入「{}」· 可在下拉裡找到", par), 0.0)),
                        Err(e) => app.toast = Some((e, 0.0)),
                    }
                }
                app.col_menu = None;
            }
        }
    } else {
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(move_fly_id));
    }
    // 歸入組別子選單：未分組＋現有組＋新組…；當前組打勾。
    let group_fly_id = egui::Id::new("col_menu_group_fly");
    let prev_group: Rect = ctx.data(|d| d.get_temp::<Option<Rect>>(group_fly_id)).unwrap_or(None).unwrap_or(Rect::NOTHING);
    let cur_group = col.group.clone();
    // 現有成員組 + 空盒子清單（盒子即分組，扁平一層，不嵌套）。
    let mut used_groups = app.col_used_groups();
    for b in app.box_names() {
        if !used_groups.contains(&b) { used_groups.push(b); }
    }
    used_groups.sort();
    used_groups.dedup();
    let group_active = match (group_row, ptr) {
        (Some(gr), Some(q)) => gr.contains(q) || prev_group.contains(q),
        _ => false,
    };
    if let (Some(gr), true) = (group_row, group_active) {
        let mut grows: Vec<(String, bool, bool)> = Vec::new();
        grows.push((format!("{}{}", if cur_group.trim().is_empty() { "✓ " } else { "　" }, "未分組"), true, false));
        for g in &used_groups {
            let on = *g == cur_group;
            grows.push((format!("{}{}", if on { "✓ " } else { "　" }, g), true, false));
        }
        grows.push(("＋ 新組…".to_string(), true, false));
        let (gclk, _, grect) = ctx_fly_rows_disabled(ctx, "col_group_fly",
            Pos2::new(gr.max.x + 2.0, gr.min.y - 4.0), 180.0, p, &grows);
        ctx.data_mut(|d| d.insert_temp(group_fly_id, Some(grect)));
        if let Some(gi) = gclk {
            if gi == 0 { app.col_set_group(id, ""); app.col_menu = None; }
            else if gi <= used_groups.len() {
                let g = used_groups[gi - 1].clone();
                app.col_set_group(id, &g); app.col_menu = None;
            } else {
                app.col_group_edit = Some((id, String::new())); app.col_menu = None;
            }
        }
    } else {
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(group_fly_id));
    }
    let rect = resp_rect;
    let col_hit = menu_hit::hit_rect(rect, menu_hit::HIT_MIN_H);
    let now2 = ctx.input(|i| i.time);
    let in_fly = prev_move.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0)))
        || prev_group.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0)));
    if clk && now2 - opened_at > 0.18 && !col_hit.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))) && !in_fly {
        app.col_menu = None; return;
    }
    if picked.is_none() {
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) || ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            if let Some((_, k, en)) = nav.get(sel).copied() { if en { picked = Some(if ctx.input(|i| i.key_pressed(egui::Key::F2)) { "rename" } else { k }); } }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !is_def { picked = Some("del"); }
    }
    if app.col_menu.is_some() { ctx.request_repaint(); }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.col_menu = None; return; }
    let Some(kind) = picked else { return };
    match kind {
        "open" => {
            app.col_touch(id); app.col_sel = Some(id); app.col_open = true;
            app.home = false; app.bm_note_open_keep_tab();
            app.col_menu = None;
        }
        "rename" => {
            {
                // 與上方 F2／雙擊入口同一判斷：只有「已經帶來源路徑的只讀夾」
                // （no_container 且底下有成員）才拒絕改名。新建的空資料夾磚
                // 雖然也標 no_container，但沒有路徑、非要改名不可。
                let ro = app.cfg.cols.iter().find(|c| c.id == id)
                    .map(|c| c.no_container && !c.items.is_empty()).unwrap_or(false);
                if ro {
                    app.toast = Some(("文件夾不可改名（只引用磁碟上的資料夾）".into(), 0.0));
                    app.col_menu = None;
                    return;
                }
            }
            app.col_rename = Some((id, nm.clone()));
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("colrn_focus"), true));
            app.col_menu = None;
        }
        "tint" => {
            let cur = app.cfg.cols.iter().find(|c| c.id == id).map(|c| c.tint).unwrap_or(0);
            let next = if cur >= crate::wairo::TILE_TINT_N as u8 { 0 } else { cur + 1 };
            app.col_set_tint(id, next);
            app.col_menu = None;
        }
        "pin" => { app.col_toggle_pin(id); app.col_menu = None; }
        "del" => {
            // 先進確認彈窗；預設夾在選單列已灰顯，col_dissolve 內另有保護。
            app.col_del_confirm = Some(id);
            app.col_menu = None;
        }
        _ => {}
    }
}

fn center(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // 本幀彈層佔用標記由 ui::draw 入口統一的 popup_own.begin_frame() 清；
    // 這裡再清一次會把入口與中央繪製之間已認領的彈層抹掉，造成同一幀雙選單。
    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            // 主工作區底＝暖白微漸層（不是主題染色），縮圖陰影才不會發灰
            // v30.219：改用「圓角漸層」——工作區四角是圓的，
            // 以前方角漸層鋪滿整個矩形，四角就會各留一小塊白色方框（使用者回報的殘影）。
            let ws_r = if crate::theme::retro(p) { 0.0 } else { crate::theme::R_WINDOW };
            crate::theme::vgrad_round(ui.painter(), ui.max_rect(), ws_r, p.card, p.card2);
            // 工作區外框的線已全部移除（v30.179）：縮圖牆那一圈只剩由內往外的柔和陰影。
            // 地址欄與命令列已改成 ctx 的 top panel（見 bars_panel），
            // 左右停駐面板因此只能從命令列下面開始排，不會再穿到地址欄／ribbon 之間。
            // （原本的「資料夾名／張數／倒序」那一列已併進上面的篩選列，整列拿掉，多留一條給圖片）

            // 轉場（照 DeckCraft 的 53 種）：換資料夾前後各一張整窗截圖，
            // 逐幀依照轉場種類把「舊畫面／新畫面」當貼圖四邊形疊起來。
            // 動畫只負責畫面，命中判定仍然是新版面（同原版原則）。
            let pane = ui.available_rect_before_wrap();
            app.pane_rect = pane;
            // v1.191 壁紙作用域：離開主葉就立刻清掉過渡殘態（wall_prev/wall_t0），
            // 非主頁分支不得讀它；頁籤切換由 bm_switch_tab 同步清。
            if !app.home {
                app.wall_prev = (String::new(), String::new());
                app.wall_t0 = 0.0;
            }
            let ribbon = ribbon_tab(app);
            // v2：壁紙只畫在 wall_paint_rect 批准的背景層（僅主葉）；
            // 所有頁籤／縮圖／收藏視圖回傳 None，壁紙不閃進這些區。clip 矩形也用這個壁紙區，不拿整個 pane。
            let wall_rect = wall_paint_rect(app.home, &ribbon, pane);
            // v1.185 修正：自訂工作區（工作區N 頁籤）的壁紙以前畫在功能區那一條 105px 高的
            // 畫布裡（ui.available_rect_before_wrap 在 ribbon 內），所以整頁只有頂端一條照片、
            // 下方主區仍是白底。這裡把同一套壁紙改畫在主區背景上，磚與縮圖再疊上去。
            if let Some(wr) = wall_rect {
                {
                    let wmode = app.cfg.fav_wall.clone();
                    let wpath = app.wall_global_path();
                    let home_key = crate::pagefx::cache_key(app.home_page, "home");
                    let wt = if wpath.trim().is_empty() { None } else { app.wall_texture_from(ui.ctx(), &home_key, &wpath) };
                    let dimc = app.wall_dim_eff();
                    let wmode2 = wmode.clone();
                    // 段4：壁紙 0.42 視差平移（主葉跨頁拖動）；位移由拖拽歸一 t 經 slide_wall_x 純層取，非主葉不參與。
                    let wall_dx = if app.home {
                        let w = wr.width().max(1.0);
                        // 拖曳期用即時位移；甩手動畫期沿用 home_grid 上一幀算好的進度與方向，
                        // 壁紙 0.42 視差才會一路伴隨翻頁，而不是在放手瞬間回到原位。
                        let (t, dir) = if app.home_swipe.is_some() {
                            let sw = app.home_swipe.unwrap_or(0.0);
                            ((sw / w).abs().clamp(0.0, 1.0), if sw >= 0.0 { 1.0 } else { -1.0 })
                        } else {
                            (app.home_fx_t.clamp(0.0, 1.0), app.home_fx_dir)
                        };
                        (dir * crate::pagefx::slide_wall_x(t, w) / w).clamp(-0.5, 0.5)
                    } else { 0.0 };
                    paint_wall(ui.painter(), wr, &wmode2, p, wt.as_ref(), dimc, app.home, &ribbon, wall_dx);
                }
                // 磚名／資料夾名是深色字，壁紙太暗會讀不到；鋪一層很淡的白紗提升可讀性，
                // 照片與網印仍看得見（不是把照片洗成黑白）
                ui.painter().rect_filled(wr, 0.0, Color32::from_white_alpha(26));
            }
            // v1.148：F＝一秒收藏（選取優先，其次目前焦點），任何葉都可用
            if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::F)) {
                let paths = col_targets(app);
                let id = app.col_default_id();
                if !paths.is_empty() && id > 0 {
                    let n = app.col_add(id, &paths);
                    app.toast = Some((format!("已收藏 {} 張到「我的收藏」", n), 0.0));
                }
            }
            // 收藏頁（白卡總覽）獨立入口：只有「查看更多收藏 ›」把 ribbon 設成 col 時才顯示，
            // 頁籤切換不會替換縮圖區。
            if app.cfg.ribbon == "col" && !app.home {
                col_panel(ui, app, p, acts, pane);
                return;
            }
            // 使用者定案：切「收藏」頁籤只換功能區，縮圖區一律不動（不得被換成收藏頁內容）。
            // 收藏頁（白卡總覽）改由主頁磚／「查看更多收藏 ›」進入，不再由頁籤切換替代縮圖區。
            // v29.43：縮圖區框選（橡皮筋）。這顆互動加在縮圖之前，
            // 所以指標壓在縮圖上時仍然是縮圖拿到拖曳，只有空白處才會拉框。
            let marq_bg = ui.interact(pane, egui::Id::new("marq_bg"), egui::Sense::click_and_drag());
            let now = ctx.input(|i| i.time);
            let base_clip = ui.clip_rect();
            // 主葉（地址欄的房子鍵）：整片壁紙＋下面的收藏磚，像 Android 桌面
            if app.home {
                let content = pane.shrink(0.0);
                // 逐頁壁紙：每一頁用自己的壁紙（wall_by_page），沒設才回落全域。
                let page_wall_path = app.wall_page_path(app.home_page);
                let cur = (app.cfg.fav_wall.clone(), page_wall_path.clone());
                let home_wall_key = crate::app::App::wall_page_key(app.home_page);
                // W13：拖拽中（含 ghost）先不切，放手後才起過渡
                let busy = app.col_drag.is_some() || app.drag_files.is_some() || app.drag_dir.is_some();
                if !busy && app.wall_last != cur {
                    if !app.wall_last.0.is_empty() || !app.wall_last.1.is_empty() {
                        app.wall_prev = app.wall_last.clone();
                        app.wall_t0 = now;
                    }
                    app.wall_last = cur.clone();
                }
                if app.wall_last != cur { app.wall_last = cur.clone(); }
                let dim_eff = app.wall_dim_eff_for(&page_wall_path);
                let fx = app.cfg.wall_fx.clone();
                // 調試開關：JHENHUAJING_WALL_SLOW=1 把過渡拉到 3 秒，把一幀閃變成穩定可複現；
                // 發布包默認關閉，不進 UI，僅讀環境變量。
                let wall_slow = crate::debugflags::on(crate::debugflags::Flag::WallSlow);
                let dur = if wall_slow { 3.0 } else {
                    match fx.as_str() { "focus" => 0.60, "drift" => 0.50, "parallax" => 0.45, _ => 0.45 }
                };
                let wr = wall_rect.unwrap_or(pane);
                // 資料夾拼貼背景優先：有來源資料夾就畫隨機拼貼，跳過舊單張壁紙過渡層；
                // 疊印仍照舊疊在拼貼之上。
                let collage_on = paint_home_collage(ctx, app, ui, wr);
                let t = if dur > 0.0 { ((now - app.wall_t0) / dur).clamp(0.0, 1.0) as f32 } else { 1.0 };
                let prev = app.wall_prev.clone();
                let prev_ok = !prev.0.is_empty() || !prev.1.is_empty();
                if !collage_on && t < 1.0 && prev_ok {
                    let ptex = if prev.1.is_empty() { None } else { app.wall_texture_from(ctx, "global", &prev.1) };
                    let wtex = if page_wall_path.is_empty() { None }
                        else { app.wall_texture_from(ctx, &home_wall_key, &page_wall_path) };
                    let (d_prev, d_next, dx_prev, dx_next, sc_next) = match fx.as_str() {
                        "focus" => (t * 38.0, 38.0 * (1.0 - t), 0.0, 0.0, 1.0),
                        "drift" => (0.0, 0.0, 0.0, 0.0, 1.06 - 0.06 * t),
                        "parallax" if prev.1.is_empty() || page_wall_path.is_empty() => (0.0, 0.0, 0.0, 0.0, 1.0),
                        "parallax" => (0.0, 0.0, -0.03 * t, 0.03 * (1.0 - t), 1.0),
                        _ => (0.0, 0.0, 0.0, 0.0, 1.0),
                    };
                    paint_scene(ui.painter(), wr, &prev.0, p, ptex.as_ref(), dim_eff + d_prev, 1.0, 1.0, dx_prev, app.home, &ribbon_tab(app));
                    paint_scene(ui.painter(), wr, &cur.0, p, wtex.as_ref(), dim_eff + d_next, t, sc_next, dx_next, app.home, &ribbon_tab(app));
                    if t < 1.0 { ctx.request_repaint(); }
                } else if !collage_on {
                    let wtex = if page_wall_path.is_empty() { None }
                        else { app.wall_texture_from(ctx, &home_wall_key, &page_wall_path) };
                    paint_scene(ui.painter(), wr, &cur.0, p, wtex.as_ref(), dim_eff, 1.0, 1.0, 0.0, app.home, &ribbon_tab(app));
                }
                // 主頁照片壁紙之上的 MusicBee XBOX 劇院模式原版疊印（形狀／強度選了就要看得到）。
                let ov_geom = app.cfg.ov_geom;
                let ov_strength = app.cfg.overlay_strength;
                let ov_tex = app.ov_texture(ui.ctx(), ov_geom);
                if let Some(wr0) = wall_rect {
                    paint_wall_overlay(ui.painter(), wr0, ov_geom, ov_tex.as_ref(), ov_strength, p);
                }
                // 從系統拖檔案進來時，整片主葉亮起來預告「放開＝加入收藏」
                let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty())
                    || app.drag_files.is_some() || app.drag_dir.is_some();
                let over = ctx.pointer_hover_pos().map(|q| pane.contains(q)).unwrap_or(false);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| { home_grid(ui, app, p, acts, content); });
                // 段2：主葉底部抽屜圓鈕＋浮層面板（疊在磚區之上，不吃磚區滾輪）。
                if hovering_files && over {
                    ui.painter().rect_filled(pane, 0.0, Color32::from_rgba_unmultiplied(0x2F, 0x6F, 0xE0, 18));
                    ui.painter().rect_stroke(pane.shrink(6.0), 10.0,
                        Stroke::new(2.0_f32, Color32::from_rgb(0x2F, 0x6F, 0xE0)));
                    ui.painter().text(pane.center(), Align2::CENTER_CENTER, "放開即可加入收藏",
                        FontId::proportional(16.0), Color32::from_rgb(0x2F, 0x6F, 0xE0));
                }
                return;
            }
            let mode = app.cfg.view.clone();
            // 使用者定案：收藏／工作區子標籤只是上方功能區的切換，縮圖牆類型與來源keep原樣；
            // 不再在這裡偷 rebuild 成 fav://，否則點一下子標籤下方就跳走。
            // 圖片牆照 Picrand：直接用瀑布流排版（圖填滿卡片、圓角、12px 縫），
            // 不再用「白卡＋圖內縮一圈」那種觀感（使用者說明不合格的那個）
            // 縮圖區鋪一片平底色：圓角要用這片底色挖角，底下若是漸層底，
            // 每個角都會留一小塊對不上的淡邊（使用者回報的「邊緣還沒解決」）。
            // v30.157「框線遮蓋預覽圖」：框線是最後畫的，縮圖若滿鋪到 pane 邊緣，
            // 線就會壓在圖片上。把版面放進內框（四邊各縮 7px）的子 Ui，
            // 圖片只排在框線裡，框線就只留在留白帶，不再蓋到縮圖。
            // v30.220：以前內容區完全沒有裁剪，最後一排格子／卡片會畫到工作區的圓角弧線外面，
            // 四角就各露出一塊白色方框（使用者回報的殘影）。
            // 內框縮 7px 並把「繪製裁剪」設成這個內框：弧線外側不會再有東西畫上去，
            // 四角只留下工作區自己的圓角漸層。
            let content = pane.shrink(7.0);
            ui.set_clip_rect(content.intersect(base_clip));
            if mode == "mason" {
                // v30.157：縮圖底固定用 p.card（不吃主題色），縮圖陰影才不會被染成灰髒色；
                // 這裡刻意用平色而不是 p.card→p.card2 漸層，讓外圈圓角挖角時四邊同色。
                // v30.220：以前這裡傳 0.0＝用「方角」把整個工作區再鋪一次白底，
                // 四個圓角就被白方塊蓋掉了（使用者回報的「四角白色方框」）。
                // 改成跟工作區同一個圓角半徑，方塊就不會再壓到弧線外側。
                crate::theme::vgrad_soft(ui.painter(), pane, ws_r, p.card, p.card, p);
            }
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content), |ui| {
                if mode == "mason" { mason(ui, app, p, acts); }
                else if mode == "fit" { fitview(ui, app, p, acts); }
                else if mode == "plain" { grid(ui, app, p, acts, false, true); }
                else if mode == "grid" || mode == "card" { grid(ui, app, p, acts, mode == "card", false); }
                else { grid(ui, app, p, acts, false, false) }
            });
            ui.set_clip_rect(base_clip);
            // ---- v30.36：縮圖區「空白處」右鍵 → 檢視／排序／分組／篩選／貼上／新增／過渡動畫
            // 只在指標落在縮圖區裡、又沒壓到任何一格縮圖時才算空白處；
            // 壓在縮圖上的右鍵照舊由那一格自己開圖片選單（圖片選單已拿掉過渡動畫）。
            let sec_pos = ui.input(|i| i.pointer.interact_pos());
            if app.ctx_menu.is_none()
                && app.ctx_blank == false
                && ui.input(|i| i.pointer.secondary_clicked())
                && sec_pos.map_or(false, |q| pane.contains(q)
                    && !app.thumb_rects.iter().any(|(_, r)| r.contains(q))
                    // 會同時命中「空白處選單」，結果永遠只彈出檢視／排序那一套。
                    && !app.dir_rects.iter().any(|(_, r)| r.contains(q)))
            {
                if let Some(q) = sec_pos { acts.push(Act::OpenBlankCtx(q)); }
            }
            // ---- v29.43：框選（拉橡皮筋就選取框到的縮圖；Ctrl／Shift 追加）----
            // 只用左鍵拖曳拉框（右鍵留給內容選單）
            let prim_drag = ctx.input(|i| i.pointer.primary_down());
            if prim_drag && marq_bg.drag_started() {
                // 起點要用「按下去那一點」：interact_pointer_pos 是現在的位置，
                // 拖過門檻才起拖時它已經跑掉，畫出來的框會變成一條線。
                let p0 = ui.input(|i| i.pointer.press_origin())
                    .or_else(|| marq_bg.interact_pointer_pos());
                if let Some(p0) = p0 {
                    let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
                    app.marq_base = if add { app.sel.iter().cloned().collect() } else { Vec::new() };
                    if !add { app.sel.clear(); app.tab_state.dir_sel = None; }
                    app.marq = Some((p0, p0));
                }
            } else if prim_drag && marq_bg.dragged() {
                if let (Some((s, _)), Some(pos)) = (app.marq, marq_bg.interact_pointer_pos()) {
                    app.marq = Some((s, pos));
                    let r = Rect::from_two_pos(s, pos);
                    let mut next: std::collections::HashSet<PathBuf> = app.marq_base.iter().cloned().collect();
                    for (pth, cr) in app.thumb_rects.iter() {
                        if cr.intersects(r) { next.insert(pth.clone()); }
                    }
                    app.sel = next;
                    ui.ctx().request_repaint();
                }
            }
            if marq_bg.drag_stopped() || !prim_drag { app.marq = None; }
            if let Some((a, b)) = app.marq {
                let r = Rect::from_two_pos(a, b);
                ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 26));
                ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0_f32, p.accent));
            }
            // 拖著照片靠近上下緣就自動捲動（長清單才不用一邊拖一邊滾輪）
            if app.drag_files.is_some() || app.manual_drag.is_some() {
                if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
                    if pane.contains(pos) {
                        let edge = 42.0;
                        let dy = if pos.y < pane.min.y + edge { -10.0 }
                            else if pos.y > pane.max.y - edge { 10.0 } else { 0.0 };
                        if dy != 0.0 { ui.scroll_with_delta(Vec2::new(0.0, dy)); ui.ctx().request_repaint(); }
                    }
                }
            }

            // 轉場收尾：貼圖畫在最上層，畫到 100% 就收工回到即時畫面
            if let Some(a) = app.anim_tx.clone() {
                let e = ((now - a.t0) / a.dur).clamp(0.0, 1.0);
                if e >= 1.0 {
                    app.anim_tx = None;
                    ui.set_clip_rect(base_clip);
                } else {
                    ctx.request_repaint();
                    let aspect = (pane.width() / pane.height().max(1.0)) as f64;
                    let layers = crate::tranx::transition_frame(&a.kind, &a.opt, e as f64, aspect);
                    let tx = a.texes();
                    crate::tranx::paint(ui.painter(), &layers, pane, &tx, p.bg2);
                    ui.set_clip_rect(base_clip);
                }
            }
            // 縮圖牆這一整片（使用者標紅框的範圍）外圍一圈圓角框：
            // 畫在最後、所有縮圖都畫完之後，才不會被卡片蓋掉。
            {
                ui.set_clip_rect(base_clip);
                // v30.157「框線貼邊」：四邊一律內縮 7px。原本上邊只有 1px，
                // 看起來就像框線貼著篩選列，和左右下三邊的留白不一致。
                let m = 7.0;
                let fr = Rect::from_min_max(
                    Pos2::new(pane.min.x + m, pane.min.y + m),
                    Pos2::new(pane.max.x - m, pane.max.y - m),
                );
                let rad = 10.0;
                let pnt = ui.painter();
                // v30.175（使用者要求「色塊沒去掉 沒換陰影」）：這一圈以前是
                // chrome_tint(#D4DAE2, accent, .34) 的淡藍染色底 → 就是那條怎麼看都
                // 有顏色的色塊。現在整圈不再上色，改成「框線往外的陰影」：
                // 由內（貼着框線，最深）往外交替堆疊，7px 內衰減到 0，純黑透明，
                // 不含任何色相（所以換色也不會再冒出淡藍）。
                {
                    let steps = m.ceil() as i32;
                    for i in 0..steps {
                        let d = i as f32;
                        let t = d / m.max(1.0);                 // 0＝貼框線 → 1＝最外
                        let a = (0.17f32 * (1.0 - t) * (1.0 - t) * 255.0).round() as u8;
                        if a == 0 { continue; }
                        let c = Color32::from_black_alpha(a);
                        let o = pane.shrink(d);
                        pnt.rect_filled(Rect::from_min_max(o.min, Pos2::new(o.max.x, o.min.y + 1.0)), 0.0, c);
                        pnt.rect_filled(Rect::from_min_max(Pos2::new(o.min.x, o.max.y - 1.0), o.max), 0.0, c);
                        pnt.rect_filled(Rect::from_min_max(o.min, Pos2::new(o.min.x + 1.0, o.max.y)), 0.0, c);
                        pnt.rect_filled(Rect::from_min_max(Pos2::new(o.max.x - 1.0, o.min.y), o.max), 0.0, c);
                    }
                }
                let band = p.card;
                // v30.220：以前四角先用 band（純白 p.card）鋪滿一個方塊、再用扇形蓋掉圓角內側，
                // 弧線「外側」那一小塊就一直留著純白 → 使用者看到的就是四角的白色方框。
                // 現在方塊直接鋪工作區漸層的同一個顏色，弧線外側和周圍無縫接上。
                let _ = band;
                // v30.157「框線不整齊」：四角外側本來用 mix(p.panel2, p.card)，
                // 但上／下／左／右四條邊實際填的是 band，兩者差一階，轉角就會多看見一塊色差。
                // 外側統一用 band；內側扇形也要跟著縮圖區實際底色走，不能固定 p.card。
                // v30.220：四角這一塊以前填 band＝純白，圓角弧線以外的部分就變成
                // 一小塊白色方框（使用者回報的殘影）。改成填「工作區底色」——
                // 這一塊本來就只是框線外的留白，填底色就等於沒有東西。
                let _out = band;
                let work = ui.max_rect();
                let inner_at = |y: f32| {
                    if mode == "mason" {
                        // mason 模式在前面鋪的是固定 p.card 平底（不參與換色）。
                        p.card
                    } else {
                        // 其他模式沒另鋪底，透出來的就是整個工作區 p.card→p.card2 漸層。
                        crate::theme::mix(p.card, p.card2,
                            ((y - work.min.y) / work.height().max(1.0)).clamp(0.0, 1.0))
                    }
                };
                for (cx, cy, sx, sy) in [
                    (fr.min.x, fr.min.y, 1.0, 1.0), (fr.max.x, fr.min.y, -1.0, 1.0),
                    (fr.min.x, fr.max.y, 1.0, -1.0), (fr.max.x, fr.max.y, -1.0, -1.0),
                ] {
                    let c = Pos2::new(cx + sx * rad, cy + sy * rad);
                    let q = Rect::from_min_max(
                        Pos2::new(cx.min(c.x), cy.min(c.y)),
                        Pos2::new(cx.max(c.x), cy.max(c.y)),
                    );
                    pnt.rect_filled(q, 0.0, inner_at(cy));
                    let (a0, a1) = match (sx, sy) {
                        (1.0, 1.0) => (std::f32::consts::PI, std::f32::consts::PI * 1.5),
                        (-1.0, 1.0) => (std::f32::consts::PI * 1.5, std::f32::consts::PI * 2.0),
                        (1.0, -1.0) => (std::f32::consts::PI * 0.5, std::f32::consts::PI),
                        _ => (0.0, std::f32::consts::PI * 0.5),
                    };
                    let mut fan = vec![c];
                    for k in 0..=14 {
                        let a = a0 + (a1 - a0) * (k as f32 / 14.0);
                        fan.push(Pos2::new(c.x + rad * a.cos(), c.y + rad * a.sin()));
                    }
                    pnt.add(egui::Shape::convex_polygon(fan, inner_at(c.y), Stroke::NONE));
                }
                // v30.179（使用者圈起來的那一圈）：這條 1px 圓角框線整條拿掉。
                // 外圈那圈由內往外的黑透明衰減（上面那段）本身就是陰影，
                // 有了陰影就不需要再畫線；兩者疊著看就是「框線 + 一層灰」。
                let _ = (fr, rad);
            }
        });
    // v1.146：底部關鍵字三模式面板（畫在中央面板之後，才會壓在圖片上、也才吃得到點擊）
    kw3_panel(ctx, app, p, acts);
    // v1.150：Ribbon 收藏葉下拉（Office 式，錨定在「全部 N ›」下方）
    col_dropdown(ctx, app, p, acts);
    // v1.151：收藏編輯內核（右鍵菜單／就地改名）
    col_menu_panel(ctx, app, p);
    home_bg_menu_panel(ctx, app, p, acts);
    quick_find_panel(ctx, app, p);
    rib_bg_menu_panel(ctx, app, p, acts);
    box_edit_panel(ctx, app, p);
    // 主葉設置浮層已移除：磚塊／翻葉／主葉內容全進全域設定窗「主頁」羣組。
    col_del_confirm_panel(ctx, app, p);
}

// ---------------- Eagle 式「過濾」----------------
const FCHIP_NAMES: [&str; 9] = ["顏色", "關鍵字", "資料夾", "評分", "格式", "尺寸", "大小", "標註", "修改日期"];

/// 小小線稿圖示（Eagle 那排篩選鈕前面那一顆）
fn filter_glyph(pt: &egui::Painter, c: Pos2, id: u8, col: Color32) {
    let st = Stroke::new(crate::theme::BORDER_W, col);
    match id {
        0 => { // 顏色：一圈四段彩環
            let r = 5.2;
            for (i, cc) in [Color32::from_rgb(0xE0,0x4C,0x4C), Color32::from_rgb(0xE0,0x9A,0x3C),
                            Color32::from_rgb(0x5C,0xB8,0x5C), Color32::from_rgb(0x4C,0x8F,0xBF)] .iter().enumerate() {
                let a0 = i as f32 * std::f32::consts::FRAC_PI_2 + 0.15;
                let a1 = a0 + std::f32::consts::FRAC_PI_2 - 0.3;
                let n = 6;
                let mut pts = Vec::new();
                for k in 0..=n {
                    let a = a0 + (a1 - a0) * k as f32 / n as f32;
                    pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
                }
                pt.add(egui::Shape::line(pts, Stroke::new(crate::theme::BORDER_W, *cc)));
            }
        }
        1 => { // 關鍵字：吊牌
            pt.add(egui::Shape::closed_line(vec![
                Pos2::new(c.x - 5.0, c.y - 1.0), Pos2::new(c.x - 1.0, c.y - 5.0),
                Pos2::new(c.x + 5.0, c.y - 5.0), Pos2::new(c.x + 5.0, c.y + 5.0),
                Pos2::new(c.x - 1.0, c.y + 5.0)], st));
            pt.circle_filled(Pos2::new(c.x + 2.2, c.y - 2.2), 1.1, col);
        }
        2 => { // 資料夾
            pt.add(egui::Shape::closed_line(vec![
                Pos2::new(c.x - 5.5, c.y - 3.0), Pos2::new(c.x - 1.0, c.y - 3.0),
                Pos2::new(c.x + 0.2, c.y - 1.4), Pos2::new(c.x + 5.5, c.y - 1.4),
                Pos2::new(c.x + 5.5, c.y + 4.5), Pos2::new(c.x - 5.5, c.y + 4.5)], st));
        }
        3 => { // 星
            let mut pts = Vec::new();
            for k in 0..10 {
                let r = if k % 2 == 0 { 5.4 } else { 2.3 };
                let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            pt.add(egui::Shape::closed_line(pts, st));
        }
        4 => { // 格式：括號裡一顆點
            pt.add(egui::Shape::line(vec![Pos2::new(c.x - 2.0, c.y - 5.0), Pos2::new(c.x - 4.5, c.y - 5.0),
                                          Pos2::new(c.x - 4.5, c.y + 5.0), Pos2::new(c.x - 2.0, c.y + 5.0)], st));
            pt.add(egui::Shape::line(vec![Pos2::new(c.x + 2.0, c.y - 5.0), Pos2::new(c.x + 4.5, c.y - 5.0),
                                          Pos2::new(c.x + 4.5, c.y + 5.0), Pos2::new(c.x + 2.0, c.y + 5.0)], st));
            pt.circle_filled(c + Vec2::new(0.0, 0.0), 1.3, col);
        }
        5 => { // 尺寸：方框＋斜箭頭
            pt.rect_stroke(Rect::from_center_size(c, Vec2::new(10.0, 7.5)), 1.0, st);
            pt.line_segment([c + Vec2::new(-2.0, 2.0), c + Vec2::new(2.0, -2.0)], st);
        }
        6 => { // 大小：文件
            pt.add(egui::Shape::closed_line(vec![
                Pos2::new(c.x - 3.8, c.y - 5.2), Pos2::new(c.x + 2.2, c.y - 5.2),
                Pos2::new(c.x + 3.8, c.y - 3.4), Pos2::new(c.x + 3.8, c.y + 5.2),
                Pos2::new(c.x - 3.8, c.y + 5.2)], st));
        }
        7 => { // 標註：圓圈裡一顆點
            pt.circle_stroke(c, 5.2, st);
            pt.circle_filled(c + Vec2::new(0.0, -0.6), 1.5, col);
        }
        _ => { // 修改日期：時鐘
            pt.circle_stroke(c, 5.2, st);
            pt.line_segment([Pos2::new(c.x, c.y - 3.2), Pos2::new(c.x, c.y + 0.4)], st);
            pt.line_segment([Pos2::new(c.x, c.y + 0.4), Pos2::new(c.x + 2.6, c.y + 1.6)], st);
        }
    }
}

/// 篩選鈕的選值清單：(文字, 是否目前值)
fn filter_popup(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let Some(id) = app.fpop else { app.fpop_rect = Rect::NOTHING; return; };
    let mut rect = Rect::NOTHING;
    let mut changed = false;
    egui::Area::new(egui::Id::new("filter_pop"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.fpop_pos)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(if id == 1 { 8.0 } else { 2.0 })
                .inner_margin(egui::Margin::symmetric(7.0, 6.0))
                .show(ui, |ui| {
                    // 關鍵字那葉是依既有設計「搜索標籤」的兩欄對話框，寬度要夠放清單＋張數
                    ui.set_width(if id == 1 { 600.0 } else { 238.0 });
                    changed |= fpop_body(ui, app, p, id);
                    rect = ui.min_rect();
                });
        });
    app.fpop_rect = rect;
    if changed { acts.push(Act::Reload); }
    // 面板底部寫了「關閉 ESC」就要真的能按 ESC 關（依既有設計 的對話框）
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { app.fpop = None; }
    let clicked = ctx.input(|i| i.pointer.any_click());
    let pos = ctx.input(|i| i.pointer.interact_pos());
    let t0 = ctx.input(|i| i.time);
    if clicked && t0 - app.fpop_time > 0.12 {
        if let Some(q) = pos { if !rect.contains(q) { app.fpop = None; } }
    }
}

/// 小標題（每個篩選維度上面那一行灰字）
fn fp_head(ui: &mut Ui, p: &Pal, t: &str) {
    // 面板內的小分區標題照 LightCraft 的 section header：左側一小段強調色細標記、
    // 標題字比內文稍強、後面接一條延伸到底的極淡細線，讓一長串設定項有斷句。
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 19.0), Sense::hover());
    let c = r.center().y;
    let mark = Rect::from_min_size(Pos2::new(r.min.x, c - 5.5), Vec2::new(2.0, 11.0));
    ui.painter().rect_filled(mark, 1.0, p.accent.gamma_multiply(0.75));
    let tx = mark.max.x + 6.0;
    let galley = ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(11.0), p.text);
    let tw = galley.size().x;
    ui.painter().galley(Pos2::new(tx, c - galley.size().y * 0.5), galley, p.text);
    let line_x = tx + tw + 8.0;
    if line_x < r.max.x - 2.0 {
        ui.painter().line_segment([Pos2::new(line_x, c), Pos2::new(r.max.x, c)],
            Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    }
}

/// 數字輸入（0 視為「不限」，所以空白就等於不限）
fn fp_u32(ui: &mut Ui, v: &mut u32, hint: &str, w: f32) -> bool {
    let mut t = if *v == 0 { String::new() } else { v.to_string() };
    let te = egui::TextEdit::singleline(&mut t).hint_text(hint).desired_width(w)
        .font(FontId::proportional(12.0));
    let ch = ui.add(te).changed();
    if ch { *v = t.trim().parse().unwrap_or(0); }
    ch
}

fn fp_f32(ui: &mut Ui, v: &mut f32, hint: &str, w: f32) -> bool {
    let mut t = if *v == 0.0 { String::new() } else { format!("{}", v) };
    let te = egui::TextEdit::singleline(&mut t).hint_text(hint).desired_width(w)
        .font(FontId::proportional(12.0));
    let ch = ui.add(te).changed();
    if ch { *v = t.trim().parse().unwrap_or(0.0); }
    ch
}

/// 一列「最小 － 最大 ＋ 排除」
fn fp_range(ui: &mut Ui, p: &Pal, lo: &mut u32, hi: &mut u32, ex: &mut bool) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ch |= fp_u32(ui, lo, "最小", 66.0);
        ui.label(RichText::new("-").size(11.0).color(p.weak));
        ch |= fp_u32(ui, hi, "最大", 66.0);
        ui.add_space(6.0);
        if chip(ui, "排除", *ex, p).clicked() { *ex = !*ex; ch = true; }
    });
    ch
}

/// 每個篩選維度的內容（照 Serpent：複選、上下限、每個維度都能「排除」）
fn fpop_body(ui: &mut Ui, app: &mut App, p: &Pal, id: u8) -> bool {
    let mut ch = false;
    let colors: [(ColorLabel, &str, Color32); 6] = [
        (ColorLabel::Red, "紅", Color32::from_rgb(0xC8, 0x3C, 0x3C)),
        (ColorLabel::Orange, "橙", Color32::from_rgb(0xD8, 0x88, 0x30)),
        (ColorLabel::Yellow, "黃", Color32::from_rgb(0xD8, 0xC0, 0x40)),
        (ColorLabel::Green, "綠", Color32::from_rgb(0x50, 0xA8, 0x58)),
        (ColorLabel::Blue, "藍", Color32::from_rgb(0x44, 0x84, 0xC8)),
        (ColorLabel::Purple, "紫", Color32::from_rgb(0x9C, 0x64, 0xC0)),
    ];
    match id {
        0 => {
            fp_head(ui, p, "色彩標籤（可多選）");
            ui.horizontal_wrapped(|ui| {
                for (lab, name, col) in colors {
                    let on = app.filter.colors.contains(&lab);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(66.0, 24.0), Sense::click());
                    if on || resp.hovered() { ui.painter().rect_filled(r, 3.0, if on { p.accent_soft } else { p.hover }); }
                    ui.painter().circle_filled(Pos2::new(r.min.x + 11.0, r.center().y), 6.0, col);
                    if on {
                        ui.painter().circle_stroke(Pos2::new(r.min.x + 11.0, r.center().y), 7.5, Stroke::new(crate::theme::BORDER_W, p.accent));
                    }
                    ui.painter().text(Pos2::new(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, name,
                        FontId::proportional(12.0), p.text);
                    if resp.clicked() {
                        if on { app.filter.colors.retain(|c| *c != lab); }
                        else { app.filter.colors.push(lab); }
                        ch = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                if chip(ui, "排除（沒有這些顏色）", app.filter.ex_color, p).clicked() {
                    app.filter.ex_color = !app.filter.ex_color; ch = true;
                }
                if chip(ui, "清空", false, p).clicked() {
                    app.filter.colors.clear(); app.filter.ex_color = false; ch = true;
                }
            });
        }
        1 => {
            // 關鍵字＝依既有設計「搜索標籤」對話框整段重做（使用者附圖指定）：
            // 上面一條搜尋、右上一組邏輯鈕（任意／全部／完全相同），
            // 左邊「已選定」欄、右邊整片標籤清單（勾選框＋標籤圖示＋名字＋張數）。
            ch |= kwfp_panel(ui, app, p);
        }
        2 => {
            fp_head(ui, p, "資料夾範圍");
            ui.horizontal(|ui| {
                if chip(ui, "含子資料夾", app.cfg.recursive, p).clicked() {
                    app.cfg.recursive = true; app.mark_cfg_dirty(); ch = true;
                }
                if chip(ui, "只此資料夾", !app.cfg.recursive, p).clicked() {
                    app.cfg.recursive = false; app.mark_cfg_dirty(); ch = true;
                }
            });
        }
        3 => {
            fp_head(ui, p, "星等（下限／上限，可只填一邊）");
            let mut lo = app.filter.min_stars as u32;
            let mut hi = app.filter.max_stars as u32;
            ch |= fp_range(ui, p, &mut lo, &mut hi, &mut app.filter.ex_rating);
            app.filter.min_stars = lo.min(5) as u8;
            app.filter.max_stars = hi.min(5) as u8;
            ui.horizontal(|ui| {
                if chip(ui, "未評分", app.filter.unrated, p).clicked() { app.filter.unrated = !app.filter.unrated; ch = true; }
                if chip(ui, "所有評級", app.filter.rated, p).clicked() { app.filter.rated = !app.filter.rated; ch = true; }
            });
        }
        4 => {
            fp_head(ui, p, "檔案格式（可多選）");
            for (_name, list) in [
                ("影像", vec!["jpg", "jpeg", "jxl", "png", "gif", "webp", "bmp", "tif", "tiff", "avif"]),
                ("相機 RAW", vec!["cr2", "cr3", "nef", "arw", "orf", "rw2", "raf", "dng"]),
                ("影片", vec!["mp4", "mov", "avi", "mkv", "webm", "wmv"]),
                ("其他", vec!["pdf", "svg", "txt", "psd"]),
            ] {
                ui.horizontal_wrapped(|ui| {
                    for e in list {
                        let on = app.filter.exts.iter().any(|x| x == e);
                        let lab = e.to_uppercase();
                        if chip(ui, &lab, on, p).clicked() {
                            if on { app.filter.exts.retain(|x| x != e); } else { app.filter.exts.push(e.to_string()); }
                            ch = true;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if chip(ui, "排除（不要這些格式）", app.filter.ex_ext, p).clicked() { app.filter.ex_ext = !app.filter.ex_ext; ch = true; }
            });
        }
        5 => {
            fp_head(ui, p, "像素尺寸與長邊");
            ui.horizontal(|ui| { ui.label(RichText::new("寬").size(11.0).color(p.weak));
                ch |= fp_range(ui, p, &mut app.filter.w_min, &mut app.filter.w_max, &mut app.filter.ex_dim); });
            ui.horizontal(|ui| { ui.label(RichText::new("高").size(11.0).color(p.weak));
                ch |= fp_range(ui, p, &mut app.filter.h_min, &mut app.filter.h_max, &mut app.filter.ex_dim); });
            ui.horizontal(|ui| { ui.label(RichText::new("長邊").size(11.0).color(p.weak));
                ch |= fp_range(ui, p, &mut app.filter.edge_min, &mut app.filter.edge_max, &mut app.filter.ex_dim); });
            ui.horizontal(|ui| {
                for (lab, px) in [("1K", 1024u32), ("2K", 2048u32), ("4K", 4096u32)] {
                    if chip(ui, lab, app.filter.edge_min == px, p).clicked() {
                        app.filter.edge_min = if app.filter.edge_min == px { 0 } else { px };
                        ch = true;
                    }
                }
                if chip(ui, "清空", false, p).clicked() {
                    app.filter.w_min = 0; app.filter.w_max = 0; app.filter.h_min = 0; app.filter.h_max = 0;
                    app.filter.edge_min = 0; app.filter.edge_max = 0; app.filter.ar_min = 0.0; app.filter.ar_max = 0.0;
                    ch = true;
                }
            });
            fp_head(ui, p, "寬高比");
            ui.horizontal(|ui| {
                ch |= fp_f32(ui, &mut app.filter.ar_min, "最小", 66.0);
                ui.label(RichText::new(": 1 -").size(11.0).color(p.weak));
                ch |= fp_f32(ui, &mut app.filter.ar_max, "最大", 66.0);
            });
            ui.horizontal(|ui| {
                for (lab, a, b) in [("橫", 1.2f32, 0.0), ("豎", 0.0, 0.9), ("方", 0.95, 1.05), ("16:9", 1.70, 1.85), ("9:16", 0.54, 0.59)] {
                    let on = app.filter.ar_min == a && app.filter.ar_max == b;
                    if chip(ui, lab, on, p).clicked() {
                        app.filter.ar_min = a; app.filter.ar_max = b; ch = true;
                    }
                }
            });
        }
        6 => {
            fp_head(ui, p, "檔案大小（KB／MB，留白＝不限）");
            let mut mb_lo = (app.filter.bytes_min / 1024) as u32;
            let mut mb_hi = (app.filter.bytes_max / 1024) as u32;
            ui.horizontal(|ui| {
                let mut l = if mb_lo == 0 { String::new() } else { mb_lo.to_string() };
                if ui.add(egui::TextEdit::singleline(&mut l).hint_text("最小").desired_width(66.0)
                    .font(FontId::proportional(12.0))).changed() { mb_lo = l.trim().parse().unwrap_or(0); ch = true; }
                ui.label(RichText::new("KB -").size(11.0).color(p.weak));
                let mut h = if mb_hi == 0 { String::new() } else { mb_hi.to_string() };
                if ui.add(egui::TextEdit::singleline(&mut h).hint_text("最大").desired_width(66.0)
                    .font(FontId::proportional(12.0))).changed() { mb_hi = h.trim().parse().unwrap_or(0); ch = true; }
                ui.label(RichText::new("KB").size(11.0).color(p.weak));
                if ch { app.filter.bytes_min = mb_lo as u64 * 1024; app.filter.bytes_max = mb_hi as u64 * 1024; }
            });
            ui.horizontal(|ui| {
                for (lab, lo, hi) in [("< 1 MB", 0u64, 1024u64 * 1024), ("1–10 MB", 1024 * 1024, 10 * 1024 * 1024), ("> 10 MB", 10 * 1024 * 1024, 0)] {
                    let on = app.filter.bytes_min == lo && app.filter.bytes_max == hi;
                    if chip(ui, lab, on, p).clicked() {
                        app.filter.bytes_min = lo; app.filter.bytes_max = hi;
                        app.filter.file_bucket = 0; ch = true;
                    }
                }
                if chip(ui, "排除", app.filter.ex_size, p).clicked() { app.filter.ex_size = !app.filter.ex_size; ch = true; }
            });
        }
        7 => {
            fp_head(ui, p, "標記（旗標）");
            ui.horizontal(|ui| {
                if chip(ui, "不限", app.filter.flag.is_none() && !app.filter.unflagged, p).clicked() {
                    app.filter.flag = None; app.filter.unflagged = false; ch = true;
                }
                if chip(ui, "已標記", app.filter.flag == Some(Flag::Pick), p).clicked() {
                    app.filter.flag = if app.filter.flag == Some(Flag::Pick) { None } else { Some(Flag::Pick) };
                    app.filter.unflagged = false; ch = true;
                }
                if chip(ui, "已退回", app.filter.flag == Some(Flag::Reject), p).clicked() {
                    app.filter.flag = if app.filter.flag == Some(Flag::Reject) { None } else { Some(Flag::Reject) };
                    app.filter.unflagged = false; ch = true;
                }
                if chip(ui, "未標記", app.filter.unflagged, p).clicked() {
                    app.filter.unflagged = !app.filter.unflagged; app.filter.flag = None; ch = true;
                }
            });
        }
        _ => {
            fp_head(ui, p, "修改日期");
            for (i, lab) in ["不限", "今天", "本週", "本月", "今年"].iter().enumerate() {
                if chip(ui, lab, app.filter.date_range as usize == i, p).clicked() {
                    app.filter.date_range = i as u8; ch = true;
                }
            }
        }
    }
    ch
}

/// 「搜索標籤」面板（依既有設計 的對話框）：搜尋列＋邏輯鈕＋左「已選定」＋右標籤清單。
/// 三個邏輯＝任意（有任一個就留）／全部（每個都要有）／完全相同（標籤集合正好相等）。
fn kwfp_panel(ui: &mut Ui, app: &mut App, p: &Pal) -> bool {
    let mut ch = false;
    let shown_n = app.tab().filtered.len();
    let total_n = app.tab().items.len();
    let untagged_n = app.tab().items.iter()
        .filter(|it| it.meta.as_ref().map(|m| m.keywords.is_empty()).unwrap_or(true)).count();

    // ── 標頭：握把＋「篩選」＋邏輯鈕＋關閉（照使用者附圖的浮動面板標頭） ──
    let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    for i in 0..2 {
        for j in 0..3 {
            ui.painter().circle_filled(
                Pos2::new(hr.min.x + 4.0 + i as f32 * 5.0, hr.center().y - 4.0 + j as f32 * 4.0),
                1.3, p.weak);
        }
    }
    ui.painter().text(Pos2::new(hr.min.x + 20.0, hr.center().y), Align2::LEFT_CENTER,
        "篩選", FontId::proportional(13.5), p.text);
    // 右端：關閉叉
    let xr = Rect::from_min_size(Pos2::new(hr.max.x - 20.0, hr.center().y - 9.0), Vec2::splat(18.0));
    let xresp = ui.interact(xr, egui::Id::new("kwfp_close"), Sense::click());
    if xresp.hovered() { ui.painter().rect_filled(xr, 3.0, p.hover); }
    let c = xr.center();
    let xink = if xresp.hovered() { p.text } else { p.weak };
    ui.painter().line_segment([c + Vec2::new(-4.5, -4.5), c + Vec2::new(4.5, 4.5)], Stroke::new(1.3_f32, xink));
    ui.painter().line_segment([c + Vec2::new(-4.5, 4.5), c + Vec2::new(4.5, -4.5)], Stroke::new(1.3_f32, xink));
    if xresp.clicked() { app.fpop = None; }
    // 邏輯三鈕（任意／全部／完全相同）：貼在關閉叉左邊，小圖示沿用原本那組
    let mut rx = hr.max.x - 26.0;
    for (v, tip) in [(2u8, "完全相同：關鍵字集合正好等於已選定"), (0, "全部：每一個已選關鍵字都要有"), (1, "任意：有任一個已選關鍵字就留下")] {
        let rr = Rect::from_min_size(Pos2::new(rx - 24.0, hr.center().y - 10.0), Vec2::new(24.0, 20.0));
        let resp = ui.interact(rr, egui::Id::new(("kwfp_logic", v)), Sense::click());
        let on = app.filter.kw_logic == v;
        if on { ui.painter().rect_filled(rr, 3.0, p.accent_soft); }
        else if resp.hovered() { ui.painter().rect_filled(rr, 3.0, p.hover); }
        let col = if on { p.text } else if resp.hovered() { p.text } else { p.weak };
        kwa_logic_icon(ui.painter(), rr.center(), v, col);
        let cl = resp.clicked();
        resp.on_hover_text(tip);
        if cl && !on { app.filter.kw_logic = v; ch = true; }
        rx -= 26.0;
    }
    ui.painter().hline(hr.x_range(), hr.max.y - 0.5, Stroke::new(1.0_f32, crate::theme::frame_line(p)));

    // ── 依「最上層關鍵字」分欄：每個分組一欄，欄內一條篩選框、一份勾選清單 ──
    let mut groups: Vec<(String, Vec<(String, String, usize)>)> = Vec::new();
    for full in app.folder_tags.iter() {
        if app.kw_parent_set.contains(full) { continue; }
        let leaf = full.rsplit('|').next().unwrap_or(full).to_string();
        let n = app.counts.get(full).cloned().unwrap_or(0);
        let gname = if full.contains('|') {
            full.split('|').next().unwrap_or(full).to_string()
        } else { "關鍵字".to_string() };
        match groups.iter_mut().find(|(g, _)| *g == gname) {
            Some((_, v)) => v.push((full.clone(), leaf, n)),
            None => groups.push((gname, vec![(full.clone(), leaf, n)])),
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, v) in groups.iter_mut() { v.sort_by(|a, b| a.1.cmp(&b.1)); }
    if groups.is_empty() { groups.push(("關鍵字".to_string(), Vec::new())); }

    // 每欄自己的搜尋字（存在 egui 暫存，關掉面板就重來）
    let qid = egui::Id::new("kwfp_col_q");
    let mut qs: std::collections::HashMap<String, String> =
        ui.data(|d| d.get_temp(qid).unwrap_or_default());

    let body_h = 258.0f32;
    let col_w = 176.0f32;
    let gap = 8.0f32;
    scroll_box(ui, Axis::H, "kwfp_h", ScrollOpts { auto_shrink: [false, true], ..Default::default() }, |ui| {
        ui.horizontal_top(|ui| {
            for (gi, (gname, items)) in groups.iter().enumerate() {
                ui.push_id(("kwcol", gname), |ui| {
                    ui.allocate_ui_with_layout(Vec2::new(col_w, body_h),
                        egui::Layout::top_down(egui::Align::Min), |ui| {
                        // 欄名
                        let (tr, _) = ui.allocate_exact_size(Vec2::new(col_w, 18.0), Sense::hover());
                        ui.painter().text(Pos2::new(tr.min.x + 2.0, tr.center().y), Align2::LEFT_CENTER,
                            gname.clone(), FontId::proportional(12.5), p.text);
                        // 篩選框（放大鏡＋提示字，照附圖每一欄那一條）
                        let mut q = qs.get(gname).cloned().unwrap_or_default();
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(col_w, 24.0), Sense::hover());
                        ui.painter().rect_filled(sr, 3.0, p.card);
                        ui.painter().rect_stroke(sr, 3.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                        let mg = Pos2::new(sr.min.x + 10.0, sr.center().y);
                        ui.painter().circle_stroke(mg, 4.0, Stroke::new(1.0_f32, p.weak));
                        ui.painter().line_segment([mg + Vec2::new(2.9, 2.9), mg + Vec2::new(5.6, 5.6)],
                            Stroke::new(1.0_f32, p.weak));
                        let te_rect = Rect::from_min_max(Pos2::new(sr.min.x + 20.0, sr.min.y + 1.0),
                            Pos2::new(sr.max.x - 5.0, sr.max.y - 1.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(te_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
                        child.add(egui::TextEdit::singleline(&mut q)
                            .frame(false)
                            .hint_text(format!("篩選{}", gname))
                            .font(FontId::proportional(11.5)));
                        if q != qs.get(gname).cloned().unwrap_or_default() {
                            qs.insert(gname.clone(), q.clone());
                        }
                        ui.add_space(4.0);
                        // 勾選清單：外框＋可捲動
                        let list_h = body_h - 18.0 - 24.0 - 4.0;
                        let (lr, _) = ui.allocate_exact_size(Vec2::new(col_w, list_h), Sense::hover());
                        ui.painter().rect_filled(lr, 3.0, p.card);
                        ui.painter().rect_stroke(lr, 3.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                        let inner = lr.shrink(2.0);
                        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
                        let ql = q.to_lowercase();
                        let last_col = gi + 1 == groups.len();
                        scroll_box(&mut lui, Axis::V, ("kwfp_list", gname), ScrollOpts::default(), |ui| {
                            let row_w = ui.available_width();
                            let mut any = false;
                            for (full, leaf, n) in items.iter() {
                                if !ql.is_empty() && !leaf.to_lowercase().contains(&ql) { continue; }
                                any = true;
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(row_w, 20.0), Sense::click());
                                let on = app.filter.keywords.iter().any(|x| *x == *full);
                                if resp.hovered() {
                                    ui.painter().rect_filled(rr, 2.0, p.hover);
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let cb = Rect::from_min_size(Pos2::new(rr.min.x + 5.0, rr.center().y - 5.5), Vec2::splat(11.0));
                                ui.painter().rect_filled(cb, 1.5, p.card);
                                ui.painter().rect_stroke(cb, 1.5, Stroke::new(1.0_f32,
                                    if on { p.accent } else { crate::theme::lighten(p.border, 10) }));
                                if on {
                                    ui.painter().line_segment([cb.min + Vec2::new(2.2, 5.5), cb.min + Vec2::new(4.6, 8.4)],
                                        Stroke::new(crate::theme::BORDER_W, p.accent));
                                    ui.painter().line_segment([cb.min + Vec2::new(4.6, 8.4), cb.min + Vec2::new(8.8, 2.8)],
                                        Stroke::new(crate::theme::BORDER_W, p.accent));
                                }
                                let tx = cb.max.x + 8.0;
                                let cnt = if *n == 0 { String::new() } else { n.to_string() };
                                let cg = ui.painter().layout_no_wrap(cnt.clone(), FontId::proportional(10.5), p.weak);
                                let tw = (rr.max.x - 6.0 - cg.size().x - 4.0 - tx).max(20.0);
                                let gal = ui.painter().layout_no_wrap(leaf.clone(), FontId::proportional(11.5), p.text);
                                ui.painter().with_clip_rect(Rect::from_min_size(Pos2::new(tx, rr.min.y), Vec2::new(tw, rr.height())))
                                    .galley(Pos2::new(tx, rr.center().y - gal.size().y * 0.5), gal, p.text);
                                if cg.size().x > 0.0 {
                                    ui.painter().galley(Pos2::new(rr.max.x - 6.0 - cg.size().x, rr.center().y - cg.size().y * 0.5), cg, p.weak);
                                }
                                let cl = resp.clicked();
                                if cl {
                                    if on { app.filter.keywords.retain(|x| *x != *full); }
                                    else if !app.filter.keywords.contains(full) { app.filter.keywords.push(full.clone()); }
                                    ch = true;
                                }
                            }
                            // 未標籤：永遠排在最後一欄的最後一列
                            if last_col && (ql.is_empty() || "無關鍵字".contains(&ql)) {
                                let (rr, resp) = ui.allocate_exact_size(Vec2::new(row_w, 20.0), Sense::click());
                                let on = app.filter.untagged;
                                if resp.hovered() { ui.painter().rect_filled(rr, 2.0, p.hover); }
                                let cb = Rect::from_min_size(Pos2::new(rr.min.x + 5.0, rr.center().y - 5.5), Vec2::splat(11.0));
                                ui.painter().rect_filled(cb, 1.5, p.card);
                                ui.painter().rect_stroke(cb, 1.5, Stroke::new(1.0_f32, if on { p.accent } else { crate::theme::lighten(p.border, 10) }));
                                if on {
                                    ui.painter().line_segment([cb.min + Vec2::new(2.2, 5.5), cb.min + Vec2::new(4.6, 8.4)],
                                        Stroke::new(crate::theme::BORDER_W, p.accent));
                                    ui.painter().line_segment([cb.min + Vec2::new(4.6, 8.4), cb.min + Vec2::new(8.8, 2.8)],
                                        Stroke::new(crate::theme::BORDER_W, p.accent));
                                }
                                ui.painter().text(Pos2::new(cb.max.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                                    "無關鍵字", FontId::proportional(11.5), p.text);
                                let cg = ui.painter().layout_no_wrap(untagged_n.to_string(), FontId::proportional(10.5), p.weak);
                                ui.painter().galley(Pos2::new(rr.max.x - 6.0 - cg.size().x, rr.center().y - cg.size().y * 0.5), cg, p.weak);
                                if resp.clicked() { app.filter.untagged = !app.filter.untagged; ch = true; }
                            }
                            if !any && !last_col {
                                let (rr, _) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::hover());
                                ui.painter().text(rr.center(), Align2::CENTER_CENTER, "（沒有符合的關鍵字）",
                                    FontId::proportional(10.5), p.weak);
                            }
                        });
                    });
                });
                if gi + 1 < groups.len() { ui.add_space(gap); }
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(qid, qs));

    // ── 底部：左「顯示 N 張 · 共 M 張」，右「清除篩選」 ──
    ui.add_space(3.0);
    let (fr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
    ui.painter().hline(fr.x_range(), fr.min.y, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    ui.painter().text(fr.left_center(), Align2::LEFT_CENTER,
        format!("顯示 {} 張 · 共 {} 張", shown_n, total_n), FontId::proportional(11.0), p.weak);
    let clear_w = 64.0;
    let cr = Rect::from_min_size(Pos2::new(fr.max.x - clear_w, fr.center().y - 8.0), Vec2::new(clear_w, 16.0));
    let cresp = ui.interact(cr, egui::Id::new("kwfp_clear"), Sense::click());
    ui.painter().text(cr.center(), Align2::CENTER_CENTER, "清除篩選", FontId::proportional(11.0),
        if cresp.hovered() { p.accent } else { p.weak });
    if cresp.clicked() {
        app.filter.keywords.clear();
        app.filter.untagged = false;
        ch = true;
    }
    ch
}

/// 邏輯鈕的小圖示：1＝任意（兩枚方塊分開）、0＝全部（兩枚疊在一起）、2＝完全相同（兩條等號線）
fn kwa_logic_icon(pt: &egui::Painter, c: Pos2, mode: u8, col: Color32) {
    match mode {
        1 => {
            let a = Rect::from_min_size(c + Vec2::new(-6.5, -6.0), Vec2::splat(8.0));
            let b = Rect::from_min_size(c + Vec2::new(-1.5, -1.0), Vec2::splat(8.0));
            pt.rect_stroke(a, 1.5, Stroke::new(1.0_f32, col));
            pt.rect_stroke(b, 1.5, Stroke::new(1.0_f32, col));
        }
        0 => {
            let a = Rect::from_min_size(c + Vec2::new(-7.0, -6.5), Vec2::splat(10.0));
            let b = Rect::from_min_size(c + Vec2::new(-2.0, -2.0), Vec2::splat(10.0));
            pt.rect_stroke(a, 1.5, Stroke::new(1.0_f32, col));
            pt.rect_stroke(b, 1.5, Stroke::new(1.0_f32, col));
        }
        _ => {
            pt.line_segment([c + Vec2::new(-6.0, -3.5), c + Vec2::new(6.0, -3.5)], Stroke::new(crate::theme::BORDER_W, col));
            pt.line_segment([c + Vec2::new(-6.0, 3.5), c + Vec2::new(6.0, 3.5)], Stroke::new(crate::theme::BORDER_W, col));
        }
    }
}

/// 篩選鈕按下去的小選單（照 Eagle：深底、圓角 4、列高 24、目前值打勾）
fn filter_add_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.fmenu { app.fmenu_rect = Rect::NOTHING; return; }
    let mut rect = Rect::NOTHING;
    let mut toggle: Option<u8> = None;
    egui::Area::new(egui::Id::new("filter_add"))
        .order(egui::Order::Foreground)
        .fixed_pos(app.fmenu_pos)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.style())
                .fill(crate::theme::popup_fill(p.card2))
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(2.0)
                .inner_margin(egui::Margin::symmetric(6.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(200.0);
                    // 搜尋列
                    let (sr, _) = ui.allocate_exact_size(Vec2::new(188.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(sr, 4.0, p.bg2);
                    ui.painter().rect_stroke(sr, 4.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                    let cc = Pos2::new(sr.min.x + 13.0, sr.center().y);
                    ui.painter().circle_stroke(cc, 4.6, Stroke::new(crate::theme::BORDER_W, p.weak));
                    ui.painter().line_segment([cc + Vec2::new(3.2, 3.2), cc + Vec2::new(6.6, 6.6)], Stroke::new(crate::theme::BORDER_W, p.weak));
                    let tr = Rect::from_min_max(Pos2::new(sr.min.x + 26.0, sr.min.y + 3.0), Pos2::new(sr.max.x - 6.0, sr.max.y - 3.0));
                    let mut tmp = app.fsearch.clone();
                    ui.put(tr, egui::TextEdit::singleline(&mut tmp).hint_text("搜索…").frame(false).font(FontId::proportional(12.0)));
                    if tmp != app.fsearch { app.fsearch = tmp; }
                    ui.add_space(4.0);
                    let q = app.fsearch.trim().to_lowercase();
                    for id in 0..FCHIP_NAMES.len() as u8 {
                        // 「資料夾」與「標註」兩個維度已從篩選列移除（使用者指定刪掉），
                        // ＋ 的加篩選清單裡也不再提供，不然加回來又跟篩選列對不上。
                        if id == 2 || id == 7 || id == 8 { continue; }
                        let name = FCHIP_NAMES[id as usize];
                        if !q.is_empty() && !crate::pykey::matches(&q, name) { continue; }
                        let (row, resp) = ui.allocate_exact_size(Vec2::new(188.0, 25.0), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(row, 3.0, p.hover); }
                        // 拖曳把手（兩欄六點）
                        let gx = row.min.x + 9.0;
                        for col in 0..2 {
                            for k in 0..3 {
                                ui.painter().circle_filled(Pos2::new(gx + col as f32 * 4.0, row.center().y - 4.0 + k as f32 * 4.0), 0.9, p.weak);
                            }
                        }
                        filter_glyph(ui.painter(), Pos2::new(row.min.x + 30.0, row.center().y), id,
                            if app.fchips.contains(&id) { p.accent } else { p.text });
                        ui.painter().text(Pos2::new(row.min.x + 42.0, row.center().y), Align2::LEFT_CENTER,
                            name, FontId::proportional(12.0), p.text);
                        // 右邊：釘選圖示（已釘＝實心圖釘）
                        let pin = Pos2::new(row.max.x - 12.0, row.center().y);
                        let pinned = app.fchips.contains(&id);
                        let pc = if pinned { p.accent } else { p.weak };
                        ui.painter().line_segment([pin + Vec2::new(-3.0, 3.6), pin + Vec2::new(3.0, -3.6)], Stroke::new(crate::theme::BORDER_W, pc));
                        ui.painter().add(egui::Shape::convex_polygon(vec![
                            pin + Vec2::new(-0.4, -0.4), pin + Vec2::new(3.2, -0.4),
                            pin + Vec2::new(-0.4, 3.2)], pc, Stroke::NONE));
                        if resp.clicked() { toggle = Some(id); }
                    }
                    rect = ui.min_rect();
                });
        });
    app.fmenu_rect = rect;
    if let Some(id) = toggle {
        if app.fchips.contains(&id) { app.fchips.retain(|x| *x != id); }
        else { app.fchips.push(id); app.fchips.sort(); }
    }
    let clicked = ctx.input(|i| i.pointer.any_click());
    let pos = ctx.input(|i| i.pointer.interact_pos());
    let t1 = ctx.input(|i| i.time);
    if clicked && t1 - app.fmenu_time > 0.12 {
        if let Some(q) = pos {
            if !rect.contains(q) { app.fmenu = false; }
        }
    }
}

/// v30.15：YiziView「精準選擇系統」的 Shift 範圍連選。
/// 原本 `ctrl || shift` 都只是累加選取，`Act::SelectRange` 雖然定義了卻沒有任何 UI 接它；
/// 現在 Ctrl＝切換單項、Shift＝從焦點到點擊項的範圍連選、無修飾鍵＝單選。
/// 只改「送出哪一個 Act」，縮圖外觀、Ctrl 行為、框選行為統統沒動。
fn push_select<P: AsRef<std::path::Path>>(_app: &App, acts: &mut Vec<Act>, ui: &Ui, path: P) {
    let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
    let p = path.as_ref().to_path_buf();
    if shift { acts.push(Act::SelectRange(p)); } else { acts.push(Act::Select(p, ctrl)); }
}

#[derive(Clone)]
struct GroupVis {
    label: String,
    key: String,
    path: Option<PathBuf>,
    idxs: Vec<usize>,
    top: f32,
    bottom: f32,
    collapsed: bool,
}

fn group_path_for(app: &App, idxs: &[usize]) -> Option<PathBuf> {
    idxs.first().copied()
        .and_then(|i| app.tab().items.get(i))
        .and_then(|it| it.path.parent().map(|q| q.to_path_buf()))
}

fn group_key_for(app: &App, label: &str, path: &Option<PathBuf>) -> String {
    if app.group == crate::app::Group::Folder {
        path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| label.to_string())
    } else {
        label.to_string()
    }
}

fn group_header_row(
    ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>,
    vis: &GroupVis, rect: Rect,
) {
    let painter = ui.painter();
    let bar = Color32::from_rgba_unmultiplied(p.card.r(), p.card.g(), p.card.b(), 217);
    painter.rect_filled(rect, crate::theme::R_CHIP, bar);
    painter.line_segment(
        [Pos2::new(rect.min.x, rect.max.y), Pos2::new(rect.max.x, rect.max.y)],
        Stroke::new(1.0_f32, p.border),
    );

    let folder_group = app.group == crate::app::Group::Folder && vis.path.is_some();
    let arrow = Rect::from_min_size(
        Pos2::new(rect.min.x + 4.0, rect.center().y - 14.0),
        Vec2::new(28.0, 28.0),
    );
    let aresp = ui.interact(arrow, egui::Id::new(("grp_arrow", &vis.key)), Sense::click());
    if aresp.hovered() { painter.rect_filled(arrow, 4.0, p.hover); }
    painter.text(
        arrow.center(), Align2::CENTER_CENTER,
        if vis.collapsed { "▶" } else { "▼" },
        FontId::proportional(12.0), p.text,
    );
    if aresp.clicked() {
        if vis.collapsed { app.group_collapsed.remove(&vis.key); }
        else { app.group_collapsed.insert(vis.key.clone()); }
    }

    let mut tx = arrow.max.x + 6.0;
    if folder_group {
        let _ = crate::icons::draw(painter, Pos2::new(tx + 9.0, rect.center().y), "folder", p.accent, 15.0);
        tx += 24.0;
    }
    let label_gal = painter.layout_no_wrap(vis.label.clone(), FontId::proportional(13.0), p.text);
    painter.text(
        Pos2::new(tx, rect.center().y), Align2::LEFT_CENTER,
        vis.label.clone(), FontId::proportional(13.0), p.text,
    );
    tx += label_gal.size().x + 8.0;
    painter.text(
        Pos2::new(tx, rect.center().y), Align2::LEFT_CENTER,
        format!("{}", vis.idxs.len()), FontId::proportional(11.0), p.weak,
    );

    if folder_group {
        if let Some(path) = &vis.path {
            let btn = Rect::from_min_size(
                Pos2::new(rect.max.x - 32.0, rect.center().y - 14.0),
                Vec2::new(28.0, 28.0),
            );
            let bresp = ui.interact(btn, egui::Id::new(("grp_open", &vis.key)), Sense::click());
            if bresp.hovered() { painter.rect_filled(btn, 4.0, p.hover); }
            let _ = crate::icons::draw(painter, btn.center() - Vec2::new(2.0, 0.0), "folder", p.accent, 14.0);
            let c = btn.center();
            painter.line_segment([c + Vec2::new(3.0, -3.0), c + Vec2::new(7.0, 1.0)], Stroke::new(1.4_f32, p.accent));
            painter.line_segment([c + Vec2::new(3.0, 3.0), c + Vec2::new(7.0, 1.0)], Stroke::new(1.4_f32, p.accent));
            painter.line_segment([c + Vec2::new(4.5, 1.0), c + Vec2::new(8.5, 1.0)], Stroke::new(1.4_f32, p.accent));
            let clicked = bresp.clicked();
            bresp.on_hover_text("在資源管理器開啟");
            if clicked { acts.push(Act::AlbumOpenInManager(path.clone())); }
        }
    }
}

/// 網格視圖：整段照 YiziView 的增強型圖像網格（`src/components/ImageGrid.jsx`）。
/// - 欄數：CSS `repeat(auto-fill, minmax(--grid-item-size, 1fr))` → 先由最小邊長算出欄數，
///   剩下的寬度平均分給每一欄，所以每格等寬、整列剛好鋪滿（不是固定欄寬再留空）。
/// - 間距：Tailwind `gap-4` ＝ 16px（網格自己的 grid_gap）。
/// - 格比例：`aspect-ratio`（網格自己的 wall_ratio）。
/// - 卡片：圓角 8、`overflow:hidden`、2px 邊框（平常透明／滑過淺框／選中藍框＋外光）。
/// - 檔名：只有滑過時在卡片底部浮出（黑 60% 帶、12px 白字）。
/// - Ctrl＋滾輪：改網格自己的 grid_size（100～600）。
fn grid(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, cards: bool, plain: bool) {
    if ui.rect_contains_pointer(ui.max_rect()) {
        let (ctrl, dy) = ui.input(|i| (i.modifiers.ctrl, i.raw_scroll_delta.y));
        if ctrl && dy.abs() > 0.5 {
            let step = if dy > 0.0 { 16.0 } else { -16.0 };
            app.cfg.grid_size = (app.cfg.grid_size + step).clamp(100.0, 600.0);
            app.mark_cfg_dirty();
        }
    }
    // 網格自己的間距（三個視圖各有一套：網格 grid_gap／自適應 fit_gap／瀑布流 thumb_gap）
    // 普通視圖（照 LightCraft 的正方形格狀檢視）：圓角／陰影／間距一律不吃設定，
    // 固定 12px 間距、12px 容器留白、正方形格子，設定面板也不顯示那幾顆鈕。
    let (gap, target, pad, plain_rh) = if plain {
        // 普通視圖：格寬＝thumb_size，間距吃功能區那條「間距」滑桿（thumb_gap），
        // 容器留白跟著間距走（至少 6px），滑桿拉到 0 才是完全貼齊。
        // 以前這裡寫死 1px 間距＋4px 留白，滑桿怎麼拉都沒反應（使用者說的「有陰影、沒有間距」）。
        let g = app.cfg.thumb_gap.clamp(0.0, 48.0);
        (g, app.cfg.thumb_size.clamp(96.0, 320.0), (g * 0.5).max(6.0), 1.0f32)
    } else {
        (app.cfg.grid_gap.clamp(0.0, 48.0), app.cfg.grid_size.clamp(100.0, 600.0), 16.0f32, -1.0f32)
    };
    let avail = (ui.available_width() - pad * 2.0).max(60.0);
    let cols = (((avail + gap) / (target + gap)).floor() as usize).max(1);
    let cell_w = ((avail - gap * cols.saturating_sub(1) as f32) / cols as f32).max(40.0);
    let rh = if plain { plain_rh } else if cards { 1.0 } else { crate::ui::wall_ratio_hw(&app.cfg.wall_ratio) };
    let cell_h = (cell_w * rh).max(40.0);
    let groups = app.grouped();
    let dirs = app.tab().dirs.clone();
    // 同層目錄集合：資料夾磚取色時用來把相鄰色相拉開（根層規則）。
    let dir_refs: Vec<&std::path::Path> = dirs.iter().map(|p| p.as_path()).collect();
    let total_items: usize = groups.iter().map(|(_, v)| v.len()).sum();
    let mut total_h = pad + 4.0;
    if !dirs.is_empty() {
        total_h += ((dirs.len() + cols - 1) / cols) as f32 * (cell_h + gap);
        total_h += 8.0;
    }
    let mut vis: Vec<GroupVis> = Vec::new();
    for (gname, idxs) in groups.iter() {
        let path = group_path_for(app, idxs);
        let key = group_key_for(app, gname, &path);
        let collapsed = app.group_collapsed.contains(&key);
        let top = total_h;
        if !gname.is_empty() { total_h += 30.0; }
        let rows = if collapsed { 0 } else { (idxs.len() + cols - 1) / cols };
        total_h += rows as f32 * (cell_h + gap);
        vis.push(GroupVis {
            label: gname.clone(), key, path, idxs: idxs.clone(),
            top, bottom: total_h, collapsed,
        });
    }
    if total_items == 0 && dirs.is_empty() {
        let c = ui.available_rect_before_wrap().center() - Vec2::new(0.0, 40.0);
        let kw_loading = app.kw_loading && matches!(&app.tab().source, crate::app::Source::Keyword(_));
        paint_empty_hint(ui, p, c, &app.tab().source, kw_loading);
        if matches!(app.tab().source, crate::app::Source::Folder(_)) {
            ui.painter().text(c + Vec2::new(0.0, 46.0), Align2::CENTER_CENTER,
                "左側「資料夾」可按 ＋ 加入資料夾", FontId::proportional(12.0), p.weak);
        }
        return;
    }
    scroll_viewport(ui, Axis::V, "main_grid", ScrollOpts::default(), |ui, vp| {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("grid_scroll_y"), vp.min.y));
            ui.set_min_height(total_h);
            let origin = ui.min_rect().min;
            let vp_top = vp.min.y - 60.0;
            let vp_bot = vp.max.y + 60.0;
            let y = pad;
            let mut fcells: Vec<ExpCell> = Vec::new();
            for d in dirs.iter() {
                fcells.push(ExpCell::Dir(d.clone()));
                if app.cfg.expand_folders && app.expand_is_open(d) {
                    for it in app.expand_get(d) { fcells.push(ExpCell::Nested(it)); }
                }
            }
            if !fcells.is_empty() {
                let frows = (fcells.len() + cols - 1) / cols;
                for ri in 0..frows {
                    let row_y = y + ri as f32 * (cell_h + gap);
                    if row_y + cell_h < vp_top || row_y > vp_bot { continue; }
                    for ci in 0..cols {
                        let k = ri * cols + ci;
                        if k >= fcells.len() { break; }
                        let x = pad + ci as f32 * (cell_w + gap);
                        let rect = Rect::from_min_size(Pos2::new(origin.x + x, origin.y + row_y), Vec2::new(cell_w, cell_h));
                        match &fcells[k] {
                            ExpCell::Dir(dpath) => yizi_folder_card(ui, app, p, acts, dpath, &dir_refs, rect),
                            ExpCell::Nested(it) => {
                                if plain { plain_sq_cell(ui, app, p, acts, it, &it.path.clone(), rect) }
                                else { yizi_cell(ui, app, p, acts, it, &it.path.clone(), rect) }
                            }
                            ExpCell::Pic(_) => {}
                        }
                    }
                }
            }
            for g in &vis {
                if g.collapsed { continue; }
                let rows = (g.idxs.len() + cols - 1) / cols;
                for ri in 0..rows {
                    let row_y = g.top + 30.0 + ri as f32 * (cell_h + gap);
                    if row_y + cell_h < vp_top || row_y > vp_bot { continue; }
                    for ci in 0..cols {
                        let k = ri * cols + ci;
                        if k >= g.idxs.len() { break; }
                        let idx = g.idxs[k];
                        let it = app.tab().items[idx].clone();
                        let path = it.path.clone();
                        let x = pad + ci as f32 * (cell_w + gap);
                        let rect = Rect::from_min_size(Pos2::new(origin.x + x, origin.y + row_y), Vec2::new(cell_w, cell_h));
                        if plain { plain_sq_cell(ui, app, p, acts, &it, &path, rect); }
                        else { yizi_cell(ui, app, p, acts, &it, &path, rect); }
                    }
                }
            }
            let sticky_key = vis.iter()
                .find(|g| !g.label.is_empty() && g.top <= vp.min.y && g.bottom > vp.min.y)
                .map(|g| g.key.clone());
            for g in &vis {
                if g.label.is_empty() { continue; }
                let is_sticky = sticky_key.as_ref() == Some(&g.key);
                let hy = if is_sticky { vp.min.y } else { g.top };
                let sticky_folder = is_sticky && app.group == crate::app::Group::Folder && g.path.is_some();
                let h = if sticky_folder { 37.0 } else { 30.0 };
                if hy + h < vp.min.y - 40.0 || hy > vp.max.y + 40.0 { continue; }
                let hrect = Rect::from_min_size(
                    Pos2::new(origin.x + pad, origin.y + hy),
                    Vec2::new(cell_w * cols as f32 + gap * (cols as f32 - 1.0), h),
                );
                group_header_row(ui, app, p, acts, g, hrect);
            }
        });
    // YiziView 的浮動底欄：貼在網格底部中央，五顆格比例按鈕（僅瀏覽葉，不進 keyword/plain 格）。
    if !plain { yiziview_dock(ui, app, p); }
}

/// 只畫「框外那一圈」的落影：不透明貼邊塊自己蓋住內側，陰影分別 clip 到框外四條帶子，
/// 內側一個像素都不碰。四帶漸沿用 Pulse 的 key 核（σ8/下移6/0.16）＋ ambient 核（σ1/下移0.5/0.10）。
fn frame_outline_shadow(painter: &egui::Painter, inner: egui::Rect, radius: f32) {
    if inner.width() <= 0.0 || inner.height() <= 0.0 { return; }
    let m = crate::theme::PULSE_SHADOW_MARGIN;
    let strips = [
        egui::Rect::from_min_max(egui::pos2(inner.left() - m, inner.top() - m), egui::pos2(inner.right() + m, inner.top())),
        egui::Rect::from_min_max(egui::pos2(inner.left() - m, inner.bottom()), egui::pos2(inner.right() + m, inner.bottom() + m)),
        egui::Rect::from_min_max(egui::pos2(inner.left() - m, inner.top()), egui::pos2(inner.left(), inner.bottom())),
        egui::Rect::from_min_max(egui::pos2(inner.right(), inner.top()), egui::pos2(inner.right() + m, inner.bottom())),
    ];
    for s in strips {
        let clip = painter.clip_rect().intersect(s);
        if clip.width() <= 0.0 || clip.height() <= 0.0 { continue; }
        let sp = painter.with_clip_rect(clip);
        crate::theme::css_box_shadow(&sp, inner, radius, 16.0, crate::theme::PULSE_KEY_DROP, crate::theme::PULSE_KEY_ALPHA);
        crate::theme::css_box_shadow(&sp, inner, radius, 2.0, crate::theme::PULSE_AMBIENT_DROP, crate::theme::PULSE_AMBIENT_ALPHA);
    }
}

/// YiziView 的浮動底欄：五顆格比例按鈕，貼在網格底部中央。
/// 面板走不透明底色＋框外陰影（陰影不碰內側），避免半透明底／擴散陰影在壁紙上留一條殘帶。
fn yiziview_dock(ui: &mut Ui, app: &mut App, p: &Pal) {
    let area = ui.max_rect();
    if area.height() < 120.0 { return; }
    let ratios: [(&str, f32); 5] = [("9:16", 0.5625), ("3:4", 0.75), ("1:1", 1.0), ("4:3", 1.3333), ("16:9", 1.7778)];
    let btn = 30.0f32; let bgap = 6.0f32; let pad = 8.0;
    let w = btn * 5.0 + bgap * 4.0 + pad * 2.0;
    let h = 44.0f32;
    // 避讓底部 kw3 關鍵字條（收起態 40px／展開態 240px／全高），膠囊整枚落在縮圖區，不壓工具條。
    let reserve = if false && app.kw3_open && !app.home && ribbon_tab(app) != "fav" {
        let tall = app.pane_rect.height() * 0.70;
        match app.kw3_h { 0 => 40.0, 1 => 240.0, _ => tall.max(240.0) }
    } else { 0.0 };
    let r = Rect::from_min_size(Pos2::new(area.center().x - w * 0.5, area.max.y - reserve - 10.0 - h), Vec2::new(w, h));
    let painter = ui.painter();
    frame_outline_shadow(painter, r, h * 0.5);
    // 不透明面板底（與抽屜面板同色），壓在壁紙／漸層上不會透出底下舊底。
    painter.rect_filled(r, h * 0.5, p.panel);
    painter.rect_stroke(r, h * 0.5, Stroke::new(1.0_f32, p.border));
    let mut x = r.min.x + pad;
    for (key, ar) in ratios.iter() {
        let br = Rect::from_min_size(Pos2::new(x, r.center().y - btn * 0.5), Vec2::new(btn, btn));
        let resp = ui.interact(br, egui::Id::new(("yzratio", key)), Sense::click());
        let on = app.cfg.wall_ratio == *key;
        let hv = ui.ctx().animate_bool_with_time(egui::Id::new(("yzratiohv", key)), resp.hovered(), 0.10);
        if on {
            painter.rect_filled(br.shrink(2.0), 6.0, p.hover);
        } else if hv > 0.02 {
            painter.rect_filled(br.shrink(2.0), 6.0, p.hover.gamma_multiply(0.4 + 0.6 * hv));
        }
        let maxw = 17.0f32; let maxh = 17.0f32;
        let (iw, ih) = if *ar >= 1.0 { (maxw, (maxw / ar).max(7.0)) } else { ((maxh * ar).max(7.0), maxh) };
        let ir = Rect::from_center_size(br.center(), Vec2::new(iw, ih));
        let col = if on { p.text } else { p.weak };
        painter.rect_stroke(ir, 3.0, Stroke::new(if on { 2.0 } else { 1.6_f32 }, col));
        if resp.clicked() {
            app.cfg.wall_ratio = key.to_string();
            app.mark_cfg_dirty();
        }
        x += btn + bgap;
    }
}

/// 網格的資料夾卡：照 YiziView 的 header card——透明底、內縮虛線框、中央圓形資料夾圖示＋置中名稱。
fn yizi_folder_card(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, path: &std::path::PathBuf, siblings: &[&std::path::Path], rect: Rect) {
    let resp = ui.interact(rect, egui::Id::new(("yzdir", path)), Sense::click_and_drag());
    if resp.drag_started() {
        // 批量：Ctrl/Shift 選中的資料夾一次拖走；沒多選才拖單一資料夾。
        let mut list = app.dir_sel_multi.clone();
        if !list.contains(path) {
            list = vec![path.clone()];
            app.dir_sel_multi.clear();
            app.dir_sel_multi.push(path.clone());
        }
        app.drag_dir = Some(path.clone());
        app.drag_files = Some(list);
        app.sel.clear();
        app.tab_state.dir_sel = Some(path.clone());
    }
    let sel = app.tab_state.dir_sel.as_ref() == Some(path) || app.dir_sel_multi.contains(path);
    let hv = ui.ctx().animate_bool_with_time(egui::Id::new(("yzdirhv", path)), resp.hovered(), 0.12);
    // 內縮 4px 的虛線框（`inset-[4px] border-2 border-dashed`）
    let inner = rect.shrink(4.0);
    let dcol = if sel { p.accent.gamma_multiply(0.55) } else { crate::theme::frame_line(p).gamma_multiply(0.45 + 0.25 * hv) };
    dashed_rect(ui.painter(), inner, 4.0, dcol, 2.0);
    // 中央資料夾圖標：山巒風景卡（使用者定案，所有資料夾／收藏夾一律此效果）。
    let rgb = crate::ui::ficon_dir_rgb(path, siblings);
    let fw = (rect.width() * 0.62).clamp(56.0, 230.0);
    let fh = (fw * 0.72).min(rect.height() * 0.55);
    let fc = Pos2::new(rect.center().x, rect.center().y - rect.height() * 0.04);
    let folder = Rect::from_center_size(fc, Vec2::new(fw, fh));
    crate::ui::ficon_scene_icon(ui.painter(), folder, rgb, false);
    // 名稱：大寫、置中、可折行
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = app.trad_name(&name).to_uppercase();
    let g = ui.painter().layout(name.clone(), FontId::proportional(12.0), p.weak, rect.width() - 28.0);
    ui.painter().galley(Pos2::new(rect.center().x - g.size().x * 0.5, folder.max.y + 10.0), g, p.weak);
    app.dir_rects.push((path.clone(), rect));
    // 使用者定案：資料夾單擊＝只選中，雙擊才打開（與檔案總管一致）。
    // egui 在拖曳起手後不會回 clicked()，所以不影響拖曳移動。
    if resp.clicked() {
        let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if add {
            if let Some(pos) = app.dir_sel_multi.iter().position(|x| x == path) {
                app.dir_sel_multi.remove(pos);
            } else {
                app.dir_sel_multi.push(path.clone());
            }
        } else {
            app.dir_sel_multi.clear();
        }
        app.tab_state.dir_sel = Some(path.clone());
        app.sel.clear();
        app.focus = None;
    }
    if resp.double_clicked() {
        app.dir_sel_multi.clear();
        app.tab_state.dir_sel = Some(path.clone());
        app.sel.clear();
        app.focus = None;
        acts.push(Act::Open(Source::Folder(path.clone())));
    }
    if resp.secondary_clicked() {
        let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        acts.push(Act::OpenDirCtx(path.clone(), pos));
    }
}

/// 虛線圓角矩形（egui 沒有內建 dashed stroke，照 CSS `border-dashed` 的節奏自己切段）
fn dashed_rect(painter: &egui::Painter, r: Rect, rad: f32, col: Color32, w: f32) {
    let dash = 6.0f32; let gapd = 4.0f32;
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for i in 0..4 {
        let a = corners[i]; let b = corners[(i + 1) % 4];
        let vec = b - a; let len = vec.length();
        if len < 1.0 { continue; }
        let dir = vec / len;
        let mut t = rad.min(len * 0.5);
        while t < len - rad.min(len * 0.5) {
            let s0 = t; let s1 = (t + dash).min(len);
            painter.line_segment([a + dir * s0, a + dir * s1], Stroke::new(w, col));
            t = s1 + gapd;
        }
    }
}

/// 普通視圖的一格：ACDSee 的方格檢視——
/// 整格底色＋四周 1px 虛線、照片完整顯示並帶柔和投影、照片下方一條虛線隔開檔名，
/// 檔名在虛線下方居中；關鍵字標籤自動找空白帶：豎圖放左右兩側、橫圖放上下兩邊，
/// 盡量不壓在照片畫面上。
fn plain_sq_cell(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, it: &Item, path: &std::path::PathBuf, rect: Rect) {
    let resp = ui.interact(rect, egui::Id::new(("plsq", path)), Sense::click_and_drag());

    app.thumb_rects.push((path.clone(), rect));
    if resp.drag_started() || (resp.is_pointer_button_down_on() && app.drag_files.is_none()) {
        let mut list: Vec<PathBuf> = app.sel.iter().cloned().collect();
        if !list.contains(path) {
            list = vec![path.clone()];
            app.sel.clear();
            app.sel.insert(path.clone());
            app.focus = Some(path.clone());
        }
        app.drag_files = Some(list);
        let _ = app.begin_manual_drag(path);
    }
    let selected = app.sel.contains(path) || app.focus.as_ref() == Some(path);
    let _hovered = resp.hovered();
    let line = crate::theme::frame_line(p).gamma_multiply(0.55);
    // 整格底色（直角）＋四面虛線：相鄰格共用細線，整個縮圖區看起來像一張虛線網格紙
    ui.painter().rect_filled(rect, 0.0, p.card);
    // v30.252：滑過時「格子底下的網底」浮出這張照片自己的色調（照 ArtCraft Launcher 的 hover wash）。
    // 色值走 tradcolor 的傳統色，照片最後才貼上去，所以圖片本身不會被染色，
    // 只有格子底色（照片四周留白＋下方檔名帶）會被淡淡染上這張照片的色。
    let hvz = ui.ctx().animate_bool_with_time(egui::Id::new(("sqz", path)), resp.hovered(), 0.12);
    let name_h = 20.0f32;
    let divider_y = rect.max.y - name_h;
    let tone = photo_tone(app, path, hvz);
    if let Some(t) = tone {
        let k = hvz.clamp(0.0, 1.0);
        ui.painter().rect_filled(rect, 0.0, crate::theme::mix(p.card, t, 0.13 * k));
        let band = Rect::from_min_max(Pos2::new(rect.min.x, divider_y), rect.max);
        ui.painter().rect_filled(band, 0.0, crate::theme::mix(p.card, t, 0.26 * k));
        // 同 ArtCraft Launcher 卡片頂端那條：滑過時從左上角沿著格子頂沿往右擦出一條 2px 色條，
        // 滑出再照原路收回（寬度＝格寬 * 動畫進度），顏色就是這張照片的傳統色。
        if k > 0.02 {
            let x0 = rect.min.x + 4.0;
            let w = ((rect.width() - 8.0) * k).max(1.0);
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(x0, rect.min.y + 1.0), Vec2::new(w, 3.5)), 0.0, t);
        }
    }
    dashed_rect(ui.painter(), rect, 0.0, line, 1.0);
    // 版面：上方照片區（內縮 10）／中間留給關鍵字的空白帶／下方檔名列（name_h／divider_y 見上）
    let img_area = Rect::from_min_max(
        Pos2::new(rect.min.x + 10.0, rect.min.y + 10.0),
        Pos2::new((rect.max.x - 10.0).max(rect.min.x + 20.0), (divider_y - 2.0).max(rect.min.y + 24.0)),
    );
    // 先量一下這張照片最寬的那枚標籤有多寬：豎版要據此在右邊留一條空白帶，
    // 讓標籤「右對齊框線」又不壓在照片上（以前是直接壓上去、甚至被格子裁掉半截）。
    let kw_w: f32 = if app.cfg.kw_other {
        let all = kws_of(app, it);
        let ks = kw_leaves(&all, &app.kw_parent_set);
        let font = egui::FontId::new(12.0, egui::FontFamily::Name("pixel".into()));
        ks.iter().map(|k| {
            let name = crate::opencc::to_traditional(k);
            let label = if name.chars().count() > 8 {
                let t: String = name.chars().take(7).collect();
                format!("{}…", t)
            } else { name };
            ui.painter().layout_no_wrap(label, font.clone(), p.text).size().x + 10.0
        }).fold(0.0f32, f32::max)
    } else { 0.0 };
    let mut photo_rect = img_area;
    if let Some(t) = app.thumbs.get(path) {
        let sz = t.tex.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 {
            // 完整顯示（不裁切）。照片一律居中；只有豎版會在最右邊讓出一條標籤帶
            let portrait = sz.y > sz.x + 0.5;
            let mut area = img_area;
            if portrait && kw_w > 0.5 {
                let g = (kw_w + 2.0).min(img_area.width() * 0.45);
                area.max.x = (area.max.x - g).max(area.min.x + 20.0);
            }
            let sc = (area.width() / sz.x).min(area.height() / sz.y).max(0.01);
            let w = (sz.x * sc).min(area.width());
            let h = (sz.y * sc).min(area.height());
            photo_rect = Rect::from_center_size(area.center(), Vec2::new(w, h));
            // 照片投影：三層黑色矩形往下偏移，做出「紙片浮起來」的立體感。
            // 強度吃「圖片陰影」滑桿（0＝不畫，30＝最深），只影響普通視圖
            let sh = app.cfg.plain_shadow.clamp(0.0, SHADOW_MAX);
            if sh > 0.5 {
                let k = sh / 12.0;
                // 投影一律不許越過格子邊框：可用的外擴量＝照片到格線的空白（再留 0.5px）
                let room = (photo_rect.min.x - rect.min.x)
                    .min(photo_rect.min.y - rect.min.y)
                    .min(rect.max.x - photo_rect.max.x)
                    .min((divider_y - photo_rect.max.y).max(0.0))
                    .max(0.0) - 0.5;
                for (grow, alpha, drop) in [(7.0f32, 9.0f32, 4.0f32), (4.0f32, 13.0f32, 3.0f32), (1.5f32, 17.0f32, 2.0f32)] {
                    let a = (alpha * k).clamp(0.0, 64.0) as u8;
                    let g2 = (grow * k).min(room.max(0.0));
                    let d2 = (drop * k).min(room.max(0.0));
                    if g2 <= 0.0 && d2 <= 0.0 { continue; }
                    ui.painter().rect_filled(photo_rect.expand(g2).translate(Vec2::new(0.0, d2)), 0.0,
                                             Color32::from_black_alpha(a));
                }
            }
            paint_img_round(ui.painter(), photo_rect, t.tex.id(), 0.0, Color32::WHITE);
        }
    } else {
        app.want_thumb(path, &it.ext, 480, it.meta.as_ref().map(|m| m.orientation).unwrap_or(1));
    }
    // 照片與檔名之間的虛線：貫穿整格
    let dy = divider_y;
    let mut x = rect.min.x + 4.0;
    while x < rect.max.x - 4.0 {
        let x2 = (x + 4.0).min(rect.max.x - 4.0);
        ui.painter().line_segment([Pos2::new(x, dy), Pos2::new(x2, dy)], Stroke::new(1.0_f32, line));
        x += 8.0;
    }
    // v30.252：這條「檔名／關鍵字」分隔線也跟著長色條——但方向相反：從右往左擦。
    // 頂沿那條（照片上方）由左往右、這條由右往左，兩條對開，看起來像整格被「框」起來。
    if let Some(t) = tone {
        let k = hvz.clamp(0.0, 1.0);
        if k > 0.02 {
            let x0 = rect.min.x + 4.0;
            let x1 = rect.max.x - 4.0;
            let w = ((x1 - x0) * k).max(1.0).min(x1 - x0);
            if w > 1.0 {
                ui.painter().rect_filled(
                    Rect::from_min_max(Pos2::new(x1 - w, dy - 1.0), Pos2::new(x1, dy + 1.0)), 0.0, t);
            }
        }
    }
    if app.cfg.plain_names {
        let name = app.trad_name(&it.name);
        let tw = (rect.width() - 12.0).max(20.0);
        // v30.252：普通視圖的檔名一律「整串顯示」，不截成「…」。
        // 以前用 fit_text 硬截在格寬內，檔名尾巴（副檔名、序號、版本）全部被吃掉；
        // 現在改成「先量真寬度，塞不下就一階一階縮字級」，最小 7px，再不行就讓它滿格排——
        // 格子寬度是固定的，縮字級才不會像截字那樣把資訊直接弄丟。
        let mut size = 11.5f32;
        loop {
            let w = ui.painter()
                .layout_no_wrap(name.clone(), FontId::proportional(size), p.text).size().x;
            if w <= tw || size <= 7.0 { break; }
            size -= 0.5;
        }
        ui.painter().text(Pos2::new(rect.center().x, dy + name_h * 0.5), Align2::CENTER_CENTER,
            name, FontId::proportional(size), p.text);
    }
    // 關鍵字：自動挑空白帶——豎圖優先左右兩側、橫圖優先上下兩邊，都不夠才退回照片右上
    if app.cfg.kw_other {
        let kws_all: Vec<String> = kws_of(app, it);
        let mut ks = kw_leaves(&kws_all, &app.kw_parent_set);
        if !ks.is_empty() {
            let pal = app.thumbs.get(path).map(|t| t.pal.clone()).unwrap_or_default();
            ks.sort_by(|a, b| app.counts.get(b).copied().unwrap_or(0)
                .cmp(&app.counts.get(a).copied().unwrap_or(0))
                .then_with(|| a.cmp(b)));
            // 標籤位置：追蹤（自己找空白帶）／預設（舊排版、貼最右側格線），兩態都保留
            if !app.cfg.plain_kw_track {
                let cell_area = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, divider_y));
                kw_bars(ui.painter(), &ks, &pal, cell_area, p.accent, p.card, p.text, 0);
            } else {
            // 追蹤：豎版跟平常一樣貼右邊、跟右側框線對齊（縱向由上往下堆，容量不足就自動減枚）；
            // 橫版貼照片下方、靠左框線起排、固定 12px 間距，最多 4 枚。
            let portrait = photo_rect.height() > photo_rect.width() + 1.0;
            if portrait {
                let band = Rect::from_min_max(
                    Pos2::new(photo_rect.max.x, img_area.min.y),
                    Pos2::new(rect.max.x, (divider_y - 2.0).max(img_area.min.y)),
                );
                kw_bars(ui.painter(), &ks, &pal, band, p.accent, p.card, p.text, 4);
            } else {
                if ks.len() > 4 { ks.truncate(4); }
                let band = Rect::from_min_max(
                    Pos2::new(rect.min.x, rect.min.y + 2.0),
                    Pos2::new(rect.max.x, divider_y - 1.0),
                );
                kw_bars(ui.painter(), &ks, &pal, band, p.accent, p.card, p.text, 5);
            }
            }
        }
    }
    // 選中＝照片外圍 1.5px 強調色細環
    if selected {
        ui.painter().rect_stroke(photo_rect.expand(1.0), 0.0, Stroke::new(1.5_f32, p.accent));
    }
    if resp.clicked() {
        // 慢速雙擊檔名帶（虛線下方那 20px）＝就地改名；間隔太短就照舊＝開啟
        let now = ui.input(|i| i.time);
        let in_name = ui.input(|i| i.pointer.interact_pos())
            .map(|q| q.y >= divider_y && q.y <= rect.max.y + 1.0).unwrap_or(false);
        if app.slow_rename_click(path.as_path(), now, in_name) {
            app.last_click = None;
            acts.push(Act::BeginRename(path.clone()));
            return;
        }
        push_select(app, acts, ui, &path);
        if app.click_is_double(path, now) { app.last_click = None; acts.push(Act::OpenFull(path.clone())); }
    }
    if resp.double_clicked() {
        app.last_click = None;
        acts.push(Act::OpenFull(path.clone()));
    }
    if resp.secondary_clicked() {
        let fpos = ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        acts.push(Act::OpenCtx(fpos));
    }
}

/// 網格的一格：照 YiziView 的圖卡（`ImageGrid.jsx` 的 `image-card`＋`Thumbnail`）。
fn yizi_cell(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, it: &Item, path: &std::path::PathBuf, rect: Rect) {
    let resp = ui.interact(rect, egui::Id::new(("yzcell", path)), Sense::click_and_drag());
    app.thumb_rects.push((path.clone(), rect));
    if resp.drag_started() || (resp.is_pointer_button_down_on() && app.drag_files.is_none()) {
        let mut list: Vec<PathBuf> = app.sel.iter().cloned().collect();
        if !list.contains(path) {
            list = vec![path.clone()];
            app.sel.clear();
            app.sel.insert(path.clone());
            app.focus = Some(path.clone());
        }
        app.drag_files = Some(list);
        let _ = app.begin_manual_drag(path);
    }
    let selected = app.sel.contains(path) || app.focus.as_ref() == Some(path);
    let hv = ui.ctx().animate_bool_with_time(egui::Id::new(("yzv", path)), resp.hovered(), 0.12);
    // 圓角跟其他視圖共用同一個「圓角」設定；陰影也吃同一個「陰影」設定（網格不再固定無影）
    let rad = app.cfg.thumb_radius.clamp(0.0, 30.0);
    let gapx = app.cfg.grid_gap.clamp(0.0, 48.0);
    // 標題要「畫在畫框外面」：畫框（卡）本體先讓掉底部那條，
    // 卡＝照片那塊矩形，標題落在卡外的空白帶上，不會被框線圈在裡面。
    let cap_hh = cap_h(app);
    let img_area = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, (rect.max.y - cap_hh).max(rect.min.y + 20.0)));
    fx_shadow_fit(ui.painter(), app, img_area, rad, gapx);
    // 卡底（YiziView `bg-neutral-800` → 亮色主題的白卡）
    ui.painter().rect_filled(img_area, rad, p.card);
    // 圖片：`object-fit: cover`（YiziView 的 settings_thumb_fit 預設 cover），
    // 滑過時照 `group-hover:scale-105` 放大 5%（超出卡片的邊由 clip 切掉，卡片圓角不受影響）
    if let Some(t) = app.thumbs.get(path) {
        let sz = t.tex.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 {
            let asp = (sz.x / sz.y).clamp(0.05, 20.0);
            let zoom = 1.0 + 0.05 * hv;
            paint_img_cover_zoom(ui.painter(), img_area, t.tex.id(), rad, Color32::WHITE, asp, (0.5, 0.5), zoom);
        }
    } else {
        let need = (app.cfg.grid_size * 2.0).clamp(320.0, 1200.0) as u32;
        app.want_thumb(path, &it.ext, need, it.meta.as_ref().map(|m| m.orientation).unwrap_or(1));
    }
    // 關鍵字標籤：跟其他檢視同一套（照片自己的調色盤實色小籤、貼右上角往下堆疊）。
    // 不論照片是 cover 裁切還是等比顯示，標籤都貼在「格子」右上角，不會被裁掉。
    if app.cfg.kw_grid {
        let kws_all: Vec<String> = kws_of(app, it);
        let mut ks = kw_leaves(&kws_all, &app.kw_parent_set);
        if !ks.is_empty() {
            let pal = app.thumbs.get(path).map(|t| t.pal.clone()).unwrap_or_default();
            ks.sort_by(|a, b| app.counts.get(b).copied().unwrap_or(0)
                .cmp(&app.counts.get(a).copied().unwrap_or(0))
                .then_with(|| a.cmp(b)));
            kw_bars(ui.painter(), &ks, &pal, img_area, p.accent, p.card, p.text, 0);
        }
    }
    // 邊框：YiziView `border-2`——平常透明、滑過淺框、選中藍框再加一圈 2px 光
    let bw = 2.0f32;
    if selected {
        ui.painter().rect_stroke(img_area.shrink(bw * 0.5), rad, Stroke::new(bw, p.accent));
        ui.painter().rect_stroke(img_area.expand(2.0), rad + 2.0, Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(
            p.accent.r(), p.accent.g(), p.accent.b(), 76)));
    } else if hv > 0.02 {
        ui.painter().rect_stroke(img_area.shrink(bw * 0.5), rad, Stroke::new(bw, crate::theme::frame_line_strong(p).gamma_multiply(hv))); 
    }
    // 檔名：固定在照片下方的說明帶（不再用滑過才浮出的黑帶壓圖）
    if cap_hh > 0.0 {
        draw_cap(ui, app, p, it, Rect::from_min_max(Pos2::new(rect.min.x, img_area.max.y), rect.max), selected);
    }
    if resp.clicked() {
        // 慢速雙擊說明帶＝就地改名（跟普通視圖同一套檔案總管手感；沒有檔名帶就不啟用）
        let now = ui.input(|i| i.time);
        let in_name = cap_hh > 0.0 && ui.input(|i| i.pointer.interact_pos())
            .map(|q| q.y >= img_area.max.y && q.y <= rect.max.y + 1.0).unwrap_or(false);
        if app.slow_rename_click(path.as_path(), now, in_name) {
            app.last_click = None;
            acts.push(Act::BeginRename(path.clone()));
            return;
        }
        push_select(app, acts, ui, &path);
        if app.click_is_double(path, now) { app.last_click = None; acts.push(Act::OpenFull(path.clone())); }
    }
    if resp.double_clicked() {
        app.last_click = None;
        acts.push(Act::OpenFull(path.clone()));
    }
    if resp.secondary_clicked() {
        let fpos = ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        acts.push(Act::OpenCtx(fpos));
    }
}

// ───────────── 縮圖牆（照 Ashampoo Photo Commander 的縮圖顯示）─────────────
// 只照它的「縮圖本身」：正方形貼圖、1px 細邊、右上角一顆小方塊，
// 不寫檔名、圖與圖之間只留 5px 細縫，一列排滿整個寬度。
// （它的群組標頭收合、滑過彈大預覽、右下縮圖滑桿這次不做。）
/// 檔案顯示區的一格：資料夾、展開後排进来的图片、或普通图片
#[derive(Clone)]
enum ExpCell { Dir(PathBuf), Nested(Item), Pic(usize) }

#[cfg(test)]
/// 縮圖牆裡的資料夾格：跟圖片一樣是正方形，只是內容換成資料夾圖示＋名字。
/// 資料夾磚預覽：掃這一層前 4 張圖（掃一次就快取，避免每幀打磁碟）
fn folder_preview_set(app: &mut App, dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    if let Some(v) = app.dir_prev.get(dir) { return v.clone(); }
    let mut out: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        // v29.20：只掃前 400 筆。資料夾磚的預覽是在 UI 執行緒上同步讀的，
        // 碰上「C:\Windows」或整顆碟根目錄那種幾千筆的資料夾，原本會把這一幀卡住，
        // 使用者看到的就是縮圖一直空白、滾輪也不動。
        for e in rd.flatten().take(400) {
            if out.len() >= 4 { break; }
            let pa = e.path();
            if pa.is_file() {
                if let Some(ext) = pa.extension().and_then(|s| s.to_str()) {
                    if crate::model::is_img_ext(ext) { out.push(pa); }
                }
            }
        }
    }
    app.dir_prev.insert(dir.to_path_buf(), out.clone());
    out
}

/// 排進縮圖佇列（資料夾磚裡的小圖也走同一套快取）
fn ensure_thumb(app: &mut App, path: &std::path::Path, px: f32) {
    if app.thumbs.contains_key(path) { return; }
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("jpg").to_string();
    app.want_thumb(path, &ext, (px * 2.0).max(128.0) as u32, 1);
}

/// 資料夾磚：一律只畫山巒風景卡，名字寫在下面，選中／展開再加強調框。
/// 使用者定案：普通文件夾＝直角正方形、扁平；不再嵌任何子圖預覽（含 2×2 子照片），
/// 避免資料夾裡剛好有漸層圖時，舊預覽把山巒卡蓋掉。
/// 顏色照層級規則取日本傳統色板原色（根層相鄰色相拉開，子層跟父級色相），不改色板參數。
fn folder_tile_shape(ui: &mut Ui, app: &mut App, p: &Pal, area: Rect,
    dir: &std::path::Path, siblings: &[&std::path::Path], sel: bool) {
    app.dir_vis.insert(dir.to_path_buf());
    let rgb = crate::ui::ficon_dir_rgb(dir, siblings);
    let _ink = crate::ui::ficon_ink(rgb, false);
    // 山巒風景卡（使用者定案）：所有資料夾／收藏夾一律此效果，關鍵字例外。
    // 整顆磚就是單張卡＋資料夾標籤，不再疊 2×2 子圖預覽。
    crate::ui::ficon_scene_icon(ui.painter(), area, rgb, false);
    if sel { ui.painter().rect_stroke(area.expand(1.0), egui::Rounding::ZERO,
        Stroke::new(2.0_f32, p.accent)); }
}

fn wall_dir(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, path: &std::path::PathBuf,
    siblings: &[&std::path::Path], rect: Rect, exp_ui: bool) {
    let resp = ui.interact(rect, egui::Id::new(("walldir", path)), Sense::click_and_drag());
    if resp.drag_started() {
        // 批量：與網格資料夾卡共用 dir_sel_multi，一次拖走所有 Ctrl/Shift 選中的資料夾。
        let mut list = app.dir_sel_multi.clone();
        if !list.contains(path) {
            list = vec![path.clone()];
            app.dir_sel_multi.clear();
            app.dir_sel_multi.push(path.clone());
        }
        app.drag_dir = Some(path.clone());
        app.drag_files = Some(list);
    }
    let mut glyph_clicked = false;
    let sel = app.tab_state.dir_sel.as_ref() == Some(path) || app.dir_sel_multi.contains(path);
    let hv = resp.hovered();
    // 資料夾磚跟圖片卡同一套：亮色主題＝白卡＋細邊＋微陰影，深色主題才用卡片色
    let f_r = fx_radius_c(app, rect);
    let bg = if app.theme_light { Color32::WHITE } else { p.card };
    fx_shadow(ui.painter(), app, rect, f_r + 2.0);
    ui.painter().rect_filled(rect, f_r, bg);
    if hv || sel {
        ui.painter().rect_stroke(rect, f_r, Stroke::new(1.0_f32, if sel { p.accent } else { crate::theme::tint(crate::theme::frame_line(p), p.accent, 0.35) }));
    } else {
        ui.painter().rect_stroke(rect, f_r, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
    }
    // 資料夾磚＝金色資料夾＋2×2 子圖預覽（照使用者參考圖）
    let name_h = 20.0;
    let area = Rect::from_min_max(
        Pos2::new(rect.min.x + 6.0, rect.min.y + 5.0),
        Pos2::new(rect.max.x - 6.0, rect.max.y - name_h),
    );
    if area.width() > 10.0 && area.height() > 10.0 {
        folder_tile_shape(ui, app, p, area, path, siblings, sel && !exp_ui);
    }
    if exp_ui && app.cfg.expand_folders {
        glyph_clicked = expand_glyph(ui, app, p, path, rect.min + Vec2::new(2.0, 2.0));
    }
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let label = fit_text(&app.trad_name(&name), 11.0, rect.width() - 10.0);
    // 名字畫在卡片下緣內側，亮色主題用深字（原本黑底＋深字＝看不見）
    ui.painter().text(Pos2::new(rect.center().x, rect.max.y - 11.0), Align2::CENTER_CENTER, label,
        FontId::proportional(11.0), if app.theme_light { p.text } else { Color32::WHITE });
    // 使用者定案：資料夾單擊＝選中、雙擊才打開；展開箭頭點到時不觸發這兩種。
    if resp.clicked() && !glyph_clicked {
        let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if add {
            if let Some(pos) = app.dir_sel_multi.iter().position(|x| x == path) {
                app.dir_sel_multi.remove(pos);
            } else {
                app.dir_sel_multi.push(path.clone());
            }
        } else {
            app.dir_sel_multi.clear();
        }
        app.tab_state.dir_sel = Some(path.clone());
        app.sel.clear();
        app.focus = None;
    }
    if resp.double_clicked() && !glyph_clicked {
        app.dir_sel_multi.clear();
        app.tab_state.dir_sel = Some(path.clone());
        app.sel.clear();
        app.focus = None;
        acts.push(Act::Open(Source::Folder(path.clone())));
    }
    app.dir_rects.push((path.clone(), rect));
    if resp.secondary_clicked() {
        let pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        acts.push(Act::OpenDirCtx(path.clone(), pos));
    }
}

// ───────────── 自適應／瀑布流（同一套貼圖，只是排法不同）─────────────

/// 原圖長寬比（拿不到中繼資料時當 1:1，避免排版先跳一下）
/// 卡片的寬高比：優先用已解碼縮圖的真實像素（meta 的寬高常常是 0，
/// 之前一律退成 1.0，卡片就全變方的、圖被壓扁——這是「縮圖簡直不能看」的根）。
fn card_aspect(app: &App, path: &std::path::Path, it: &Item) -> f32 {
    if let Some(t) = app.thumbs.get(path) {
        let s = t.tex.size_vec2();
        if s.x > 1.0 && s.y > 1.0 { return (s.x / s.y).clamp(0.2, 5.0); }
    }
    let (w, h) = (it.width(), it.height());
    if w > 0 && h > 0 { return (w as f32 / h as f32).clamp(0.2, 5.0); }
    1.0
}

fn item_aspect(app: &App, idx: usize) -> f32 {
    let it = &app.tab().items[idx];
    // v30.183：排版用的比例必須跟「畫圖時用的比例」同一個來源，否則格子算 1.6:1、
    // 縮圖貼圖是 1.5:1，contain 進去左右各留一條白邊，看起來就是「間距調不小」。
    if let Some(t) = app.thumbs.get(&it.path) {
        let sz = t.tex.size_vec2();
        if sz.x > 0.5 && sz.y > 0.5 { return (sz.x / sz.y).clamp(0.25, 4.0); }
    }
    let (w, h) = (it.width(), it.height());
    if w > 0 && h > 0 { (w as f32 / h as f32).clamp(0.25, 4.0) }
    else {
        // v30.181：圖片尺寸還沒讀出來時，退回「縮圖貼圖」的實際比例。
        // 以前這裡固定回 1.0，格子被當成正方形，照片等比縮進去後上下各留一大片空白，
        // 看起來就是使用者說的「自適應邊距調不小、距離過大」。
        app.thumbs.get(&it.path).map(|t| {
            let sz = t.tex.size_vec2();
            if sz.x > 0.5 && sz.y > 0.5 { (sz.x / sz.y).clamp(0.25, 4.0) } else { 1.0 }
        }).unwrap_or(1.0)
    }
}

/// 自適應（justified rows）：照抄 LightCraft `panels/grid.rs::layout` 的作法——
/// 一直往一列裡塞照片，直到「整列等高填滿寬度之後的高度」掉到目標高度（base）以下才換列；
/// 於是每一列都恰好填滿可用寬度、列高各不相同，最後一列不再硬撐（維持目標高度），
/// 所以只剩一兩張時也不會被放大成巨圖。
fn justify_rows(asp: &[f32], avail: f32, base: f32, gap: f32) -> Vec<(usize, usize, f32)> {
    let mut out: Vec<(usize, usize, f32)> = Vec::new();
    let mut i = 0usize;
    while i < asp.len() {
        let mut sum = 0.0f32;
        let mut j = i;
        while j < asp.len() {
            sum += asp[j].max(0.05);
            let h = (avail - gap * (j - i) as f32) / sum;
            j += 1;
            if h <= base { break; }
        }
        let row_h = (avail - gap * (j - i - 1) as f32) / sum.max(0.05);
        // 最後一列（或這一列已經比目標矮）就照算出來的高度，不拉滿
        let h = if j < asp.len() || row_h <= base { row_h } else { base };
        out.push((i, j - i, h.max(24.0)));
        i = j;
    }
    out
}

fn fitview(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // Ctrl＋滾輪＝縮圖放大／縮小（跟網格、圖片牆同一套）
    if ui.rect_contains_pointer(ui.max_rect()) {
        let (ctrl, dy) = ui.input(|i| (i.modifiers.ctrl, i.raw_scroll_delta.y));
        if ctrl && dy.abs() > 0.5 {
            let step = if dy > 0.0 { 16.0 } else { -16.0 };
            app.cfg.thumb_size = (app.cfg.thumb_size + step).clamp(96.0, 320.0);
            app.mark_cfg_dirty();
        }
    }
    let base = app.cfg.thumb_size.clamp(96.0, 320.0);
    // 自適應有自己的間距（cfg.fit_gap），不跟瀑布流／圖片牆的 thumb_gap 共用
    let gap = app.cfg.fit_gap.clamp(0.0, 48.0);
    let text_h = cap_h(app);
    // v30.174：自適應的邊距也吃「圖片間距」，滑桿 4～40px 會同時改變外框留白與行內間隙
    let pad = gap;
    let avail = (ui.available_width() - pad * 2.0 - 4.0).max(80.0);
    let groups = app.grouped();
    let dirs = app.tab().dirs.clone();
    let dir_side = (base * 0.66).clamp(64.0, 190.0);
    let mut pos: Vec<(ExpCell, Rect)> = Vec::new();
    let mut dir_pos: Vec<(usize, Rect)> = Vec::new();
    let mut vis: Vec<GroupVis> = Vec::new();
    let mut dir_hdr: Option<(String, f32, usize)> = None;
    let mut y = pad;
    let grouping = app.cfg.group != "none";
    if !dirs.is_empty() {
        if grouping { dir_hdr = Some(("資料夾".to_string(), y, dirs.len())); y += 24.0; }
        let per = ((avail + gap) / (dir_side + gap)).floor().max(1.0) as usize;
        for (i, _) in dirs.iter().enumerate() {
            let c = i % per;
            let r = (i / per) as f32;
            dir_pos.push((i, Rect::from_min_size(
                Pos2::new(pad + c as f32 * (dir_side + gap), y + r * (dir_side + gap)),
                Vec2::splat(dir_side))));
        }
        let rows = ((dirs.len() + per - 1) / per) as f32;
        y += rows * (dir_side + gap) + 4.0;
    }
    // 展開的資料夾：裡面的圖片接在資料夾區後面（同一套「整行等高」排法）
    if app.cfg.expand_folders {
        let mut exp_items: Vec<Item> = Vec::new();
        for d in dirs.iter() {
            if app.expand_is_open(d) { for it in app.expand_get(d) { exp_items.push(it); } }
        }
        let asps: Vec<f32> = exp_items.iter().map(|it| {
            let (w0, h0) = (it.width(), it.height());
            if w0 > 0 && h0 > 0 { (w0 as f32 / h0 as f32).clamp(0.18, 6.0) } else { 1.0 }
        }).collect();
        for (start, n, row_h) in justify_rows(&asps, avail, base, gap) {
            let mut x = 0.0f32;
            for k in 0..n {
                let card = Rect::from_min_size(Pos2::new(pad + x, y),
                    Vec2::new(row_h * asps[start + k], row_h + text_h));
                pos.push((ExpCell::Nested(exp_items[start + k].clone()), card));
                x += row_h * asps[start + k] + gap;
            }
            y += row_h + text_h + gap;
        }
        if !exp_items.is_empty() { y += 2.0; }
    }
    for (gname, idxs) in groups.iter() {
        let path = group_path_for(app, idxs);
        let key = group_key_for(app, gname, &path);
        let collapsed = app.group_collapsed.contains(&key);
        let top = y;
        if !gname.is_empty() { y += 24.0; }
        if !collapsed {
            let asps: Vec<f32> = idxs.iter().map(|i| item_aspect(app, *i)).collect();
            for (start, n, row_h) in justify_rows(&asps, avail, base, gap) {
                let mut x = 0.0f32;
                for k in 0..n {
                    let idx = idxs[start + k];
                    let card = Rect::from_min_size(Pos2::new(pad + x, y),
                        Vec2::new(row_h * asps[start + k], row_h + text_h));
                    pos.push((ExpCell::Pic(idx), card));
                    x += row_h * asps[start + k] + gap;
                }
                y += row_h + text_h + gap;
            }
        }
        vis.push(GroupVis {
            label: gname.clone(), key, path, idxs: idxs.clone(),
            top, bottom: y + 4.0, collapsed,
        });
        y += 4.0;
    }
    let total = y + 8.0;
    if pos.is_empty() && dir_pos.is_empty() {
        let c = ui.available_rect_before_wrap().center() - Vec2::new(0.0, 40.0);
        ui.painter().text(c, Align2::CENTER_CENTER, "此資料夾沒有圖片", FontId::proportional(16.0), p.text);
        return;
    }
    scroll_viewport(ui, Axis::V, "grid_a", ScrollOpts::default(), |ui, vp| {
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("grid_scroll_y"), vp.min.y));
        ui.set_min_height(total);
        let origin = ui.min_rect().min;
        if let Some((name, hy, n)) = dir_hdr {
            if hy + 24.0 >= vp.min.y - 40.0 && hy <= vp.max.y + 40.0 {
                ui.painter().text(Pos2::new(origin.x + 14.0, origin.y + hy + 12.0), Align2::LEFT_CENTER,
                                  name.clone(), FontId::proportional(13.0), p.text);
                let w = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.0), p.text).size().x;
                ui.painter().text(Pos2::new(origin.x + 20.0 + w, origin.y + hy + 12.0), Align2::LEFT_CENTER,
                                  format!("{}", n), FontId::proportional(11.0), p.weak);
            }
        }
        // 同層目錄集合：資料夾磚取色時用來把相鄰色相拉開（根層規則）。
        let dir_refs: Vec<&std::path::Path> = dirs.iter().map(|p| p.as_path()).collect();
        for (di, r) in dir_pos.iter() {
            let rect = Rect::from_min_size(Pos2::new(origin.x + r.min.x, origin.y + r.min.y), r.size());
            if r.max.y < vp.min.y - 60.0 || r.min.y > vp.max.y + 60.0 { continue; }
            let dpath = dirs[*di].clone();
            wall_dir(ui, app, p, acts, &dpath, &dir_refs, rect, true);
        }
        for (cell, r) in pos.iter() {
            let rect = Rect::from_min_size(Pos2::new(origin.x + r.min.x, origin.y + r.min.y), r.size());
            if r.max.y < vp.min.y - 60.0 || r.min.y > vp.max.y + 60.0 { continue; }
            let it = match cell { ExpCell::Nested(it) => it.clone(), ExpCell::Pic(i) => app.tab().items[*i].clone(), ExpCell::Dir(_) => continue };
            let path = it.path.clone();
            plain_cell(ui, app, p, acts, &it, &path, rect, base, false, false);
        }
        let sticky_key = vis.iter()
            .find(|g| !g.label.is_empty() && g.top <= vp.min.y && g.bottom > vp.min.y)
            .map(|g| g.key.clone());
        for g in &vis {
            if g.label.is_empty() { continue; }
            let is_sticky = sticky_key.as_ref() == Some(&g.key);
            let hy = if is_sticky { vp.min.y } else { g.top };
            let sticky_folder = is_sticky && app.group == crate::app::Group::Folder && g.path.is_some();
            let h = if sticky_folder { 37.0 } else { 24.0 };
            if hy + h < vp.min.y - 40.0 || hy > vp.max.y + 40.0 { continue; }
            let hrect = Rect::from_min_size(
                Pos2::new(origin.x + pad, origin.y + hy),
                Vec2::new(avail, h),
            );
            group_header_row(ui, app, p, acts, g, hrect);
        }
    });
    // hover_plate 已移除：亮色下會在卡片外留下一圈白線
}

/// PicRand（GalleryCanvas.vue `pickColumn`）逐字照抄的選欄演算法：
/// 對每一欄試算「放進去之後全體欄高的最大差」，取差值最小的那一欄。
/// 比「直接丟到最短欄」更平均，瀑布流底部不會出現一條長短不齊的鋸齒。
fn picrand_pick_column(heights: &[f32], img_h: f32, gap: f32) -> usize {
    let cc = heights.len().max(1);
    let mut best = 0usize;
    let mut best_diff = f32::INFINITY;
    for i in 0..cc {
        let altered = heights[i] + img_h + gap;
        let mut max_h = altered;
        let mut min_h = altered;
        for j in 0..cc {
            if j == i { continue; }
            if heights[j] > max_h { max_h = heights[j]; }
            if heights[j] < min_h { min_h = heights[j]; }
        }
        let diff = max_h - min_h;
        if diff < best_diff { best_diff = diff; best = i; }
    }
    best
}

/// PicRand `itemHeight()`：`round(max(60, min(colW * h/w, colW * 6)))`，
/// 抓不到比例時退回 `round(colW * 0.75)`。`asp` 這裡傳的是寬高比（w/h）。
fn picrand_item_h(colw: f32, asp: f32) -> f32 {
    if asp.is_finite() && asp > 0.0 {
        (colw / asp).clamp(60.0, colw * 6.0).round()
    } else {
        (colw * 0.75).round()
    }
}

/// 瀑布流（照 Eagle）：固定欄寬、每張按原比例給高度，往最短的一欄排，錯落有致。

fn mason(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    // ── 排版（照 Picrand 的瀑布流，但欄寬改吃「縮圖大小」滑桿）────────────
    // 以前的寫法：欄寬一律 = 可用寬度 / 欄數，所以工具列那顆「縮圖大小」在瀑布流
    // 拉了半天完全沒反應（使用者回報的第一個問題）。
    // 現在：縮圖大小＝目標欄寬 → 自動欄數由它反算（拉大＝欄數變少、圖變大）；
    // 手動指定欄數時，欄寬就照滑桿（但不會超過整列平均寬），整排置中不貼左。
    // ── 完全照抄 PicRand `GalleryCanvas.vue` 的排版參數 ─────────────────────
    //   GAP_PADDING = 12：四邊固定 12 px，不做「置中補償」（PicRand 靠左貼齊）
    //   columnWidth = floor((容器寬 - 12*2 - (cols-1)*gap) / cols)
    //   itemHeight  = round(clamp(colW * h/w, 60, colW*6))，無比例時 round(colW*0.75)
    //   pickColumn  = 選「最高－最低」落差最小的那一欄
    //   totalHeight = max(各欄高度) + 12
    let pad = 12.0f32;
    let gap = app.cfg.thumb_gap.clamp(4.0, 40.0);
    let text_h = 0.0f32; // Picrand：卡片底下沒有說明列，檔名只在滑過時浮出
    let avail = (ui.available_width() - pad * 2.0).max(80.0);
    // 欄數：PicRand 是 2～8 固定欄；沒指定時仍按縮圖大小反算（既有行為）
    let cols = if app.cfg.mason_cols >= 2 {
        (app.cfg.mason_cols as usize).clamp(2, 8)
    } else {
        let want = app.cfg.thumb_size.clamp(96.0, 320.0);
        (((avail + gap) / (want + gap)).floor() as usize).clamp(1, 12)
    };
    // 欄寬＝把可用寬度平均分給各欄（PicRand 用 floor，餘數留在最右邊）
    let tile = ((avail - (cols as f32 - 1.0) * gap) / cols as f32).floor().max(60.0);
    let groups = app.grouped();
    let dirs = app.tab().dirs.clone();
    let mut pos: Vec<(ExpCell, Rect)> = Vec::new();
    let mut dir_pos: Vec<(usize, Rect)> = Vec::new();
    let mut vis: Vec<GroupVis> = Vec::new();
    let mut dir_hdr: Option<(String, f32, usize)> = None;
    let mut ch = vec![0f32; cols];
    let mut y0 = 6.0f32;
    let dir_side = (tile * 0.72).clamp(60.0, 190.0);
    // 正常模式：資料夾不單獨佔一段（不畫「資料夾」標頭、不留空隙），直接混進瀑布流；
    // 只有開 Windows 分組模式時才像檔案總管那樣分一群。
    let grouping = app.cfg.group != "none";
    if !dirs.is_empty() && grouping {
        dir_hdr = Some(("資料夾".to_string(), y0, dirs.len()));
        for c in ch.iter_mut() { *c = y0 + 24.0; }
        for (i, _) in dirs.iter().enumerate() {
            let col = picrand_pick_column(&ch, dir_side, gap);
            dir_pos.push((i, Rect::from_min_size(
                Pos2::new(pad + col as f32 * (tile + gap), ch[col]), Vec2::splat(dir_side))));
            ch[col] += dir_side + gap;
        }
        let top = ch.iter().cloned().fold(0.0f32, f32::max) + gap;
        for c in ch.iter_mut() { *c = top; }
        y0 = top;
    } else if !dirs.is_empty() {
        for (i, _) in dirs.iter().enumerate() {
            let col = picrand_pick_column(&ch, dir_side, gap);
            dir_pos.push((i, Rect::from_min_size(
                Pos2::new(pad + col as f32 * (tile + gap), ch[col]), Vec2::new(tile, dir_side))));
            ch[col] += dir_side + gap;
        }
    }
    // 展開的資料夾：裡面的圖片直接接在它後面，跟大家同一片瀑布流
    if app.cfg.expand_folders {
        for d in dirs.iter() {
            if !app.expand_is_open(d) { continue; }
            for it in app.expand_get(d) {
                let asp = card_aspect(app, &it.path, &it);
                let ih = picrand_item_h(tile, asp);
                let col = picrand_pick_column(&ch, ih, gap);
                pos.push((ExpCell::Nested(it), Rect::from_min_size(
                    Pos2::new(pad + col as f32 * (tile + gap), ch[col]),
                    Vec2::new(tile, ih + text_h))));
                ch[col] += ih + text_h + gap;
            }
        }
    }
    let _ = y0;
    for (gname, idxs) in groups.iter() {
        let path = group_path_for(app, idxs);
        let key = group_key_for(app, gname, &path);
        let collapsed = app.group_collapsed.contains(&key);
        let top = ch.iter().cloned().fold(0.0f32, f32::max);
        if !gname.is_empty() {
            for c in ch.iter_mut() { *c = top + 24.0; }
        }
        if !collapsed {
            for &idx in idxs.iter() {
                let it0 = app.tab().items[idx].clone();
                let asp = card_aspect(app, &it0.path, &it0);
                let ih = picrand_item_h(tile, asp);
                let col = picrand_pick_column(&ch, ih, gap);
                pos.push((ExpCell::Pic(idx), Rect::from_min_size(
                    Pos2::new(pad + col as f32 * (tile + gap), ch[col]),
                    Vec2::new(tile, ih + text_h))));
                ch[col] += ih + text_h + gap;
            }
        }
        let bottom = ch.iter().cloned().fold(0.0f32, f32::max);
        vis.push(GroupVis {
            label: gname.clone(), key, path, idxs: idxs.clone(),
            top, bottom, collapsed,
        });
    }
    let total = ch.iter().cloned().fold(0.0f32, f32::max) + pad;
    if pos.is_empty() && dir_pos.is_empty() {
        let c = ui.available_rect_before_wrap().center() - Vec2::new(0.0, 40.0);
        ui.painter().text(c, Align2::CENTER_CENTER, "此資料夾沒有圖片", FontId::proportional(16.0), p.text);
        return;
    }
    scroll_viewport(ui, Axis::V, "grid_b", ScrollOpts::default(), |ui, vp| {
        ui.set_min_height(total);
        let origin = ui.min_rect().min;
        if let Some((name, hy, n)) = dir_hdr {
            if hy + 24.0 >= vp.min.y - 40.0 && hy <= vp.max.y + 40.0 {
                ui.painter().text(Pos2::new(origin.x + 14.0, origin.y + hy + 12.0), Align2::LEFT_CENTER,
                                  name.clone(), FontId::proportional(13.0), p.text);
                let w = ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.0), p.text).size().x;
                ui.painter().text(Pos2::new(origin.x + 20.0 + w, origin.y + hy + 12.0), Align2::LEFT_CENTER,
                                  format!("{}", n), FontId::proportional(11.0), p.weak);
            }
        }
        // 同層目錄集合：資料夾磚取色時用來把相鄰色相拉開（根層規則）。
        let dir_refs: Vec<&std::path::Path> = dirs.iter().map(|p| p.as_path()).collect();
        for (di, r) in dir_pos.iter() {
            let rect = Rect::from_min_size(Pos2::new(origin.x + r.min.x, origin.y + r.min.y), r.size());
            if r.max.y < vp.min.y - 60.0 || r.min.y > vp.max.y + 60.0 { continue; }
            let dpath = dirs[*di].clone();
            wall_dir(ui, app, p, acts, &dpath, &dir_refs, rect, false);
        }
        for (cell, r) in pos.iter() {
            let rect = Rect::from_min_size(Pos2::new(origin.x + r.min.x, origin.y + r.min.y), r.size());
            if r.max.y < vp.min.y - 60.0 || r.min.y > vp.max.y + 60.0 { continue; }
            let it = match cell { ExpCell::Nested(it) => it.clone(), ExpCell::Pic(i) => app.tab().items[*i].clone(), ExpCell::Dir(_) => continue };
            let path = it.path.clone();
            plain_cell(ui, app, p, acts, &it, &path, rect, tile, false, true);
        }
        let sticky_key = vis.iter()
            .find(|g| !g.label.is_empty() && g.top <= vp.min.y && g.bottom > vp.min.y)
            .map(|g| g.key.clone());
        for g in &vis {
            if g.label.is_empty() { continue; }
            let is_sticky = sticky_key.as_ref() == Some(&g.key);
            let hy = if is_sticky { vp.min.y } else { g.top };
            let sticky_folder = is_sticky && app.group == crate::app::Group::Folder && g.path.is_some();
            let h = if sticky_folder { 37.0 } else { 24.0 };
            if hy + h < vp.min.y - 40.0 || hy > vp.max.y + 40.0 { continue; }
            let hrect = Rect::from_min_size(
                Pos2::new(origin.x + pad, origin.y + hy),
                Vec2::new(avail, h),
            );
            group_header_row(ui, app, p, acts, g, hrect);
        }
    });
    // hover_plate 已移除：亮色下會在卡片外留下一圈白線
}

/// 自適應／瀑布流共用的卡片：上面等比貼圖（不裁切），下面照 Eagle 寫檔名與大小。

// ── 縮圖卡片說明列（檔名／大小／日期）：設定與工具列「縮圖」選單共用 ──────────

/// 方案對應的說明列高度（px）；卡片排版一律問這裡，四個視圖才會一致
/// 格比例字串 → 高／寬（"9:16" → 16/9）。非法輸入一律回 1.0（正方形）。
pub fn wall_ratio_hw(ratio: &str) -> f32 {
    let mut sp = ratio.split(':');
    let w: f32 = sp.next().and_then(|v| v.trim().parse().ok()).unwrap_or(1.0);
    let h: f32 = sp.next().and_then(|v| v.trim().parse().ok()).unwrap_or(1.0);
    if w <= 0.0 || h <= 0.0 { 1.0 } else { (h / w).clamp(0.25, 4.0) }
}

/// 比例小圖標（YiziView 的「自定義比例圖標」：CSS 畫的是外框矩形，這裡用 painter 畫一樣的框）
pub fn ratio_icon(painter: &egui::Painter, center: egui::Pos2, ratio: &str, col: Color32) {
    let mut sp = ratio.split(':');
    let w: f32 = sp.next().and_then(|v| v.trim().parse().ok()).unwrap_or(1.0);
    let h: f32 = sp.next().and_then(|v| v.trim().parse().ok()).unwrap_or(1.0);
    let box_sz = 15.0f32;
    let (bw, bh) = if w >= h { (box_sz, (box_sz * h / w).max(4.0)) } else { ((box_sz * w / h).max(4.0), box_sz) };
    let r = egui::Rect::from_center_size(center, egui::Vec2::new(bw, bh));
    painter.rect_stroke(r, 2.0, egui::Stroke::new(crate::theme::BORDER_W, col));
}

pub fn cap_h(_app: &App) -> f32 {
    // 檔名功能已整段移除：所有檢視都不再留說明帶，縮圖直接吃滿格子
    0.0
}

/// 檔名／說明列：功能已整段移除（使用者要求所有檢視都不要檔名），
/// 保留一個空殼讓舊呼叫點不用全部改，畫面上不會再出現任何檔名文字。
fn draw_cap(_ui: &mut Ui, _app: &mut App, _p: &Pal, _it: &Item, _rect: Rect, _selected: bool) {
}

/// PicRand 的圓角做法（＝ CSS `border-radius` + `overflow:hidden` 的等效）：
/// 直接把整張紋理畫成「帶圓角的矩形」，圓角由 epaint 產生扇形＋抗鋸齒。
/// 以前「先畫方圖、再用底色三角扇補四角」必然在四個角留下 1px 接縫——
/// 那就是使用者看到的「白邊四角有殘餘框線、圖片邊緣鋸齒」。
fn paint_img_round(pt: &egui::Painter, rect: Rect, tex: egui::TextureId, rad: f32, tint: Color32) {
    if rect.width() < 1.0 || rect.height() < 1.0 { return; }
    let r = rad.max(0.0).min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut sh = egui::epaint::RectShape::filled(rect, egui::Rounding::same(r), tint);
    sh.fill_texture_id = tex;
    // 沒給 uv 就整張取左上角那一點（畫面會是空白卡）——這裡一定要鋪滿整張紋理
    sh.uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    sh.stroke = Stroke::NONE;
    pt.add(egui::Shape::Rect(sh));
}

fn plain_cell(ui: &mut Ui, app: &mut App, p: &Pal, acts: &mut Vec<Act>, it: &Item,
              path: &std::path::PathBuf, rect: Rect, thumb: f32, _with_text: bool, fill: bool) {
    let resp = ui.interact(rect, egui::Id::new(("plaincell", path)), Sense::click_and_drag());
    // 關鍵字拖到照片上＝套用（digiKam）：把卡片矩形留給 draw_tag_drag 做落點判定
    app.thumb_rects.push((path.clone(), rect));
    // 說明帶一律保留（檔名畫在圖片外面，不壓圖）
    let text_h = cap_h(app);
    let img_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), (rect.height() - text_h).max(20.0)));
    if ui.rect_contains_pointer(img_rect) && app.hover_rect.is_none() { app.hover_rect = Some(img_rect); }
    // 現在一律建 drag_files（拖曳只認收藏落點記書籤），排序模式再接 begin_manual_drag 當額外行為。
    // 有些平台／某些滑鼠移動速度下那一步根本不會成立，payload 永遠是空的，放手就是「沒反應」。
    if resp.drag_started() || (resp.is_pointer_button_down_on() && app.drag_files.is_none()) {
        let mut list: Vec<PathBuf> = app.sel.iter().cloned().collect();
        if !list.contains(path) {
            list = vec![path.clone()];
            app.sel.clear();
            app.sel.insert(path.clone());
            app.focus = Some(path.clone());
        }
        app.drag_files = Some(list);
        let _ = app.begin_manual_drag(path);
    }
    let selected = app.sel.contains(path) || app.focus.as_ref() == Some(path);
    let _hv = resp.hovered();
    // 滑過放大：跟網格視圖同一個 1.05 倍（照片只放大自己，超出格子的部分由 clip 收掉）
    // v30.218：自適應（等高排版）與瀑布流（錯落排列）取消 hover 放大——
    // 這兩種排法的格子是「照片的真實尺寸」，一放大就會壓到隔壁那張，
    // 使用者明確要求這兩個視圖滑過不要有任何縮放（普通／網格維持 1.05 倍）。
    let hover_zoom_on = true;
    let hvz = if hover_zoom_on {
        ui.ctx().animate_bool_with_time(egui::Id::new(("pz", path)), resp.hovered(), 0.12)
    } else {
        0.0
    };
    let zoomz = 1.0 + 0.05 * hvz;
    let f_r = fx_radius_c(app, rect);
    // v30.252：滑過時浮出「這張照片自己的色調」。
    // 手法照 ArtCraft Launcher（storytold/craft-launcher，crates/ui-egui/src/views.rs 的 card()）：
    // 滑鼠進來時底色朝該項目的本色 lerp（5%）、隨 hover 動畫淡入，而不是一律塗系統強調色。
    // 「項目本色」＝縮圖調色盤的主色（palette_of 的 k-means 第一叢集，面積最大的那一色），
    // 再按傳統色值認色：拿主色去 tradcolor 的傳統色表做 CIEDE2000 最近鄰，
    // 用那顆傳統色的色值（例如主色偏青就落到「石青」「天青」）當強調色，
    // 不用 k-means 均值那種灰撲撲的原始像素色。
    // 只有真的在 hover 動畫中（hvz>0.02）才算，避免每一格每一幀都跑一次 Lab 最近鄰。
    let tone: Option<Color32> = photo_tone(app, path, hvz);
    // 卡片＝白底（跟畫布底色分得開，才看得出「一格一格獨立的區域」）
    let bg_c = Color32::WHITE;
    // 先把「圖片真正會佔到的矩形」算出來（等比 contain 之後），
    // 陰影與選取框只貼著它畫——框套在整格上時，比例不合就會框住一片留白，
    // 看起來就是「整卡藍框、圖內留白不均」的自適應錯誤。
    // v30.184：同上，自適應／正方形牆不再替星等保留底部 17px（見 draw_cell 的說明）
    let star_h_pre = 0.0f32;
    let canvas_pre = Rect::from_min_max(img_rect.min,
        Pos2::new(img_rect.max.x, img_rect.max.y - star_h_pre));
    let mut shown_pre = if fill { img_rect } else { canvas_pre };
    if let Some(t) = app.thumbs.get(path) {
        let size = t.tex.size_vec2();
        if size.x > 0.5 && size.y > 0.5 {
            let scale = (canvas_pre.width() / size.x).min(canvas_pre.height() / size.y);
            shown_pre = Rect::from_center_size(canvas_pre.center(), (size * scale).max(Vec2::splat(1.0)));
        }
    }
    if fill {
        // Picrand 瀑布流：卡片高度就是圖片的等比高度，所以圖直接填滿整張卡，
        // 沒有白邊、沒有 letterbox；圓角 8px（picRadius 預設值）用四片扇形遮出來。
        if selected { picrand_glow(ui.painter(), app, p, rect, f_r); }
        if let Some(t) = tone { tone_wash(ui.painter(), p, rect, f_r, t, hvz); }
        fx_shadow(ui.painter(), app, rect, f_r);
        ui.painter().rect_filled(rect, f_r, bg_c);
        if let Some(t) = tone { tone_band(ui.painter(), bg_c, rect, f_r, t, hvz); }
        let line = if hvz > 0.01 {
            match tone { Some(t) => crate::theme::mix(crate::theme::frame_line(p), t, 0.30 * hvz),
                         None => crate::theme::frame_line(p) }
        } else { crate::theme::frame_line(p) };
        ui.painter().rect_stroke(rect, f_r, Stroke::new(1.0_f32, line));
    } else {
        // 自適應／正方形牆：每格是一張獨立的白卡（1px 細邊＋立體落影），
        // 照片等比放在卡裡、四角自己圓；滑過／選中的光暈貼著卡片走。
        // v30.180（自適應視圖）：卡片收成照片本身的大小（shown_pre ＝ 等比 contain 後的真實圖片框），
        // 不再留一圈白邊、也不再畫 1px 框線；立體感只交給外側陰影。
        //
        // v30.217 修「圓角」：這裡的圓角半徑以前是拿「整格 rect」算的（fx_radius_c(app, rect)），
        // 可是自適應的格子可能比照片大很多（豎長圖左右一堆空白），於是把半徑設 30 時，
        // 照片只有 40px 寬，30 的半徑已經超過短邊的一半 → 四角被挖成黑洞、邊緣一圈鋸齒。
        // 現在半徑一律以「照片自己的短邊」為上限，滑桿調多大都不會爆。
        let gap = app.cfg.fit_gap.clamp(0.0, 48.0);
        let pr = fx_radius(app)
            .min(shown_pre.width().min(shown_pre.height()) * 0.5)
            .max(0.0);
        if selected { picrand_glow(ui.painter(), app, p, shown_pre, pr); }
        // v30.217 修「陰影」：以前左右各只留 1px、下面留 16px，等於只畫下半截，
        // 看起來像照片底下貼了一條灰帶（不是陰影）。現在四邊都留「半個間距」，
        // 影往四面均勻擴散；再往外就會吃到隔壁格，所以用半個間距封頂。
        let e = (gap * 0.5).max(1.5);
        let sh_clip = shown_pre.expand(e).intersect(rect.expand(e));
        if let Some(t) = tone { tone_wash(&ui.painter().with_clip_rect(rect), p, rect, 0.0, t, hvz); }
        fx_shadow_fit(&ui.painter().with_clip_rect(sh_clip), app, shown_pre, pr, gap);
        ui.painter().rect_filled(shown_pre, pr, bg_c);
    }
    // 需要的像素＝顯示邊長 × 螢幕縮放；手上的縮圖比這小就直接重排一次解碼，
    // 不然格子變大／DPI 變高時就是把舊小圖硬拉大，看起來一片糊（使用者說的「渲染很差」）。
    {
        let need = (thumb * ui.ctx().pixels_per_point()).max(160.0);
        let have = app.thumbs.get(path).map(|t| t.tex.size()[0].max(t.tex.size()[1]) as f32).unwrap_or(0.0);
        if have + 4.0 < need {
            app.want_thumb(path, &it.ext, (need * 1.25).ceil() as u32,
                it.meta.as_ref().map(|m| m.orientation).unwrap_or(1));
        }
    }
    if let Some(t) = app.thumbs.get(path) {
        let size = t.tex.size_vec2();
        if size.x > 0.5 && size.y > 0.5 {
            // v27.7：縮圖一律「完整顯示、不裁切」（使用者要求）——等比縮到卡片裡、置中，
            // 多出來的空間留給卡片底色，不再用 cover 把圖片切掉。
            // 卡片就是一張白卡＋四周等寬的白邊（Picrand 的觀感），圖片等比縮在白邊裡面，
            // 這樣任何比例都完整顯示、四角也永遠不會被裁掉。
            if fill {
                // PicRand 的照片牆卡片：卡片高度本來就是「圖片等比高度」，所以圖用
                // contain 貼進來剛好填滿、不切邊也不壓扁；圓角由縮圖設定決定。
                //
                // v30.218 修「圓角」：以前這裡把圓角寫死 8.0，所以網格模式的圓角滑桿
                // 怎麼拉都沒有反應；現在一律吃 fx_radius（並以卡片短邊一半為上限）。
                //
                // v30.218 修「hover 放大」：以前是把照片放大成 shownz（比卡片大 5%），
                // 再用方形 clip 去裁——方形裁切會把四個圓角直接切平，滑過就變成方角。
                // 現在放大倍率鎖在卡片邊界內：方圖本來就滿格（放大倍率停在 1.0），
                // 只有長圖／橫圖會往卡片留白區長，四角永遠是圓的、也不會壓到隔壁。
                let sc = (img_rect.width() / size.x).min(img_rect.height() / size.y);
                let shown = Rect::from_center_size(img_rect.center(), (size * sc).max(Vec2::splat(1.0)));
                let rr = fx_radius(app)
                    .min(shown.width().min(shown.height()) * 0.5)
                    .max(0.0);
                let zp = ui.painter().with_clip_rect(img_rect.intersect(rect));
                // 放大走「uv 取樣窗縮小」：目的矩形永遠等於卡片，
                // 四角維持圓的、邊緣不會多出一圈白（以前放大矩形再方形裁切，
                // 圓角被切平、卡片白底從縫裡透出來，就是使用者說的圓角／白邊問題）
                // v30.253 修「懸停動畫時的四角」：以前 hover 前後走兩條不同的繪製路徑
                // （靜止 paint_img_round／放大 paint_img_cover_zoom），兩者的取樣窗與羽化
                // 不完全一致，動畫開始那一瞬四角的弧會「跳」一下、角上閃出一圈卡片底色。
                // 現在只留一條路徑（zoom = 1.0 與靜態完全等價），畫完再把四角補回圓弧。
                paint_img_cover_zoom(&zp, shown, t.tex.id(), rr, thumb_fade(app, path, ui.ctx()),
                    size.x / size.y, (0.5, 0.5), zoomz);

            } else {
                // 不鋪白邊：圖片區域整塊就是圖片（圓角 8），比例不合才用底下同色 canvas 補齊
                let star_h = 0.0f32;
                let canvas = Rect::from_min_max(img_rect.min,
                    Pos2::new(img_rect.max.x, img_rect.max.y - star_h));
                let scale = (canvas.width() / size.x).min(canvas.height() / size.y);
                let shown = Rect::from_center_size(canvas.center(), size * scale);
                let zp = ui.painter().with_clip_rect(canvas_pre.intersect(rect));
                let pr = if app.cfg.view == "plain" { 0.0 }
                    else { fx_radius(app).min(shown.width().min(shown.height()) * 0.5).max(0.0) };
                // 同上：自適應／圖片牆也只留一條繪製路徑，畫完補弧，
                // 四角在任何 hover 動畫幀都與卡片的圓角同一個弧。
                paint_img_cover_zoom(&zp, shown, t.tex.id(), pr, thumb_fade(app, path, ui.ctx()),
                    size.x / size.y, (0.5, 0.5), zoomz);
            }
        }
    } else {
        app.want_thumb(path, &it.ext, (thumb * 2.0).max(320.0) as u32,
            it.meta.as_ref().map(|m| m.orientation).unwrap_or(1));
        ui.painter().text(img_rect.center(), Align2::CENTER_CENTER, "載入中…", FontId::proportional(11.0), p.weak);
    }
    // 選取框＋編號徽章：一律等圖片畫完再畫（框貼邊 2px，不會把照片染成藍色）
    if selected {
        // v30.218：格子圓角設定改了以後，選取環也必須跟著同一顆圓角，否則環是方角、圖是圓角。
        let sr = if fill { rect } else { shown_pre };
        let rr = if fill { f_r } else { fx_radius(app).min(sr.width().min(sr.height()) * 0.5).max(0.0) };
        picrand_ring(ui.painter(), p, sr, rr);
        // 多選編號黑方塊不再畫（同上）
    }
    // 關鍵字標籤：貼在照片右上角、由上往下堆疊（照 Shutter-cn 的 DrawTags 放置法）
    let kws_all: Vec<String> = kws_of(app, it);
    let mut ks = kw_leaves(&kws_all, &app.kw_parent_set);
    let kw_on = match app.cfg.view.as_str() {
        "grid" | "card" => app.cfg.kw_grid,
        "mason" => app.cfg.kw_mason,
        "fit" => app.cfg.kw_fit,
        _ => app.cfg.kw_other,
    };
    if kw_on && !ks.is_empty() {
        let pal = app.thumbs.get(path).map(|t| t.pal.clone()).unwrap_or_default();
        // 「常用幾條」＝依全庫使用次數排序（digiKam 的 Tag 使用量），只取前幾條畫
        ks.sort_by(|a, b| app.counts.get(b).copied().unwrap_or(0)
            .cmp(&app.counts.get(a).copied().unwrap_or(0))
            .then_with(|| a.cmp(b)));
        // 標籤一律對齊「格子」：右緣＝格子右線、頂端＝格子上緣。
        // 之前跟著照片的 shown_pre 走，照片豎長置中就會縮進去，整排縮圖的標籤參差不齊。
        let tar = rect;
        kw_bars(ui.painter(), &ks, &pal, tar, p.accent, p.card, p.text, 0);
    }
    // 檔名（含大小／日期）永遠畫在圖片下方的說明帶，不再壓在照片上
    if text_h > 0.0 {
        draw_cap(ui, app, p, it, Rect::from_min_max(Pos2::new(rect.min.x, img_rect.max.y),
                                                    rect.max), selected);
    }
    if resp.clicked() {
        // 慢速雙擊說明帶＝就地改名（自適應／瀑布流也跟檔案總管一致）
        let now = ui.input(|i| i.time);
        let in_name = text_h > 0.0 && ui.input(|i| i.pointer.interact_pos())
            .map(|q| q.y >= img_rect.max.y && q.y <= rect.max.y + 1.0).unwrap_or(false);
        if app.slow_rename_click(path.as_path(), now, in_name) {
            app.last_click = None;
            acts.push(Act::BeginRename(path.clone()));
            return;
        }
        push_select(app, acts, ui, &path);
        if app.click_is_double(path, now) { app.last_click = None; acts.push(Act::OpenFull(path.clone())); }
    }
    if resp.double_clicked() {
        app.last_click = None;
        acts.push(Act::OpenFull(path.clone()));
    }
    if resp.secondary_clicked() {
        let fpos = ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center());
        acts.push(Act::OpenCtx(fpos));
    }
}

/// 子資料夾磚：既有設計／檔案總管的中控面板裡，資料夾是第一等公民。
/// 單擊選取、雙擊進去；縮圖牆只放「這一層」的圖片，不把整棵樹攤平。
/// 就地展開後排在資料夾後面的圖片：墊一層底色，看得出它屬於上面那個資料夾
// ── 縮圖特效（照 Picrand 的縮圖設定：圓角／間距／陰影／選中發光）──────────
fn fx_radius(app: &App) -> f32 { app.cfg.thumb_radius.clamp(0.0, 30.0) }

/// 卡片實際可用的圓角：不准超過短邊的 14%（小縮圖套 30px 圓角時，
/// 遮罩會把四個角挖成半圓黑洞，正是「縮圖顯示 bug」的成因）
fn fx_radius_c(app: &App, rect: Rect) -> f32 {
    let r = fx_radius(app);
    // PicRand 是 CSS `border-radius` + `overflow:hidden`，沒有 14% 這種自訂上限；
    // 只留「短邊一半」這個幾何極限（超過會畫不出來）。
    let cap = rect.width().min(rect.height()) * 0.5;
    r.min(cap).max(0.0)
}

fn fx_shadow(painter: &egui::Painter, app: &App, rect: Rect, r: f32) { fx_shadow_k(painter, app, rect, r, 0.0) }

/// v30.252：滑過時「格子底下的網底」浮出這一張照片自己的色調。
/// 手法照 ArtCraft Launcher（storytold/craft-launcher，`crates/ui-egui/src/views.rs` 的 `card()`：
/// 「A faint wash in the app's colour fades in under the pointer」，`t.bg.lerp_to_gamma(app_color, 0.05 * lift)`）：
/// 網底朝該項目本色混幾趴、隨 hover 動畫淡入，而不是全站塗同一個強調色。
/// 這裡的「項目本色」＝照片主色去 tradcolor 的傳統色表做 CIEDE2000 最近鄰，
/// 用那顆傳統色的色值當強調色（主色偏青就落「石青」、偏赭就落「赭石」，不用 k-means 均值那種灰泥色）。
///
/// 只畫在照片「下面」那一層：卡片底下墊的一圈網底（tone_wash）＋ 卡片內照片之外的底色（tone_band）。
/// 照片永遠最後才貼上去，所以圖片本身一個像素都不會被染色。
/// 網底只往外擴 3px（半個格距內），不會蓋到隔壁那一張的照片。
fn tone_wash(painter: &egui::Painter, p: &Pal, rect: Rect, r: f32, tone: Color32, k: f32) {
    let k = k.clamp(0.0, 1.0);
    if k <= 0.02 || rect.width() < 4.0 { return; }
    // 5% 是 ArtCraft 的基準；網底比卡片還外圍一圈，取 8% 才看得出「有顏色」又不搶圖
    let ring = crate::theme::mix(p.bg, tone, 0.08 * k);
    // v30.255 修「懸停時四角」：以前是把「放大 3px 的圓角矩形」整塊填色，
    // 圓角外那 4 個角會多出四片月牙形的色塊（hover 動畫淡入時最明顯，就是四角的 bug）。
    // 現在只填卡片外側的四條「直邊」帶，圓角外一律不碰，四角保持乾淨。
    let m = 3.0;
    let _ = r;
    let strips = [
        Rect::from_min_max(Pos2::new(rect.left() - m, rect.top() - m), Pos2::new(rect.right() + m, rect.top())),
        Rect::from_min_max(Pos2::new(rect.left() - m, rect.bottom()), Pos2::new(rect.right() + m, rect.bottom() + m)),
        Rect::from_min_max(Pos2::new(rect.left() - m, rect.top()), Pos2::new(rect.left(), rect.bottom())),
        Rect::from_min_max(Pos2::new(rect.right(), rect.top()), Pos2::new(rect.right() + m, rect.bottom())),
    ];
    for srect in strips {
        let clip = painter.clip_rect().intersect(srect);
        if clip.width() <= 0.0 || clip.height() <= 0.0 { continue; }
        painter.with_clip_rect(clip).rect_filled(srect, 0.0, ring);
    }
}

/// 卡片內、照片之外的那圈底色（普通視圖裡就是照片下方那條說明帶）也跟著染一點。
fn tone_band(painter: &egui::Painter, base: Color32, rect: Rect, r: f32, tone: Color32, k: f32) {
    let k = k.clamp(0.0, 1.0);
    if k <= 0.02 || rect.width() < 4.0 { return; }
    let wash = crate::theme::mix(base, tone, 0.14 * k);
    painter.rect_filled(rect, r, wash);
}

/// 一張照片的「本色」：調色盤主色 → tradcolor 傳統色表的 CIEDE2000 最近鄰。
/// 只回色值、不回名字：普通視圖要的是「底色偏這張照片的色」，不是跳色。
fn photo_tone(app: &App, path: &std::path::Path, k: f32) -> Option<Color32> {
    if k <= 0.02 { return None; }
    let c = app.thumbs.get(path)?.pal.first().copied()?;
    let one = [[c[0], c[1], c[2], 255]];
    Some(match crate::tradcolor::match_colors(&one, "traditional").into_iter().next() {
        Some(h) => Color32::from_rgb(h.rgb[0], h.rgb[1], h.rgb[2]),
        None => Color32::from_rgb(c[0], c[1], c[2]),
    })
}

/// `k`＝hover 提亮係數（0 表示一般狀態）：滑過時陰影再深一點，像卡片被輕輕抬起。
fn fx_shadow_k(painter: &egui::Painter, app: &App, rect: Rect, r: f32, k: f32) {
    // 照抄 PicRand 的三段式（`GalleryCanvas.vue` 的 --pic-shadow）：
    //   none  → none
    //   light → 0 2px 8px rgba(0,0,0,.3)
    //   heavy → 0 4px 20px rgba(0,0,0,.6)   ← PicRand 的預設值
    // hover 只把同一顆影的透明度提一點（不換 offset／blur），位置與 CSS 完全一致。
    let a = 1.0 + k.clamp(0.0, 1.0) * 0.25;
    match app.cfg.thumb_shadow.as_str() {
        "none" => {}
        "heavy" => {
            // 遠景（0 5px 20px）+ 貼邊（0 2px 4px）：遠景給「浮起來」的範圍，貼邊給「卡片有厚度」
            crate::theme::css_box_shadow(painter, rect, r, 20.0, 5.0, 0.44 * a);
            crate::theme::css_box_shadow(painter, rect, r, 4.0, 2.0, 0.24 * a);
        }
        _ => {
            crate::theme::css_box_shadow(painter, rect, r, 12.0, 3.0, 0.30 * a);
            crate::theme::css_box_shadow(painter, rect, r, 3.0, 1.0, 0.16 * a);
        }
    }
}

/// 自適應視圖專用的落影：模糊半徑跟著「自適應間距」一起縮，
/// 間距調到很小時陰影不會各自擴散出去、把兩張照片之間灌成一條寬灰帶
///（使用者反映「自適應間距不能調最小、距離過大」就是 20px blur 撐出來的）。
fn fx_shadow_fit(painter: &egui::Painter, app: &App, rect: Rect, r: f32, gap: f32) {
    let a = 1.0;
    match app.cfg.thumb_shadow.as_str() {
        "none" => {}
        "heavy" => {
            let blur = (gap * 0.9 + 6.0).clamp(4.0, 20.0);
            crate::theme::css_box_shadow(painter, rect, r, blur, 2.0, 0.34 * a);
            crate::theme::css_box_shadow(painter, rect, r, 3.0, 1.0, 0.20 * a);
        }
        _ => {
            let blur = (gap * 0.7 + 4.0).clamp(3.0, 14.0);
            crate::theme::css_box_shadow(painter, rect, r, blur, 1.5, 0.26 * a);
            crate::theme::css_box_shadow(painter, rect, r, 3.0, 1.0, 0.14 * a);
        }
    }
}

/// 縮圖淡入：PicRand 的 `.gallery-img` 是 `opacity 0 → 1`、`transition: opacity 0.10s ease`。
/// 回傳這張縮圖這一幀該用的著色（白＝完全不透明）。
fn thumb_fade(app: &mut App, path: &std::path::PathBuf, ctx: &egui::Context) -> Color32 {
    let now = ctx.input(|i| i.time);
    let born = *app.thumb_fade_at.entry(path.clone()).or_insert(now);
    let t = ((now - born) / 0.10).clamp(0.0, 1.0) as f32;
    if t < 1.0 { ctx.request_repaint(); }
    Color32::from_white_alpha((t * 255.0) as u8)
}

/// PicRand 的 `.gallery-item-selected`：outline 2px、offset -2（框往內收），
/// 外加 `0 0 18px 2px` 與 `0 0 6px` 兩層光暈。egui 沒有高斯模糊，
/// 這裡用「往外擴、逐層降透明」的圓角矩形疊出同樣的擴散感。
fn picrand_glow(pt: &egui::Painter, app: &App, p: &Pal, r: Rect, rad: f32) {
    // 只看外圈：往外的擴散必須畫在圖片「之前」，畫在之後會把照片邊緣染成藍色
    //（使用者回報的「圖片選中變色」就是這樣來的）
    if app.cfg.thumb_glow {
        // 一定要用「描邊」而不是 rect_filled：填充會把整個矩形內部（含圖片的 letterbox 區）
        // 鋪上一層顏色，選中時整格泛藍＝使用者回報的「一點擊直接變色」。
        for (e, a) in [(2.0f32, 0.22f32), (4.0, 0.13), (7.0, 0.08), (10.0, 0.05)] {
            pt.rect_stroke(r.expand(e), rad + e, Stroke::new(crate::theme::BORDER_W, Color32::from_rgba_unmultiplied(
                p.accent.r(), p.accent.g(), p.accent.b(), (255.0 * a) as u8)));
        }
    }
}

/// 選取框：PicRand 的 `outline 2px / offset -2` —— 只有貼邊 2px，壓不到照片內容
fn picrand_ring(pt: &egui::Painter, p: &Pal, r: Rect, rad: f32) {
    pt.rect_stroke(r.shrink(1.0), (rad - 1.0).max(0.0), Stroke::new(2.0_f32, p.accent));
}

/// PicRand 正方形牆的裁切：整格填滿（cover），裁切窗口對準 `focus`（0..1）。
/// 這是使用者唯一允許裁切的視圖：「圖片牆把縮圖按照照片焦點裁成同樣尺寸大小」。
/// 跟 `paint_img_cover_focus` 一樣的 cover 幾何，但多一個 `zoom`：
/// 放大是把「取樣窗」縮小 1/zoom，目的矩形永遠等於卡片，圓角才不會被裁成直角。
fn paint_img_cover_zoom(pt: &egui::Painter, rect: Rect, tex: egui::TextureId, rad: f32,
                        tint: Color32, asp: f32, focus: (f32, f32), zoom: f32) {
    if rect.width() < 1.0 || rect.height() < 1.0 { return; }
    let r = rad.max(0.0).min(rect.width() * 0.5).min(rect.height() * 0.5);
    let a_t = rect.width() / rect.height().max(1.0);
    let a_i = if asp.is_finite() && asp > 0.01 { asp } else { 1.0 };
    let (mut u0, mut u1, mut v0, mut v1) = (0.0f32, 1.0f32, 0.0f32, 1.0f32);
    if a_i > a_t {
        let fw = (a_t / a_i).min(1.0);
        let c = focus.0.clamp(0.0, 1.0);
        u0 = (c * (1.0 - fw)).clamp(0.0, 1.0 - fw);
        u1 = u0 + fw;
    } else {
        let fh = (a_i / a_t).min(1.0);
        let c = focus.1.clamp(0.0, 1.0);
        v0 = (c * (1.0 - fh)).clamp(0.0, 1.0 - fh);
        v1 = v0 + fh;
    }
    let z = zoom.max(1.0);
    if z > 1.001 {
        let cu = (u0 + u1) * 0.5; let hu = (u1 - u0) * 0.5 / z;
        u0 = (cu - hu).max(0.0); u1 = (cu + hu).min(1.0);
        let cv = (v0 + v1) * 0.5; let hv = (v1 - v0) * 0.5 / z;
        v0 = (cv - hv).max(0.0); v1 = (cv + hv).min(1.0);
    }
    let mut sh = egui::epaint::RectShape::filled(rect, egui::Rounding::same(r), tint);
    sh.fill_texture_id = tex;
    sh.uv = Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
    sh.stroke = Stroke::NONE;
    pt.add(egui::Shape::Rect(sh));
}

/// 資料夾磚左上角那顆「就地展開」小三角（收合▸／展開▾）；回傳這一下有沒有按到它
fn expand_glyph(ui: &mut Ui, app: &mut App, p: &Pal, path: &std::path::Path, at: Pos2) -> bool {
    let open = app.expand_is_open(path);
    let _any_open = !app.expand_open.is_empty();
    // v30.221：舊版這顆鈕可以靠 expand_hide_btn 藏起來（該設定已移除），結果資料夾磚上沒有任何「可以就地展開」的線索，
    // 使用者就以為功能不見了。現在一律畫出來：白底小方鈕＋細框，壓在金色資料夾上也看得清。
    let gr = Rect::from_min_size(at, Vec2::new(17.0, 16.0));
    let gresp = ui.interact(gr, egui::Id::new(("dir_exp", path)), Sense::click());
    let hov = gresp.hovered();
    ui.painter().rect_filled(gr, 3.0,
        if open { p.accent } else if hov { p.hover } else { Color32::from_rgba_unmultiplied(255, 255, 255, 240) });
    ui.painter().rect_stroke(gr, 3.0, Stroke::new(1.0_f32, if open { p.accent } else { crate::theme::frame_line(p) }));
    let col = if open { Color32::WHITE } else { p.text };
    let c = gr.center();
    if open {
        ui.painter().line_segment([c + Vec2::new(-4.0, -1.6), c + Vec2::new(0.0, 2.6)], Stroke::new(crate::theme::BORDER_W, col));
        ui.painter().line_segment([c + Vec2::new(0.0, 2.6), c + Vec2::new(4.0, -1.6)], Stroke::new(crate::theme::BORDER_W, col));
    } else {
        ui.painter().line_segment([c + Vec2::new(-1.6, -4.0), c + Vec2::new(2.6, 0.0)], Stroke::new(crate::theme::BORDER_W, col));
        ui.painter().line_segment([c + Vec2::new(2.6, 0.0), c + Vec2::new(-1.6, 4.0)], Stroke::new(crate::theme::BORDER_W, col));
    }
    let cl = gresp.clicked();
    gresp.on_hover_text(if open {
        "收合這個資料夾（裡面的圖片不再展開在下面）"
    } else {
        "就地展開：不用進資料夾，直接把裡面的圖片排在後面（Alt＋單擊再展開一層）"
    });
    let _ = hov;
    if cl {
        let alt = ui.input(|i| i.modifiers.alt);
        app.expand_toggle(path, alt && !open);
        return true;
    }
    false
}

// ================= 詳細／清單檢視的表格欄位 =================
// 欄位目錄（依既有設計 的「可用的詳細資訊」分組，但只留本程式真的讀得到的，
// 既有設計 自家那組中繼資料（檔名／大小／已標記／評級／標題）不搬）。

/// v30.230：空清單講對話——不同來源（資料夾／珍藏／待分類／隨機／相似／回收筒）
/// 各有各的下一步，不要一律寫「此資料夾沒有圖片」。
fn empty_hint(src: &crate::app::Source) -> (&'static str, &'static str) {
    use crate::app::Source;
    match src {
        Source::Untagged => ("沒有待分類的照片", "這裡只列「一個關鍵字都沒有」的照片，全部標好就會變空"),
        Source::Random => ("這裡沒有照片可以隨機", "「隨機瀏覽」只是打散目前資料夾的照片；先開一個有圖的資料夾"),
        Source::Trash => ("資源回收筒是空的", "刪除的照片會先放在這裡，可以再撿回來"),
        Source::Keyword(k) => (if k.is_empty() { "沒有符合的照片" } else { "這個關鍵字沒有照片" }, "換個關鍵字，或到「關鍵字」面板看整棵樹"),
        _ => ("此資料夾沒有圖片", "在地址欄輸入路徑後按 Enter，或把資料夾拖進視窗"),
    }
}

/// v30.231：珍藏（愛心）角標 —— 四個檢視（網格／瀑布流／圖片牆／普通）共用同一顆。
/// 空清單的畫面：珍藏多畫一顆玫紅心（跟縮圖角標同一顆），讓空集合也有出口。
fn paint_empty_hint(ui: &Ui, p: &Pal, c: Pos2, src: &crate::app::Source, kw_loading: bool) {
    // 關鍵字索引還在背景建：這時清單是空的，但照片其實有——只說「正在建立」。
    let (t1, t2) = if kw_loading {
        ("正在建立關鍵字索引…", "建好會自動把照片列出來，不用再點一次")
    } else {
        empty_hint(src)
    };
    let _ = src;
    ui.painter().text(c, Align2::CENTER_CENTER, t1, FontId::proportional(16.0), p.text);
    ui.painter().text(c + Vec2::new(0.0, 26.0), Align2::CENTER_CENTER,
        t2, FontId::proportional(12.0), p.weak);
}

/// 安卓／Win11 款「收藏夾磚塊原地展開」：雙擊磚後在磚下面長出一塊預覽卡
/// （名字＋張數＋前 6 張縮圖＋「開啟」），不在裁切區裡畫，所以永遠看得見。
/// 關閉：點卡片外任一處、按 Esc。
/// 收藏磚「原地張開」——照 Android Launcher3 / Lawnchair 的資料夾展開：
/// 雙擊磚 → 整幕壓暗（scrim）→ 磚由原位放大成半透明資料夾面板（0.30 s ease-out）→
/// 面板裡是 4 欄縮圖格、底部頁點；點格子只選中、雙擊格才開照片，點面板外／Esc＝收回，右鍵＝打開這個收藏夾。
/// 資料夾名浮在面板上方；面板是「收藏文件夾內容」的縮圖牆，不是單張預覽卡。

/// 磚上的身分標誌（使用者指定）：
///   容器＝愛心（茜 #B23A48，可以拖東西進來收著）
///   釘選＝星星（胡粉 #FFFFFC 填、墨線描邊，兩色都是色板原色）
///   非容器（自己拖進來的資料夾）＝壓縮包圖示（只讀：只是一條引用，收不進東西）。

/// 安卓觸感：按下時從指尖擴散的白色水波（0.34 s 擴散＋fade），裁在磚的圓角框內。
pub(crate) fn touch_ripple(ui: &egui::Ui, tid: egui::Id, body: Rect, pressed: bool, radius: f32) {
    let now = ui.ctx().input(|i| i.time);
    let key = tid.with("rip");
    let st: Option<(f64, Pos2)> = ui.ctx().data(|d| d.get_temp(key));
    let mut st = st;
    if pressed {
        if st.is_none() {
            if let Some(q) = ui.ctx().pointer_interact_pos() { st = Some((now, q)); }
        }
    } else if let Some((t0, _)) = st {
        if now - t0 > 0.6 { st = None; }
    }
    if let Some((t0, q0)) = st {
        ui.ctx().data_mut(|d| d.insert_temp(key, (t0, q0)));
        let p = (((now - t0) / 0.34) as f32).clamp(0.0, 1.0);
        if p < 1.0 || pressed { ui.ctx().request_repaint(); }
        let rad = body.width().max(body.height()) * 1.35 * p;
        let a = (58.0 * (1.0 - p)) as u8;
        let clip = body.shrink(radius.min(6.0));
        let pa = ui.painter().with_clip_rect(clip);
        pa.circle_filled(q0, rad.max(2.0), Color32::from_white_alpha(a));
    }
}

/// 3a：ribbon／主頁容器磚懸停下拉（200ms 仲裁）。兩形態：有子容器→「子容器」＋「只讀磚」兩段；
/// 無子容器→只列「只讀磚」。雙擊子容器鑽第二層（只列只讀磚、‹ 返回），單擊只選中。只讀磚不進此路徑。
pub(crate) fn draw_col_dropdown(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let now = ctx.input(|i| i.time);
    // 仲裁：第一次點下後 200ms 內無第二次點才開下拉；雙擊會在磚處理端取消 pending。
    if let Some(pid) = app.pending_drop {
        if now - app.pending_drop_at >= 0.200 {
            app.drop_open = Some(pid);
            app.drop_layer = None;
            app.pending_drop = None;
        } else {
            ctx.request_repaint();
            return;
        }
    }
    let Some(root) = app.drop_open else { return };
    let Some(_root_col) = app.cfg.cols.iter().find(|c| c.id == root).cloned() else {
        app.drop_open = None; app.drop_layer = None; return;
    };
    // 關閉：Esc。
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.drop_open = None; app.drop_layer = None; return;
    }
    let target = app.drop_layer.unwrap_or(root);
    let Some(tcol) = app.cfg.cols.iter().find(|c| c.id == target).cloned() else {
        app.drop_layer = None; return;
    };
    let kids = app.col_children(target);
    let mut cont: Vec<u64> = Vec::new();
    for k in kids {
        match app.cfg.cols.iter().find(|c| c.id == k) {
            Some(c) if !c.no_container => cont.push(k),
            Some(_) => {}
            None => {}
        }
    }
    // 第二層不得出現任何子容器列（髒資料濾掉）。
    if app.drop_layer.is_some() { cont.clear(); }
    // 段二「只讀磚」＝該容器（或子容器）自己收著的書籤條目 items，不是 Col 實體；
    // 不可收東西、不可改名，點資料夾開資料夾、點照片進預覽。不改 items 語義／守衛／資料層。
    let ro: Vec<std::path::PathBuf> = tcol.items.iter()
        .map(|i| std::path::PathBuf::from(&i.path)).collect();
    let label_of = |p: &std::path::Path| -> String {
        p.file_stem().map(|s| s.to_string_lossy().into_owned())
            .or_else(|| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| p.display().to_string())
    };

    let mut drill: Option<u64> = None;
    let mut open_ro: Option<std::path::PathBuf> = None;
    let mut select_ro: Option<std::path::PathBuf> = None;
    let mut back = false;
    let dd_id = egui::Id::new("col_drop");
    let area_out = egui::Area::new(dd_id)
        .order(egui::Order::Foreground)
        .fixed_pos(app.drop_pos)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin { left: 6.0, right: 6.0, top: 6.0, bottom: 6.0 })
                .shadow(crate::theme::pulse_frame_shadow())
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    let weak = p.weak;
                    let ink = p.text;
                    // 頂部容器名 10px weak。
                    let (tr, _) = ui.allocate_exact_size(Vec2::new(208.0, 20.0), egui::Sense::hover());
                    ui.painter().text(Pos2::new(tr.min.x, tr.center().y), Align2::LEFT_CENTER,
                        fit_text(&crate::opencc::to_traditional(&tcol.name), 10.0, 200.0),
                        FontId::proportional(10.0), weak);
                    // 第二層：頂部一列「‹ 返回」。
                    if app.drop_layer.is_some() {
                        let (br, brsp) = ui.allocate_exact_size(Vec2::new(208.0, 30.0), egui::Sense::click());
                        if brsp.hovered() { ui.painter().rect_filled(br, 6.0, p.hover); }
                        ui.painter().text(Pos2::new(br.min.x + 4.0, br.center().y), Align2::LEFT_CENTER,
                            "‹ 返回", FontId::proportional(11.5), ink);
                        if brsp.clicked() { back = true; }
                    }
                    ui.vertical(|ui| {
                        // ── 子容器段（僅第一層；有子容器才畫，否則併入空態）──
                        // ── 子容器段（僅第一層）──
                        if app.drop_layer.is_none() {
                            if !cont.is_empty() {
                                let (hr, _) = ui.allocate_exact_size(Vec2::new(208.0, 24.0), egui::Sense::hover());
                                ui.painter().text(Pos2::new(hr.min.x, hr.center().y), Align2::LEFT_CENTER,
                                    "子收藏夾", FontId::proportional(10.0), weak);
                                ui.painter().hline(hr.x_range(), hr.max.y - 0.5, Stroke::new(1.0_f32, weak));
                                for k in &cont {
                                    let Some(kc) = app.cfg.cols.iter().find(|c| c.id == *k).cloned() else { continue };
                                    let (rr, rsp) = ui.allocate_exact_size(Vec2::new(208.0, 30.0), egui::Sense::click());
                                    if rsp.hovered() { ui.painter().rect_filled(rr, 6.0, p.hover); }
                                    ui.painter().text(Pos2::new(rr.min.x + 16.0, rr.center().y), Align2::LEFT_CENTER,
                                        fit_text(&crate::opencc::to_traditional(&kc.name), 11.5, 170.0),
                                        FontId::proportional(11.5), ink);
                                    ui.painter().text(Pos2::new(rr.max.x - 10.0, rr.center().y), Align2::CENTER_CENTER,
                                        "›", FontId::proportional(11.0), weak);
                                    // 收藏磚統一：單擊只選中，雙擊才鑽入子收藏夾。
                                    if rsp.clicked() { app.col_sel = Some(*k); }
                                    if rsp.double_clicked() { drill = Some(*k); }
                                }
                            } else {
                                let (er, _) = ui.allocate_exact_size(Vec2::new(208.0, 30.0), egui::Sense::hover());
                                ui.painter().text(Pos2::new(er.min.x + 4.0, er.center().y), Align2::LEFT_CENTER,
                                    "這裡沒有子收藏夾", FontId::proportional(10.0), weak);
                            }
                        }
                        // ── 只讀磚段：列本容器／子容器自己的 items 書籤條目 ──
                        if ro.is_empty() {
                            let (er, _) = ui.allocate_exact_size(Vec2::new(208.0, 30.0), egui::Sense::hover());
                            ui.painter().text(Pos2::new(er.min.x + 4.0, er.center().y), Align2::LEFT_CENTER,
                                "這裡沒有只讀磚", FontId::proportional(10.0), weak);
                        } else {
                            // 只有一段時不畫段標題。
                            if app.drop_layer.is_none() && !cont.is_empty() {
                                let (hr, _) = ui.allocate_exact_size(Vec2::new(208.0, 24.0), egui::Sense::hover());
                                ui.painter().text(Pos2::new(hr.min.x, hr.center().y), Align2::LEFT_CENTER,
                                    "只讀磚", FontId::proportional(10.0), weak);
                                ui.painter().hline(hr.x_range(), hr.max.y - 0.5, Stroke::new(1.0_f32, weak));
                            }
                            for ph in &ro {
                                let is_dir = ph.is_dir();
                                let (rr, rsp) = ui.allocate_exact_size(Vec2::new(208.0, 30.0), egui::Sense::click());
                                if rsp.hovered() { ui.painter().rect_filled(rr, 6.0, p.hover); }
                                ui.painter().text(Pos2::new(rr.min.x + 16.0, rr.center().y), Align2::LEFT_CENTER,
                                    fit_text(&crate::opencc::to_traditional(&label_of(ph)), 11.5, 170.0),
                                    FontId::proportional(11.5), ink);
                                if is_dir {
                                    ui.painter().text(Pos2::new(rr.max.x - 10.0, rr.center().y), Align2::CENTER_CENTER,
                                        "›", FontId::proportional(11.0), weak);
                                }
                                // 全軟件統一：只讀磚條目單擊只選中（資料夾／照片都一樣），雙擊才進目標。
                                if rsp.clicked() && !rsp.double_clicked() { select_ro = Some(ph.clone()); }
                                if rsp.double_clicked() { open_ro = Some(ph.clone()); }
                            }
                        }
                    });
                });
        });
    // 點外面關閉（egui 偵測落在 Area 外的點擊）。
    let outside = area_out.response.clicked_elsewhere();
    if back { app.drop_layer = None; return; }
    if let Some(k) = drill { app.drop_layer = Some(k); return; }
    if let Some(d) = select_ro {
        if d.is_dir() {
            app.tab_state.dir_sel = Some(d);
            app.sel.clear();
            app.focus = None;
        } else {
            app.tab_state.dir_sel = None;
            app.sel.clear();
            app.sel.insert(d.clone());
            app.focus = Some(d);
        }
    }
    if let Some(ph) = open_ro {
        app.drop_open = None; app.drop_layer = None;
        if ph.is_dir() {
            acts.push(Act::Open(crate::app::Source::Folder(ph)));
        } else {
            // 照片＝進預覽：與縮圖牆點格同一套（focus／sel、回收藏葉、開父資料夾）。
            app.focus = Some(ph.clone());
            app.sel.clear();
            app.sel.insert(ph.clone());
            app.home = false;
            app.home_exp = None;
            app.bm_note_open_keep_tab();
            if let Some(par) = ph.parent() {
                acts.push(Act::Open(crate::app::Source::Folder(par.to_path_buf())));
            }
        }
        return;
    }
    if outside { app.drop_open = None; app.drop_layer = None; }
}

pub(crate) fn draw_col_expand(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let now = ctx.input(|i| i.time);
    // 開合進度：home_exp＝開啟中；home_exp_close＝關閉反向收斂中（同 300ms 倒放）。
    // 回溯：AOSP FolderAnimationManager 實測 200ms（config.xml:49），本案依使用者口徑 300ms。
    let (eid, t): (u64, f32) = if let Some(eid) = app.home_exp {
        let t = ((now - app.home_exp_t) / 0.30).clamp(0.0, 1.0) as f32;
        (eid, t)
    } else if let Some((cid, ct0)) = app.home_exp_close {
        let ct = 1.0 - ((now - ct0) / 0.30).clamp(0.0, 1.0) as f32;
        if ct <= 0.0 { app.home_exp_close = None; return; }
        (cid, ct)
    } else { return };
    let Some(col) = app.cfg.cols.iter().find(|c| c.id == eid).cloned() else {
        app.home_exp = None; app.home_exp_close = None; return;
    };
    // 只讀磚不是容器，永不張開面板：雙擊才在縮圖區開其參考資料夾（見 ro_brick_decision）。
    if col.no_container {
        app.home_exp = None; app.home_exp_close = None; return;
    }
    // 3b：就地鑽入子容器時，面板內容換成該子容器；返回回頂層容器。
    let tid = app.home_exp_layer.unwrap_or(eid);
    let tcol = app.cfg.cols.iter().find(|c| c.id == tid).cloned().unwrap_or(col.clone());
    // 子容器段：底下還能再收的容器磚；鑽入第二層後不論髒資料與否都不再出現子容器列。
    let cont_ids: Vec<u64> = if app.home_exp_layer.is_some() { Vec::new() } else {
        app.col_children(tid).into_iter()
            .filter(|k| app.cfg.cols.iter().find(|c| c.id == *k).map(|c| !c.no_container).unwrap_or(false))
            .collect()
    };
    let k = 1.0 - (1.0 - t).powi(3);
    if t > 0.0 && t < 1.0 { ctx.request_repaint(); }

    let scr = ctx.screen_rect();
    let n = tcol.items.len();
    let per = 12usize;
    let ncol = 4usize;
    let pgs = ((n + per - 1) / per).max(1);
    if app.home_exp_pg >= pgs { app.home_exp_pg = pgs - 1; }
    let shown: Vec<std::path::PathBuf> = tcol.photos().into_iter()
        .skip(app.home_exp_pg * per).take(per).collect();
    let rows = ((shown.len().max(1) + ncol - 1) / ncol) as f32;
    let cell = 84.0f32;
    let label_h = 18.0f32;
    let slot_h = cell + label_h;
    let gap = 12.0f32;
    let pad = 24.0f32;
    // 安卓資料夾張開：標題在面板正上方居中（面板內，不是面板外），底下一排／多排圖示。
    let title_h = 52.0f32;
    let dots = if pgs > 1 { 26.0f32 } else { 0.0 };
    // 子容器段高度（段標題 18px＋格徑）；無子容器整段不畫。
    let cont_rows = ((cont_ids.len().max(0) + ncol - 1) / ncol) as f32;
    let cont_h = if cont_ids.is_empty() { 0.0 } else { cont_rows * cell + (cont_rows - 1.0) * gap + 18.0 };
    let ro_h = rows * slot_h + (rows - 1.0) * gap;
    let tw = (ncol as f32 * cell + (ncol as f32 - 1.0) * gap + pad * 2.0).max(260.0);
    let th = title_h + cont_h + ro_h + dots + pad;
    let a = app.home_exp_a;
    // Win11 式錨定：面板水平中心對齊圖標中心，不左右偏掛；垂直優先圖標正上方，
    // 上方放不下才翻到圖標正下方。兩軸都以圖標為準，不允許偏離圖標。
    let gap_to_brick = 10.0f32;
    let target = if a == Rect::NOTHING {
        Rect::from_center_size(scr.center(), Vec2::new(tw, th))
    } else {
        let x = (a.center().x - tw * 0.5)
            .clamp(scr.min.x + 12.0, (scr.max.x - tw - 12.0).max(scr.min.x + 12.0));
        let above_y = a.min.y - gap_to_brick - th;
        let below_y = a.max.y + gap_to_brick;
        let y = if above_y >= scr.min.y + 12.0 { above_y } else { below_y };
        let y = y.clamp(scr.min.y + 12.0, (scr.max.y - th - 12.0).max(scr.min.y + 12.0));
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw, th))
    };
    app.home_exp_panel = target;
    // 圖示張開的起點＝磚心（面板貼在磚旁，兩者同一組）
    let c0 = if a == Rect::NOTHING { target.center() } else { a.center() };
    let from = if a == Rect::NOTHING { target } else { a };
    // 磚矩形 → 面板矩形：四邊同時插值（安卓的「圖示漲成資料夾」就是這個）
    let cur = Rect::from_min_max(
        Pos2::new(from.min.x + (target.min.x - from.min.x) * k, from.min.y + (target.min.y - from.min.y) * k),
        Pos2::new(from.max.x + (target.max.x - from.max.x) * k, from.max.y + (target.max.y - from.max.y) * k),
    );
    let rad = 12.0 * (1.0 - k) + 20.0 * k;
    let nm = crate::opencc::to_traditional(&tcol.name);
    let mut hit_cell_double: Option<std::path::PathBuf> = None;
    let mut nav_dir = false;
    let mut drill: Option<u64> = None;
    let mut go_back = false;
    let drop_now = {
        let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false) || app.drag_dir.is_some();
        let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        if app.home_exp.is_some() && dragging && ctx.input(|i| i.pointer.any_released()) && q.map(|q| target.expand(4.0).contains(q)).unwrap_or(false) {
            app.drag_files.clone().filter(|v| !v.is_empty()).or_else(|| app.drag_dir.clone().map(|d| vec![d]))
        } else { None }
    };
    egui::Area::new(egui::Id::new("col_expand_card"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let pa = ui.painter().with_clip_rect(scr);
            // 1) scrim：整幕壓暗（安卓資料夾開啟時的 dim）
            let scrim_a = (0.42 * k * 255.0) as u8;
            pa.rect_filled(scr, 0.0, Color32::from_black_alpha(scrim_a));
            // 2) 面板：深色半透明 + 一點投影，圓角跟隨動畫
            pa.rect_filled(cur.translate(Vec2::new(0.0, 10.0)).shrink(2.0), rad, Color32::from_black_alpha((70.0 * k) as u8));
            pa.rect_filled(cur, rad, Color32::from_rgba_unmultiplied(34, 37, 44, (236.0 * k) as u8));
            pa.rect_stroke(cur, rad, Stroke::new(1.0_f32, Color32::from_white_alpha((30.0 * k) as u8)));
            // scrim 互動先於內容註冊：egui 同層最後插入＝最上層，先註冊才不會蓋過面板內格子。
            let bg = ui.interact(scr, egui::Id::new("col_exp_scrim"), Sense::click());
            // 3) 資料夾名：面板**內**、頂端居中（照安卓資料夾張開的標題位置；不在面板外飄）
            let fa = (((t - 0.60) / 0.032).clamp(0.0, 1.0)) as f32;
            if fa > 0.0 {
                let ty = target.min.y + title_h * 0.5;
                pa.text(Pos2::new(target.center().x, ty), Align2::CENTER_CENTER,
                    fit_text(&nm, 17.0, target.width() - pad * 2.0),
                    FontId::proportional(17.0), Color32::from_white_alpha((245.0 * fa) as u8));
            }
            // 4) 面板內容：返回列 → 子容器段 → 只讀磚段。
            // 子 Ui 綁在 target 矩形上，配置槽的布局起點＝面板左上角（對齊繪製矩形，命中才有效）。
            let content_top = target.min.y + title_h;
            let mut inner = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(Pos2::new(target.min.x + pad, content_top),
                        Vec2::new(target.width() - pad * 2.0, target.max.y - content_top - pad)))
                    .layout(egui::Layout::top_down(egui::Align::LEFT)));
            // 4a) 返回鈕：面板左上角常顯。第二層＝回上層容器；頂層＝收起面板（跟點面板外同一條收合路徑）。
            let bb = Rect::from_min_size(Pos2::new(target.min.x + 10.0, target.min.y + 13.0), Vec2::new(58.0, 26.0));
            let bk = ui.interact(bb, egui::Id::new(("col_exp_back", eid)), Sense::click());
            if fa > 0.0 {
                pa.rect_filled(bb, 7.0, Color32::from_white_alpha(if bk.hovered() { 52 } else { 26 }));
                pa.text(bb.center(), Align2::CENTER_CENTER, "‹ 返回",
                    FontId::proportional(12.0), Color32::from_white_alpha(235));
            }
            if bk.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            if bk.clicked() {
                if app.home_exp_layer.is_some() { go_back = true; }
                else {
                    app.home_exp_close = Some((eid, now));
                    app.home_exp = None;
                    app.home_exp_pg = 0;
                    app.home_exp_panel = Rect::NOTHING;
                }
            }
            // 4b) 子容器段（無子容器整段不畫）。
            if !cont_ids.is_empty() {
                let (tr, _) = inner.allocate_exact_size(Vec2::new(target.width() - pad * 2.0, 18.0), Sense::hover());
                pa.text(Pos2::new(tr.min.x, tr.center().y), Align2::LEFT_CENTER, "子收藏夾",
                    FontId::proportional(10.0), Color32::from_white_alpha(150));
                // 子收藏夾：繼承父容器色系，在父色鄰近板色中挑一顆，與父不同色、兄弟拉開。
                let parent_rgb = crate::wairo::assigned(&format!("col:{tid}")).unwrap_or([76, 100, 115]);
                let mut kid_used: Vec<[u8; 3]> = Vec::new();
                for (ci, chunk) in cont_ids.chunks(ncol).enumerate() {
                    if ci > 0 { let _ = inner.allocate_exact_size(Vec2::new(target.width() - pad * 2.0, gap), Sense::hover()); }
                    inner.horizontal(|ui| {
                        for &cid in chunk {
                            let (r, rsp) = ui.allocate_exact_size(Vec2::splat(cell), Sense::click());
                            let ccol = app.cfg.cols.iter().find(|c| c.id == cid);
                            let krgb = crate::wairo::alloc_child(&format!("col:{cid}"), parent_rgb, &kid_used);
                            kid_used.push(krgb);
                            let kc = Color32::from_rgb(krgb[0], krgb[1], krgb[2]);
                            pa.rect_filled(r, 10.0, kc);
                            let khl = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() * 0.42));
                            pa.rect_filled(khl, egui::Rounding::same(10.0), Color32::from_white_alpha(28));
                            let cn = ccol.map(|c| crate::opencc::to_traditional(&c.name)).unwrap_or_default();
                            pa.text(Pos2::new(r.center().x, r.max.y - 12.0), Align2::CENTER_BOTTOM,
                                fit_text(&cn, 11.5, r.width() - 12.0), FontId::proportional(11.5),
                                Color32::from_white_alpha(235));
                            // 收藏磚統一：單擊只選中，雙擊才鑽入子收藏夾。
                            if rsp.clicked() { app.col_sel = Some(cid); }
                            if rsp.double_clicked() { drill = Some(cid); }
                        }
                    });
                }
            }
            // 圖片格：整排依實際張數居中（安卓資料夾裡圖示是置中的，不是貼左邊）。
            let row_n = (shown.len().min(ncol)).max(1) as f32;
            let row_w = row_n * cell + (row_n - 1.0) * gap;
            let gx0 = target.center().x - row_w * 0.5;
            let cont_h = if cont_ids.is_empty() { 0.0 } else { 18.0 + cont_rows * cell + (cont_rows - 1.0) * gap };
            let gy0 = content_top + cont_h;
            let opening = app.home_exp.is_some();
            for (i2, ph) in shown.iter().enumerate() {
                let delay = i2 as f32 * 0.020;
                let ia = egui::emath::easing::cubic_out(
                    (((t - delay) / 0.30).clamp(0.0, 1.0)) as f32);
                let gx = i2 % ncol;
                let gy = i2 / ncol;
                let r = Rect::from_min_size(
                    Pos2::new(gx0 + gx as f32 * (cell + gap), gy0 + gy as f32 * slot_h),
                    Vec2::splat(cell));
                let label_r = Rect::from_min_size(
                    Pos2::new(r.min.x, r.max.y), Vec2::new(cell, label_h));
                let pc = Pos2::new(
                    c0.x + (r.center().x - c0.x) * (0.72 + 0.28 * ia),
                    c0.y + (r.center().y - c0.y) * (0.72 + 0.28 * ia));
                let rr = Rect::from_center_size(pc, r.size() * (0.72 + 0.28 * ia));
                pa.rect_filled(rr, 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, (10.0 * ia) as u8));
                if let Some(tex) = col_thumb_tex(app, ph, cell * 2.0) {
                    let sz = ui.ctx().tex_manager().read().meta(tex)
                        .map(|m| Vec2::new(m.size[0] as f32, m.size[1] as f32)).unwrap_or(Vec2::new(1.0, 1.0));
                    let car = rr.width() / rr.height().max(1.0);
                    let iar = sz.x / sz.y.max(1.0);
                    let uv = if iar > car {
                        let w = car / iar;
                        Rect::from_min_max(Pos2::new((1.0 - w) / 2.0, 0.0), Pos2::new((1.0 + w) / 2.0, 1.0))
                    } else {
                        let h = iar / car;
                        Rect::from_min_max(Pos2::new(0.0, (1.0 - h) / 2.0), Pos2::new(1.0, (1.0 + h) / 2.0))
                    };
                    pa.image(tex, rr, uv, Color32::from_white_alpha((255.0 * ia) as u8));
                }
                // 圖示下方名稱小標籤（安卓桌面圖標下帶名字）；去副檔名、轉繁體。
                let file_nm = ph.file_stem().map(|s| s.to_string_lossy().into_owned())
                    .or_else(|| ph.file_name().map(|s| s.to_string_lossy().into_owned()))
                    .unwrap_or_default();
                pa.text(label_r.center(), Align2::CENTER_CENTER,
                    fit_text(&crate::opencc::to_traditional(&file_nm), 10.5, cell - 6.0),
                    FontId::proportional(10.5), Color32::from_white_alpha((220.0 * ia) as u8));
                let slot = r.union(label_r);
                let ci = ui.interact(slot, egui::Id::new(("col_exp_cell", eid, app.home_exp_pg, i2)), Sense::click_and_drag());
                if ci.hovered() {
                    pa.rect_filled(r.translate(Vec2::new(0.0, -2.0)), 10.0, Color32::from_white_alpha(26));
                }
                if opening && ci.clicked() {
                    // 收藏磚統一：單擊只選中（含 Ctrl/Shift 多選），雙擊才開目標。
                    let add = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
                    if add {
                        if app.sel.contains(ph) { app.sel.remove(ph); }
                        else { app.sel.insert(ph.clone()); }
                        app.focus = Some(ph.clone());
                    } else {
                        app.sel.clear();
                        app.sel.insert(ph.clone());
                        app.focus = Some(ph.clone());
                        if ph.is_dir() { app.tab_state.dir_sel = Some(ph.clone()); }
                        else { app.tab_state.dir_sel = None; }
                    }
                }
                // 雙擊才是「開啟」：資料夾進它自己，照片進預覽。
                if opening && ci.double_clicked() { hit_cell_double = Some(ph.clone()); }
                if opening && ci.secondary_clicked() { nav_dir = true; }
                // 從容器展開卡起拖：把這一格（照片／資料夾）交給全域拖曳鏈，並記住來源容器。
                // 放開在面板外 → 從來源容器移除這條引用（不刪磁碟檔）；放開在別的收藏夾 →
                // flush_drop 照收，等於把成員搬到另一個收藏夾。位移 <6px 仍走上面的選中／雙擊路徑。
                if opening && (ci.drag_started() || (ci.is_pointer_button_down_on() && app.drag_files.is_none())) {
                    let mut list: Vec<PathBuf> = app.sel.iter().cloned().collect();
                    if !list.contains(ph) { list = vec![ph.clone()]; }
                    app.drag_files = Some(list);
                    if ph.is_dir() { app.drag_dir = Some(ph.clone()); }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                // 來源標記只在「真的拖起來」時寫：單擊（位移 <6px）不寫，
                // 免得放開時把點開照片誤判成「移出容器」。
                if opening && ci.drag_started() {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("col_exp_drag_src"), tid));
                }
            }
            // 5) 頁點（多頁時）
            if pgs > 1 {
                let dy = target.max.y - 16.0;
                let dw = 5.0f32; let dgap = 7.0f32;
                let total = (pgs - 1) as f32 * (dw + dgap) + 14.0;
                let mut x = target.center().x - total * 0.5;
                for i2 in 0..pgs {
                    let w = if i2 == app.home_exp_pg { 14.0 } else { dw };
                    let r = Rect::from_center_size(Pos2::new(x + w * 0.5, dy), Vec2::new(w, dw));
                    let rsp = ui.interact(r.expand(5.0), egui::Id::new(("col_exp_dot", eid, i2)), Sense::click());
                    let al = if i2 == app.home_exp_pg { 235 } else if rsp.hovered() { 190 } else { 110 };
                    pa.rect_filled(r, dw * 0.5, Color32::from_white_alpha(al));
                    if rsp.clicked() { app.home_exp_pg = i2; }
                    x += w + dgap;
                }
            }
            // 6) scrim 吃點擊：面板外圍＝收回（反向收斂 300ms）。
            // 張開那一幀的同一顆點擊不能拿來關（不然剛點開就被自己關掉），前 120ms 不認。
            let q = ctx.input(|i| i.pointer.interact_pos());
            let settled = (now - app.home_exp_t) > 0.12;
            if opening && ((settled && bg.clicked()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
                && q.map(|q| !target.expand(6.0).contains(q)).unwrap_or(true) {
                app.home_exp_close = Some((eid, now));
                app.home_exp = None;
                app.home_exp_layer = None;
                app.home_exp_panel = Rect::NOTHING;
            }
            let _ = p;
        });
    if go_back {
        app.home_exp_layer = None;
        app.home_exp_pg = 0;
    }
    if let Some(cid) = drill {
        app.home_exp_layer = Some(cid);
        app.home_exp_pg = 0;
    }
    if nav_dir {
        app.home_exp = None;
        acts.push(Act::ColNav(eid));
    }
    // 只有雙擊才開目標：容器裡的普通資料夾進「資料夾本身」看照片，
    // 圖片則回退到所在資料夾並聚焦該圖；單擊已在格子上只做選中。
    if let Some(ph) = hit_cell_double {
        app.focus = Some(ph.clone());
        app.sel.clear();
        app.sel.insert(ph.clone());
        app.home = false;
        app.home_exp = None;
        app.bm_note_open_keep_tab();
        let ps = ph.to_string_lossy().to_string();
        let dir = match crate::app::ro_brick_decision(false, false, &[ps]) {
            crate::app::BrickClick::OpenFolder(d) => Some(d),
            crate::app::BrickClick::OpenFile(f) => f.parent().map(|p| p.to_path_buf()),
            _ => None,
        };
        if let Some(dir) = dir { acts.push(Act::Open(crate::app::Source::Folder(dir))); }
    }
    if let Some(fs) = drop_now {
        let shell = col.no_container;
        if shell {
            app.toast = Some((format!("「{}」是拖進來的收藏文件夾，不是收藏夾（不能放東西在裡面）", col.name), 0.0));
            app.drag_files = None; app.drag_dir = None;
        } else {
            let (dirs, files) = crate::app::split_drop_dirs(&fs);
            if !dirs.is_empty() {
                let kk = app.col_add(eid, &dirs);
                app.col_touch(eid);
                app.col_drop_bounce = Some(crate::app::ColDropBounce { id: eid, t0: now });
                app.toast = Some((format!("已放入「{}」· {} 個資料夾", col.name, kk), 0.0));
            }
            if !files.is_empty() {
                app.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
            }
            app.drag_files = None; app.drag_dir = None;
        }
    }
    // 從容器展開卡拖出、放開在面板外 → 從來源容器移除該成員引用（不刪磁碟檔）。
    // 只有「本卡內起拖」（上面寫了 col_exp_drag_src）才算；外面拖進來的東西不處理。
    // 落點若剛好是別的收藏夾／關鍵字／麵包屑，flush_drop 仍會照常接手搬移或打標。
    let drag_src: Option<u64> = ctx.data(|d| d.get_temp(egui::Id::new("col_exp_drag_src")));
    if let Some(src_id) = drag_src {
        ctx.data_mut(|d| d.remove_temp::<u64>(egui::Id::new("col_exp_drag_src")));
        let released = ctx.input(|i| i.pointer.any_released());
        if released {
            let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            let out_of_panel = q.map(|p| !target.expand(4.0).contains(p)).unwrap_or(false);
            if out_of_panel {
                if let Some(fs) = app.drag_files.clone() {
                    let mut removed = 0usize;
                    for p in &fs {
                        let ps = p.to_string_lossy().to_string();
                        let before = app.cfg.cols.iter().find(|c| c.id == src_id).map(|c| c.items.len()).unwrap_or(0);
                        app.col_remove_photo(src_id, &ps);
                        let after = app.cfg.cols.iter().find(|c| c.id == src_id).map(|c| c.items.len()).unwrap_or(0);
                        if after < before { removed += 1; }
                    }
                    if removed > 0 {
                        app.toast = Some((format!("已從收藏夾移出 {} 項（檔案還在原處）", removed), 0.0));
                    }
                }
            }
        }
    }
}

/// 關鍵字容器展開浮層：與收藏夾浮層同型（scrim＋深色圓角面板＋返回鈕＋錨定磚旁），
/// 資料源是標籤樹子節點。有子標籤的磚就地鑽下一層；葉子標籤點開＝篩出該標籤照片並收合。
pub(crate) fn draw_kw_expand(ctx: &egui::Context, app: &mut App, acts: &mut Vec<Act>) {
    let now = ctx.input(|i| i.time);
    let (open_path, t): (String, f32) = if let Some(p) = &app.kw_exp {
        let t = ((now - app.kw_exp_t) / 0.30).clamp(0.0, 1.0) as f32;
        (p.clone(), t)
    } else if let Some((p, t0)) = &app.kw_exp_close {
        let ct = 1.0 - ((now - t0) / 0.30).clamp(0.0, 1.0) as f32;
        if ct <= 0.0 { app.kw_exp_close = None; return; }
        (p.clone(), ct)
    } else { return };

    let cur_path = app.kw_exp_layer.clone().unwrap_or(open_path.clone());
    let Some(node) = app.find_tag_node(&cur_path) else {
        app.kw_exp = None; app.kw_exp_layer = None; app.kw_exp_close = None; return;
    };
    let kids = node.children.clone();

    let k = 1.0 - (1.0 - t).powi(3);
    if t > 0.0 && t < 1.0 { ctx.request_repaint(); }

    let scr = ctx.screen_rect();
    let cell = 84.0f32;
    let label_h = 18.0f32;
    let gap = 12.0f32;
    let pad = 24.0f32;
    let ncol = 4usize;
    let rows = ((kids.len().max(1) + ncol - 1) / ncol) as f32;
    let title_h = 52.0f32;
    let body_h = rows * (cell + label_h) + (rows - 1.0) * gap;
    let tw = (ncol as f32 * cell + (ncol as f32 - 1.0) * gap + pad * 2.0).max(260.0);
    let th = title_h + body_h + pad;
    let a = app.kw_exp_a;
    let target = if a == Rect::NOTHING {
        Rect::from_center_size(scr.center(), Vec2::new(tw, th))
    } else {
        let x = (a.center().x - tw * 0.5)
            .clamp(scr.min.x + 12.0, (scr.max.x - tw - 12.0).max(scr.min.x + 12.0));
        let above_y = a.min.y - 10.0 - th;
        let below_y = a.max.y + 10.0;
        let y = if above_y >= scr.min.y + 12.0 { above_y } else { below_y };
        let y = y.clamp(scr.min.y + 12.0, (scr.max.y - th - 12.0).max(scr.min.y + 12.0));
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw, th))
    };
    let c0 = if a == Rect::NOTHING { target.center() } else { a.center() };
    let from = if a == Rect::NOTHING { target } else { a };
    let cur = Rect::from_min_max(
        Pos2::new(from.min.x + (target.min.x - from.min.x) * k, from.min.y + (target.min.y - from.min.y) * k),
        Pos2::new(from.max.x + (target.max.x - from.max.x) * k, from.max.y + (target.max.y - from.max.y) * k),
    );
    let rad = 12.0 * (1.0 - k) + 20.0 * k;
    let nm = crate::opencc::to_traditional(&node.name);

    let mut drill: Option<String> = None;
    let mut open_leaf: Option<String> = None;
    let mut go_back = false;
    let mut close_now = false;

    egui::Area::new(egui::Id::new("kw_expand_card"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            ui.set_clip_rect(scr);
            let pa = ui.painter().with_clip_rect(scr);
            let scrim_a = (0.42 * k * 255.0) as u8;
            pa.rect_filled(scr, 0.0, Color32::from_black_alpha(scrim_a));
            pa.rect_filled(cur.translate(Vec2::new(0.0, 10.0)).shrink(2.0), rad, Color32::from_black_alpha((70.0 * k) as u8));
            pa.rect_filled(cur, rad, Color32::from_rgba_unmultiplied(34, 37, 44, (236.0 * k) as u8));
            pa.rect_stroke(cur, rad, Stroke::new(1.0_f32, Color32::from_white_alpha((30.0 * k) as u8)));
            // scrim 最先註冊＝最底層，不搶返回鈕與子磚的按下（egui 同層取最後註冊者為頂層）。
            let bg = ui.interact(scr, egui::Id::new("kw_exp_scrim"), Sense::click());

            let fa = (((t - 0.60) / 0.032).clamp(0.0, 1.0)) as f32;
            if fa > 0.0 {
                let ty = target.min.y + title_h * 0.5;
                pa.text(Pos2::new(target.center().x, ty), Align2::CENTER_CENTER,
                    fit_text(&nm, 17.0, target.width() - pad * 2.0),
                    FontId::proportional(17.0), Color32::from_white_alpha((245.0 * fa) as u8));
            }

            let bk_btn = Rect::from_min_size(Pos2::new(target.min.x + 10.0, target.min.y + 13.0), Vec2::new(58.0, 26.0));
            // 命中區放大到整條標題列，避免小矩形因指標偏移落空；外觀仍只畫小按鈕。
            let bb = Rect::from_min_size(Pos2::new(target.min.x, target.min.y), Vec2::new(target.width(), title_h));
            let mut bk_ui = ui.new_child(egui::UiBuilder::new().max_rect(bb).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let (_, bk) = bk_ui.allocate_exact_size(bb.size(), Sense::click());
            if fa > 0.0 {
                pa.rect_filled(bk_btn, 7.0, Color32::from_white_alpha(if bk.hovered() { 52 } else { 26 }));
                pa.text(bk_btn.center(), Align2::CENTER_CENTER, "‹ 返回",
                    FontId::proportional(12.0), Color32::from_white_alpha(235));
            }
            if bk.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            if bk.clicked() {
                if app.kw_exp_layer.is_some() { go_back = true; } else { close_now = true; }
            }

            let content_top = target.min.y + title_h;
            let row_n = (kids.len().min(ncol)).max(1) as f32;
            let row_w = row_n * cell + (row_n - 1.0) * gap;
            let gx0 = target.center().x - row_w * 0.5;
            let parent_rgb = crate::wairo::assigned(&format!("tag:{cur_path}")).unwrap_or([76, 100, 115]);
            let mut used: Vec<[u8; 3]> = Vec::new();
            for (i2, kid) in kids.iter().enumerate() {
                let gx = i2 % ncol;
                let gy = i2 / ncol;
                let r = Rect::from_min_size(
                    Pos2::new(gx0 + gx as f32 * (cell + gap), content_top + gy as f32 * (cell + label_h)),
                    Vec2::splat(cell));
                let krgb = crate::wairo::alloc_child(&format!("tag:{}", kid.path), parent_rgb, &used);
                used.push(krgb);
                let kc = Color32::from_rgb(krgb[0], krgb[1], krgb[2]);
                pa.rect_filled(r, 10.0, kc);
                let khl = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() * 0.42));
                pa.rect_filled(khl, Rounding::same(10.0), Color32::from_white_alpha(28));
                let kind = node_icon_key(app, kid);
                let _ = kw_icon_draw(ui.painter(), Pos2::new(r.center().x, r.center().y - 6.0), &kind, Color32::WHITE, 18.0);
                let kn = crate::opencc::to_traditional(&kid.name);
                pa.text(Pos2::new(r.center().x, r.max.y - label_h * 0.5), Align2::CENTER_CENTER,
                    fit_text(&kn, 11.5, r.width() - 12.0), FontId::proportional(11.5),
                    Color32::from_white_alpha(235));
                let slot = r.union(Rect::from_min_size(Pos2::new(r.min.x, r.max.y), Vec2::new(cell, label_h)));
                let ci = ui.interact(slot, egui::Id::new(("kw_exp_cell", cur_path.as_str(), i2)), Sense::click());
                if ci.hovered() { pa.rect_filled(r.translate(Vec2::new(0.0, -2.0)), 10.0, Color32::from_white_alpha(26)); }
                if ci.clicked() {
                    if kid.children.is_empty() { open_leaf = Some(kid.path.clone()); }
                    else { drill = Some(kid.path.clone()); }
                }
            }

            let q = ctx.input(|i| i.pointer.interact_pos());
            let settled = (now - app.kw_exp_t) > 0.12;
            if app.kw_exp.is_some() && ((settled && bg.clicked()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
                && q.map(|q| !target.expand(6.0).contains(q)).unwrap_or(true) {
                close_now = true;
            }
            let _ = c0;
        });

    if go_back { app.kw_exp_layer = None; }
    if let Some(d) = drill { app.kw_exp_layer = Some(d); }
    let is_leaf = open_leaf.is_some();
    if let Some(leaf) = open_leaf.take() {
        app.kw_exp = None; app.kw_exp_layer = None; app.kw_exp_close = None;
        acts.push(Act::Open(Source::Keyword(leaf)));
    }
    if close_now && !is_leaf {
        app.kw_exp_close = Some((open_path.clone(), now));
        app.kw_exp = None;
        app.kw_exp_layer = None;
    }
}
