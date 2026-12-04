// 文件模式 UI（2026-11-30）。
// 隔離模式：進入切到專用分頁，退出還原收藏頁；開啟交系統預設程式，程式內不預覽正文。
// 收藏是虛擬參照，獨立存檔（doc_ 前綴），不進圖片 Col／fav2 體系，也不與影片簿 vd_ 混用。
// 雙欄狀態模型吸收 dc-rs 歷史棧與 Rove 分屏語意；本批為基礎框架。
// 視圖採檔案管理器通用四種：大圖示／小圖示／清單／詳細資訊；另移植圖片模式的
// 自適應／網格／瀑布流三種（只給圖片與影片；「普通」與縮圖關鍵字標籤不移植）。
// 「內容」視圖需獨立預覽面板，本批剔除。

use crate::docbook::{self, DocEntry, DocPane, DocTab};

/// 進入文件模式：尚未掃描就先掃本機文件；雙欄各建一個預設標籤。
pub(crate) fn doc_enter(app: &mut App) {
    // 獨立入口守衛：只有 jhenhuajing-doc 這個 exe 能進文件模式。
    if !crate::entry_allows(crate::EntryMode::Doc) {
        app.toast = Some(("請開啟「文件模式」獨立程式".into(), app.tick as f64));
        return;
    }
    // 隔離：進模式先清掉收藏夾／其他模式的拖曳殘態，避免舊 col_hold 擋下一顆磚。
    app.clear_pending_drag();
    // 圖片模式的 ACD 排序／篩選浮層是 Foreground 層，不清會直接浮在文件模式上。
    app.close_image_popups();
    // 單模式互斥：進文件前釋放圖片模式佔的記憶體。
    app.close_other_isolated("doc");
    app.release_image_memory();
    // 壓縮方案清單：舊設定檔可能是空清單，進模式時補「預設」。
    app.cfg.doc_zip.ensure();
    // 7z.exe 偵測原本在這裡同步跑：會啟動 5 次 `where` 子行程（每次數十～數百 ms），
    // 是「點右鍵進文件模式後卡很久」的元兇。改成懶偵測——只在真正打開壓縮面板時
    // 才做（見 ensure_sevenz_lazy），進入模式這一步不再有任何子行程／磁碟探測。
    if !app.doc.scanned {
        doc_scan_async(app);
    }
    if app.doc.tab.is_empty() {
        app.doc.tab = "all".into();
    }
    if app.doc.view.is_empty() {
        app.doc.view = "details".into();
    }
    // 單／雙欄預設雙欄（執行期狀態；進模式時補上預設值）。
    if !app.doc.dual { app.doc.dual = true; }
    if app.doc.pane_split <= 0.0 { app.doc.pane_split = 0.5; }
    let home = app
        .cfg
        .roots
        .first()
        .map(|r| r.to_string_lossy().into_owned())
        .unwrap_or_else(|| "此電腦".into());
    if app.doc.panes[0].tabs.is_empty() {
        app.doc.panes[0] = DocPane::new(&home);
    }
    if app.doc.panes[1].tabs.is_empty() {
        app.doc.panes[1] = DocPane::new(&home);
    }
    // 自動還原上次雙視窗工作階段（DC session.ini／cm_SaveTabs 語意）。
    if let Some(s) = app.cfg.doc_session_auto.clone() {
        docbook::restore_session(&mut app.doc, &s, &home);
    }
    app.doc.open = true;
    // 獨立入口啟動先落「文件主頁」：主頁是文件專屬落地頁（收藏夾／磁碟／常用資料夾），
    // 點磚或資料夾才進雙視窗。主頁狀態與圖片模式 app.home 是兩個不同欄位。
    if crate::entry_mode() == crate::EntryMode::Doc {
        app.doc.home = true;
        app.doc.home_fav_open = None;
    }
    app.bm_switch_tab("doc");
    app.mark_cfg_dirty();
}

/// 退出文件模式：清空選取，回到原本收藏頁；記住此夾手動選擇，不再自動切換。
pub(crate) fn doc_exit(app: &mut App) {
    // 獨立 exe 没有「回到圖片主程式」這種狀態：只能關窗退出。
    if crate::entry_mode() == crate::EntryMode::Doc { return; }
    // 自動保存雙視窗工作階段（DC SaveConfiguration／Pulse SaveChangedSession：
    // 失敗保持 dirty 讓下次有機會重試；這裡舊設定存在就保守不覆蓋為空）。
    let snap = docbook::snapshot_session(&app.doc, "auto",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    if snap.left.tabs.iter().any(|t| !t.path.is_empty())
        || snap.right.tabs.iter().any(|t| !t.path.is_empty()) {
        app.cfg.doc_session_auto = Some(snap);
        app.mark_cfg_dirty();
        app.save_cfg();
    }
    app.doc.open = false;
    app.doc.clear_all_sel();
    if let Some(d) = app.cur_dir() {
        app.mode_override.insert(d, "image".into());
    }
    app.bm_switch_tab(crate::app::TAB_FAV);
}

/// 背景掃描：進入文件模式／手动重新整理都不再阻塞 UI 執行緒。
/// 樂觀保留舊清單：第一次進模式時空白，但介面立刻可操作，掃完自動收進來。
fn doc_scan_async(app: &mut App) {
    if app.doc.scan_busy { return; }
    let roots = app.cfg.roots.clone();
    let ignores = app.cfg.ignore_dirs.clone();
    // 執行緒建立失敗時還要同步兜底，先留一份給主執行緒。
    let roots_fb = roots.clone();
    let ignores_fb = ignores.clone();
    let now = app.tick as f64;
    let (tx, rx) = std::sync::mpsc::channel();
    match std::thread::Builder::new().name("jhhj-doc-scan".to_string()).spawn(move || {
        let list = docbook::scan_docs(&roots, &ignores, now);
        let _ = tx.send(list);
    }) {
        Ok(_) => {
            app.doc.scan_rx = Some(rx);
            app.doc.scan_busy = true;
            app.doc.scanned = false;
        }
        Err(_) => {
            // 極端情況（執行緒資源不足）才退回同步掃描，保證功能不影響。
            app.doc.docs = docbook::scan_docs(&roots_fb, &ignores_fb, now);
            app.doc.scanned = true;
        }
    }
}

/// 每幀收取背景掃描結果；未回來時持續要下一幀，避免停在「掃描中」不動。
fn doc_poll_scan(ctx: &egui::Context, app: &mut App) {
    let Some(rx) = app.doc.scan_rx.take() else { return; };
    match rx.try_recv() {
        Ok(list) => {
            app.doc.docs = list;
            app.doc.scanned = true;
            app.doc.scan_busy = false;
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            app.doc.scan_rx = Some(rx);
            ctx.request_repaint();
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.doc.scan_busy = false;
            if app.doc.docs.is_empty() { app.doc.scanned = true; }
        }
    }
}

/// 單一晶片按鈕：回傳是否被點。寬度按字數算（CJK 約 13px／字，避免四字以上互相疊）。
fn doc_chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let w = 12.0 + label.chars().count() as f32 * 13.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    let bg = if on { Color32::from_rgb(211, 226, 238) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(r, 4.0, bg);
    ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(214, 214, 214)));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(11.0), Color32::from_rgb(40, 40, 40));
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.clicked()
}


/// 容器磚自訂色板：1–6 直接取 `wairo` 465 和色表的磁貼六色（單一真相源），
/// 0＝自動交給 alloc_color。換磚色選單與本函式共用同一張表，不再另建色名，
/// 也不再出現「色名查不到就 fallback 隨機色」。
fn doc_tint_rgb(tint: u8) -> Option<[u8; 3]> {
    if tint == 0 { return None; }
    crate::wairo::TILE_TINT_RGB.get(tint as usize - 1).copied()
}

/// 功能區大按鈕：圖示在上、兩行標籤在下（Office 的 rib_big 尺寸）。
/// 和色原色取色：只讀 `jpcolor::JP` 定義值，不改明度／色相／飽和。
fn wa(name: &str) -> Color32 {
    crate::jpcolor::JP.iter().find(|e| e.name == name)
        .map(|e| Color32::from_rgb(e.rgb[0], e.rgb[1], e.rgb[2]))
        .unwrap_or(Color32::from_rgb(145, 152, 159))
}


/// 把方案的設定壓成 3–4 行短句，供功能區「預設」格顯示（只顯示已存的內容）。
fn zip_cfg_lines(c: &crate::docbook::ZipCfg) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let fmt = if c.format.eq_ignore_ascii_case("7z") { "7Z" } else { "ZIP" };
    let lvl = if c.level == 0 { "僅打包".to_string() } else { format!("級別 {}", c.level) };
    out.push(format!("{} · {} · {}", fmt, c.method.to_uppercase(), lvl));
    let mut flags: Vec<&str> = Vec::new();
    if c.solid { flags.push("固實"); }
    if c.hide_names { flags.push("隱藏檔名"); }
    match c.pw_mode.as_str() {
        "pool" => flags.push("密碼池"),
        "random" => flags.push("隨機密碼"),
        "manual" if !c.password.is_empty() => flags.push("手填密碼"),
        _ => {}
    }
    if c.pw_to_name { flags.push("密碼進檔名"); }
    if c.sub_each { flags.push("子夾各包"); }
    if c.del_src { flags.push("刪來源"); }
    out.push(if flags.is_empty() { "無附加開關".to_string() } else { flags.join("·") });
    if c.use_template && !c.template.trim().is_empty() {
        out.push(format!("檔名 {}", c.template.trim()));
    } else if !c.out_dir.trim().is_empty() {
        out.push(format!("輸出 {}", shorten(&c.out_dir, 22)));
    } else {
        out.push("輸出 與來源同層".to_string());
    }
    let mut f: Vec<String> = Vec::new();
    if !c.include.trim().is_empty() { f.push(format!("只收 {}", c.include.trim())); }
    if !c.exclude.trim().is_empty() { f.push(format!("排除 {}", c.exclude.trim())); }
    if !f.is_empty() { out.push(shorten(&f.join("  "), 30)); }
    if !c.extra.trim().is_empty() { out.push(shorten(&format!("參數 {}", c.extra.trim()), 30)); }
    out.truncate(4);
    out
}

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n { return s.to_string(); }
    let head: String = s.chars().take(n.saturating_sub(1)).collect();
    format!("{}…", head)
}

/// 舊 icon 名稱 → DeckCraft 線條圖示（照 GitHub ildrm/deckcraft 的 icons.rs 畫法）。
/// 文件模式功能區从 emoji／彩色 PNG 全面改用這套 24×24 格線的程式畫線圖示，
/// 與圖片模式的 crate::icons 完全不同套、互不干擾。
fn dc_icon(name: &str) -> crate::dcui::Icon {
    use crate::dcui::Icon as I;
    match name {
        "folder" | "open" => I::Folder,
        "open_folder" => I::OpenFolder,
        "file" | "detail" | "thumb" | "scannew" => I::File,
        "clipboard" | "paste" => I::Paste,
        "copy" => I::Copy,
        "cut" => I::Cut,
        "delete" | "trash" => I::Delete,
        "edit" => I::Rename,
        "gear" => I::Gear,
        "grid" => I::Grid,
        "fit" => I::Eye,
        "list" => I::List,
        "key" => I::Lock,
        "layers" => I::Layers,
        "archive" => I::Archive,
        "filter" => I::Search,
        "plus" => I::Plus,
        "redo" => I::Refresh,
        "undo" => I::Undo,
        "star_fill" | "star" => I::Star,
        "home" | "主頁" => I::Home,
        "save" => I::Save,
        "export" => I::Export,
        "check" => I::Check,
        "image" | "photo" => I::Image,
        "box" => I::Box,
        "pen" => I::Pen,
        "eye" => I::Eye,
        "clock" => I::Clock,
        "link" => I::Link,
        "group" => I::Group,
        "info" => I::Info,
        "help" => I::Help,
        "lock" => I::Lock,
        "unlock" => I::Unlock,
        "close" => I::Close,
        _ => I::File,
    }
}

/// 大鈕：照 DeckCraft widgets.rs::big_button_ex——30px 線條圖示在上、一至兩行 11px 標籤在下，
/// 三態背景（選取／懸停），圓角 4。保留 62×58 外形以相容既有分組的固定寬度版面。
fn rb_big(ui: &mut Ui, icon: &str, label: &str, tint: Color32, active: bool, open: bool, p: &Pal) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(62.0, 60.0), Sense::click());
    let rc = rib_colors(p);
    let ink = if open { rc.ink } else { Color32::from_rgb(0xA8, 0xA8, 0xA8) };
    // 三態背景：選取 > 懸停（照 deckcraft bg()）。色的深淺沿用舊主題 tint，讓選取仍有品牌色。
    if active && open {
        ui.painter().rect_filled(rect, 4.0, p.sel);
    } else if resp.hovered() && open {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    // 圖示：DeckCraft 24×24 格線畫線圖示，墨色吃主題 ink，停用降 alpha（不再用彩色底板＋emoji）。
    let ic = dc_icon(icon);
    let ip = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 17.0), Vec2::splat(28.0));
    crate::dcui::paint(ui.painter(), ip, ic, if open { tint } else { ink }, !open);
    // 標籤：一至兩行，置中於圖示下方（照 deckcraft 的 y=39、行距 12.5 的排版精神）。
    let g = ui.painter().layout(label.to_string(), FontId::proportional(11.0), ink, 56.0);
    let gh = g.size().y;
    let ty = rect.min.y + 33.0 + ((rect.height() - 33.0) - gh).max(0.0) * 0.45;
    ui.painter().galley(Pos2::new(rect.center().x - g.size().x * 0.5, ty), g, ink);
    if resp.hovered() && open { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.clicked() && open
}

/// 功能區小按鈕：照 DeckCraft widgets.rs::small_button——17px 線條圖示＋單行標籤。
/// icon=None 時退回去圓點（給純文字切換用）。
fn rb_small(ui: &mut Ui, icon: Option<&str>, label: &str, tint: Color32, active: bool, p: &Pal) -> bool {
    let font = FontId::proportional(11.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font, p.text);
    let iw = if icon.is_some() { 18.0 } else { 10.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 14.0 + iw, 24.0), Sense::click());
    if active { ui.painter().rect_filled(rect, 4.0, p.sel); }
    else if resp.hovered() { ui.painter().rect_filled(rect, 4.0, p.hover); }
    let mut x = rect.min.x + 7.0;
    if icon.is_none() {
        ui.painter().circle_filled(Pos2::new(x + 3.0, rect.center().y), 2.5, tint);
        x += iw;
    }
    if let Some(k) = icon {
        crate::dcui::paint(
            ui.painter(),
            Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(15.0)),
            dc_icon(k),
            p.text,
            false,
        );
        x += iw;
    }
    ui.painter().galley(Pos2::new(x, rect.center().y - g.size().y * 0.5), g, p.text);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp.clicked()
}

/// 純圖標開關：ribbon 風格 24×24 線條圖標，名稱只在 hover 提示。
/// 保留給少數純切換場合；壓縮功能區已改回「線條圖示＋可讀標籤」的 ribbon 大／小鈕。
#[allow(dead_code)]
fn rb_icon(ui: &mut Ui, icon: &str, tip: &str, tint: Color32, active: bool, p: &Pal) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
    let rc = rib_colors(p);
    if active {
        ui.painter().rect_filled(rect, 4.0, p.sel);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    let ip = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    crate::dcui::paint(ui.painter(), ip, dc_icon(icon), if active { tint } else { rc.ink }, false);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let hit = resp.clicked();
    resp.on_hover_text(egui::RichText::new(tip).size(11.0));
    hit
}

/// 壓縮功能區「均勻鋪滿」的一列：組按權重瓜分整條白卡的寬度，
/// 組間只留固定細縫，不再有「左邊幾顆、右邊幾顆、中間一大片空」的情況。
/// 每組只放一列 24px 小鈕／選單鈕；標題畫在組上方，分隔線畫在組中間。
fn doc_zip_uniform_row(
    ui: &mut Ui,
    p: &Pal,
    row: Rect,
    caps: &[&str],
    weights: &[f32],
    groups: &mut dyn FnMut(usize, &mut Ui, Rect),
) {
    if caps.is_empty() { return; }
    let rc = rib_colors(p);
    let gap = 8.0_f32;
    let total: f32 = weights.iter().sum();
    let usable = (row.width() - gap * (caps.len() - 1) as f32).max(1.0);
    let mut x = row.min.x;
    for (i, cap) in caps.iter().enumerate() {
        let w = if total > 0.0 {
            usable * weights[i] / total
        } else {
            usable / caps.len() as f32
        };
        let area = Rect::from_min_max(Pos2::new(x, row.min.y), Pos2::new(x + w, row.max.y));
        ui.painter().text(Pos2::new(area.min.x + 2.0, area.min.y), Align2::LEFT_TOP,
            *cap, FontId::proportional(9.5), rc.weak);
        let body = Rect::from_min_max(Pos2::new(area.min.x, area.min.y + 11.0),
            Pos2::new(area.max.x, area.max.y));
        let mut sub = ui.new_child(
            egui::UiBuilder::new().max_rect(body).layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        sub.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
        sub.set_clip_rect(body);
        groups(i, &mut sub, body);
        if i + 1 < caps.len() {
            ui.painter().line_segment(
                [Pos2::new(area.max.x + gap * 0.5, row.min.y + 2.0),
                 Pos2::new(area.max.x + gap * 0.5, row.max.y - 1.0)],
                Stroke::new(crate::theme::BORDER_W, rc.line),
            );
        }
        x += w + gap;
    }
}

/// 文件模式「工具」頁大按鈕：以漢字作圖標（使用者定案「漢字圖標」），點即啟動獨立程式。
/// 只做到達——不碰收藏／會話／主頁任何資料。
/// 回傳是否被點擊；提示語直接綁在 response 上（Rect 沒有 on_hover_text）。
fn doc_tool_tile(ui: &mut Ui, glyph: &str, label: &str, tip: &str, tint: Color32, p: &Pal) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(72.0, 62.0), Sense::click());
    let rc = rib_colors(p);
    let bg = if resp.hovered() { p.hover } else { rc.white };
    ui.painter().rect_filled(rect.shrink2(Vec2::new(2.0, 2.0)), 5.0, bg);
    ui.painter().rect_stroke(rect.shrink2(Vec2::new(2.0, 2.0)), 5.0,
        Stroke::new(crate::theme::BORDER_W, rc.line));
    // 漢字圖標：和色 tint 作底、白字，確保清晰（照全軟體「對比清晰」規律）。
    let icon_r = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 20.0), Vec2::splat(30.0));
    ui.painter().rect_filled(icon_r, 4.0, tint);
    ui.painter().text(icon_r.center(), Align2::CENTER_CENTER, glyph,
        FontId::proportional(19.0), Color32::WHITE);
    let g = ui.painter().layout(label.to_string(), FontId::proportional(11.0), rc.ink, 68.0);
    ui.painter().galley(Pos2::new(rect.center().x - g.size().x * 0.5, rect.min.y + 39.0), g, rc.ink);
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let hit = resp.clicked();
    resp.on_hover_text(tip);
    hit
}

/// 「採集」主標籤：文件模式的採集入口。所缺的 gallery-dl 調度、背景通道、
/// 中轉目錄與三份收藏落點都已接上；這裡只做可視入口與狀態回饋。
fn doc_collect_ribbon_content(
    ui: &mut Ui,
    app: &mut App,
    p: &Pal,
    group: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui)),
    group_r: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui)),
) {
    group(ui, "來源", 216.0, &mut |ui: &mut Ui| {
        let any = app.cfg.doc_collect_source == crate::collect::SOURCE_ANY;
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(!any, "X 帳號").clicked() {
                    app.cfg.doc_collect_source = crate::collect::SOURCE_X;
                    app.mark_cfg_dirty();
                }
                if ui.selectable_label(any, "通用網址").clicked() {
                    app.cfg.doc_collect_source = crate::collect::SOURCE_ANY;
                    app.mark_cfg_dirty();
                }
            });
            // 之前這裡只是一行 label，看起來像輸入框其實不能打——採集入口等於沒有。
            // 改成真正的單行輸入框＋「貼上」，所見即所得。
            let hint = if any {
                "貼上支援網站的帖子／相簿網址"
            } else {
                "貼上 x.com／twitter.com 帳號網址"
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                ui.add_sized([158.0, 22.0],
                    egui::TextEdit::singleline(&mut app.doc_collect_url).hint_text(hint));
                if ui.button(RichText::new("貼上").size(11.0)).on_hover_text("從系統剪貼簿貼入網址").clicked() {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        if let Ok(txt) = cb.get_text() {
                            app.doc_collect_url = txt.trim().to_string();
                        }
                    }
                }
            });
        });
    });
    group(ui, "採集", 176.0, &mut |ui: &mut Ui| {
        if doc_tool_tile(ui, "網", "採集網圖", "打開採集窗：來源、落點、數量、尺寸、間隔都可選", wa("青碧"), p) {
            app.dialog = crate::app::Dialog::DocCollect;
        }
        let can_start = !app.doc_collect_busy && !app.doc_collect_url.trim().is_empty();
        let go = ui.add_enabled(can_start,
            egui::Button::new(RichText::new("貼網址並開始").size(11.0)))
            .on_hover_text(if can_start { "用上面輸入的網址開始採集" } else { "先在左邊貼上網址" });
        if go.clicked() {
            app.apply(crate::app::Act::DocCollectStart, ui.ctx());
        }
    });
    group_r(ui, "狀態", 320.0, &mut |ui: &mut Ui| {
        ui.vertical(|ui| {
            let f = &app.doc_collect_filter;
            let s = if app.doc_collect_busy {
                "採集中…".to_string()
            } else if !app.doc_collect_status.is_empty() {
                app.doc_collect_status.clone()
            } else {
                format!("候選 {} · 保留 {} · 跳過 {}", f.candidates, f.kept, f.skipped())
            };
            ui.label(RichText::new(s).size(11.0).color(rib_colors(p).ink));
            let target = match app.cfg.doc_collect_target_kind {
                1 => "落點：Ribbon 收藏",
                2 => "落點：主葉收藏",
                3 => "落點：菜單收藏",
                _ => "只下載，不加入收藏",
            };
            ui.label(RichText::new(target).size(10.0).color(rib_colors(p).weak));
        });
    });
}

#[cfg(test)]
fn doc_group_caption(ui: &mut Ui, text: &str) {
    ui.painter().text(Pos2::new(ui.min_rect().min.x, ui.min_rect().min.y), Align2::LEFT_TOP,
        text, FontId::proportional(10.0), Color32::from_rgb(140, 140, 140));
}

/// 只有「收藏」主頁籤真的作用時，清單才走收藏資料。
/// 之前只認 doc.tab，切到常用／壓縮後 doc.tab 仍停在 fav，導致瀏覽頁讀空收藏、
/// 明明在 D:\ 卻顯示「這個資料夾是空的」。主功能頁籤才是唯一權威。
fn doc_fav_filter_active(app: &App) -> bool {
    if app.doc.tab != "fav" || app.doc.home || app.doc.home_fav_open.is_some() {
        return false;
    }
    // 空白收藏組不當過濾器：點到還沒拖入內容的組時，下方雙視窗維持原本瀏覽位置，
    // 不要被清空／跳到別的地方。只有組裡真的有收藏項才切下方清單去顯示它。
    if let Some(gid) = app.doc.active_group {
        let has = app.cfg.doc_groups.iter().find(|g| g.id == gid)
            .map(|g| !g.items.is_empty()).unwrap_or(false);
        if !has { return false; }
    }
    true
}

/// 任何目錄導航都先離開收藏過濾：瀏覽清單看的是目前資料夾，不是收藏組。
fn doc_leave_fav(app: &mut App) {
    app.doc.tab = "all".into();
    app.doc.active_group = None;
    app.doc.home_fav_open = None;
}

/// 目前分頁＋群組過濾後的清單（雙欄共用同一份掃描結果）。
fn doc_filtered(app: &App) -> Vec<DocEntry> {
    let mut list = docbook::query_docs(&app.doc, &app.doc.docs);
    // 主頁收藏夾：點主頁收藏磚進來時，home_fav_open 指向 cfg.doc_home_favs 的某一組。
    // 這批資料與瀏覽頁的 cfg.doc_groups 完全不通——只讀主頁那份，绝不混進瀏覽頁收藏。
    if let Some(hid) = app.doc.home_fav_open {
        let paths: Vec<String> = app.cfg.doc_home_favs.iter()
            .find(|g| g.id == hid)
            .map(|g| g.items.iter().map(|r| r.path.clone()).collect())
            .unwrap_or_default();
        let mut dir_prefixes: Vec<String> = Vec::new();
        let mut exact: std::collections::HashSet<String> = std::collections::HashSet::new();
        for p in &paths {
            if std::path::Path::new(p).is_dir() {
                let mut q = p.trim_end_matches(['/', '\\']).to_string();
                q.push(std::path::MAIN_SEPARATOR);
                dir_prefixes.push(q);
            }
            exact.insert(p.clone());
        }
        let mut known: std::collections::HashSet<String> =
            list.iter().map(|d| d.path.clone()).collect();
        for p in &paths {
            if known.contains(p) { continue; }
            if let Some(e) = docbook::entry_for_path(p, app.tick as f64) {
                known.insert(p.clone());
                list.push(e);
            }
        }
        list.retain(|d| exact.contains(&d.path) || dir_prefixes.iter().any(|p| d.path.starts_with(p)));
        list.sort_by(|a, b| {
            let cmp = match app.doc.sort_key.as_str() {
                "type" => a.kind.label().cmp(b.kind.label()),
                "size" => a.size_bytes.cmp(&b.size_bytes),
                "modified" => a.modified.cmp(&b.modified),
                _ => a.name.cmp(&b.name),
            };
            if app.doc.sort_desc { cmp.reverse() } else { cmp }
        });
        return list;
    }
    if doc_fav_filter_active(app) {
        // 文件收藏的資料源只能是 cfg.doc_groups（源碼開頭鐵律：doc_ 前綴獨立存檔，
        // 不進圖片 Col／fav2 體系）。點哪一顆磚／哪一張子標籤，active_group 就是哪個群組；
        // None＝全部群組。絶不讀 cfg.cols，也不讀主頁 pin_home。
        let mut refs: Vec<&crate::docbook::DocRef> = Vec::new();
        // 收藏過濾只看目前收藏主標籤的組，別頁的收藏不摻進來。
        let owner = app.doc_fav_owner();
        if let Some(gid) = app.doc.active_group
            .filter(|id| app.cfg.doc_groups.iter().any(|g| g.id == *id && g.owner == owner))
        {
            docbook::refs_in_group(&app.cfg, gid, true, &mut refs);
        } else {
            for g in app.cfg.doc_groups.iter().filter(|g| g.owner == owner) {
                refs.extend(g.items.iter());
            }
        }
        let paths: Vec<String> = refs.iter().map(|r| r.path.clone()).collect();
        // 收藏可能存「資料夾」或「檔案」路徑：資料夾→顯示它的子項目（前綴比對）；
        // 檔案→精確比對。關鍵效能：is_dir() 是磁碟 stat，絕對不能放在「每列 × 每收藏」
        // 的內層迴圈（右鍵／捲動時每幀數千次 stat＝明顯卡頓）。這裡先算一次dir前綴表。
        let mut dir_prefixes: Vec<String> = Vec::new();
        let mut exact: std::collections::HashSet<String> = std::collections::HashSet::new();
        for p in &paths {
            if std::path::Path::new(p).is_dir() {
                let mut q = p.trim_end_matches(['/', '\\']).to_string();
                q.push(std::path::MAIN_SEPARATOR);
                dir_prefixes.push(q);
            }
            exact.insert(p.clone());
        }
        // 收藏路徑可能在掃描根目錄之外：直接補成條目，點開收藏組才不會「文件消失」。
        let mut known: std::collections::HashSet<String> =
            list.iter().map(|d| d.path.clone()).collect();
        for p in &paths {
            if known.contains(p) { continue; }
            if let Some(e) = docbook::entry_for_path(p, app.tick as f64) {
                known.insert(p.clone());
                list.push(e);
            }
        }
        list.retain(|d| {
            if exact.contains(&d.path) { return true; }
            dir_prefixes.iter().any(|p| d.path.starts_with(p))
        });
        list.sort_by(|a, b| {
            let cmp = match app.doc.sort_key.as_str() {
                "type" => a.kind.label().cmp(b.kind.label()),
                "size" => a.size_bytes.cmp(&b.size_bytes),
                "modified" => a.modified.cmp(&b.modified),
                _ => a.name.cmp(&b.name),
            };
            if app.doc.sort_desc { cmp.reverse() } else { cmp }
        });
    }
    list
}

/// 雙擊條目：資料夾原地進目前分頁；檔案交給系統開啟（DC 雙擊進目錄語意）。
fn doc_open_entry(app: &mut App, pane: usize, path: &str) {
    if Path::new(path).is_dir() {
        doc_leave_fav(app); app.doc.panes[pane].cur_mut().push_hist(path);
    } else {
        docbook::open_path(path);
    }
}

/// 壓縮進度輪詢：把背景執行緒送回來的訊息寫進訊息列，完成時重掃本機文件。
fn doc_poll_zip(app: &mut App) {
    let Some(rx) = app.doc.zip_rx.take() else { return };
    let mut finished = false;
    let mut last: Option<String> = None;
    loop {
        match rx.try_recv() {
            Ok(crate::doczip::ZipMsg::Started { total }) => {
                last = Some(format!("開始壓縮 {} 項…", total));
            }
            Ok(crate::doczip::ZipMsg::Item { done, total, name }) => {
                let short = std::path::Path::new(&name)
                    .file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or(name);
                last = Some(format!("壓縮中 {}/{}：{}", done, total, short));
            }
            Ok(crate::doczip::ZipMsg::Percent { pct, line }) => {
                last = Some(format!("{}%（{}）", pct, line));
            }
            Ok(crate::doczip::ZipMsg::Done { files, bytes, outs, pw }) => {
                last = Some(format!("壓縮完成：{} 個檔案，成品 {}", files, crate::docbook::fmt_size(bytes)));
                // 記錄每一件成品：時間、路徑、當時的密碼（隨機密碼就靠這找回）
                let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                for o in &outs {
                    app.cfg.doc_zip.log.push(crate::docbook::ZipRec { time: stamp.clone(), out: o.clone(), pw: pw.clone() });
                }
                while app.cfg.doc_zip.log.len() > 100 { app.cfg.doc_zip.log.remove(0); }
                app.mark_cfg_dirty();
                app.save_cfg();
                finished = true;
            }
            Ok(crate::doczip::ZipMsg::Err(e)) => {
                last = Some(format!("壓縮失敗：{}", e));
                finished = true;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => { finished = true; break; }
        }
    }
    if let Some(m) = last {
        app.doc.msg = Some((m, app.tick as f64));
    }
    if finished {
        app.doc.zip_busy = false;
        doc_scan_async(app);
    } else {
        app.doc.zip_rx = Some(rx);
    }
}

/// 開一個壓縮任務（背景執行緒；UI 不卡）。idx＝用哪個方案（已保存的設定）。
fn doc_start_zip(app: &mut App, srcs: Vec<PathBuf>, idx: usize) {
    if app.doc.zip_busy || srcs.is_empty() { return; }
    let job = app.cfg.doc_zip.job(idx, srcs);
    let (tx, rx) = std::sync::mpsc::channel();
    app.doc.zip_rx = Some(rx);
    app.doc.zip_busy = true;
    let name = app.cfg.doc_zip.presets.get(idx).map(|p| p.name.clone()).unwrap_or_default();
    app.doc.msg = Some((format!("壓縮中（方案：{}）…", name), app.tick as f64));
    std::thread::spawn(move || crate::doczip::run_job(tx, job));
}

/// 執行一次撤銷／重做，並把結果寫進訊息列。
fn doc_undo_redo(app: &mut App, redo: bool) {
    let op = if redo { app.doc.redo.pop() } else { app.doc.undo.pop() };
    let Some(op) = op else {
        app.doc.msg = Some(((if redo { "沒有可重做的操作" } else { "沒有可撤銷的操作" }).into(), app.tick as f64));
        return;
    };
    let label = op.label.clone();
    // 撤銷後定位（FileOrganizer 招牌）：記住還原／重做後的第一個落點，掃描後把多欄指過去。
    let landmark = if redo { op.pairs.last().map(|(_, b)| b.clone()) }
        else { op.pairs.last().map(|(a, _)| a.clone()) };
    let res = if redo { op.apply() } else { op.revert() };
    match res {
        Ok(()) => {
            if redo { app.doc.undo.push(op); } else { app.doc.redo.push(op); }
            app.doc.msg = Some((format!("{}：{}", if redo { "重做" } else { "撤銷" }, label), app.tick as f64));
            app.doc.clear_sel();
            if let Some(dest) = landmark {
                // 還原到原檔所在的資料夾；檔還在就順手選中它。
                let (dir, name) = if dest.is_dir() {
                    (dest.clone(), None)
                } else {
                    (dest.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| dest.clone()),
                        dest.file_name().map(|s| s.to_string_lossy().into_owned()))
                };
                let n = app.doc.browse.ncols_public();
                let fc = app.doc.browse.focus_col_public().min(n.saturating_sub(1));
                while app.doc.browse.dirs.len() < n { app.doc.browse.dirs.push(String::new()); }
                app.doc.browse.dirs[fc] = dir.to_string_lossy().into_owned();
                if let Some(name) = name { app.doc.browse.set_focus_sel_public(name); }
            }
            doc_scan_async(app);
        }
        Err(e) => {
            // 中途失敗：把操作退回原出棧，保留可重試；訊息標明可能已部分完成。
            if redo { app.doc.redo.push(op); } else { app.doc.undo.push(op); }
            app.doc.msg = Some((format!("{}失敗（可能已部分完成，已保留在棧中）：{}",
                if redo { "重做" } else { "撤銷" }, e), app.tick as f64));
        }
    }
}

/// 功能主標籤 key → 顯示名（拖成瀏覽葉時用）。
fn doc_ribbon_label(key: &str) -> &'static str {
    match key {
        "主頁" => "主葉", "常用" => "常用", "收藏" => "收藏", "壓縮" => "壓縮",
        "暫存盤" => "暫存盤", "分裝箱" => "分裝箱", "會話" => "會話", "工具" => "工具",
        "採集" => "採集",
        _ => "功能葉",
    }
}

/// 目前作用欄「畫面上看得到」的路徑，用來算被篩選隱藏但仍勾選的風險。
fn doc_visible_paths(app: &App, idx: usize) -> Vec<String> {
    if doc_fav_filter_active(app) {
        return app.cfg.doc_groups.iter().flat_map(|g| g.items.iter())
            .map(|r| r.path.clone()).collect();
    }
    let mut l = docbook::list_dir(&app.doc.panes[idx].cur_path(), &app.cfg.ignore_dirs, app.tick as f64);
    let q = app.doc.search.trim().to_lowercase();
    if !q.is_empty() { l.retain(|d| d.name.to_lowercase().contains(&q)); }
    if matches!(app.doc.view.as_str(), "fit" | "grid" | "mason") {
        l.retain(|d| {
            if d.is_dir { return false; }
            let ext = Path::new(&d.path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            crate::model::is_img_ext(&ext) || crate::vidthumb::is_video_ext(&ext)
        });
    }
    l.into_iter().map(|d| d.path).collect()
}

/// 實際執行刪除；所有守衛仍走 docops→danger.rs 單一口徑。
fn doc_delete_paths_commit(app: &mut App, paths: Vec<PathBuf>) {
    match crate::docops::delete_to_trash(&paths) {
        Ok(()) => {
            app.doc.msg = Some((format!("已移到資源回收桶：{} 項", paths.len()), app.tick as f64));
            app.doc.clear_sel();
            doc_scan_async(app);
        }
        Err(e) => app.doc.msg = Some((format!("刪除失敗：{}", e), app.tick as f64)),
    }
}

/// 刪除選取到資源回收桶（Rove／ZSDesk）。有被篩選隱藏的勾選先問一次。
fn doc_delete_sel(app: &mut App) {
    let paths: Vec<PathBuf> = app.doc.selected().into_iter().map(PathBuf::from).collect();
    if paths.is_empty() { return; }
    let idx = app.doc.active_pane;
    let visible = doc_visible_paths(app, idx);
    let selected: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if let Some(warn) = crate::danger::hidden_selection_warning(&selected, &visible) {
        app.doc.delete_confirm = Some((paths, warn));
        return;
    }
    doc_delete_paths_commit(app, paths);
}

/// 風險確認框：只在「被篩選隱藏的勾選」出現，取消不删、確定才走原有 delete_to_trash。
fn doc_delete_confirm_popup(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((paths, warn)) = app.doc.delete_confirm.clone() else { return; };
    let mut commit = false;
    let mut cancel = false;
    let screen = ctx.screen_rect();
    egui::Window::new("刪除風險確認")
        .id(egui::Id::new("doc_delete_confirm"))
        .order(egui::Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_pos(screen.center() - Vec2::new(190.0, 70.0))
        .min_size(Vec2::new(360.0, 130.0))
        .frame(egui::Frame::none()
            .fill(crate::theme::popup_fill(p.panel))
            .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
            .stroke(Stroke::new(1.0, crate::theme::frame_line(p)))
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .shadow(crate::theme::pulse_frame_shadow()))
        .show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(&warn).color(wa("銀朱")).size(12.0));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("共 {} 項仍會一併移到資源回收桶", paths.len()))
                .color(p.weak).size(10.5));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() { cancel = true; }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("仍然刪除").clicked() { commit = true; }
                });
            });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
    if cancel { app.doc.delete_confirm = None; }
    if commit {
        app.doc.delete_confirm = None;
        doc_delete_paths_commit(app, paths);
    }
}

/// 在作用欄目前資料夾新增「新資料夾」，可撤銷（DC Ctrl+N 語意）。
fn doc_new_folder(app: &mut App) {
    let parent = app.doc.panes[app.doc.active_pane].cur_path();
    if parent.is_empty() {
        app.doc.msg = Some(("這一欄還沒有資料夾".into(), app.tick as f64));
        return;
    }
    let target = crate::docops::unique_path(Path::new(&parent), std::ffi::OsStr::new("新資料夾"));
    match std::fs::create_dir(&target) {
        Ok(()) => {
            crate::docops::push_undo(&mut app.doc.undo, &mut app.doc.redo,
                crate::docops::DocUndoOp::mkdirs(vec![target.clone()]));
            doc_scan_async(app);
            app.doc.msg = Some((format!("已新增資料夾：{}", target.file_name()
                .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()), app.tick as f64));
        }
        Err(e) => app.doc.msg = Some((format!("新增資料夾失敗：{}", e), app.tick as f64)),
    }
}

/// 把目前選取放進暫存盤；cut=true 記為剪下，供 Ctrl+V 決定移動／複製。
/// 同時寫系統剪貼簿（CF_HDROP），讓多欄瀏覽器／檔案總管也能貼上這批檔。
fn doc_stage_add_selected(app: &mut App, cut: bool) {
    let sel = app.doc.selected();
    if sel.is_empty() { return; }
    let n = crate::docops::Stage::add(&mut app.doc.stage, &sel);
    app.doc.stage_cut = cut;
    let pb: Vec<PathBuf> = sel.iter().map(PathBuf::from).collect();
    let _ = crate::dragout::put_files(app.hwnd, &pb, cut);
    app.doc.msg = Some((format!("暫存盤{} {} 項（共 {}）",
        if cut { "剪下" } else { "複製" }, n, app.doc.stage.len()), app.tick as f64));
}

/// 把暫存盤落到作用欄；暫存盤空時退回系統剪貼簿（檔案總管／多欄瀏覽器複製的檔）。
/// `cut_override` 供 ribbon「複製到此欄／移動到此欄」明確指定；成功才清空暫存盤。
fn doc_stage_drop_active(app: &mut App, cut_override: bool) {
    let (paths, cut) = if !app.doc.stage.is_empty() {
        (app.doc.stage.clone(), cut_override)
    } else {
        let sys: Vec<String> = crate::dragout::get_files(app.hwnd)
            .into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
        if sys.is_empty() {
            app.doc.msg = Some(("暫存盤與剪貼簿都是空的".into(), app.tick as f64));
            return;
        }
        (sys, crate::dragout::clipboard_is_cut(app.hwnd))
    };
    let target = app.doc.active_pane;
    if doc_transfer_to_pane(app, &paths, target, cut) {
        app.doc.stage.clear();
        app.doc.stage_cut = false; // 落地成功後回到複製模式，避免下次貼上誤剪下
    }
}

/// 文件模式快捷鍵（融合 Rove／ZSDesk／Pulse 的通用鍵位）。
fn doc_hotkeys(ctx: &egui::Context, app: &mut App) {
    // 有輸入框正在編輯時，字母鍵讓給輸入框，不觸發作用欄動作鍵。
    // 多欄瀏覽器開著時，剪貼簿／改名／刪除／建資料夾／F5 由 pathbrowse 自己處理，
    // 這裡讓開，避免同一次按鍵既進作用欄又進瀏覽器欄（Ctrl+V 貼兩份）。
    let typing = ctx.wants_keyboard_input();
    let browse_owns_keys = app.doc.browse.open;
    let ctrl = ctx.input(|i| i.modifiers.ctrl);
    let shift = ctx.input(|i| i.modifiers.shift);
    if !typing {
        if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::Z)) { doc_undo_redo(app, false); }
        if ctrl && (ctx.input(|i| i.key_pressed(egui::Key::Y)) || (shift && ctx.input(|i| i.key_pressed(egui::Key::Z)))) {
            doc_undo_redo(app, true);
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::A)) {
            let all: Vec<String> = doc_filtered(app).into_iter().map(|d| d.path).collect();
            let p = app.doc.active_pane;
            if all.is_empty() {
                app.doc.panes[p].clear_sel();
            } else {
                app.doc.panes[p].sel = None;
                app.doc.panes[p].sel_multi = all;
            }
        }
        // 暫存盤當剪貼簿：Ctrl+X/C 收集，Ctrl+V 落到作用欄。
        if !browse_owns_keys {
            if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::X)) { doc_stage_add_selected(app, true); }
            if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::C)) { doc_stage_add_selected(app, false); }
            if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::V)) {
                let cut = app.doc.stage_cut;
                doc_stage_drop_active(app, cut);
            }
        }
        // DC 分頁：Ctrl+T 在作用欄開新分頁；Tab 在左右欄之間切換作用欄。
        if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::T)) {
            let cur = app.doc.panes[app.doc.active_pane].cur_path();
            app.doc.panes[app.doc.active_pane].add_tab(&cur);
        }
        if app.doc.dual && ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            app.doc.active_pane = 1 - app.doc.active_pane;
        }
        if !browse_owns_keys && ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::N)) { doc_new_folder(app); }
        if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::C)) {
            let sel = app.doc.selected();
            if !sel.is_empty() {
                match crate::docops::copy_text(&sel.join("\n")) {
                    Ok(()) => {
                        app.doc.msg = Some((format!("已複製 {} 條完整路徑", sel.len()), app.tick as f64));
                        // Pulse CopyFeedback：原位 ✓ pop（不另彈 toast）。
                        app.doc.fx.copy_pop.trigger(ctx.input(|i| i.time), 240.0, 1200.0);
                    }
                    Err(e) => app.doc.msg = Some((format!("複製路徑失敗：{}", e), app.tick as f64)),
                }
            }
        }
        if !browse_owns_keys && ctx.input(|i| i.key_pressed(egui::Key::Delete)) { doc_delete_sel(app); }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::F)) {
            // 關鍵字搜尋改為彈出式：Ctrl+F 只喚起浮層，不再抓功能區的常駐輸入框。
            app.doc.search_open = true;
            app.doc.search_focus = true;
            app.doc.search_anchor = None;
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::R)) { app.doc.ren_open = true; }
        // Double Commander 常用功能和對應鍵位（僅本模式；menu.rs 已加隔離守衛）。
        // Ctrl+D＝加入目前資料夾到常用目錄；Ctrl+Shift+D＝重複檔（不可同時觸發前者）；
        // Ctrl+H＝校驗和；Ctrl+M＝比較目錄；Ctrl+Shift+G＝常用目錄面板；F2＝改名（DC 同款）。
        if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::D)) { hotdir_add_current(app); }
        if ctrl && !shift && ctx.input(|i| i.key_pressed(egui::Key::H)) { app.doc.hash_open = !app.doc.hash_open; }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::M)) { dc_compare(app); }
        if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::G)) { app.doc.hotdir_open = !app.doc.hotdir_open; }
        // 保存會話只走右鍵選單／ribbon 白板按鈕；Ctrl+Shift+S 不再另開保存入口。
        // 管理會話已整合進設定窗：Ctrl+Shift+T 開設定窗並定位到「會話 · 管理」。
        if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::T)) {
            app.doc.doc_set_tab = "會話".into();
            app.doc.doc_set_open = true;
        }
        // asset-console：Ctrl+Shift+D 重複檔；Ctrl+Shift+H 操作歷史。
        if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::D)) { dc_scan_duplicates(app); }
        if ctrl && shift && ctx.input(|i| i.key_pressed(egui::Key::H)) { app.doc.hist_open = !app.doc.hist_open; }
        if !browse_owns_keys && ctx.input(|i| i.key_pressed(egui::Key::F2)) { app.doc.ren_open = true; }
    }
}

fn hotdir_add_current(app: &mut App) {
    let path = app.doc.panes[app.doc.active_pane].cur_path();
    if path.is_empty() { return; }
    if app.cfg.doc_hot_dirs.iter().any(|d| d.path == path) {
        app.doc.msg = Some(("已在常用目錄".into(), app.tick as f64));
        return;
    }
    let name = Path::new(&path).file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    app.cfg.doc_hot_dirs.push(crate::docbook::DocHotDir { name, path });
    app.mark_cfg_dirty();
    app.doc.msg = Some((format!("已加入常用目錄：{}", app.cfg.doc_hot_dirs.last().unwrap().name), app.tick as f64));
}

/// 計算左右兩欄目前資料夾的差異（DC Synced dirs）。
fn dc_compare(app: &mut App) {
    let left = app.doc.panes[0].cur_path();
    let right = app.doc.panes[1].cur_path();
    if left.is_empty() || right.is_empty() {
        app.doc.msg = Some(("兩欄都要先進入資料夾才能比較".into(), app.tick as f64));
        return;
    }
    match crate::docops::compare_dirs(Path::new(&left), Path::new(&right)) {
        Ok(rows) => {
            let n = rows.len();
            app.doc.diff_rows = rows;
            app.doc.diff_filter.clear();
            app.doc.diff_open = true;
            app.doc.msg = Some((format!("比較完成：{} 項差異", n), app.tick as f64));
        }
        Err(e) => app.doc.msg = Some((format!("比較失敗：{}", e), app.tick as f64)),
    }
}

/// 對目前選取計算校驗和（DC checksum）；沒選取就用兩欄目前資料夾。
fn dc_checksum(app: &mut App) {
    let mut paths: Vec<PathBuf> = app.doc.selected().into_iter().map(PathBuf::from).collect();
    if paths.is_empty() {
        for i in 0..2usize {
            let p = app.doc.panes[i].cur_path();
            if !p.is_empty() { paths.push(PathBuf::from(p)); }
        }
    }
    if paths.is_empty() { return; }
    let algo = crate::docops::HashAlgo::all()[app.doc.hash_algo.min(1)];
    app.doc.hash_results = crate::docops::checksum_many(&paths, algo);
    app.doc.hash_open = true;
}

/// 掃描目前清單中的重複檔（asset-console groupDuplicateAssets 的在地版）。
/// 用取樣指紋分組；只扫目前可見清單，不遞迴整機，避免誤刪與長時間卡頓。
fn dc_scan_duplicates(app: &mut App) {
    let paths: Vec<PathBuf> = doc_filtered(app).into_iter().map(|d| PathBuf::from(d.path)).collect();
    let groups = crate::docops::find_duplicates(&paths);
    let n = groups.len();
    app.doc.dup_groups = groups;
    app.doc.dup_expanded = None;
    app.doc.dup_open = true;
    app.doc.msg = Some((format!("重複檔掃描完成：{} 組（依取樣指紋）", n), app.tick as f64));
}

/// 統計作用欄目前資料夾（DC「計算佔用空間」）。
fn dc_dir_stats(app: &mut App) {
    let path = app.doc.panes[app.doc.active_pane].cur_path();
    if path.is_empty() { return; }
    match crate::docops::dir_stats(Path::new(&path)) {
        Ok(s) => app.doc.dir_stat_text = format!("{} 個檔案、{} 個資料夾、{}",
            s.files, s.dirs, docbook::fmt_size(s.bytes)),
        Err(e) => app.doc.dir_stat_text = e,
    }
    app.doc.msg = Some((format!("佔用空間：{}", app.doc.dir_stat_text), app.tick as f64));
    // 「計算空間」過去只寫進已移除的訊息列，按了等於沒反應；直接給可見回饋。
    app.toast = Some((format!("佔用空間：{}", app.doc.dir_stat_text), 0.0));
}

// ---------------------------------------------------------------------------
// FileOrganizer 分裝箱（僅文件模式；獨立拖曳狀態機，不碰收藏夾的全域 drag_*）
// ---------------------------------------------------------------------------

const BOX_PALETTE: [&str; 8] = ["山吹", "青碧", "藤紫", "群青", "若竹", "珊瑚朱", "梔子", "露草"];

fn box_tint(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }

fn short_text(s: &str, n: usize) -> String {
    let v: Vec<char> = s.chars().collect();
    if v.len() <= n { s.to_string() } else { format!("{}…", v[..n].iter().collect::<String>()) }
}

/// 收藏夾同款 64×56 色磚：底色平塊、白字名稱、下方小字備註。
fn box_ink(c: Color32) -> Color32 {
    let lum = (c.r() as u32 * 299 + c.g() as u32 * 587 + c.b() as u32 * 114) / 1000;
    if lum > 170 { Color32::from_rgb(40, 40, 40) } else { Color32::WHITE }
}

fn doc_box_tile(ui: &mut Ui, id: &str, name: &str, sub: &str, tint: Color32, hot: bool,
    missing: bool) -> (Rect, Response)
{
    let (r, _) = ui.allocate_exact_size(Vec2::new(64.0, 56.0), Sense::hover());
    // 用穩定 id 註冊交互：不同標籤／不同磚不會因游標順序錯位而互搶點擊。
    let resp = ui.interact(r, egui::Id::new(("doc_tile", id.to_string())), Sense::click_and_drag());
    // 失效紅底＋紅框（FileOrganizer IsPathMissing）：一眼看出這顆不能收檔。
    let bg = if missing { Color32::from_rgb(150, 42, 42) } else { tint };
    ui.painter().rect_filled(r, 5.0, bg);
    let ink = box_ink(bg);
    if hot {
        ui.painter().rect_stroke(r.expand(2.0), 5.0, Stroke::new(2.0_f32, ink));
    } else if resp.hovered() || missing {
        ui.painter().rect_stroke(r.expand(1.0), 5.0, Stroke::new(if missing { 2.0 } else { 1.0 }, ink));
    }
    let g = ui.painter().layout_no_wrap(short_text(name, 6), FontId::proportional(11.0), ink);
    ui.painter().galley(Pos2::new(r.center().x - g.size().x * 0.5, r.min.y + 20.0), g, ink);
    let gs = ui.painter().layout_no_wrap(short_text(sub, 7), FontId::proportional(9.0), ink);
    ui.painter().galley(Pos2::new(r.center().x - gs.size().x * 0.5, r.min.y + 38.0), gs, ink);
    if missing {
        ui.painter().text(Pos2::new(r.max.x - 4.0, r.min.y + 3.0), Align2::RIGHT_TOP,
            "⚠", FontId::proportional(10.0), Color32::WHITE);
    }
    (r, resp)
}

fn doc_box_open_edit(app: &mut App, id: Option<u64>) {
    let cur = app.doc.panes[app.doc.active_pane].cur_path();
    let preset = Path::new(&cur).file_name()
        .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(b) = app.cfg.doc_boxes.iter().find(|b| Some(b.id) == id) {
        app.doc.box_edit_id = Some(b.id);
        app.doc.box_edit_name = b.name.clone();
        app.doc.box_edit_path = b.path.clone();
        app.doc.box_edit_remark = b.remark.clone();
        app.doc.box_edit_color = BOX_PALETTE.iter().position(|n| {
            let c = wa(n); c.r() == b.color[0] && c.g() == b.color[1] && c.b() == b.color[2]
        }).unwrap_or(0);
    } else {
        app.doc.box_edit_id = None;
        app.doc.box_edit_name = preset;
        app.doc.box_edit_path = cur;
        app.doc.box_edit_remark.clear();
        app.doc.box_edit_color = 0;
    }
    app.doc.box_edit_open = true;
}

fn doc_box_save_edit(app: &mut App) {
    let name = app.doc.box_edit_name.trim().to_string();
    let path = app.doc.box_edit_path.trim().to_string();
    // 空白直接 return 會讓「儲存」看起來是死鈕：給可見提示，視窗保持打開讓使用者補。
    if name.is_empty() || path.is_empty() {
        app.doc.msg = Some(("名稱與目標資料夾都不能空白".into(), app.tick as f64));
        return;
    }
    let idx = app.doc.box_edit_color.min(BOX_PALETTE.len() - 1);
    let c = wa(BOX_PALETTE[idx]);
    let color = [c.r(), c.g(), c.b()];
    let remark = app.doc.box_edit_remark.trim().to_string();
    let norm = crate::docbook::box_path_normalized(&path);
    let editing = app.doc.box_edit_id;
    // 同路徑覆蓋＋解除隱藏（FileOrganizer AddBox/UpdateBox）：絶不長出兩顆指向同一夾的箱子。
    let dup = app.cfg.doc_boxes.iter().find(|b| {
        Some(b.id) != editing && crate::docbook::box_path_normalized(&b.path).eq_ignore_ascii_case(&norm)
    }).map(|b| b.id);
    let msg = if let Some(did) = dup {
        if let Some(b) = app.cfg.doc_boxes.iter_mut().find(|b| b.id == did) {
            b.name = name.clone(); b.remark = remark; b.visible = true; b.color = color;
        }
        if let Some(oid) = editing { app.cfg.doc_boxes.retain(|b| b.id != oid); }
        format!("已覆蓋同路徑箱子「{}」並解除隱藏", name)
    } else if let Some(id) = editing {
        if let Some(b) = app.cfg.doc_boxes.iter_mut().find(|b| b.id == id) {
            b.name = name; b.path = path; b.remark = remark; b.color = color;
        }
        "分裝箱已更新".into()
    } else {
        let id = app.cfg.doc_boxes.iter().map(|b| b.id).max().unwrap_or(0) + 1;
        app.cfg.doc_boxes.push(crate::docbook::DocBox {
            id, name, path, remark, visible: true, color,
        });
        "分裝箱已新增".into()
    };
    app.mark_cfg_dirty();
    app.doc.box_edit_open = false;
    app.doc.msg = Some((msg, app.tick as f64));
}

/// 把路徑移動／複製到任意目標資料夾（跨欄／麵包屑／分頁拖放共用）。
fn doc_transfer_to_path(app: &mut App, paths: &[String], dest: &str, dest_word: &str, cut: bool) -> bool {
    if paths.is_empty() { return false; }
    if dest.is_empty() {
        app.doc.msg = Some(("目標還沒有資料夾".into(), app.tick as f64));
        return false;
    }
    let (pairs, errs) = crate::docops::Stage::drop(paths, Path::new(dest), cut);
    let ok = pairs.len();
    if !pairs.is_empty() {
        let op = if cut { crate::docops::DocUndoOp::moves(pairs) }
            else { crate::docops::DocUndoOp::copies(pairs) };
        let label = op.label.clone();
        crate::docops::push_undo(&mut app.doc.undo, &mut app.doc.redo, op);
        doc_scan_async(app);
        if errs.is_empty() {
            app.doc.msg = Some((format!("{}到{} {} 項（可撤銷）", label, dest_word, ok), app.tick as f64));
        } else {
            app.doc.msg = Some((format!("部分{}：成功 {} 項，失敗 {} 項（{}）",
                label, ok, errs.len(), errs.first().unwrap_or(&String::new())), app.tick as f64));
        }
        return true;
    }
    app.doc.msg = Some((format!("{}失敗：{}",
        if cut { "移動" } else { "複製" }, errs.first().unwrap_or(&"未知錯誤".into())), app.tick as f64));
    false
}

/// 把路徑移動／複製到指定欄（跨欄拖放、右鍵「到另一欄」、貼上都走這裡）。
fn doc_transfer_to_pane(app: &mut App, paths: &[String], target: usize, cut: bool) -> bool {
    if paths.is_empty() { return false; }
    let dest = app.doc.panes[target].cur_path();
    let word = if target == app.doc.active_pane { "此欄" } else { "另一欄" };
    doc_transfer_to_path(app, paths, &dest, word, cut)
}

/// 拖放落點執行：箱子／另一欄＝移動或複製（依 doc_box_copy），回收桶＝安全刪除。
fn doc_box_apply_drop(app: &mut App, id: &str, paths: &[String], from_pane: usize) {
    doc_box_apply_drop_copy(app, id, paths, from_pane, None);
}

/// `copy_override` 供右拖／Alt+拖的動作選單用：Some(true)＝複製、Some(false)＝移動；
/// None＝沿用分裝箱目前的移動／複製模式。其餘落點與安全守衛完全共用。
fn doc_box_apply_drop_copy(app: &mut App, id: &str, paths: &[String], from_pane: usize, copy_override: Option<bool>) {
    if paths.is_empty() { return; }
    let cut = !copy_override.unwrap_or(app.cfg.doc_box_copy);
    // 文件模式收藏帶：落在哪一顆收藏磚／子標籤就進哪一組；落在＋或空白才新建。
    // 資料源只能是 cfg.doc_groups；和圖片模式的 cfg.cols 完全隔離。
    if id == "__fav_new__" {
        let base = PathBuf::from(&paths[0]).file_name()
            .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "新收藏夾".to_string());
        let gid = app.doc_fav_new_group(&base);
        app.doc_fav_add_paths(Some(gid), &paths.iter().map(PathBuf::from).collect::<Vec<_>>());
        return;
    }
    // 容器磚落點：收進該容器的 items（照圖片模式 col_add，只記引用）。
    if let Some(inner) = id.strip_prefix("__favref").and_then(|s| s.strip_suffix("__")) {
        if let Some((gid_s, rid_s)) = inner.split_once(':') {
            if let (Ok(gid), Ok(rid)) = (gid_s.parse::<u64>(), rid_s.parse::<u64>()) {
                let mut added = 0usize;
                if let Some(g) = app.cfg.doc_groups.iter_mut().find(|g| g.id == gid) {
                    // 只有頂層容器能直接收項目；子容器只做中轉，避免造出第三層。
                    // 守衛統一走 ref_can_receive（與右鍵「可收」同一口徑）。
                    if let Some(r) = g.items.iter_mut().find(|r| {
                        r.id == rid && docbook::ref_can_receive(r)
                    }) {
                        for p in paths {
                            if !r.items.contains(p) { r.items.push(p.clone()); added += 1; }
                        }
                    }
                }
                if added > 0 { app.mark_cfg_dirty(); }
                app.doc.msg = Some((if added > 0 {
                    format!("已放入容器 {} 項（可雙擊展開查看）", added)
                } else {
                    "子容器只做中轉，不能直接收項目".to_string()
                }, app.tick as f64));
                app.doc.panes[from_pane].clear_sel();
                return;
            }
        }
    }
    if let Some(gid) = id.strip_prefix("__fav").and_then(|s| s.strip_suffix("__"))
        .and_then(|s| s.parse::<u64>().ok()) {
        app.doc_fav_add_paths(Some(gid), &paths.iter().map(PathBuf::from).collect::<Vec<_>>());
        return;
    }
    // 分頁旁空白（含 ＋）：拖資料夾過來＝每個資料夾開一個新分頁並開啟（僅限資料夾）。
    if let Some(rest) = id.strip_prefix("__doctab_new|") {
        let pane = rest.parse::<usize>().unwrap_or(from_pane).min(1);
        let dirs: Vec<PathBuf> = paths.iter().map(PathBuf::from)
            .filter(|p| p.is_dir()).collect();
        if dirs.is_empty() {
            app.doc.msg = Some(("只有資料夾才能在分葉旁開新分葉".into(), app.tick as f64));
        } else {
            for d in &dirs { app.doc.panes[pane].add_tab(&d.display().to_string()); }
            doc_scan_async(app);
            app.doc.msg = Some((format!("已開 {} 個新分葉（資料夾）", dirs.len()), app.tick as f64));
        }
        app.doc.panes[from_pane].clear_sel();
        return;
    }
    // 麵包屑段：拖到哪一層就把檔案送進哪一層資料夾。
    if let Some(dest) = id.strip_prefix("__doccrumb|") {
        let word = Path::new(dest).file_name()
            .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| dest.to_string());
        doc_transfer_to_path(app, paths, dest, &word, cut);
        app.doc.panes[from_pane].clear_sel();
        return;
    }
    // 分頁標籤：拖到哪一張就把檔案送進那張分頁的資料夾。
    if let Some(rest) = id.strip_prefix("__doctab_") {
        if let Some((ps, ts)) = rest.split_once('_') {
            if let (Ok(pane), Ok(ti)) = (ps.parse::<usize>(), ts.parse::<usize>()) {
                if let Some(dest) = app.doc.panes.get(pane).and_then(|p| p.tabs.get(ti))
                    .map(|t| t.path.clone()) {
                    let word = Path::new(&dest).file_name()
                        .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| dest.clone());
                    doc_transfer_to_path(app, paths, &dest, &word, cut);
                    app.doc.panes[from_pane].clear_sel();
                    return;
                }
            }
        }
    }
    if id == "__pane0__" || id == "__pane1__" {
        let target = if id == "__pane0__" { 0 } else { 1 };
        if target == from_pane { return; }
        doc_transfer_to_pane(app, paths, target, cut);
        app.doc.panes[from_pane].clear_sel();
        return;
    }
    // 密碼方案色塊：拖到哪一條＝把這條密碼綁給目前方案（只綁，不壓縮）。
    // 作者定案「一個動作只在一處」：壓縮入口只有壓縮方案磚，密碼磚不壓檔案。
    if let Some(pw_i) = docbook::pw_preset_drop_index(id) {
        if app.cfg.doc_zip.pool.get(pw_i).is_none() {
            app.doc.msg = Some(("密碼條目已不存在，請重新選擇".into(), app.tick as f64));
        } else {
            let c = app.cfg.doc_zip.cur_mut();
            c.pw_mode = "pool".into();
            c.pw_idx = pw_i;
            app.mark_cfg_dirty();
            let nm = app.cfg.doc_zip.pool[pw_i].name.clone();
            app.doc.msg = Some((format!("密碼「{}」已綁到目前方案；請拖到壓縮方案磚執行壓縮", nm), app.tick as f64));
        }
        app.doc.panes[from_pane].clear_sel();
        return;
    }
    // 壓縮方案鈕：拖到哪一顆就用那份方案壓縮，不改「目前方案」（拖是動作，不是設定）。
    if let Some(idx) = docbook::zip_preset_drop_index(id) {
        let pv: Vec<PathBuf> = paths.iter().map(PathBuf::from)
            .filter(|p| p.exists()).collect();
        if pv.is_empty() {
            app.doc.msg = Some(("沒有可壓縮的資料夾／檔案（來源已不存在）".into(), app.tick as f64));
        } else if app.cfg.doc_zip.presets.get(idx).is_none() {
            app.doc.msg = Some(("方案已不存在，請重新選擇".into(), app.tick as f64));
        } else if app.doc.zip_busy {
            app.doc.msg = Some(("上一輪壓縮還在進行，請稍候".into(), app.tick as f64));
        } else {
            doc_start_zip(app, pv, idx);
        }
        app.doc.panes[from_pane].clear_sel();
        return;
    }
    if id == "__recycle__" {
        let pv: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        // 與 Delete 鍵同一套風險守衛：被篩選隱藏但仍勾選的項目要先確認，
        // 不能因為改用拖放就繞過。
        let visible = doc_visible_paths(app, from_pane);
        let selected: Vec<String> = pv.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        if let Some(warn) = crate::danger::hidden_selection_warning(&selected, &visible) {
            app.doc.delete_confirm = Some((pv, warn));
            return;
        }
        doc_delete_paths_commit(app, pv);
    } else {
        let Some(b) = app.cfg.doc_boxes.iter().find(|b| b.id.to_string() == id).cloned() else { return };
        // 健康自檢：路徑失效就紅標拒絕，絶不盲目建目錄（FileOrganizer Q2）。
        if !Path::new(&b.path).is_dir() {
            app.doc.msg = Some((format!("箱子「{}」路徑失效，已拒絕歸檔（不建立目錄）：{}",
                b.name, b.path), app.tick as f64));
            app.doc.panes[from_pane].clear_sel();
            return;
        }
        let (pairs, errs) = crate::docops::Stage::drop_to_box(paths, Path::new(&b.path), cut);
        let ok = pairs.len();
        if !pairs.is_empty() {
            let op = if cut { crate::docops::DocUndoOp::moves(pairs) }
                else { crate::docops::DocUndoOp::copies(pairs) };
            crate::docops::push_undo(&mut app.doc.undo, &mut app.doc.redo, op);
            if errs.is_empty() {
                app.doc.msg = Some((format!("已{}到「{}」：{} 項",
                    if cut { "移動" } else { "複製" }, b.name, ok), app.tick as f64));
            } else {
                app.doc.msg = Some((format!("部分歸檔「{}」：成功 {} 項，失敗 {} 項（{}）",
                    b.name, ok, errs.len(), errs.first().unwrap_or(&String::new())), app.tick as f64));
            }
        } else {
            app.doc.msg = Some((format!("歸檔失敗：{}", errs.first().unwrap_or(&"未知錯誤".into())), app.tick as f64));
        }
    }
    app.doc.panes[from_pane].clear_sel();
    doc_scan_async(app);
}

/// 從文件模式列／磚起拖：只寫 DocUi.box_drag，不碰任何全域收藏拖曳欄位。
/// `ask=true`（右拖／Alt+拖）放手時先問移動／複製／捷徑，不直接落地。
fn doc_box_drag_begin(app: &mut App, d: &DocEntry, selected: bool, pane: usize, ask: bool) {
    let mut paths = if selected { app.doc.selected() } else { vec![d.path.clone()] };
    if paths.is_empty() { paths.push(d.path.clone()); }
    app.doc.box_drag = Some(crate::docbook::DocBoxDrag { paths, from_pane: pane, ask });
    app.doc.box_drop_hit = None;
    app.doc.box_last_hit = None;
    app.doc.spring_hover = None;
    if ask { app.doc.box_right_drag = true; }
}

/// 右鍵按住拖：egui 的 Sense::click_and_drag 只認左鍵，這裡自行按-button 狀態判定。
fn doc_right_drag_begin(ui: &Ui, app: &mut App, r: Rect, d: &DocEntry, selected: bool, pane: usize) {
    if app.doc.box_drag.is_some() { return; }
    let ctx = ui.ctx();
    if !ctx.input(|i| i.pointer.button_down(egui::PointerButton::Secondary)) { return; }
    let (Some(origin), Some(q)) = (ctx.input(|i| i.pointer.press_origin()), ctx.pointer_latest_pos()) else { return; };
    if r.contains(origin) && (q - origin).length() > 6.0 {
        doc_box_drag_begin(app, d, selected, pane, true);
    }
}

/// 資料夾行＝精確落點（拖到該行就進那層）＋彈簧展開的 Hall 區；來源欄自己不登記。
/// 與麵包屑／三欄瀏覽器共用 `__doccrumb|` 協定，命中時不用另寫一套結算。
fn doc_register_row(app: &mut App, d: &DocEntry, r: Rect, pane: usize) {
    if !d.is_dir { return; }
    app.doc.doc_row_targets.push((d.path.clone(), r, pane));
    if app.doc.box_drag.as_ref().map(|dg| dg.from_pane) == Some(pane) { return; }
    app.doc.box_targets.push((format!("__doccrumb|{}", d.path),
        [r.min.x, r.min.y, r.width(), r.height()]));
}

/// 統一落點命中：本幀所有已登記的 box_targets ＋目前開啟的多欄瀏覽器資料夾行，
/// 重疊時取面積最小者。拖曳結算、系統拖放、多欄拖出共用同一套，
/// 避免多欄拖出只看收藏組、壓縮方案鈕永遠收不到。
fn doc_box_hit_target(app: &App, q: Pos2) -> Option<String> {
    let mut best: Option<(String, f32)> = None;
    let mut consider = |id: &str, area: f32| {
        if best.as_ref().map(|(_, a)| area < *a).unwrap_or(true) {
            best = Some((id.to_string(), area));
        }
    };
    for (id, r) in &app.doc.box_targets {
        let rect = Rect::from_min_size(Pos2::new(r[0], r[1]), Vec2::new(r[2], r[3]));
        if rect.contains(q) { consider(id, r[2] * r[3]); }
    }
    // 瀏覽器沒開時 drop_dirs 是上一幀殘留，不能拿來命中。
    if app.doc.browse.open {
        for (dir, rect) in app.doc.browse.drop_dirs.iter() {
            if rect.contains(q) {
                consider(&format!("__doccrumb|{}", dir.display()), rect.width() * rect.height());
            }
        }
    }
    best.map(|(id, _)| id)
}

/// 文件模式專用拖曳狀態機：只用 DocUi.box_*，完全不碰 col_drag／drag_files／gest_*。
fn doc_box_drag_tick(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.open { return; }
    let Some(dg) = app.doc.box_drag.clone() else { return; };
    let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    // 所見即所得：面積最小者命中。拖曳／系統拖放／多欄拖出共用同一套命中，
    // 不能再讓多欄拖出跳過方案鈕直接進收藏組。
    let hit = q.and_then(|q| doc_box_hit_target(app, q));
    if hit.is_some() {
        app.doc.box_last_hit = hit.clone();
    } else if q.is_some() {
        // 游標還在畫面內但已離開所有箱子：視為取消，別讓上一次命中在放開時誤觸發。
        app.doc.box_last_hit = None;
    }
    app.doc.box_drop_hit = hit.clone();
    // 彈簧資料夾：拖過「別的欄」的資料夾行停 0.5 秒就自動進那一層；來源欄不展開，
    // 同一路徑只觸發一次，指標移開即重置。與行級落點高亮互補，它是導航不是落地。
    let mut spring_here: Option<(String, usize)> = None;
    if let Some(q) = q {
        for (path, rect, pane) in app.doc.doc_row_targets.iter() {
            if *pane != dg.from_pane && rect.contains(q) {
                spring_here = Some((path.clone(), *pane));
                break;
            }
        }
    }
    let now = ctx.input(|i| i.time);
    let mut spring_fire: Option<(String, usize)> = None;
    match spring_here {
        Some((path, pane)) => {
            let changed = app.doc.spring_hover.as_ref().map(|(p, _, _)| p != &path).unwrap_or(true);
            if changed {
                app.doc.spring_hover = Some((path, now, false));
                ctx.request_repaint();
            } else if let Some((_, since, fired)) = app.doc.spring_hover.as_mut() {
                if !*fired && now - *since >= 0.5 {
                    *fired = true;
                    spring_fire = Some((path, pane));
                } else if !*fired {
                    ctx.request_repaint();
                }
            }
        }
        None => {
            if app.doc.spring_hover.is_some() {
                app.doc.spring_hover = None;
                ctx.request_repaint();
            }
        }
    }
    if let Some((path, pane)) = spring_fire {
        if Path::new(&path).is_dir() {
            doc_open_entry(app, pane, &path);
            doc_scan_async(app);
            let name = Path::new(&path).file_name()
                .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            app.doc.msg = Some((format!("彈簧展開：{}", name), app.tick as f64));
        }
        app.doc.spring_hover = None;
        app.doc.doc_row_targets.retain(|(_, _, p)| *p != pane);
        ctx.request_repaint();
    }
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if escape {
        // Escape 取消拖曳：不落地、清狀態。
        app.doc.box_drag = None;
        app.doc.box_drop_hit = None;
        app.doc.box_last_hit = None;
        app.doc.spring_hover = None;
        app.doc.box_right_drag = false;
        return;
    }
    let released = ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
        || ctx.input(|i| i.pointer.any_released());
    if released {
        let target = hit.or_else(|| app.doc.box_last_hit.clone());
        app.doc.box_drag = None;
        app.doc.box_drop_hit = None;
        app.doc.box_last_hit = None;
        app.doc.spring_hover = None;
        app.doc.box_right_drag = false;
        if let Some(t) = target {
            if dg.ask {
                // 右拖／Alt+拖：先問再做，絶不在此刻搬檔。
                app.doc.box_drop_menu = Some((t, dg.paths.clone(), dg.from_pane,
                    q.map(|p| p.x).unwrap_or(400.0), q.map(|p| p.y).unwrap_or(300.0)));
            } else {
                doc_box_apply_drop(app, &t, &dg.paths, dg.from_pane);
            }
        }
    } else if let Some(q) = q {
        let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_box_drag_ghost")));
        let r = Rect::from_center_size(q, Vec2::new(158.0, 28.0));
        lp.rect_filled(r, 6.0, p.accent);
        let hint: String = match hit.as_deref() {
            Some("__recycle__") => "回收桶".into(),
            Some("__pane0__") => "左欄".into(),
            Some("__pane1__") => "右欄".into(),
            Some(s) if s.starts_with("__zip_preset|") => s.strip_prefix("__zip_preset|")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| app.cfg.doc_zip.presets.get(i))
                .map(|x| format!("方案：{}", x.name)).unwrap_or_else(|| "壓縮方案".into()),
            Some(s) if s.starts_with("__fav") => "文件收藏組".into(),
            Some(_) => "箱子".into(),
            None => "拖到箱子／另一欄".into(),
        };
        lp.text(r.center(), Align2::CENTER_CENTER,
            format!("{}{} 項 → {}", if dg.ask { "選動作 · " } else { "" }, dg.paths.len(), hint),
            FontId::proportional(11.5), Color32::WHITE);
    }
}

/// 一拖起就把所有已登記落點描邊：收藏磚／箱子／回收桶／窗格一次看清，不用試探。
/// 只讀本幀 box_targets，不改命中狀態；重疊／重複登記的同一個矩形只畫一次。
fn doc_draw_drop_targets(ctx: &egui::Context, app: &App, p: &Pal) {
    if app.doc.box_drag.is_none() { return; }
    let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_drop_targets")));
    let mut seen: std::collections::HashSet<(u32, u32, u32, u32)> = std::collections::HashSet::new();
    let hit = app.doc.box_drop_hit.as_deref().unwrap_or("");
    for (id, r) in &app.doc.box_targets {
        if r[2] <= 2.0 || r[3] <= 2.0 { continue; }
        let key = (r[0].round() as u32, r[1].round() as u32, r[2].round() as u32, r[3].round() as u32);
        if !seen.insert(key) { continue; }
        let rect = Rect::from_min_size(Pos2::new(r[0], r[1]), Vec2::new(r[2], r[3]));
        let on = id == hit;
        let c = p.accent;
        lp.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), if on { 34 } else { 12 }));
        lp.rect_stroke(rect, 6.0, Stroke::new(if on { 2.0_f32 } else { 1.0_f32 },
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), if on { 255 } else { 120 })));
    }
}

/// 新增／編輯箱子的浮動表單（不進功能區高度，與其他設定浮層同款）。
fn doc_box_edit_window(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.box_edit_open { return; }
    let screen = ctx.screen_rect();
    let w = 420.0f32.min(screen.width() - 40.0).max(320.0);
    let h = 250.0f32.min(screen.height() - 60.0).max(220.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut save = false;
    egui::Area::new(egui::Id::new("doc_box_edit_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                if app.doc.box_edit_id.is_some() { "編輯分裝箱" } else { "新增分裝箱" },
                FontId::proportional(13.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_box_edit_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(full.min.x + 14.0, full.min.y + 40.0), Vec2::new(w - 28.0, h - 78.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.label(RichText::new("名稱").size(11.0).color(p.weak));
                ui.text_edit_singleline(&mut app.doc.box_edit_name);
                ui.label(RichText::new("目標資料夾").size(11.0).color(p.weak));
                ui.text_edit_singleline(&mut app.doc.box_edit_path);
                ui.label(RichText::new("備註").size(11.0).color(p.weak));
                ui.text_edit_singleline(&mut app.doc.box_edit_remark);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (i, nm) in BOX_PALETTE.iter().enumerate() {
                        let c = wa(nm);
                        let r = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click()).0;
                        ui.painter().rect_filled(r.shrink(2.0), 3.0, c);
                        if app.doc.box_edit_color == i {
                            ui.painter().rect_stroke(r, 3.0, Stroke::new(1.5_f32, Color32::WHITE));
                        }
                        if ui.interact(r, egui::Id::new(("doc_box_color", i)), Sense::click()).clicked() {
                            app.doc.box_edit_color = i;
                        }
                    }
                });
            });
            let br = Rect::from_min_size(Pos2::new(full.max.x - 128.0, full.max.y - 34.0), Vec2::new(112.0, 24.0));
            if ui.interact(br, egui::Id::new("doc_box_edit_save"), Sense::click()).clicked() { save = true; }
            ui.painter().rect_filled(br, 4.0, p.accent);
            ui.painter().text(br.center(), Align2::CENTER_CENTER, "儲存", FontId::proportional(11.5), Color32::WHITE);
        });
    if save { doc_box_save_edit(app); }
    if close { app.doc.box_edit_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_box_edit_win")));
}

/// 「暫存盤」主標籤內容：收集／清單／落地三子標籤，接法同壓縮功能區。
fn doc_stage_ribbon_content(ui: &mut Ui, app: &mut App, p: &Pal,
    group: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui))) {
    let sub = app.doc.stage_ribbon_sub.clone();
    let empty = app.doc.stage.is_empty();
    let sel_empty = app.doc.selected().is_empty();

    if sub == "收集" {
        group(ui, "加入", 150.0, &mut |ui| {
            if rb_big(ui, "copy", "複製加入", wa("青碧"), false, !sel_empty, p) {
                doc_stage_add_selected(app, false);
            }
            if rb_big(ui, "cut", "剪下加入", wa("藤紫"), false, !sel_empty, p) {
                doc_stage_add_selected(app, true);
            }
        });
        group(ui, "狀態", 150.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                rb_small(ui, None, &format!("共 {} 項", app.doc.stage.len()), wa("露草"), true, p);
                rb_small(ui, None, if app.doc.stage_cut { "目前：剪下" } else { "目前：複製" },
                    wa("若竹"), true, p);
            });
        });
        group(ui, "提示", 250.0, &mut |ui| {
            ui.add(egui::Label::new(egui::RichText::new(
                "右鍵檔案 →「加入暫存盤」，或用 Ctrl+C／Ctrl+X 收集；只記路徑，不搬檔。")
                .size(11.0).color(p.weak)).wrap());
        });
    } else if sub == "清單" {
        group(ui, &format!("項目（{}）", app.doc.stage.len()), 430.0, &mut |ui| {
            egui::ScrollArea::vertical().id_salt("doc_stage_ribbon_list").max_height(72.0).show(ui, |ui| {
                let mut remove: Option<String> = None;
                for s in &app.doc.stage {
                    let name = Path::new(s).file_name().map(|x| x.to_string_lossy().into_owned())
                        .unwrap_or_else(|| s.clone());
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(name).size(11.0).color(p.text)));
                        ui.add(egui::Label::new(egui::RichText::new(shorten(s, 26)).size(10.0).color(p.weak)));
                        if ui.add(egui::Button::new(egui::RichText::new("×").size(11.0)).frame(false)).clicked() {
                            remove = Some(s.clone());
                        }
                    });
                }
                if let Some(s) = remove { crate::docops::Stage::remove(&mut app.doc.stage, &s); }
                if empty {
                    ui.add(egui::Label::new(egui::RichText::new("還沒有項目；先到「收集」把檔案收進來")
                        .size(11.0).color(p.weak)).wrap());
                }
            });
        });
        group(ui, "管理", 130.0, &mut |ui| {
            if rb_big(ui, "trash", "清空全部", wa("珊瑚朱"), false, !empty, p) {
                app.doc.stage.clear();
            }
        });
    } else {
        group(ui, "到作用欄", 150.0, &mut |ui| {
            if rb_big(ui, "paste", "複製到此欄", wa("露草"), false, !empty, p) {
                doc_stage_drop_active(app, false);
            }
            if rb_big(ui, "cut", "移動到此欄", wa("藤紫"), false, !empty, p) {
                doc_stage_drop_active(app, true);
            }
        });
        group(ui, "說明", 250.0, &mut |ui| {
            ui.add(egui::Label::new(egui::RichText::new(
                "衝突檔名自動加 -New1／-New2；落地成功才清空暫存盤；動作可撤銷。")
                .size(11.0).color(p.weak)).wrap());
        });
    }
}

/// 文件模式收藏夾：和圖片模式同款山巒卡磚帶，但資料源只有 cfg.doc_groups，
/// 與圖片 cfg.cols／字體簿 fb_／影片簿 vd_ 完全隔離，不共用、不互寫。
#[allow(dead_code)]
fn doc_fav_color(i: usize) -> Color32 {
    const TINTS: [&str; 6] = ["青碧", "藤紫", "山吹", "若竹", "茜色", "群青"];
    wa(TINTS[i % TINTS.len()])
}

/// 文件模式收藏磚＝「一個收藏項」（對應圖片模式 rib_fav_row 的一顆 Col）：
/// 山巒圖標在上、檔名在下。資料是 doc_groups 裡的一筆 DocRef.path，不是羣組本身。
/// 羣組畫在白卡底下的子標籤帶；這顆磚只代表被收進來的那個檔案／資料夾。
/// key 前綴 df:ref: 與圖片模式 col:{id} 分開，配色不互相影響。
fn doc_fav_tile(ui: &mut Ui, key: &str, path: &str, label: &str, siblings: &[[u8; 3]],
    r: Rect, sel: bool, is_container: bool, tint: u8) -> Response {
    let resp = ui.interact(r, egui::Id::new(("doc_fav_tile", key.to_string())), Sense::click_and_drag());
    let painter = ui.painter();
    let rgb = doc_tint_rgb(tint)
        .unwrap_or_else(|| crate::wairo::alloc_color(&format!("df:ref:{key}"), None, siblings));
    let body_rnd = crate::ui::ficon_rnd(r, is_container);
    // 山巒圖標放大：取較短邊 80%，中心略上移，下方留約 22px 給名稱。
    // 容器／只讀的圖標差異照圖片模式 ficon_scene_icon 的 cont 參數：
    //   cont=true  → 三張卡扇開（可展開、可收東西）；
    //   cont=false → 單張直角山巒卡（只讀引用，雙擊才開路徑）。
    let side = (r.width().min(r.height()) * 0.80).max(28.0);
    let icon = Rect::from_center_size(
        Pos2::new(r.center().x, r.min.y + r.height() * 0.33),
        Vec2::new(side, side * 0.78));
    crate::ui::ficon_scene_icon(painter, icon, rgb, is_container);
    // 圖標下緣 +3px 起畫深色底襯與名稱。
    let text_top = icon.max.y + 3.0;
    let plate = Rect::from_min_max(
        Pos2::new(r.min.x + 1.0, text_top),
        Pos2::new(r.max.x - 1.0, r.max.y - 1.0));
    if plate.height() > 4.0 {
        let text_h = plate.height();
        let label_y = text_top + text_h * 0.52;
        painter.rect_filled(plate, 3.0, Color32::from_rgba_unmultiplied(28, 30, 38, 205));
        let shown = if label.is_empty() { path.to_string() } else { label.to_string() };
        let file_s = fit_text(&crate::opencc::to_traditional(&shown), 11.0, r.width() - 10.0);
        painter.text(Pos2::new(r.center().x, label_y), Align2::CENTER_CENTER,
            file_s, FontId::proportional(11.0), crate::theme::F60_WHITE);
    }
    let tip = if is_container {
        format!("{path}\n收藏夾：單擊選中、雙擊展開；可拖東西進來收著")
    } else {
        format!("{path}\n引用：指向這個檔案／資料夾，單擊選中、雙擊開啟")
    };
    let resp = resp.on_hover_text(tip);
    if sel || resp.hovered() {
        painter.rect_stroke(r.expand(1.0), body_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// 文件主頁收藏夾磚＝一個 doc_home_favs 羣組（與瀏覽頁收藏項不同：單擊選中、雙擊展開該羣組）。
/// 山巒圖標與瀏覽頁收藏磚一致放大，圖標下顯示羣組名與項目數。
fn doc_home_fav_tile(ui: &mut Ui, id: u64, name: &str, count: usize,
    files: &[String], siblings: &[[u8; 3]], r: Rect, sel: bool, tint: u8, pinned: bool) -> Response {
    let resp = ui.interact(r, egui::Id::new(("doc_home_fav_tile", id)), Sense::click_and_drag());
    let painter = ui.painter();
    let rgb = doc_tint_rgb(tint)
        .unwrap_or_else(|| crate::wairo::alloc_color(&format!("df:grp:{id}"), None, siblings));
    let body_rnd = crate::ui::ficon_rnd(r, true);
    let side = (r.width().min(r.height()) * 0.80).max(28.0);
    let icon = Rect::from_center_size(
        Pos2::new(r.center().x, r.min.y + r.height() * 0.33),
        Vec2::new(side, side * 0.78));
    crate::ui::ficon_scene_icon(painter, icon, rgb, true);
    let text_top = icon.max.y + 3.0;
    let plate = Rect::from_min_max(
        Pos2::new(r.min.x + 1.0, text_top),
        Pos2::new(r.max.x - 1.0, r.max.y - 1.0));
    if plate.height() > 4.0 {
        painter.rect_filled(plate, 3.0, Color32::from_rgba_unmultiplied(28, 30, 38, 205));
        let mut sub = if count > 0 { format!("{name} · {count} 項") } else { name.to_string() };
        if pinned { sub.push_str(" · 釘選"); }
        let s = fit_text(&crate::opencc::to_traditional(&sub), 11.0, r.width() - 10.0);
        painter.text(Pos2::new(r.center().x, text_top + plate.height() * 0.52),
            Align2::CENTER_CENTER, s, FontId::proportional(11.0), crate::theme::F60_WHITE);
    }
    let resp = resp.on_hover_text(if files.is_empty() { name.to_string() } else { files.join("\n") });
    if sel || resp.hovered() {
        painter.rect_stroke(r.expand(1.0), body_rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
    }
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    resp
}

/// 文件收藏頁的磚與子標籤資料源：源碼既有的 cfg.doc_groups。
/// 與圖片 cfg.cols、主頁 pin_home、custom_tabs 全部無關，天然隔離。
fn doc_fav_groups(app: &App) -> Vec<(u64, String, usize)> {
    // 只投影目前收藏主標籤的組：新建頁沒有自己的組 → 空頁，等待使用者添加。
    let owner = app.doc_fav_owner();
    app.cfg.doc_groups.iter().filter(|g| g.owner == owner)
        .map(|g| (g.id, g.name.clone(), g.items.len()))
        .collect()
}

/// 收藏磚下方要顯示的文件名：只取 doc_groups 的 DocRef.path 的 basename。
/// 這是只讀投影，不新增欄位、不搬檔、不寫回圖片 cfg.cols／主頁。
fn doc_fav_file_names(app: &App, id: u64) -> Vec<String> {
    let owner = app.doc_fav_owner();
    app.cfg.doc_groups.iter().find(|g| g.id == id && g.owner == owner)
        .map(|g| g.items.iter().map(|r| {
            Path::new(&r.path).file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| r.path.clone())
        }).collect())
        .unwrap_or_default()
}

/// 文件模式收藏磚帶：照抄圖片模式 rib_fav_row 的層級語意——
///   * 子標籤（doc_group_tab_strip）＝收藏羣組／面板，新建時空白；
///   * 磚＝目前選中羣組裡的收藏項（DocRef.path），圖標下顯示檔名。
/// 拖資料夾／檔案進來 → 收進目前選中的羣組；拖到某張子標籤 → 進那一組。
/// 這樣「新建為空、拖入後才有內容」「所見即所得不串區」才成立。
/// 本函式只畫白卡「上層」；底層子標籤由 doc_group_tab_strip 畫同一張白卡內。
fn doc_fav_ribbon_content(ui: &mut Ui, app: &mut App, p: &Pal,
    group: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui)),
    rib_w: f32) {
    // 照圖片模式 rib_fav_row：位置一律由索引算插槽，不用 ui.horizontal flow。
    const TW: f32 = 80.0;
    const TH: f32 = 80.0;
    const GAP: f32 = 10.0;
    const ROWS_MAX: usize = 3;
    // 目前選中的羣組；沒選就取第一組。這是磚的資料源，也是拖放落點歸屬。
    let owner = app.doc_fav_owner();
    let gid = app.doc.active_group
        .filter(|id| app.cfg.doc_groups.iter().any(|g| g.id == *id && g.owner == owner))
        .or_else(|| app.cfg.doc_groups.iter().find(|g| g.owner == owner).map(|g| g.id));
    // 收集目前羣組的收藏項（唯讀快照，避免閉包裡同時可變借用 app）。
    // (path, 顯示名, 是否容器, 自訂色, 穩定 id)。
    let items: Vec<(String, String, bool, u8, u64)> = gid
        .and_then(|id| app.cfg.doc_groups.iter().find(|g| g.id == id))
        .map(|g| g.items.iter().filter(|r| r.parent.is_none())
            .map(|r| {
                let is_container = !r.no_container;
                let label = crate::docbook::ref_display_name(r);
                (r.path.clone(), label, is_container, r.tint, r.id)
            }).collect())
        .unwrap_or_default();
    group(ui, "收藏夾（牆上工具板）", rib_w, &mut |ui| {
        let band = ui.max_rect();
        ui.set_clip_rect(band);
        let margin = 4.0f32;
        let content_w = (band.width() - 12.0).max(TW);
        let cols = (((content_w + GAP) / (TW + GAP)).floor() as usize).max(1);
        // ＋新建群組佔最後一個插槽（和子標籤帶尾的＋同語意）。
        let slots = items.len() + 1;
        let total_rows = slots.div_ceil(cols).max(1);
        let visible_rows = (((band.height() + GAP) / (TH + GAP)).floor() as usize)
            .clamp(1, ROWS_MAX);
        let overflow = total_rows > visible_rows;
        let max_scroll = (total_rows.saturating_sub(visible_rows)) as f32 * (TH + GAP);
        app.doc.fav_scroll = app.doc.fav_scroll.clamp(0.0, max_scroll);
        if overflow && ui.rect_contains_pointer(band) {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                app.doc.fav_scroll = (app.doc.fav_scroll - dy * 24.0).clamp(0.0, max_scroll);
            }
        }
        let scroll = app.doc.fav_scroll;
        // 空羣組：顯示提示，不畫任何收藏項磚。
        if items.is_empty() {
            let tip = if gid.is_some() { "這個收藏夾是空的 · 從下方拖檔案／資料夾進來" }
                      else { "尚無收藏夾 · 點右側「＋ 新建」或下方「＋」建立" };
            ui.painter().text(Pos2::new(band.center().x, band.center().y),
                Align2::CENTER_CENTER, tip, FontId::proportional(12.0), p.weak);
        }
        let mut used: Vec<[u8; 3]> = Vec::new();
        // 與圖片 Ribbon 同款手勢：只讀磚拖到容器磚＝吸收進去（只改引用，不搬檔）。
        let mut bodies: Vec<(String, Rect)> = Vec::new();
        let drag_src_id = egui::Id::new("doc_fav_drag_src");
        for (k, (path, label, is_container, tint, rid)) in items.iter().enumerate() {
            if (k / cols) >= visible_rows { continue; }
            let px = margin + (k % cols) as f32 * (TW + GAP);
            let py = margin + (k / cols) as f32 * (TH + GAP) - scroll;
            let base = Rect::from_min_size(
                Pos2::new(band.min.x + px, band.min.y + py), Vec2::new(TW, TH));
            if !base.intersects(band) { continue; }
            let fav_sel = app.doc.fav_item_sel.as_deref() == Some(path.as_str());
            let resp = doc_fav_tile(ui, path, path, label, &used, base, fav_sel, *is_container, *tint);
            if let Some(c) = crate::wairo::assigned(&format!("df:ref:{path}")) { used.push(c); }
            bodies.push((path.clone(), base));
            // 拖曳起手／進行中：只認從本列起拖的磚，給高亮回饋（與圖片 mode 一致）。
            if resp.drag_started() {
                ui.ctx().data_mut(|d| d.insert_temp(drag_src_id, path.clone()));
            }
            let dragging = ui.ctx().data(|d| d.get_temp::<String>(drag_src_id))
                .map(|s| s == *path).unwrap_or(false);
            if dragging {
                ui.painter().rect_stroke(base.expand(2.0), crate::ui::ficon_rnd(base, *is_container),
                    Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
            }
            // 落點：容器磚＝收進該容器（__favref…）；只讀磚＝收進目前群組。
            let tag = format!("{}{}", crate::app::DOC_FAV_DROP_PREFIX, gid.unwrap_or(0));
            app.col_rects.push(app.col_target(gid.unwrap_or(0), base, &tag));
            // 文件模式內部拖曳狀態機只認 box_targets；白卡收藏磚也必須登記，
            // 否則從檔案列表拖進來沒有落點（這是「拖到＋新建沒反應」的根因）。
            let box_id = if *is_container {
                format!("__favref{}:{}__", gid.unwrap_or(0), rid)
            } else {
                format!("__fav{}__", gid.unwrap_or(0))
            };
            app.doc.box_targets.push((box_id,
                [base.min.x, base.min.y, base.width(), base.height()]));
            if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                if base.contains(q) {
                    app.col_last_hit = Some(gid.unwrap_or(0));
                    app.col_last_group = tag.clone();
                }
            }
            // 全軟件統一：收藏項單擊只選中，雙擊才開啟。
            // 容器雙擊＝原地展開預覽卡（照圖片模式）；只讀雙擊＝在作用欄打開它。
            let now_t = ui.ctx().input(|i| i.time);
            if resp.clicked() && !resp.double_clicked() {
                app.doc.fav_item_sel = Some(path.clone());
            }
            if resp.double_clicked() {
                app.doc.fav_item_sel = Some(path.clone());
                if *is_container {
                    // 容器雙擊原地張開，下方視窗不跳轉。
                    let rid = gid
                        .and_then(|id| app.cfg.doc_groups.iter().find(|g| g.id == id))
                        .and_then(|g| g.items.iter().find(|r| r.path == *path).map(|r| r.id))
                        .unwrap_or(0);
                    app.doc.fav_exp = Some((gid.unwrap_or(0), rid));
                    app.doc.fav_exp_close = None;
                    app.doc.fav_exp_pg = 0;
                    app.doc.fav_exp_t = now_t;
                    app.doc.fav_exp_a = Some(base);
                } else {
                    let pane = app.doc.active_pane;
                    // 與右鍵「開啟所在資料夾」共用同一判定：只有明確存在的檔案開所在資料夾，
                    // 資料夾引用（含暫時失效的）開引用本身。
                    let target = doc_fav_open_target(path);
                    doc_open_entry(app, pane, &target);
                }
            }
            if resp.secondary_clicked() {
                doc_close_all_ctx(app);
                app.doc.fav_item_ctx = Some((path.clone(), *is_container, base.max.x, base.max.y));
            }
        }
        // 放手：只讀磚落到容器磚＝吸收進去。與圖片 rib_fav_drag_tick 同口徑，
        // 走 docbook::fav_absorb_readonly，只改引用、不建目錄、不碰磁碟檔。
        if ui.ctx().input(|i| i.pointer.any_released()) {
            if let Some(src) = ui.ctx().data(|d| d.get_temp::<String>(drag_src_id)) {
                if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                    let dst = bodies.iter()
                        .find(|(p, r)| p != &src && r.expand(4.0).contains(q))
                        .map(|(p, _)| p.clone());
                    if let Some(dst) = dst {
                        let src_ro = items.iter().find(|(p, ..)| p == &src)
                            .map(|x| !x.2).unwrap_or(false);
                        let dst_ct = items.iter().find(|(p, ..)| p == &dst)
                            .map(|x| x.2).unwrap_or(false);
                        if src_ro && dst_ct {
                            let dst_name = items.iter().find(|(p, ..)| p == &dst)
                                .map(|x| x.1.clone()).unwrap_or_default();
                            if let Some(gid) = gid {
                                if crate::docbook::fav_absorb_readonly(&mut app.cfg, gid, &src, &dst) {
                                    app.mark_cfg_dirty();
                                    app.doc.msg = Some((format!("已放入收藏夾「{}」",
                                        crate::opencc::to_traditional(&dst_name)), app.tick as f64));
                                } else {
                                    app.doc.msg = Some(("無法收進這個收藏夾（兩層為限）".into(), app.tick as f64));
                                }
                            }
                        }
                    }
                }
                ui.ctx().data_mut(|d| d.remove_temp::<String>(drag_src_id));
            }
        }
        // ＋新建群組：最後一個插槽。
        let nk = items.len();
        if (nk / cols) < visible_rows {
            let nx = margin + (nk % cols) as f32 * (TW + GAP);
            let ny = margin + (nk / cols) as f32 * (TH + GAP) - scroll;
            let nr = Rect::from_min_size(
                Pos2::new(band.min.x + nx, band.min.y + ny), Vec2::new(TW, TH));
            if nr.intersects(band) {
                let nresp = ui.interact(nr, egui::Id::new("doc_fav_new"), Sense::click());
                let np = ui.painter();
                np.rect_filled(nr, crate::ui::ficon_rnd(nr, false), Color32::from_rgb(250, 250, 248));
                np.rect_stroke(nr, crate::ui::ficon_rnd(nr, false), Stroke::new(1.0_f32, crate::theme::F60_LINE));
                np.text(nr.center(), Align2::CENTER_CENTER, "＋ 新建",
                    FontId::proportional(12.0), crate::theme::F60_INK);
                app.col_rects.push(app.col_target(0, nr,
                    &format!("{}0", crate::app::DOC_FAV_DROP_PREFIX)));
                // 白卡內的＋新建：拖檔案／資料夾到這顆就新建群組並收進去。
                app.doc.box_targets.push(("__fav_new__".into(),
                    [nr.min.x, nr.min.y, nr.width(), nr.height()]));
                if nresp.clicked() {
                    // 點＋新建：只新增一個空群組，絶不切 active_group／tab／fav_sel。
                    // 之前只去掉 group_ren+tab 仍會跳：把 active_group 換成新空群組後，
                    // doc_fav_filter_active 因組為空而失效 → 下方雙視窗從收藏跳回全部，
                    // 白卡也從原本那組跳成空白，使用者看到「點＋收藏區自動跳走」。
                    // 現在新群組只長成一張子標籤，使用者想用時再自己點它／右鍵改名。
                    let fav_owner = app.doc_fav_owner();
                    let nm = crate::docbook::unique_group_name_in(&app.cfg, &fav_owner, "新收藏組");
                    let _id = crate::docbook::group_add_in(&mut app.cfg, &fav_owner, None, &nm);
                    app.mark_cfg_dirty();
                    app.doc.msg = Some((format!("已建立空收藏夾「{}」", nm), app.tick as f64));
                }
                if nresp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            }
        }
        // 空白＝收進目前羣組的落點，不包住任何磚；沒羣組時＝新建。
        let drop_gid = gid.unwrap_or(0);
        let blank = Rect::from_min_max(
            Pos2::new(band.min.x + margin, band.min.y),
            Pos2::new(band.max.x - 10.0, band.max.y));
        if blank.width() > 4.0 {
            app.col_blank.push(app.col_target(drop_gid, blank,
                &format!("{}{}", crate::app::DOC_FAV_DROP_PREFIX, drop_gid)));
            // 空白落在已選群組→收進該組；沒群組→新建。
            let btag = if drop_gid == 0 { "__fav_new__".to_string() }
                       else { format!("__fav{drop_gid}__") };
            app.doc.box_targets.push((btag,
                [blank.min.x, blank.min.y, blank.width(), blank.height()]));
        }
        // 照 rib_v_scrollbar：溢出時右側細軌可拖。
        if overflow && max_scroll > 0.0 {
            let tw = 6.0;
            let track = Rect::from_min_size(
                Pos2::new(band.max.x - tw - 3.0, band.min.y + 4.0),
                Vec2::new(tw, band.height() - 8.0));
            let thumb_h = (track.height() * visible_rows as f32 / total_rows as f32)
                .clamp(20.0, track.height());
            let frac = (scroll / max_scroll).clamp(0.0, 1.0);
            let thumb = Rect::from_min_size(
                Pos2::new(track.min.x, track.min.y + frac * (track.height() - thumb_h)),
                Vec2::new(tw, thumb_h));
            let sresp = ui.interact(thumb, egui::Id::new("doc_fav_v_scroll"), Sense::click_and_drag());
            if sresp.dragged() {
                let span = (track.height() - thumb_h).max(1.0);
                app.doc.fav_scroll = (scroll + sresp.drag_delta().y / span * max_scroll).clamp(0.0, max_scroll);
            }
            // 點（未拖）豎向滾動條＝彈出三／四欄路徑瀏覽器，方便把檔案拖進收藏夾。
            if sresp.clicked() { app.doc.browse.open_path(); }
            // 軌道空白也可點（更好點）：整條 track 可點、空白還原到最后。
            let tresp = ui.interact(track, egui::Id::new("doc_fav_v_track"), Sense::click());
            if tresp.clicked() { app.doc.browse.open_path(); }
            let np = ui.painter();
            np.rect_filled(track, 3.0, crate::theme::F60_LINE);
            np.rect_filled(thumb, 3.0, if tresp.hovered() || sresp.hovered() { p.accent } else { p.weak });
        }
    });
}

/// 只讀收藏項的「開啟」目標：與白卡雙擊同一口徑——明確存在的檔案開所在資料夾，
/// 其餘（含失效的資料夾引用）開引用本身，不再無條件取 parent。
/// 右鍵與雙擊共用，避免同一張磚兩種開法。
fn doc_fav_open_target(path: &str) -> String {
    let p = std::path::Path::new(path);
    if p.is_file() {
        p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
    } else {
        path.to_string()
    }
}

/// 收藏項（磚）右鍵選單：
///   容器磚 → 開啟／重新命名／換磚色／移到收藏夾／刪除（照圖片模式 col_menu）。
///   只讀磚 → 雙擊開啟所在資料夾；右鍵可從收藏移除（既有行為）。
/// 只動 cfg.doc_groups 的 items，不碰圖片 cfg.cols、不碰主頁收藏。
fn doc_fav_item_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((path, is_container, x, y)) = app.doc.fav_item_ctx.clone() else { return; };
    // ⑦ 單一彈層仲裁：同幀已被別的宿主佔用 → 本幀不繪，但保留自身狀態。
    // 仲裁失敗只代表本幀已有別的彈層，不能清掉狀態——清了下次就不出（「右鍵有時不出」）。
    // 保留到下一幀，begin_frame 清掉佔用後自然畫出。
    if !app.show_one_popup(crate::menu_hit::PopupId::ColMenu, None) {
        return;
    }
    // 找到這個收藏項所屬的群組與它在 items 中的索引（容器操作要寫回）。
    // 優先目前作用群組：同一路徑可能同時收在不同收藏頁／不同組，
    // 只凭「第一筆含此路徑」會把別組的那一筆删掉（看似隨機删錯）。
    let fav_owner = app.doc_fav_owner();
    let owner = app.doc.active_group
        .and_then(|gid| app.cfg.doc_groups.iter().position(|g| {
            g.owner == fav_owner && g.id == gid && g.items.iter().any(|r| r.path == path)
        }))
        .or_else(|| app.cfg.doc_groups.iter().position(|g| {
            g.owner == fav_owner && g.items.iter().any(|r| r.path == path)
        }));
    let rows: Vec<&str> = if is_container {
        vec!["開啟這個收藏", "重新命名…", "換磚色", "移到收藏夾", "移除此收藏"]
    } else {
        vec!["開啟所在資料夾", "從收藏移除"]
    };
    let mw = 160.0f32;
    let mh = 12.0 + rows.len() as f32 * 28.0;
    let screen = ctx.screen_rect();
    let mx = x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let mut close = false;
    let mut box_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    egui::Area::new(egui::Id::new("doc_fav_item_ctx"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(mx, my))
        .show(ctx, |ui| {
            (box_rect, _) = ui.allocate_exact_size(Vec2::new(mw, mh), Sense::hover());
            ui.painter().rect_filled(box_rect, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_rect, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            for (i, label) in rows.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(box_rect.min.x + 4.0, box_rect.min.y + 8.0 + i as f32 * 28.0),
                    Vec2::new(mw - 8.0, 26.0));
                let resp = ui.interact(r, egui::Id::new(("doc_fav_item_ctx_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 5.0, p.hover); }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *label,
                    FontId::proportional(12.0), p.text);
                if resp.clicked() {
                    close = true;
                    if !is_container {
                        if i == 0 {
                            let target = doc_fav_open_target(&path);
                            doc_open_entry(app, app.doc.active_pane, &target);
                        } else {
                            let gid = owner.map(|i| app.cfg.doc_groups[i].id)
                                .or(app.doc.active_group.filter(|id| {
                                    app.cfg.doc_groups.iter().any(|g| g.id == *id && g.owner == fav_owner)
                                }))
                                .or_else(|| app.cfg.doc_groups.iter()
                                    .find(|g| g.owner == fav_owner && g.items.iter().any(|r| r.path == path))
                                    .map(|g| g.id));
                            if let Some(g) = gid {
                                docbook::remove_ref(&mut app.cfg, g, &path);
                                app.mark_cfg_dirty();
                            }
                        }
                        continue;
                    }
                    // ── 容器操作 ──────────────────────────────────────────
                    let Some(gi) = owner else { continue };
                    match i {
                        0 => {
                            // 開啟：容器原地展開。
                            let rid = app.cfg.doc_groups[gi].items.iter()
                                .find(|r| r.path == path).map(|r| r.id).unwrap_or(0);
                            let gid = app.cfg.doc_groups[gi].id;
                            app.doc.fav_exp = Some((gid, rid));
                            app.doc.fav_exp_close = None;
                            app.doc.fav_exp_pg = 0;
                            app.doc.fav_exp_t = ctx.input(|k| k.time);
                            app.doc.fav_exp_a = Some(Rect::from_min_size(
                                Pos2::new(x - 40.0, y - 80.0), Vec2::new(80.0, 80.0)));
                        }
                        1 => {
                            // 重新命名：記下 (path, 草稿)，就地輸入框由 ribbon 繪製。
                            let cur = app.cfg.doc_groups[gi].items.iter()
                                .find(|r| r.path == path)
                                .map(|r| crate::docbook::ref_display_name(r)).unwrap_or_default();
                            app.doc.fav_item_ren = Some((path.clone(), cur));
                        }
                        2 => {
                            // 換磚色：tint 1–6 循環，0 回自動。doc_fav_tile 直接讀 r.tint 上色。
                            if let Some(r) = app.cfg.doc_groups[gi].items.iter_mut()
                                .find(|r| r.path == path) {
                                r.tint = (r.tint + 1) % 7;
                                app.mark_cfg_dirty();
                            }
                        }
                        3 => {
                            // 移到收藏夾：標記來源 path，於 ribbon 顯示容器候選（見 favorites 列）。
                            app.doc.fav_move = Some(path.clone());
                        }
                        _ => {
                            // 刪除收藏夾：移除這筆引用（容器內子項一併失去引用，不刪磁碟檔）。
                            let del_gid = app.cfg.doc_groups[gi].id;
                            docbook::remove_ref(&mut app.cfg, del_gid, &path);
                            app.mark_cfg_dirty();
                        }
                    }
                }
            }
        });
    let outside = ctx.input(|i| i.pointer.press_origin())
        .map(|q| !box_rect.contains(q)).unwrap_or(false);
    if close || outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.fav_item_ctx = None;
    }
}

/// 容器磚展開特效：照圖片模式 draw_col_expand 的開合曲線與錨定，
/// 資料源改走 cfg.doc_groups 的 DocRef.items（子項＝引用路徑，不搬檔）。
/// 雙擊容器磚＝從磚矩形「漲」出面板，點面板外／ESC 反向收斂；子項單擊選中、雙擊開檔案／資料夾。
fn draw_doc_fav_expand(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let now = ctx.input(|i| i.time);
    // 開合進度：fav_exp＝開啟中；fav_exp_close＝反向收斂（300ms）。
    let (key, t): ((u64, u64), f32) = if let Some(k) = app.doc.fav_exp {
        (k, ((now - app.doc.fav_exp_t) / 0.30).clamp(0.0, 1.0) as f32)
    } else if let Some((k, ct0)) = app.doc.fav_exp_close {
        let ct = 1.0 - ((now - ct0) / 0.30).clamp(0.0, 1.0) as f32;
        if ct <= 0.0 { app.doc.fav_exp_close = None; return; }
        (k, ct)
    } else { return };
    if t > 0.0 && t < 1.0 { ctx.request_repaint(); }
    // 取容器唯讀快照（含子項路徑）。容器不存在／已變只讀就收起。
    let snapshot: Option<(String, Vec<String>, [u8; 3])> =
        app.cfg.doc_groups.iter().find(|g| g.id == key.0)
            .and_then(|g| g.items.iter().find(|r| r.id == key.1))
            .map(|r| {
                (crate::docbook::ref_display_name(r), r.items.clone(),
                 doc_tint_rgb(r.tint).unwrap_or_else(|| [76, 100, 115]))
            });
    let Some((name, child_paths, base_rgb)) = snapshot else {
        app.doc.fav_exp = None; app.doc.fav_exp_close = None; return;
    };

    const PER: usize = 12;
    const NCOL: usize = 4;
    let n = child_paths.len();
    let pgs = ((n + PER - 1) / PER).max(1);
    if app.doc.fav_exp_pg >= pgs { app.doc.fav_exp_pg = pgs - 1; }
    let shown: Vec<String> = child_paths.into_iter()
        .skip(app.doc.fav_exp_pg * PER).take(PER).collect();
    let rows = ((shown.len().max(1) + NCOL - 1) / NCOL) as f32;
    let cell = 76.0f32; let label_h = 18.0f32; let slot_h = cell + label_h;
    let gap = 12.0f32; let pad = 24.0f32; let title_h = 52.0f32;
    let dots = if pgs > 1 { 26.0f32 } else { 0.0 };
    let ro_h = rows * slot_h + (rows - 1.0) * gap;
    let tw = (NCOL as f32 * cell + (NCOL as f32 - 1.0) * gap + pad * 2.0).max(260.0);
    let th = title_h + ro_h + dots + pad;
    let scr = ctx.screen_rect();
    let a = app.doc.fav_exp_a.unwrap_or(Rect::NOTHING);
    // 錨定：水平中心對齊磚，垂直優先磚上方，放不下翻到下方。
    let gap_to_brick = 10.0f32;
    let target = if a == Rect::NOTHING {
        Rect::from_center_size(scr.center(), Vec2::new(tw, th))
    } else {
        let x = (a.center().x - tw * 0.5)
            .clamp(scr.min.x + 12.0, (scr.max.x - tw - 12.0).max(scr.min.x + 12.0));
        let above_y = a.min.y - gap_to_brick - th;
        let below_y = a.max.y + gap_to_brick;
        let y = if above_y >= scr.min.y + 12.0 { above_y } else { below_y };
        Rect::from_min_size(Pos2::new(x,
            y.clamp(scr.min.y + 12.0, (scr.max.y - th - 12.0).max(scr.min.y + 12.0))),
            Vec2::new(tw, th))
    };
    // 磚矩形 → 面板矩形四邊插值（cubic_out），rad 同步。
    let k = 1.0 - (1.0 - t).powi(3);
    let from = if a == Rect::NOTHING { target } else { a };
    let c0 = from.center();
    let cur = Rect::from_min_max(
        Pos2::new(from.min.x + (target.min.x - from.min.x) * k, from.min.y + (target.min.y - from.min.y) * k),
        Pos2::new(from.max.x + (target.max.x - from.max.x) * k, from.max.y + (target.max.y - from.max.y) * k));
    let rad = 12.0 * (1.0 - k) + 20.0 * k;
    let nm = crate::opencc::to_traditional(&name);

    let mut hit: Option<String> = None;
    let mut close_panel = false;
    let mut drag_into: Option<Vec<std::path::PathBuf>> = None;
    let opening = app.doc.fav_exp.is_some();
    egui::Area::new(egui::Id::new("doc_fav_expand_card"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let pa = ui.painter().with_clip_rect(scr);
            // scrim 壓暗。
            pa.rect_filled(scr, 0.0, Color32::from_black_alpha((0.42 * k * 255.0) as u8));
            pa.rect_filled(cur.translate(Vec2::new(0.0, 10.0)).shrink(2.0), rad, Color32::from_black_alpha((70.0 * k) as u8));
            pa.rect_filled(cur, rad, Color32::from_rgba_unmultiplied(34, 37, 44, (236.0 * k) as u8));
            pa.rect_stroke(cur, rad, Stroke::new(1.0_f32, Color32::from_white_alpha((30.0 * k) as u8)));
            // scrim 先註冊（同層最後插入最上層，先註冊才不蓋住面板內格子）。
            let bg = ui.interact(scr, egui::Id::new("doc_fav_exp_scrim"), Sense::click());
            // 標題（延遲淡入）。
            let fa = (((t - 0.60) / 0.032).clamp(0.0, 1.0)) as f32;
            if fa > 0.0 {
                pa.text(Pos2::new(target.center().x, target.min.y + title_h * 0.5),
                    Align2::CENTER_CENTER, fit_text(&nm, 17.0, target.width() - pad * 2.0),
                    FontId::proportional(17.0), Color32::from_white_alpha((245.0 * fa) as u8));
            }
            // 返回鈕：點了收起。
            let bb = Rect::from_min_size(Pos2::new(target.min.x + 10.0, target.min.y + 13.0), Vec2::new(58.0, 26.0));
            let bk = ui.interact(bb, egui::Id::new(("doc_fav_exp_back", key)), Sense::click());
            if fa > 0.0 {
                pa.rect_filled(bb, 7.0, Color32::from_white_alpha(if bk.hovered() { 52 } else { 26 }));
                pa.text(bb.center(), Align2::CENTER_CENTER, "‹ 返回",
                    FontId::proportional(12.0), Color32::from_white_alpha(235));
            }
            if bk.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
            if bk.clicked() { close_panel = true; }
            // 子項格：照圖片模式逐格延遲淡入＋從磚心飛入。
            let content_top = target.min.y + title_h;
            let row_n = (shown.len().min(NCOL)).max(1) as f32;
            let row_w = row_n * cell + (row_n - 1.0) * gap;
            let gx0 = target.center().x - row_w * 0.5;
            let gy0 = content_top;
            for (i2, s) in shown.iter().enumerate() {
                let delay = i2 as f32 * 0.020;
                let ia = egui::emath::easing::cubic_out((((t - delay) / 0.30).clamp(0.0, 1.0)) as f32);
                let r = Rect::from_min_size(
                    Pos2::new(gx0 + (i2 % NCOL) as f32 * (cell + gap), gy0 + (i2 / NCOL) as f32 * slot_h),
                    Vec2::splat(cell));
                let label_r = Rect::from_min_size(Pos2::new(r.min.x, r.max.y), Vec2::new(cell, label_h));
                let pc = Pos2::new(c0.x + (r.center().x - c0.x) * (0.72 + 0.28 * ia),
                                   c0.y + (r.center().y - c0.y) * (0.72 + 0.28 * ia));
                let rr = Rect::from_center_size(pc, r.size() * (0.72 + 0.28 * ia));
                let is_dir = std::path::Path::new(s).is_dir();
                let rgb = crate::wairo::alloc_color(&format!("df:exp:{s}"), None, &[]);
                let _ = base_rgb;
                crate::ui::ficon_scene_icon(&pa, rr, rgb, is_dir);
                let file_nm = std::path::Path::new(s).file_stem()
                    .or_else(|| std::path::Path::new(s).file_name())
                    .map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone());
                pa.text(label_r.center(), Align2::CENTER_CENTER,
                    fit_text(&crate::opencc::to_traditional(&file_nm), 10.5, cell - 6.0),
                    FontId::proportional(10.5), Color32::from_white_alpha((220.0 * ia) as u8));
                let slot = r.union(label_r);
                let ci = ui.interact(slot, egui::Id::new(("doc_fav_exp_cell", key, app.doc.fav_exp_pg, i2)), Sense::click());
                if ci.hovered() { pa.rect_filled(r.translate(Vec2::new(0.0, -2.0)), 10.0, Color32::from_white_alpha(26)); }
                // 收藏磚統一：單擊只選中（畫描邊），雙擊才開目標。
                if app.doc.fav_item_sel.as_deref() == Some(s.as_str()) {
                    pa.rect_stroke(rr.expand(2.0), 10.0, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
                }
                if opening && ci.clicked() { app.doc.fav_item_sel = Some(s.clone()); }
                if opening && ci.double_clicked() { hit = Some(s.clone()); }
            }
            // 頁點。
            if pgs > 1 {
                let dy = target.max.y - 16.0;
                let dw = 5.0f32; let dgap = 7.0f32;
                let total = (pgs - 1) as f32 * (dw + dgap) + 14.0;
                let mut x = target.center().x - total * 0.5;
                for i2 in 0..pgs {
                    let w = if i2 == app.doc.fav_exp_pg { 14.0 } else { dw };
                    let r = Rect::from_center_size(Pos2::new(x + w * 0.5, dy), Vec2::new(w, dw));
                    let rsp = ui.interact(r.expand(5.0), egui::Id::new(("doc_fav_exp_dot", key, i2)), Sense::click());
                    pa.rect_filled(r, dw * 0.5,
                        Color32::from_white_alpha(if i2 == app.doc.fav_exp_pg { 235 } else if rsp.hovered() { 190 } else { 110 }));
                    if rsp.clicked() { app.doc.fav_exp_pg = i2; }
                    x += w + dgap;
                }
            }
            // 外部拖進面板：收進容器（子容器是中轉不放東西，這裡只認頂層容器）。
            let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false) || app.drag_dir.is_some();
            let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            if opening && dragging && ctx.input(|i| i.pointer.any_released())
                && q.map(|q| target.expand(4.0).contains(q)).unwrap_or(false) {
                drag_into = app.drag_files.clone().filter(|v| !v.is_empty())
                    .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
            }
            // 面板外點擊／ESC 收起（張開 120ms 內不認，避免自己關自己）。
            let settled = (now - app.doc.fav_exp_t) > 0.12;
            if opening && ((settled && bg.clicked()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
                && q2_outside(ctx, target) {
                close_panel = true;
            }
            let _ = p;
        });
    if close_panel {
        app.doc.fav_exp_close = Some((key, now));
        app.doc.fav_exp = None;
        app.doc.fav_exp_pg = 0;
    }
    if let Some(s) = hit {
        let pane = app.doc.active_pane;
        let is_dir = std::path::Path::new(&s).is_dir();
        let target_path = if is_dir { s.clone() } else {
            std::path::Path::new(&s).parent()
                .map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone())
        };
        doc_open_entry(app, pane, &target_path);
        app.doc.fav_exp = None;
    }
    if let Some(fs) = drag_into {
        // 非空夾／檔案不進容器（照圖片模式 DROP_ONLY_DIRS 語意）：這裡只收空夾。
        let empty: Vec<std::path::PathBuf> = fs.into_iter()
            .filter(|p| p.is_dir() && crate::app::dir_content_count(p) == 0).collect();
        let mut added = 0usize;
        if let Some(g) = app.cfg.doc_groups.iter_mut().find(|g| g.id == key.0) {
            if let Some(r) = g.items.iter_mut().find(|r| r.id == key.1) {
                for d in &empty {
                    let s = d.to_string_lossy().into_owned();
                    if !r.items.contains(&s) { r.items.push(s); added += 1; }
                }
            }
        }
        if added > 0 { app.mark_cfg_dirty(); }
        app.drag_files = None; app.drag_dir = None;
    }
}

/// 面板外判定：目前指標是否落在面板之外（含無指標）。
fn q2_outside(ctx: &egui::Context, target: Rect) -> bool {
    ctx.input(|i| i.pointer.interact_pos())
        .map(|q| !target.expand(6.0).contains(q)).unwrap_or(true)
}

/// 容器磚就地改名浮層（右鍵「重新命名…」）。資料寫回 DocRef.name。
fn doc_fav_item_rename(ctx: &egui::Context, app: &mut App, _p: &Pal) {
    let Some((path, draft)) = app.doc.fav_item_ren.clone() else { return; };
    // 從狀態草稿讀、每幀寫回；舊碼每次都從 cfg 的顯示名重讀，打字被沖掉＝改不了名。
    let mut txt = draft;
    let mut commit = false; let mut cancel = false;
    // Windows 式原地改名：貼觸發位置、位置鎖＋焦點保護，避免剛打開就被空名提交。
    let panel = crate::ui::pinned_edit_rect(ctx, "doc_fav_item_rename", 280.0, 76.0);
    let focus_ready = crate::ui::edit_focus_ready(ctx, "doc_fav_item_rename");
    egui::Area::new(egui::Id::new("doc_fav_item_rename"))
        .order(egui::Order::Tooltip).fixed_pos(panel.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                ui.label("重新命名收藏夾");
                let ed = ui.text_edit_singleline(&mut txt);
                ed.request_focus();
                if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                if focus_ready && ed.lost_focus() { commit = true; }
            });
        });
    app.doc.fav_item_ren = Some((path.clone(), txt.clone()));
    if commit {
        let nm = txt.trim().to_string();
        if nm.is_empty() {
            // 不再靜默失敗：明確告訴使用者名稱不能空白，原名稱保留。
            app.doc.msg = Some(("名稱不能空白，已保留原名稱".into(), app.tick as f64));
        } else {
            for g in app.cfg.doc_groups.iter_mut() {
                if let Some(r) = g.items.iter_mut().find(|r| r.path == path) {
                    r.name = nm.clone();
                }
            }
            app.mark_cfg_dirty();
        }
        app.doc.fav_item_ren = None;
    } else if cancel {
        app.doc.fav_item_ren = None;
    }
}

/// 「移到收藏夾」浮層：列同群組內其他頂層容器，點一個把來源容器設為它的子容器（parent）。
/// 只記引用、不搬檔；兩層為限（目標必須 parent=None 且不是自己）。
fn doc_fav_move_popup(ctx: &egui::Context, app: &mut App, _p: &Pal) {
    let Some(src) = app.doc.fav_move.clone() else { return; };
    // ⑦ 與收藏項右鍵／群組右鍵共用同一彈層所有權，同幀只准一個宿主。
    if !app.show_one_popup(crate::menu_hit::PopupId::ColMenu, None) {
        return; // 本幀已有別的彈層：保留狀態，下一幀再畫，不清掉。
    }
    let fav_owner = app.doc_fav_owner();
    // 來源必須是目前收藏頁、同群組內的頂層容器；已有子項就不許再往下移，避免造出第三層。
    let src_info: Option<(u64, u64, bool)> = app.cfg.doc_groups.iter()
        .filter(|g| g.owner == fav_owner).find_map(|g| {
        g.items.iter().find(|r| r.path == src).map(|r| {
            let has_kids = g.items.iter().any(|k| k.parent == Some(r.id));
            (g.id, r.id, has_kids)
        })
    });
    let Some((src_gid, src_rid, has_kids)) = src_info else {
        app.doc.fav_move = None;
        return;
    };
    // 候選只列「來源所在群組」的頂層容器：舊版遍歷所有群組，但寫入只寫同組，
    // 造成跨群組候選點了沒反應；這裡從源頭收斂，兩層也同時鎖死。
    let cands: Vec<(u64, u64, String)> = if has_kids { Vec::new() } else {
        app.cfg.doc_groups.iter().filter(|g| g.id == src_gid).flat_map(|g| {
            g.items.iter()
                .filter(|r| !r.no_container && r.parent.is_none()
                    && r.id != src_rid && r.path != src)
                .map(|r| (g.id, r.id, crate::docbook::ref_display_name(r)))
        }).collect()
    };
    let mut picked: Option<(u64, u64)> = None;
    let mut cancel = false;
    let h = 30.0 + cands.len() as f32 * 26.0;
    let panel = Rect::from_center_size(ctx.screen_rect().center(), Vec2::new(240.0, h));
    egui::Area::new(egui::Id::new("doc_fav_move_popup"))
        .order(egui::Order::Tooltip).fixed_pos(panel.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            ui.allocate_ui_at_rect(panel.shrink(8.0), |ui| {
                ui.label("移到收藏夾（上層）");
                if has_kids {
                    ui.label("已有子容器，不能再往下移（兩層為限）");
                } else if cands.is_empty() {
                    ui.label("沒有可移入的容器");
                }
                for (gid, rid, nm) in &cands {
                    if ui.button(nm).clicked() { picked = Some((*gid, *rid)); }
                }
                if ui.button("取消").clicked() { cancel = true; }
            });
        });
    if let Some((gid, rid)) = picked {
        // 只在來源所在群組寫入：目標必須是同組頂層容器且不是來源自己，
        // 來源寫 parent 後即從頂層隱藏（filter parent.is_none 生效），仍只有兩層。
        for g in app.cfg.doc_groups.iter_mut().filter(|g| g.id == gid) {
            let target_exists = g.items.iter()
                .any(|r| r.id == rid && r.parent.is_none() && r.id != src_rid);
            if target_exists {
                if let Some(s) = g.items.iter_mut().find(|r| r.id == src_rid) {
                    s.parent = Some(rid);
                }
            }
        }
        app.mark_cfg_dirty();
        app.doc.fav_move = None;
    } else if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.fav_move = None;
    }
}

/// 箱子磚帶：滾輪橫移、無滾動條按鈕（作者定案「不要出現滾動按鈕」）。
/// 偏移每幀按可見寬重算夾回；只畫可見區，但拖放矩形只登記可見磚，避免隱形落點。
fn doc_box_tile_strip(ui: &mut Ui, app: &mut App, p: &Pal) {
    let id = egui::Id::new("doc_box_ribbon_tiles_off");
    let boxes: Vec<_> = app.cfg.doc_boxes.iter().filter(|b| b.visible).cloned().collect();
    let tile_w = 64.0f32 + 4.0;
    let total_w = tile_w * (boxes.len() as f32 + 1.0); // +回收桶
    let rect = ui.max_rect();
    let mut off = ui.ctx().data(|d| d.get_temp::<f32>(id).unwrap_or(0.0));
    if ui.rect_contains_pointer(rect) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 96.0; }
    }
    let max_off = (total_w - rect.width()).max(0.0);
    off = off.clamp(0.0, max_off);
    ui.ctx().data_mut(|d| d.insert_temp(id, off));

    // child 的內容起點左移 off，裁剪框仍是原可見區：滾出來的磚會被裁掉，不畫滾動條。
    let shifted = Rect::from_min_max(
        Pos2::new(rect.min.x - off, rect.min.y), Pos2::new(rect.max.x - off, rect.max.y));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(shifted).layout(egui::Layout::left_to_right(egui::Align::Min)));
    child.set_clip_rect(rect);
    child.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
    let (recyc, _) = doc_box_tile(&mut child, "__recycle__", "資源回收桶", "拖入即回收",
        wa("珊瑚朱"), app.doc.box_drop_hit.as_deref() == Some("__recycle__"), false);
    if recyc.max.x >= rect.min.x && recyc.min.x <= rect.max.x {
        app.doc.box_targets.push(("__recycle__".into(),
            [recyc.min.x, recyc.min.y, recyc.width(), recyc.height()]));
    }
    for b in &boxes {
        let id_s = b.id.to_string();
        let missing = docbook::box_path_missing(&b.path);
        let sub_txt = if missing { "路徑失效".into() } else if b.remark.is_empty() {
            Path::new(&b.path).file_name().map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| short_text(&b.path, 7))
        } else { b.remark.clone() };
        let (r, _) = doc_box_tile(&mut child, &id_s, &b.name, &sub_txt, box_tint(b.color),
            app.doc.box_drop_hit.as_deref() == Some(id_s.as_str()), missing);
        if r.max.x >= rect.min.x && r.min.x <= rect.max.x {
            app.doc.box_targets.push((id_s, [r.min.x, r.min.y, r.width(), r.height()]));
        }
    }
    if boxes.is_empty() {
        child.label(RichText::new("尚無箱子，到「管理」新增").size(11.0).color(p.weak));
    }
}

/// 分裝箱內容：照 ribbon 設計原理排組——任務順序「模式 → 歸檔目標 → 管理 → 安全」，
/// 每組一條標題＋分隔線，內容嚴格裁在自己格子裡。只借 FileOrganizer 概念，C# 一行不搬。
/// 箱子磚讀同一份 `cfg.doc_boxes`，只存引用不搬檔；拖入才沿 `danger.rs` 移動／複製。
fn doc_box_ribbon_content(ui: &mut Ui, app: &mut App, p: &Pal,
    group: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui)),
    group_r: &mut dyn FnMut(&mut Ui, &str, f32, &mut dyn FnMut(&mut Ui))) {
    app.doc.box_targets.clear();
    let sub = app.doc.box_ribbon_sub.clone();
    let visible = app.cfg.doc_boxes.iter().filter(|b| b.visible).count();
    let total = app.cfg.doc_boxes.len();

    if sub == "箱子" {
        // ① 分拣模式靠左：兩顆大鈕橫排（移動／複製）。
        group(ui, "模式", 138.0, &mut |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                if rb_big(ui, "folder", "♥ 移動", wa("青碧"), !app.cfg.doc_box_copy, true, p) {
                    app.cfg.doc_box_copy = false; app.mark_cfg_dirty();
                }
                if rb_big(ui, "clipboard", "＋ 複製", wa("藤紫"), app.cfg.doc_box_copy, true, p) {
                    app.cfg.doc_box_copy = true; app.mark_cfg_dirty();
                }
            });
        });
        // ② 歸檔目標：回收桶常駐＋全部箱子橫移（無滾動條，滾輪到達），
        //    失效路徑紅底且拖入即拒絕；拖曳時金邊高亮命中磚。
        group(ui, &format!("箱子 {}/{}", visible, total), 620.0, &mut |ui| {
            doc_box_tile_strip(ui, app, p);
        });
        // ③④ 操作與安全靠右緣：從右往左退，不再跟我中間磚搶寬度。
        group_r(ui, "安全", 168.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                if rb_small(ui, Some("undo"), "撤銷上一步", wa("山吹"), false, p) { doc_undo_redo(app, false); }
                if rb_small(ui, Some("redo"), "重做", wa("梔子"), false, p) { doc_undo_redo(app, true); }
                if rb_small(ui, Some("trash"), "開啟回收桶", wa("珊瑚朱"), false, p) {
                    docbook::open_path("shell:RecycleBinFolder");
                }
            });
        });
        group_r(ui, "操作", 152.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                if rb_small(ui, Some("plus"), "新增箱子", wa("若竹"), false, p) { doc_box_open_edit(app, None); }
                if rb_small(ui, Some("gear"), "管理箱子", wa("群青"), false, p) { app.doc.box_ribbon_sub = "管理".into(); }
                if rb_small(ui, Some("open_folder"), "瀏覽檔案", wa("露草"), false, p) {
                    app.doc.browse.open_path();
                }
            });
        });
    } else if sub == "管理" {
        // ① 全部箱子清單（含隱藏），可卷動、不截斷；每行即就地操作。
        group(ui, &format!("箱子清單 {}", total), 660.0, &mut |ui| {
            egui::ScrollArea::vertical().id_salt("doc_box_ribbon_manage").max_height(72.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(1.0, 1.0);
                let ids = app.cfg.doc_boxes.iter().map(|b| b.id).collect::<Vec<_>>();
                let mut del: Option<u64> = None;
                for id in &ids {
                    let Some(b) = app.cfg.doc_boxes.iter().find(|b| b.id == *id).cloned() else { continue };
                    let missing = docbook::box_path_missing(&b.path);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        let swatch = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover()).0;
                        ui.painter().rect_filled(swatch, 2.0,
                            if missing { Color32::from_rgb(180, 40, 40) } else { box_tint(b.color) });
                        ui.label(RichText::new(short_text(&b.name, 10)).size(11.0).strong().color(
                            if missing { Color32::from_rgb(180, 40, 40) } else { p.text }));
                        ui.label(RichText::new(short_text(&b.path, 20)).size(9.5).color(p.weak));
                        if !b.visible { ui.label(RichText::new("隱藏").size(9.0).color(p.weak)); }
                        if ui.small_button("編輯").clicked() { doc_box_open_edit(app, Some(b.id)); }
                        let vis = if b.visible { "隱藏" } else { "顯示" };
                        if ui.small_button(vis).clicked() {
                            if let Some(x) = app.cfg.doc_boxes.iter_mut().find(|x| x.id == b.id) { x.visible = !x.visible; }
                            app.mark_cfg_dirty();
                        }
                        if ui.add_enabled(!missing, egui::Button::new("開啟")).clicked() {
                            docbook::open_path(&b.path);
                        }
                        if ui.small_button("刪除").clicked() { del = Some(b.id); }
                    });
                }
                if let Some(did) = del {
                    // 只移除箱子引用，絶不碰實體資料夾（FileOrganizer 確認框口徑）。
                    app.cfg.doc_boxes.retain(|x| x.id != did);
                    // 上一幀命中也要清：否則放開幀 hit 為 None 時會兜底到已刪 id，靜默不落地。
                    let gone = did.to_string();
                    if app.doc.box_drop_hit.as_deref() == Some(gone.as_str()) { app.doc.box_drop_hit = None; }
                    if app.doc.box_last_hit.as_deref() == Some(gone.as_str()) { app.doc.box_last_hit = None; }
                    if app.doc.box_edit_id == Some(did) {
                        app.doc.box_edit_open = false;
                        app.doc.box_edit_id = None;
                    }
                    app.mark_cfg_dirty();
                    app.doc.msg = Some(("已移除箱子（實體資料夾未動）".into(), app.tick as f64));
                }
                if ids.is_empty() { ui.label(RichText::new("尚無箱子").size(11.0).color(p.weak)); }
            });
        });
        // ② 批次管理＋健康自檢：一鍵顯示所有隱藏、重新判斷路徑失效。
        group(ui, "批次", 180.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                if rb_small(ui, Some("plus"), "新增箱子", wa("若竹"), false, p) { doc_box_open_edit(app, None); }
                if rb_small(ui, Some("eye"), "顯示所有隱藏", wa("露草"), false, p) {
                    for b in app.cfg.doc_boxes.iter_mut() { b.visible = true; }
                    app.mark_cfg_dirty();
                }
                if rb_small(ui, Some("refresh"), "重新檢查路徑", wa("山吹"), false, p) {
                    let missing = app.cfg.doc_boxes.iter().filter(|b| docbook::box_path_missing(&b.path)).count();
                    app.doc.msg = Some((if missing == 0 { "所有箱子路徑有效".into() }
                        else { format!("{} 個箱子路徑失效（紅標），請編輯修正", missing) }, app.tick as f64));
                }
            });
        });
        // ③ 返回與安全靠右緣。
        group_r(ui, "返回", 130.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                if rb_small(ui, Some("box"), "回到箱子磚", wa("青碧"), false, p) { app.doc.box_ribbon_sub = "箱子".into(); }
                if rb_small(ui, Some("undo"), "撤銷上一步", wa("山吹"), false, p) { doc_undo_redo(app, false); }
            });
        });
    } else {
        // 回收桶：常駐橙磚（雙擊開）＋安全刪除。拖入走 delete_to_trash；還原請到系統回收桶。
        group(ui, "系統回收桶", 240.0, &mut |ui| {
            ui.horizontal(|ui| {
                let (r, resp) = doc_box_tile(ui, "__recycle__", "資源回收桶", "雙擊開啟", wa("珊瑚朱"),
                    app.doc.box_drop_hit.as_deref() == Some("__recycle__"), false);
                app.doc.box_targets.push(("__recycle__".into(), [r.min.x, r.min.y, r.width(), r.height()]));
                if resp.double_clicked() || ui.button("開啟回收桶").clicked() {
                    docbook::open_path("shell:RecycleBinFolder");
                }
                resp.on_hover_text("拖入＝安全移到系統回收桶（可在系統回收桶還原）；雙擊＝開啟回收桶");
            });
        });
        group_r(ui, "說明", 300.0, &mut |ui| {
            ui.add(egui::Label::new(egui::RichText::new(
                "回收桶 brick 常駐；拖入即安全移到系統回收桶。如需還原請在系統回收桶操作；本程式的撤銷只處理移動／複製，不處理回收桶刪除。")
                .size(11.0).color(p.weak)).wrap());
        });
        group_r(ui, "安全", 240.0, &mut |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                if rb_small(ui, Some("undo"), "撤銷上一步", wa("山吹"), false, p) { doc_undo_redo(app, false); }
                if rb_small(ui, Some("redo"), "重做", wa("梔子"), false, p) { doc_undo_redo(app, true); }
                ui.label(RichText::new("回收桶拖入走系統回收桶，需還原請開回收桶")
                    .size(10.0).color(p.weak));
            });
        });
    }
}

/// 單一欄最多直接列出的標籤頁行數；白卡固定 96px，只能容納兩行，再多收成「另有 N 頁」。
const DOC_SESSION_TAB_LINES: usize = 2;

fn doc_session_page_of(app: &App, idx: usize) -> usize {
    // ribbon 子標籤條畫的是「投影分頁」，跳頁也必須按投影算；用全量分頁會跳到不存在的頁。
    doc_ribbon_session_pages(app).iter().position(|p| p.contains(&idx)).unwrap_or(0)
}

/// ribbon 投影：會話管理那份資料不變，只把「訂選（pinned）」的條目投到 ribbon 白板／色塊帶。
/// 投影不是第二份資料：這裡只挑索引，增刪改仍發生在 cfg.doc_sessions。
fn doc_ribbon_projection(app: &App) -> Vec<usize> {
    app.cfg.doc_sessions.iter().enumerate()
        .filter(|(_, s)| s.pinned && !s.is_group)
        .map(|(i, _)| i).collect()
}

/// ribbon 白板分頁：只數投影出來的條目，索引仍是 doc_sessions 的真實下標；
/// 同樣按標題寬度裝箱，與「壓縮方案」共用一套打開子標籤的標準。
fn doc_ribbon_session_pages(app: &App) -> Vec<Vec<usize>> {
    let proj = doc_ribbon_projection(app);
    let names: Vec<String> = proj.iter()
        .filter_map(|&i| app.cfg.doc_sessions.get(i).map(|s| s.name.clone()))
        .collect();
    // 裝箱拿到的是「投影內序號」，映射回 doc_sessions 真實下標後才交給色塊／雙擊／跳頁。
    let seq_pages = docbook::doc_title_pages(&names, app.doc.session_page_w.max(600.0));
    docbook::doc_project_pages(&seq_pages, &proj)
}

fn doc_session_auto_name(app: &App) -> String {
    let root = app.doc.panes[app.doc.active_pane.min(1)].cur_path();
    Path::new(&root).file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "會話".into())
}

/// 產生會話快照，並沿用「同清單內」同名舊會話的 visits/color/pin/id/parent/恢復策略。
/// 兩份清單各自呼叫自身，保存與訂選永不互相沿用對方資料。
fn session_make_snap(app: &App, list: &[docbook::DocSession], name: &str) -> docbook::DocSession {
    let mut snap = docbook::snapshot_session(&app.doc, name,
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    let home = app.cfg.roots.first()
        .map(|r| r.to_string_lossy().into_owned()).unwrap_or_else(|| "此電腦".into());
    snap.root = if snap.root.is_empty() { home } else { snap.root.clone() };
    if let Some(old) = list.iter().find(|s| s.name == name) {
        snap.visits = old.visits;
        snap.color_rgb = old.color_rgb;
        snap.pinned = old.pinned;
        // 同名重存：沿用層級 id/parent 與 DC 落點策略（策略是會話屬性，不因重存而丟）。
        snap.id = old.id;
        snap.parent = old.parent;
        snap.dest_left = old.dest_left.clone();
        snap.dest_right = old.dest_right.clone();
        snap.existing_keep = old.existing_keep.clone();
        snap.save_hist = old.save_hist;
        // SaveDirHistory=false：不把瀏覽歷史寫進快照（仍保留目前路徑那一筆）。
        if !snap.save_hist {
            for pane in [&mut snap.left, &mut snap.right] {
                for t in &mut pane.tabs {
                    t.hist = vec![t.path.clone()];
                    t.hist_pos = 0;
                }
            }
        }
    }
    snap
}

/// 同名覆蓋、異名附加；回傳是否為新增。
fn session_upsert(list: &mut Vec<docbook::DocSession>, snap: docbook::DocSession) -> bool {
    match list.iter().position(|s| s.name == snap.name) {
        Some(i) => { list[i] = snap; false }
        None => { list.push(snap); true }
    }
}

/// 保存菜單會話：寫入會話管理那份（doc_sessions），不投影到 ribbon。
/// 只由右鍵選單「保存菜單會話／保存目前雙欄為會話」觸發；設定窗與快捷鍵不再另開保存入口。
fn session_save_current(app: &mut App, name: &str) {
    let name = name.trim();
    if name.is_empty() { return; }
    let snap = session_make_snap(app, &app.cfg.doc_sessions, name);
    let is_new = session_upsert(&mut app.cfg.doc_sessions, snap);
    // 新增才自動跳到新裝滿的子頁；更新既有會話留在原頁，不打斷目前脈絡。
    if is_new {
        let idx = app.cfg.doc_sessions.len().saturating_sub(1);
        app.doc.session_sub = doc_session_page_of(app, idx);
        app.doc.session_tab_off = 0.0;
    }
    app.mark_cfg_dirty();
    app.save_cfg();
    app.doc.msg = Some((format!("已保存菜單會話「{}」", name), app.tick as f64));
}

/// 保存ribbon會話：把目前雙欄存為會話並標記 pinned，投影到 ribbon 白板／色塊帶。
/// 與「保存菜單會話」共用同一份 doc_sessions；差別只在 pinned 標記，同主頁收藏的投影邏輯。
fn session_pin_current(app: &mut App, name: &str) {
    let name = name.trim();
    if name.is_empty() { return; }
    let mut snap = session_make_snap(app, &app.cfg.doc_sessions, name);
    snap.pinned = true;
    let is_new = session_upsert(&mut app.cfg.doc_sessions, snap);
    if is_new {
        let idx = app.cfg.doc_sessions.len().saturating_sub(1);
        // ribbon 只顯示投影，跳頁要按投影後的分頁算，否則會跳到不存在的頁。
        let pages = doc_ribbon_session_pages(app);
        app.doc.session_sub = pages.iter().position(|p| p.contains(&idx)).unwrap_or(0);
        app.doc.session_tab_off = 0.0;
    }
    app.mark_cfg_dirty();
    app.save_cfg();
    app.doc.msg = Some((format!("已保存ribbon會話「{}」", name), app.tick as f64));
}

/// 載入命名會話（Pulse OpenWorkspace／RestoreWorkspace）：還原後造訪次數 +1。
fn session_load(app: &mut App, idx: usize) {
    let home = app.cfg.roots.first()
        .map(|r| r.to_string_lossy().into_owned()).unwrap_or_else(|| "此電腦".into());
    let Some(mut s) = app.cfg.doc_sessions.get(idx).cloned() else { return; };
    docbook::normalize_doc_session(&mut s);
    s.visits = s.visits.saturating_add(1);
    docbook::restore_session(&mut app.doc, &s, &home);
    app.cfg.doc_sessions[idx].visits = s.visits;
    app.doc.session_sub = doc_session_page_of(app, idx);
    app.mark_cfg_dirty();
    app.doc.msg = Some((format!("已載入會話「{}」（第 {} 次）", s.name, s.visits), app.tick as f64));
}

/// 舊檔／新儲存的會話補穩定 id；按索引顺序，跳過已佔用的 id。只在管理樹顯示前跑一次。
fn doc_session_ensure_ids(app: &mut App) {
    let mut used: std::collections::HashSet<u64> = app.cfg.doc_sessions.iter()
        .map(|s| s.id).filter(|&i| i != 0).collect();
    let mut next = 1u64;
    for s in app.cfg.doc_sessions.iter_mut() {
        if s.id == 0 {
            while used.contains(&next) { next = next.wrapping_add(1).max(1); }
            s.id = next;
            used.insert(next);
            next = next.wrapping_add(1).max(1);
        }
    }
}

/// 會話樹拖拽改層級（純函式，便於單測）：把 from 掛到 to 底下，to=None 表示移到頂層。
/// 沿用收藏「兩層鎖死」：群組不能拖進群組（不准孫容器）；自己不能拖進自己／自己的子層。
pub fn doc_session_reparent(sessions: &mut [docbook::DocSession], from: u64, to: Option<u64>) -> bool {
    let Some(fi) = sessions.iter().position(|s| s.id == from) else { return false; };
    if sessions[fi].is_group {
        // 群組只能留在頂層——不允許孫容器。
        if to.is_some() { return false; }
    }
    if let Some(to_id) = to {
        if to_id == from { return false; }
        let Some(ti) = sessions.iter().position(|s| s.id == to_id) else { return false; };
        if !sessions[ti].is_group { return false; } // 只有群組能當落點
        // 防止拖到自己的後代（目前只有兩層，仍守死）。
        let mut cur = Some(to_id);
        while let Some(cid) = cur {
            if cid == from { return false; }
            cur = sessions.iter().find(|s| s.id == cid).and_then(|s| s.parent);
        }
        sessions[fi].parent = Some(to_id);
    } else {
        sessions[fi].parent = None;
    }
    true
}

/// 枚舉本機磁碟（Windows：C:～Z: 存在的盤），做為主頁「磁碟／根目錄」入口。
/// 只在進入主頁時呼叫一次，存進 app.doc.home_drives，不每幀探測磁碟。
fn doc_detect_drives() -> Vec<String> {
    let mut out = Vec::new();
    for c in b'C'..=b'Z' {
        let s = format!("{}:\\", c as char);
        if std::path::Path::new(&s).exists() {
            out.push(s);
        }
    }
    out
}

/// 文件模式專屬落地主頁（與圖片主頁 app.home 完全隔離的兩套東西）。
/// 三塊內容：①主頁收藏夾磚（cfg.doc_home_favs）②磁碟／根目錄 ③常用資料夾（cfg.doc_hot_dirs）。
/// 主頁收藏與瀏覽頁收藏 cfg.doc_groups 是兩批獨立資料：拖放／新增／改名都不互通。
/// 雙擊收藏磚→進瀏覽看該主頁收藏夾；磁碟／常用資料夾捷徑仍單擊導航（非收藏磚）。
#[allow(dead_code)]
fn doc_home_overlay_legacy(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.open || !app.doc.home { return; }
    if app.doc.home_drives.is_empty() { app.doc.home_drives = doc_detect_drives(); }

    let top_y = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache"))).unwrap_or(0.0);
    let overlay_top = top_y + WIN_CTRL_H;
    let screen = ctx.screen_rect();
    // 主頁落點每幀重登記：只有主頁收藏磚與空白寫入，用 dochome: 前綴與瀏覽頁收藏完全分開。
    app.col_rects.clear();
    app.col_blank.clear();

    egui::Area::new(egui::Id::new("dochome_overlay"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(screen.min.x, overlay_top))
        .movable(false)
        .show(ctx, |ui| {
            ui.set_width(screen.width());
            ui.set_height((screen.max.y - overlay_top).max(0.0));
            let bg = Rect::from_min_max(Pos2::new(screen.min.x, overlay_top),
                Pos2::new(screen.max.x, screen.max.y));
            ui.painter().rect_filled(bg, 0.0, Color32::from_rgb(244, 244, 244));

            let rc = rib_colors(p);
            let pad = 28.0f32;
            let mut y = overlay_top + 22.0;
            // 標題列
            ui.painter().text(Pos2::new(pad, y), Align2::LEFT_TOP, "文件主葉",
                FontId::proportional(22.0), rc.ink);
            ui.painter().text(Pos2::new(pad, y + 27.0), Align2::LEFT_TOP,
                "雙擊收藏夾看內容，點磁碟或常用資料夾開始瀏覽",
                FontId::proportional(11.0), rc.weak);
            y += 52.0;

            let card_w = screen.width() - pad * 2.0;
            // ── ① 主頁收藏夾（cfg.doc_home_favs，與瀏覽頁 Collection 完全獨立）──
            {
                let band_h = 132.0f32;
                let card = Rect::from_min_max(Pos2::new(pad, y), Pos2::new(pad + card_w, y + band_h));
                ui.painter().rect_filled(card.translate(Vec2::new(0.0, 1.0)), 8.0, Color32::from_rgb(214, 216, 220));
                ui.painter().rect_filled(card, 8.0, Color32::WHITE);
                ui.painter().rect_stroke(card, 8.0, Stroke::new(crate::theme::BORDER_W, rc.line));
                ui.painter().text(Pos2::new(card.min.x + 14.0, card.min.y + 10.0), Align2::LEFT_TOP,
                    "收藏夾", FontId::proportional(13.0), rc.ink);

                const TW: f32 = 80.0; const TH: f32 = 78.0; const GAP: f32 = 10.0;
                let mut x = card.min.x + 14.0;
                let ty = card.min.y + 32.0;
                let mut used: Vec<[u8; 3]> = Vec::new();
                let ids: Vec<(u64, String, Vec<String>, u8, bool)> = app.cfg.doc_home_favs.iter().map(|g| {
                    (g.id, g.name.clone(), g.items.iter().map(|r| r.path.clone()).collect(),
                     g.tint, g.pinned_rank > 0)
                }).collect();
                for (id, name, files, tint, pinned) in &ids {
                    let r = Rect::from_min_size(Pos2::new(x, ty), Vec2::new(TW, TH));
                    if r.max.x > card.max.x - 10.0 { break; }
                    let name_s = crate::opencc::to_traditional(name);
                    let grp_key = format!("grp:{id}");
                    let grp_sel = app.doc.fav_item_sel.as_deref() == Some(grp_key.as_str());
                    let resp = doc_home_fav_tile(ui, *id, &name_s, files.len(), files, &used, r, grp_sel, *tint, *pinned);
                    // 固定色也要登記，後面的自動色才會避開它（同批磚相鄰色差拉開）。
                    if let Some(c) = doc_tint_rgb(*tint) {
                        used.push(c);
                    } else if let Some(c) = crate::wairo::assigned(&format!("df:grp:{id}")) {
                        used.push(c);
                    }
                    // 主頁磚落點：dochome: 前綴，寫 cfg.doc_home_favs，绝不進瀏覽頁收藏。
                    let tag = format!("{}{}", crate::app::DOC_HOME_FAV_DROP_PREFIX, id);
                    app.col_rects.push(app.col_target(*id, r, &tag));
                    if resp.clicked() && !resp.double_clicked() {
                        app.doc.fav_item_sel = Some(grp_key);
                    }
                    if resp.double_clicked() {
                        app.doc.fav_item_sel = Some(format!("grp:{id}"));
                        app.doc.home = false;
                        app.doc.home_fav_open = Some(*id);
                        app.doc.tab = "all".into();
                        app.doc.active_group = None;
                        app.doc.rib_collapsed = false;
                        if app.doc.doc_ribbon_tab.is_empty() { app.doc.doc_ribbon_tab = "常用".into(); }
                    }
                    if resp.secondary_clicked() {
                        doc_close_all_ctx(app);
                        app.doc.home_fav_ctx = Some((*id, r.max.x, r.max.y));
                    }
                    x += TW + GAP;
                }
                // ＋新建主頁收藏夾
                let nr = Rect::from_min_size(Pos2::new(x, ty), Vec2::new(TW, TH));
                if nr.max.x <= card.max.x - 10.0 {
                    let nresp = ui.interact(nr, egui::Id::new("doc_home_fav_new"), Sense::click());
                    ui.painter().rect_filled(nr, crate::ui::ficon_rnd(nr, false), Color32::from_rgb(250, 250, 248));
                    ui.painter().rect_stroke(nr, crate::ui::ficon_rnd(nr, false), Stroke::new(1.0_f32, rc.line));
                    ui.painter().text(nr.center(), Align2::CENTER_CENTER, "＋ 新建",
                        FontId::proportional(12.0), rc.ink);
                    let tag = format!("{}0", crate::app::DOC_HOME_FAV_DROP_PREFIX);
                    app.col_rects.push(app.col_target(0, nr, &tag));
                    if nresp.clicked() {
                        let gid = doc_home_fav_new_group(app, "新收藏夾");
                        app.doc.home_fav_ren = Some((gid, "新收藏夾".into()));
                    }
                    // 右側空白＝新建主頁收藏夾落點
                    let blank = Rect::from_min_max(Pos2::new(nr.max.x + GAP, card.min.y + 28.0),
                        Pos2::new(card.max.x - 6.0, card.max.y - 6.0));
                    if blank.width() > 4.0 {
                        let tag = format!("{}0", crate::app::DOC_HOME_FAV_DROP_PREFIX);
                        app.col_blank.push(app.col_target(0, blank, &tag));
                    }
                }
                y += band_h + 16.0;
            }

            // ── ② 磁碟／根目錄 ──
            {
                let band_h = 106.0f32;
                let card = Rect::from_min_max(Pos2::new(pad, y), Pos2::new(pad + card_w, y + band_h));
                ui.painter().rect_filled(card, 8.0, Color32::WHITE);
                ui.painter().rect_stroke(card, 8.0, Stroke::new(crate::theme::BORDER_W, rc.line));
                ui.painter().text(Pos2::new(card.min.x + 14.0, card.min.y + 10.0), Align2::LEFT_TOP,
                    "磁碟／根目錄", FontId::proportional(13.0), rc.ink);
                let mut x = card.min.x + 14.0;
                let ty = card.min.y + 32.0;
                let mut entries: Vec<String> = app.doc.home_drives.clone();
                for r in &app.cfg.roots { entries.push(r.to_string_lossy().into_owned()); }
                for path in &entries {
                    let name = Path::new(path).file_name().map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    let g = ui.painter().layout_no_wrap(crate::opencc::to_traditional(&name),
                        FontId::proportional(12.0), rc.ink);
                    let w = (g.size().x + 34.0).clamp(80.0, 160.0);
                    let r = Rect::from_min_size(Pos2::new(x, ty), Vec2::new(w, 58.0));
                    if r.max.x > card.max.x - 10.0 { break; }
                    let resp = ui.interact(r, egui::Id::new(("dochome_drive", path.clone())), Sense::click());
                    if resp.hovered() { ui.painter().rect_filled(r, 6.0, rc.hover); }
                    crate::dcui::paint(ui.painter(),
                        Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 18.0), Vec2::splat(24.0)),
                        crate::dcui::Icon::Folder, rc.ink, false);
                    ui.painter().text(Pos2::new(r.center().x, r.max.y - 10.0), Align2::CENTER_CENTER,
                        crate::opencc::to_traditional(&name), FontId::proportional(11.0), rc.ink);
                    if resp.clicked() {
                        doc_home_navigate(app, path);
                    }
                    x += w + 10.0;
                }
                y += band_h + 16.0;
            }

            // ── ③ 常用資料夾（cfg.doc_hot_dirs）──
            {
                let band_h = 106.0f32;
                let card = Rect::from_min_max(Pos2::new(pad, y), Pos2::new(pad + card_w, y + band_h));
                ui.painter().rect_filled(card, 8.0, Color32::WHITE);
                ui.painter().rect_stroke(card, 8.0, Stroke::new(crate::theme::BORDER_W, rc.line));
                ui.painter().text(Pos2::new(card.min.x + 14.0, card.min.y + 10.0), Align2::LEFT_TOP,
                    "常用資料夾", FontId::proportional(13.0), rc.ink);
                let mut x = card.min.x + 14.0;
                let ty = card.min.y + 32.0;
                let hots: Vec<(String, String)> = app.cfg.doc_hot_dirs.iter()
                    .map(|h| (h.name.clone(), h.path.clone())).collect();
                if hots.is_empty() {
                    ui.painter().text(Pos2::new(card.min.x + 14.0, ty + 18.0), Align2::LEFT_TOP,
                        "還沒有常用資料夾；到「常用」葉的「常用目錄」新增",
                        FontId::proportional(11.0), rc.weak);
                }
                for (name, path) in &hots {
                    let g = ui.painter().layout_no_wrap(crate::opencc::to_traditional(name),
                        FontId::proportional(12.0), rc.ink);
                    let w = (g.size().x + 34.0).clamp(80.0, 160.0);
                    let r = Rect::from_min_size(Pos2::new(x, ty), Vec2::new(w, 58.0));
                    if r.max.x > card.max.x - 10.0 { break; }
                    let resp = ui.interact(r, egui::Id::new(("dochome_hot", path.clone())), Sense::click());
                    if resp.hovered() { ui.painter().rect_filled(r, 6.0, rc.hover); }
                    crate::dcui::paint(ui.painter(),
                        Rect::from_center_size(Pos2::new(r.center().x, r.min.y + 18.0), Vec2::splat(24.0)),
                        crate::dcui::Icon::Star, rc.ink, false);
                    ui.painter().text(Pos2::new(r.center().x, r.max.y - 10.0), Align2::CENTER_CENTER,
                        crate::opencc::to_traditional(name), FontId::proportional(11.0), rc.ink);
                    if resp.clicked() { doc_home_navigate(app, path); }
                    x += w + 10.0;
                }
            }
        });

    doc_home_ctx_menu(ctx, app, p);
}

/// 回到文件專屬主頁：只動文件模式的 home 狀態，不碰圖片主頁 app.home，
/// 也不碰主頁收藏 cfg.doc_home_favs／瀏覽頁收藏 cfg.doc_groups。
fn doc_go_home(app: &mut App) {
    app.doc.home = true;
    app.doc.tab = "all".into();
    app.doc.active_group = None;
    app.doc.home_fav_open = None;
    app.doc.rib_collapsed = false;
    app.doc.doc_ribbon_tab = "常用".into();
    app.doc.zip_panel_open = false;
    app.doc.zip_pw_edit = None;
    app.doc.doc_set_open = false;
    app.doc.search_open = false;
}

/// 從主頁導航到某路徑：離開主頁、清掉主頁收藏過濾、把作用欄導過去並背景重掃。
fn doc_home_navigate(app: &mut App, path: &str) {
    app.doc.home = false;
    app.doc.home_fav_open = None;
    app.doc.tab = "all".into();
    app.doc.active_group = None;
    app.doc.rib_collapsed = false;
    if app.doc.doc_ribbon_tab.is_empty() { app.doc.doc_ribbon_tab = "常用".into(); }
    let pane = app.doc.active_pane;
    doc_leave_fav(app); app.doc.panes[pane].cur_mut().push_hist(path);
    app.doc.panes[pane].clear_sel();
    doc_scan_async(app);
    app.mark_cfg_dirty();
}

/// 主頁收藏夾寫入：轉調 App 方法，只寫 cfg.doc_home_favs，絶不碰 cfg.doc_groups。
fn doc_home_fav_new_group(app: &mut App, base: &str) -> u64 {
    app.doc_home_fav_new_group(base)
}

#[cfg(test)]
fn doc_home_fav_add_paths(app: &mut App, gid: u64, paths: &[String]) {
    let vpaths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let _ = app.doc_home_fav_add_paths(Some(gid), &vpaths);
}

/// 點主頁收藏磚：進瀏覽頁看該群組（雙擊同效）。
fn doc_home_open_group(app: &mut App, gid: u64) {
    app.doc.home = false;
    app.doc.home_fav_open = Some(gid);
    app.doc.tab = "all".into();
    app.doc.active_group = None;
    app.doc.rib_collapsed = false;
    if app.doc.doc_ribbon_tab.is_empty() { app.doc.doc_ribbon_tab = "常用".into(); }
}

fn doc_home_add_hot(app: &mut App, path: &str) {
    let name = std::path::Path::new(path)
        .file_name().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    if !app.cfg.doc_hot_dirs.iter().any(|h| h.path == path) {
        app.cfg.doc_hot_dirs.push(crate::docbook::DocHotDir { name, path: path.to_string() });
        app.mark_cfg_dirty();
    }
}

/// 完整桌面式文件主頁：壁紙／容器磚／手勢翻頁／展開浮層／右鍵選單，
/// 與圖片模式主頁同構，但資料只走 cfg.doc_home_favs／cfg.doc_hot_dirs，
/// 絶不讀 cfg.cols、pin_home 或主頁 app.home。
/// 文件主頁盒子面板縮放手柄命中：角優先於邊。回傳邊角碼 0 上／1 下／2 左／3 右／4 左上／5 右上／6 左下／7 右下。
fn doc_hit_box_edge(panel: Rect, q: Pos2, edge: f32) -> Option<u8> {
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

fn doc_home_overlay(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.open || !app.doc.home { return; }
    // Ctrl+Alt+W：跨盒快捷搜索，與圖片主葉同一個浮層。
    if ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::W)) {
        app.quick_find_open = !app.quick_find_open;
        if app.quick_find_open { app.quick_find_query.clear(); }
    }
    if app.doc.home_drives.is_empty() { app.doc.home_drives = doc_detect_drives(); }

    const SYS_BASE: u64 = 0x5000_0000_0000_0000;
    #[derive(Clone)]
    struct HomeTile {
        id: u64,
        name: String,
        sub: String,
        path: String,
        paths: Vec<String>,
        container: bool,
        tint: u8,
        group: Option<u64>,
    }

    // 資料快照：主頁收藏群組＝容器磚；磁碟／根目錄／常用資料夾＝唯讀引用磚。
    let mut tiles: Vec<HomeTile> = Vec::new();
    for g in &app.cfg.doc_home_favs {
        let paths: Vec<String> = g.items.iter().map(|r| r.path.clone()).collect();
        let mut sub = if paths.is_empty() { "空".into() } else { format!("{} 項", paths.len()) };
        if g.pinned_rank > 0 { sub.push_str(" · 釘選"); }
        tiles.push(HomeTile {
            id: g.id,
            name: g.name.clone(),
            sub,
            path: String::new(),
            paths,
            container: true,
            tint: g.tint,
            group: Some(g.id),
        });
    }
    let mut sys_paths: Vec<String> = app.doc.home_drives.clone();
    sys_paths.extend(app.cfg.roots.iter().map(|r| r.to_string_lossy().into_owned()));
    for (i, path) in sys_paths.into_iter().enumerate() {
        let name = std::path::Path::new(&path)
            .file_name().map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.clone());
        tiles.push(HomeTile {
            id: SYS_BASE | i as u64,
            name, sub: String::new(), path,
            paths: Vec::new(), container: false, tint: 0, group: None,
        });
    }
    for (i, h) in app.cfg.doc_hot_dirs.iter().enumerate() {
        tiles.push(HomeTile {
            id: SYS_BASE | 0x1000_0000 | i as u64,
            name: h.name.clone(), sub: "常用".into(), path: h.path.clone(),
            paths: Vec::new(), container: false, tint: 0, group: None,
        });
    }

    // 釘選磚排在最前（其餘保持原順序）；這只是主葉顯示次序，不進 ribbon。
    tiles.sort_by_key(|t| {
        let rank = app.cfg.doc_home_favs.iter().find(|g| g.id == t.id)
            .map(|g| g.pinned_rank).unwrap_or(0);
        std::cmp::Reverse(rank)
    });
    let total = tiles.len() + 1; // 末尾固定「＋ 新建收藏夾」。
    let tile = app.cfg.home_tile.clamp(88.0, 176.0);
    let gap = 12.0f32;
    let tier = app.cfg.fav_tile.clone();
    let bottom_pad = match tier.as_str() { "s" => 72.0, "l" => 96.0, _ => 84.0 };
    let top_y = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache"))).unwrap_or(0.0);
    let overlay_top = top_y + WIN_CTRL_H;
    let screen = ctx.screen_rect();
    let area = Rect::from_min_max(
        Pos2::new(screen.min.x, overlay_top), Pos2::new(screen.max.x, screen.max.y));
    if area.width() < 8.0 || area.height() < 8.0 { return; }
    let avail_w = (area.width() - 52.0).max(1.0);
    let cap = crate::app::home_page_cap(avail_w, tile, gap, app.cfg.home_per_page).max(1);
    app.doc.home_cap = cap;
    let pages = ((total + cap - 1) / cap).max(app.cfg.home_pages_min.max(1));
    if app.doc.home_page >= pages { app.doc.home_page = pages - 1; }
    let page_w = avail_w;
    let row_top = area.max.y - bottom_pad - tile;

    let target = app.doc.home_page as f32 * page_w;
    let mut shift = ctx.animate_value_with_time(
        egui::Id::new("doc_home_page_x"), target, crate::pagedrag::FLIP_ANIM_SECS as f32);
    if (shift - target).abs() > 0.5 { ctx.request_repaint(); }
    shift -= app.doc.home_swipe.unwrap_or(0.0);
    let fx_t = ((target - shift).abs() / page_w).clamp(0.0, 1.0);
    app.doc.home_fx_t = fx_t;
    app.doc.home_fx_dir = app.doc.home_flip_dir;
    let fx_kind = crate::pagefx::fx_kind(&app.cfg.page_fx);
    let (_content_x, wall_x) = crate::pagefx::layout_offset(fx_t, page_w, fx_kind);
    let wall_dx = (wall_x / page_w).clamp(-0.5, 0.5);

    // 外部拖放落點每幀重登記：只有主頁收藏磚與空白；前綴 dochome: 與瀏覽頁 doc: 分開。
    app.col_rects.clear();
    app.col_blank.clear();

    egui::Area::new(egui::Id::new("dochome_desktop"))
        .order(egui::Order::Tooltip)
        .fixed_pos(area.min)
        .movable(false)
        .show(ctx, |ui| {
            ui.set_width(area.width());
            ui.set_height(area.height());

            // ── 壁紙＋MusicBee 疊印（與圖片主頁同一套，但只用文件主頁自己的頁號）──
            let wall_mode = app.cfg.fav_wall.clone();
            let wall_path = app.wall_global_path();
            let ov_geom = app.cfg.ov_geom;
            let ov_strength = app.cfg.overlay_strength;
            let wt = if wall_path.trim().is_empty() { None } else {
                app.wall_texture_from(ctx, &format!("dochome:{}", app.doc.home_page), &wall_path)
            };
            let dim = app.wall_dim_eff_for(&wall_path);
            paint_scene(ui.painter(), area, &wall_mode, p, wt.as_ref(), dim, 1.0, 1.0, wall_dx, true, "view");
            let ov_tex = app.ov_texture(ctx, ov_geom);
            paint_wall_overlay(ui.painter(), area, ov_geom, ov_tex.as_ref(), ov_strength, p);
            // 不織白紗：圖片主頁那層 white_alpha(26) 夹在 paint_wall 與 paint_scene 之間，
            // 被後面不透明的 paint_scene 整片覆蓋、實際不生效；這裡若畫在疊印之上，
            // 反而把照片與 XBOX 劇院疊印洗淡、整片偏亮。與圖片主葉一致：只留壁紙暗化＋疊印。
            // 左下品牌標：壁紙之上、磚之下，不吃任何輸入。
            if app.brand_tex.is_none() {
                app.brand_tex = crate::brandmark::load_brand(ctx, ui.ctx().pixels_per_point());
            }
            if let Some(tex) = &app.brand_tex {
                ui.painter().image(tex.id(), crate::brandmark::mark_rect(area),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }

            // ── 手勢／框選背景 ──
            let home_bg = ui.interact(area, egui::Id::new("dochome_bg"), Sense::click_and_drag());
            let band = Rect::from_min_max(
                Pos2::new(area.min.x, row_top - 40.0),
                Pos2::new(area.max.x, row_top + tile + 28.0));
            let swipe = ui.interact(band, egui::Id::new("dochome_swipe"), Sense::drag());
            let external_dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false)
                || app.drag_dir.is_some();
            let now_t = ctx.input(|i| i.time);
            let mut want_page: Option<usize> = None;
            if swipe.dragged() && app.doc.home_drag.is_none() && !external_dragging {
                let mut dx = swipe.drag_delta().x;
                let acc = app.doc.home_swipe.unwrap_or(0.0);
                if (app.doc.home_page == 0 && acc + dx > 0.0)
                    || (app.doc.home_page + 1 >= pages && acc + dx < 0.0) { dx *= 0.35; }
                app.doc.home_swipe = Some(acc + dx);
                ctx.request_repaint();
            }
            if swipe.drag_stopped() && app.doc.home_drag.is_none() {
                if let Some(acc) = app.doc.home_swipe.take() {
                    let vx = ctx.input(|i| i.pointer.velocity().x);
                    if crate::pagefx::should_flip(vx, acc, page_w) {
                        let next = vx < 0.0 || acc < 0.0;
                        if next && app.doc.home_page + 1 < pages { want_page = Some(app.doc.home_page + 1); }
                        else if !next && app.doc.home_page > 0 { want_page = Some(app.doc.home_page - 1); }
                    }
                }
            }
            if let Some(q) = ctx.pointer_hover_pos() {
                if band.contains(q) {
                    let sy = ctx.input(|i| i.raw_scroll_delta.y);
                    if sy.abs() > 6.0 && now_t - app.doc.home_t > 0.35 {
                        app.doc.home_t = now_t;
                        if sy < 0.0 && app.doc.home_page + 1 < pages { want_page = Some(app.doc.home_page + 1); }
                        else if sy > 0.0 && app.doc.home_page > 0 { want_page = Some(app.doc.home_page - 1); }
                    }
                }
            }
            if let Some(pg) = want_page {
                app.doc.home_flip_dir = if pg > app.doc.home_page { -1.0 } else { 1.0 };
                app.doc.home_page = pg;
                ctx.request_repaint();
            }

            // 空白壁紙＝新建主頁收藏夾落點；此處不碰瀏覽頁收藏。
            let blank = Rect::from_min_max(
                Pos2::new(area.min.x + 14.0, area.min.y + 12.0),
                Pos2::new(area.max.x - 14.0, row_top - 44.0));
            if blank.height() > 8.0 {
                let tag = format!("{}0", crate::app::DOC_HOME_FAV_DROP_PREFIX);
                app.col_blank.push(app.col_target(0, blank, &tag));
            }

            let clip = Rect::from_min_max(
                Pos2::new(area.min.x - 40.0, area.min.y - 26.0),
                Pos2::new(area.max.x + 40.0, area.max.y + 40.0));
            let mut used: Vec<[u8; 3]> = Vec::new();
            let mut rects: Vec<(u64, Rect, Option<u64>)> = Vec::new();

            // ── 文件主頁盒子層：分組即盒子，全部讀寫 cfg.doc_home_box_*（與圖片盒子完全隔離）──
            // ZSDesk peek：上一幀盒子矩形判懸停，120ms 臨時展開／300ms 收回；純運行期不寫 cfg。
            let doc_box_hover = ctx.pointer_hover_pos()
                .and_then(|q| crate::app::box_hit_from_prev(&app.doc.doc_home_box_hit_prev, q.x, q.y));
            let doc_box_busy = app.doc.doc_box_menu.is_some() || app.doc.doc_box_ren.is_some()
                || app.doc.doc_home_box_drag.is_some() || app.doc.doc_home_box_resize.is_some()
                || app.drag_files.as_ref().map_or(false, |v| !v.is_empty());
            if crate::app::box_roll_tick(&mut app.doc.doc_home_box_roll, doc_box_hover.as_deref(), now_t) {
                ctx.request_repaint();
            }
            // 先看點一下／拖盒標題的命中；盒子內成員改由面板網格定位，不再吃磚的自由座標。
            const BPAD: f32 = 8.0;
            const BTITLE: f32 = 26.0;
            let bmin_w = tile + 2.0 * BPAD;
            let bmin_h = BTITLE + 2.0 * BPAD + tile;
            let valid_ids: std::collections::HashSet<u64> = tiles.iter().map(|t| t.id).collect();
            let mut bmember: std::collections::HashMap<u64, Rect> = std::collections::HashMap::new();
            let mut bhidden: std::collections::HashSet<u64> = std::collections::HashSet::new();
            // (盒名, 面板矩形, 標題帶矩形, 是否折疊, 所在頁)
            let mut bpanels: Vec<(String, Rect, Rect, bool, usize)> = Vec::new();
            let mut bdrop: Vec<(String, Rect)> = Vec::new();
            for bn in app.doc_box_names() {
                let members: Vec<u64> = app.doc_box_members(&bn)
                    .into_iter().filter(|id| valid_ids.contains(id)).collect();
                let cfg_coll = app.doc_box_is_collapsed(&bn);
                let collapsed = !crate::app::box_roll_open(cfg_coll, &app.doc.doc_home_box_roll, &bn, now_t, doc_box_busy);
                let first_slot = members.first()
                    .and_then(|id| tiles.iter().position(|t| t.id == *id)).unwrap_or(0);
                let slot_pg = first_slot / cap;
                let bpg = app.doc_box_page_get(&bn).unwrap_or(slot_pg).min(pages.saturating_sub(1));
                let col = slot_pg % cap;
                let slots_here = total.saturating_sub(slot_pg * cap).min(cap);
                let row_w = slots_here as f32 * (tile + gap) - gap;
                let px0 = (area.center().x - row_w / 2.0).max(area.min.x + 26.0);
                let anchor_x = px0 + col as f32 * (tile + gap) + slot_pg as f32 * page_w - shift;
                let nmem = members.len().max(1);
                let def_cols = nmem.min(3);
                let def_rows = (nmem + def_cols - 1) / def_cols;
                let def_w = def_cols as f32 * (tile + gap) - gap + 2.0 * BPAD;
                let def_h = BTITLE + BPAD + def_rows as f32 * (tile + gap) - gap + BPAD;
                let max_w = (area.width() - 24.0).max(bmin_w);
                let max_h = (area.height() - 24.0).max(bmin_h);
                let (pw, ph) = app.doc_box_size_get(&bn)
                    .map(|(w, h)| (w.clamp(bmin_w, max_w), h.clamp(bmin_h, max_h)))
                    .unwrap_or((def_w.clamp(bmin_w, max_w), def_h.clamp(bmin_h, max_h)));
                if app.doc_box_size_get(&bn).is_none() { app.doc_box_size_set(&bn, pw, ph); }
                // 折疊盒收成膠囊：固定一條窄帶，不吃成員尺寸。
                let (fw, fh) = if collapsed {
                    (pw.min(240.0_f32.max(bmin_w)).max(bmin_w), (BTITLE + 2.0 * BPAD).min(ph.max(BTITLE + 2.0 * BPAD)))
                } else { (pw, ph) };
                let mut pmin = Pos2::new(anchor_x - BPAD, (row_top - BTITLE).min(area.max.y - 20.0 - fh));
                if let Some((bx, by)) = app.doc_box_pos_get(&bn) {
                    if bx.is_finite() && by.is_finite() {
                        pmin = Pos2::new(area.min.x + bx + bpg as f32 * page_w - shift, area.min.y + by);
                    }
                }
                if let Some((dg, offx, offy)) = app.doc.doc_home_box_drag.clone() {
                    if dg == bn && ctx.input(|i| i.pointer.primary_down()) {
                        if let Some(q) = ctx.pointer_latest_pos() {
                            pmin = Pos2::new(q.x - offx, q.y - offy);
                        }
                    }
                }
                let panel = Rect::from_min_size(pmin, Vec2::new(fw, fh));
                let title = Rect::from_min_max(panel.min, Pos2::new(panel.max.x, panel.min.y + BTITLE));
                let rgb = crate::wairo::alloc_top(&format!("docbox:{}", bn), &used);
                used.push(rgb);
                let fill = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 36);
                let line = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 150);
                // 主頁盒子／收藏選單、命名框開著時別抓屏：同步讀回會讓選單卡頓。
                let box_menu_busy = app.doc.tab_ctx_open
                    || app.doc.home_fav_ctx.is_some() || app.doc.home_ctx_path.is_some();
                if app.cfg.glass_on && !box_menu_busy {
                    crate::glass::paint_glass(ui, &app.glass, panel,
                        app.cfg.glass_radius, app.cfg.glass_tint, 11.0,
                        [fill.r() as f32 / 255.0, fill.g() as f32 / 255.0, fill.b() as f32 / 255.0]);
                }
                let pa = ui.painter().with_clip_rect(clip);
                pa.rect_filled(panel, 11.0, fill);
                pa.rect_stroke(panel, 11.0, Stroke::new(1.0_f32, line));
                let shown = crate::opencc::to_traditional(&bn);
                let label = if collapsed { format!("{} · {}", shown, members.len()) }
                    else { shown.clone() };
                pa.text(title.center(), Align2::CENTER_CENTER,
                    fit_text(&label, 12.0, title.width() - 20.0),
                    FontId::proportional(12.0), crate::theme::F60_INK);
                // 折疊盒：成員不逐顆畫；展開盒：成員在面板網格定位。
                if collapsed {
                    for id in &members { bhidden.insert(*id); }
                } else {
                    let cols = if nmem == 0 { 1 } else {
                        ((fw - 2.0 * BPAD + gap) / (tile + gap)).floor().clamp(1.0, nmem as f32) as usize
                    };
                    for (k, id) in members.iter().enumerate() {
                        let bx = panel.min.x + BPAD + (k % cols) as f32 * (tile + gap);
                        let by = panel.min.y + BTITLE + BPAD + (k / cols) as f32 * (tile + gap);
                        if by + tile > panel.max.y + 0.5 { bhidden.insert(*id); continue; }
                        bmember.insert(*id, Rect::from_min_size(Pos2::new(bx, by), Vec2::splat(tile)));
                    }
                }
                bpanels.push((bn.clone(), panel, title, collapsed, bpg));
                bdrop.push((bn.clone(), panel));
            }
            // 寫回本幀盒子命中矩形，供下一幀 peek 懸停判定。
            app.doc.doc_home_box_hit_prev = bdrop.iter()
                .map(|(g, r)| (g.clone(), r.min.x, r.min.y, r.max.x, r.max.y)).collect();

            for i in 0..total {
                let t_opt: Option<&HomeTile> = if i < tiles.len() { Some(&tiles[i]) } else { None };
                let id = t_opt.map(|t| t.id).unwrap_or(0);
                if bhidden.contains(&id) { continue; } // 折疊盒／溢出盒成員不逐顆畫
                let pg = i / cap;
                let col = i % cap;
                let slots_here = total.saturating_sub(pg * cap).min(cap);
                let row_w = slots_here as f32 * (tile + gap) - gap;
                let px0 = (area.center().x - row_w / 2.0).max(area.min.x + 26.0);
                let mut r = Rect::from_min_size(
                    Pos2::new(px0 + col as f32 * (tile + gap) + pg as f32 * page_w - shift, row_top),
                    Vec2::splat(tile));
                // 盒內成員：用面板網格座標（已含翻頁位移）。
                if let Some(mr) = bmember.get(&id) { r = *mr; }
                // 自由擺放：記過 doc_home_pos 的磚留在手指放開處，跟翻頁位移走；
                // 盒內成员不吃自由座標（否則整盒拖動會掉隊）。
                else if id != 0 {
                    if let Some((px_, py_)) = app.doc_home_pos_get(id) {
                        if px_.is_finite() && py_.is_finite() {
                            r = Rect::from_min_size(
                                Pos2::new(area.min.x + px_ - shift, area.min.y + py_), r.size());
                        }
                    }
                }
                if r.max.x < clip.min.x || r.min.x > clip.max.x
                    || r.max.y < clip.min.y || r.min.y > clip.max.y { continue; }

                let tid = egui::Id::new(("dochome_tile", id));
                let resp = ui.interact(r, tid, Sense::click_and_drag());
                let pressed = resp.is_pointer_button_down_on();
                let hv = ctx.animate_bool_with_time(tid.with("hv"), resp.hovered() && !pressed, 0.16);
                let pv = ctx.animate_bool_with_time_and_easing(
                    tid.with("pv"), pressed, 0.09, egui::emath::easing::cubic_out);
                let ent = ctx.animate_bool_with_time(tid.with("ent"), true, 0.16);
                let mut body = r.translate(Vec2::new(0.0, -2.0 * hv));
                if let Some((dids, offx, offy)) = app.doc.home_drag.clone() {
                    if dids.contains(&id) {
                        if let Some(q) = ctx.pointer_latest_pos() {
                            body = Rect::from_min_size(Pos2::new(q.x - offx, q.y - offy), r.size());
                        }
                    }
                }
                if pv > 0.0 {
                    let c = body.center();
                    body = Rect::from_center_size(c, body.size() * (1.0 - 0.06 * pv));
                }
                if ent < 1.0 {
                    let c = body.center();
                    body = Rect::from_center_size(c, body.size() * (0.82 + 0.18 * ent));
                }
                let role = if pg == app.doc.home_page { 0 }
                    else if (pg as i32 - app.doc.home_page as i32).abs() == 1 { 1 } else { -1 };
                let tr = crate::pagefx::page_transform(fx_kind, fx_t, role, page_w, area.height());
                if tr.scale_x != 1.0 || tr.scale_y != 1.0 || tr.x != 0.0 || tr.y != 0.0 {
                    let c = body.center();
                    body = Rect::from_center_size(
                        c, Vec2::new(body.width() * tr.scale_x, body.height() * tr.scale_y))
                        .translate(Vec2::new(tr.x, tr.y));
                }
                let pointer = ctx.pointer_interact_pos().or_else(|| ctx.pointer_latest_pos());
                let drag_on = external_dragging && pointer.map(|q| body.contains(q)).unwrap_or(false);
                let zb = ctx.animate_bool_with_time_and_easing(
                    tid.with("zoom"), drag_on, 0.32, egui::emath::easing::back_out);
                if zb > 0.0 {
                    let c = body.center();
                    body = Rect::from_center_size(c, body.size() * (1.0 + 0.12 * zb));
                }

                // 覆蓋層資料源：主頁收藏群組用自己的 dochome: 前綴，與 doc: 完全不通。
                if let Some(t) = t_opt {
                    if let Some(gid) = t.group {
                        let tag = format!("{}{}", crate::app::DOC_HOME_FAV_DROP_PREFIX, gid);
                        app.col_rects.push(app.col_target(gid, r, &tag));
                    }
                } else {
                    let tag = format!("{}0", crate::app::DOC_HOME_FAV_DROP_PREFIX);
                    app.col_rects.push(app.col_target(0, r, &tag));
                }

                let rgb = if id == 0 {
                    [132, 142, 158]
                } else {
                    t_opt.and_then(|t| doc_tint_rgb(t.tint))
                        .unwrap_or_else(|| crate::wairo::alloc_color(&format!("df:home:{id}"), None, &used))
                };
                used.push(rgb);
                let is_cont = t_opt.map(|t| t.container).unwrap_or(true);
                let rnd = crate::ui::ficon_rnd(body, is_cont);
                let corner = if is_cont { crate::ui::ficon_cont_radius(body) } else { 0.0 };
                let sel = app.doc.home_sel == Some(id) || app.doc.home_multi.contains(&id);
                let mut pa = ui.painter().with_clip_rect(clip);
                pa.set_opacity(tr.alpha.clamp(0.0, 1.0));
                if hv > 0.0 || sel || zb > 0.0 {
                    pa.rect_filled(body.translate(Vec2::new(0.0, 3.0)).expand(1.0), rnd, Color32::from_black_alpha(18));
                    pa.rect_filled(body.translate(Vec2::new(0.0, 5.0)), rnd, Color32::from_black_alpha(22));
                }
                if id == 0 {
                    pa.rect_filled(body, rnd, Color32::from_black_alpha(30));
                    let dash = Stroke::new(1.5_f32, Color32::from_white_alpha(170));
                    let mut x = body.min.x;
                    while x < body.max.x {
                        pa.line_segment([Pos2::new(x, body.min.y), Pos2::new((x + 8.0).min(body.max.x), body.min.y)], dash);
                        pa.line_segment([Pos2::new(x, body.max.y), Pos2::new((x + 8.0).min(body.max.x), body.max.y)], dash);
                        x += 13.0;
                    }
                    let mut y = body.min.y;
                    while y < body.max.y {
                        pa.line_segment([Pos2::new(body.min.x, y), Pos2::new(body.min.x, (y + 8.0).min(body.max.y))], dash);
                        pa.line_segment([Pos2::new(body.max.x, y), Pos2::new(body.max.x, (y + 8.0).min(body.max.y))], dash);
                        y += 13.0;
                    }
                    pa.text(body.center(), Align2::CENTER_CENTER, "＋ 新建收藏夾",
                        FontId::proportional(12.0), Color32::WHITE);
                } else {
                    pa.rect_filled(body, rnd, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 218));
                    pa.rect_stroke(body.expand(1.0), corner, Stroke::new(1.0_f32, Color32::from_white_alpha(46)));
                    let t = t_opt.unwrap();
                    let side = (body.width().min(body.height()) * 0.80).max(28.0);
                    let icon = Rect::from_center_size(
                        Pos2::new(body.center().x, body.min.y + body.height() * 0.33),
                        Vec2::new(side, side * 0.78));
                    crate::ui::ficon_scene_icon(&pa, icon, rgb, is_cont);
                    let plate = Rect::from_min_max(
                        Pos2::new(body.min.x + 1.0, icon.max.y + 3.0),
                        Pos2::new(body.max.x - 1.0, body.max.y - 1.0));
                    if plate.height() > 4.0 {
                        pa.rect_filled(plate, 3.0, Color32::from_rgba_unmultiplied(28, 30, 38, 205));
                        let shown = if t.sub.is_empty() { t.name.clone() } else { format!("{} · {}", t.name, t.sub) };
                        pa.text(plate.center(), Align2::CENTER_CENTER,
                            fit_text(&crate::opencc::to_traditional(&shown), 11.0, body.width() - 10.0),
                            FontId::proportional(11.0), crate::theme::F60_WHITE);
                    }
                }
                if drag_on {
                    pa.rect_stroke(body.expand(2.0), rnd, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
                }
                if sel {
                    pa.rect_stroke(body.expand(2.0), rnd, Stroke::new(2.5_f32, crate::theme::F60_ACCENT));
                }
                touch_ripple(ui, tid, body, pressed, corner);
                pa.set_opacity(1.0);

                let tip = if id == 0 {
                    "點一下建立新的主葉收藏夾；也可把資料夾拖到這裡".to_string()
                } else if let Some(t) = t_opt {
                    if t.container {
                        format!("{}\n收藏夾：單擊選中、雙擊展開；可拖東西進來收著", t.name)
                    } else {
                        format!("{}\n引用：單擊選中、雙擊開啟", t.path)
                    }
                } else { String::new() };
                let resp = resp.on_hover_text(tip);

                // 全軟件統一：主頁磚（容器＋只讀）單擊只選中，雙擊才開啟／展開。
                if resp.clicked() && !resp.double_clicked() && !external_dragging && app.doc.home_drag.is_none() {
                    let shift_key = ui.ctx().input(|i| i.modifiers.shift);
                    let ctrl = ui.ctx().input(|i| i.modifiers.ctrl);
                    if shift_key || ctrl {
                        if app.doc.home_multi.contains(&id) {
                            app.doc.home_multi.retain(|x| *x != id);
                        } else {
                            app.doc.home_multi.push(id);
                        }
                    } else if t_opt.is_some() {
                        app.doc.home_sel = Some(id);
                        app.doc.home_exp = None;
                        app.doc.home_multi.clear();
                    } else {
                        let gid = doc_home_fav_new_group(app, "新收藏夾");
                        app.doc.home_fav_ren = Some((gid, "新收藏夾".into()));
                    }
                }
                if resp.double_clicked() && !external_dragging {
                    if let Some(t) = t_opt {
                        if let Some(gid) = t.group {
                            doc_home_open_group(app, gid);
                        } else if !t.path.is_empty() {
                            doc_home_navigate(app, &t.path);
                        }
                    }
                }
                if resp.secondary_clicked() {
                    doc_close_all_ctx(app);
                    // 標記「這次右鍵已被磚認領」：後面的背景右鍵只認當幀沒被認領的，
                    // 不能看 home_bg_menu／doc_box_menu 目前有沒有值——那是上一幀開著的選單。
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("doc_home_ctx_claimed"), now_t));
                    if let Some(pos) = ctx.pointer_latest_pos() {
                        if let Some(gid) = t_opt.and_then(|t| t.group) {
                            app.doc.home_fav_ctx = Some((gid, pos.x, pos.y));
                            app.doc.home_ctx_path = None;
                        } else if let Some(t) = t_opt {
                            app.doc.home_bg_menu = Some(pos);
                            app.doc.home_ctx_path = Some(t.path.clone());
                        } else {
                            app.doc.home_bg_menu = Some(pos);
                            app.doc.home_ctx_path = None;
                        }
                    }
                }
                if resp.drag_started() && !external_dragging && !bmember.contains_key(&id) {
                    // 自由擺放／調序通用：任何磚都能拖；群組磚 id 與 gid 相同，調序邏輯照舊。
                    if let Some(q) = ctx.pointer_latest_pos() {
                        let ids = if app.doc.home_multi.contains(&id) && app.doc.home_multi.len() > 1 {
                            app.doc.home_multi.clone()
                        } else {
                            vec![id]
                        };
                        app.doc.home_drag = Some((ids, q.x - r.min.x, q.y - r.min.y));
                    }
                }
                rects.push((id, r, t_opt.and_then(|t| t.group)));
            }

            // 盒子標題帶：拖動＝整盒跟手（含跨頁）；右鍵＝管理選單；折疊盒點一下＝展開。
            for (g, panel, title, collapsed, bpg) in bpanels.iter().cloned() {
                let tid = egui::Id::new(("doc_home_box_title", &g));
                let resp = ui.interact(title, tid, Sense::click_and_drag());
                // 位置鎖定：鎖住的盒子不給拖整盒；單擊展開／右鍵選單照常。
                if !app.doc_box_is_locked(&g) && resp.drag_started() {
                    if let Some(q) = ctx.pointer_latest_pos() {
                        app.doc.doc_home_box_drag = Some((g.clone(), q.x - panel.min.x, q.y - panel.min.y));
                    }
                }
                if let Some((dg, offx, offy)) = app.doc.doc_home_box_drag.clone() {
                    if dg == g && ctx.input(|i| i.pointer.primary_down()) {
                        if let Some(q) = ctx.pointer_latest_pos() {
                            // 與圖片主葉同款邊對邊吸附：其他盒與可視範圍都是吸附目標，
                            // 整塊面板鉗在畫面裡，不會被推到只剩標題露在外頭。
                            let vis = area.intersect(ctx.screen_rect());
                            let mut proposed = Rect::from_min_size(
                                Pos2::new(q.x - offx, q.y - offy), panel.size());
                            proposed = proposed.intersect(Rect::from_min_max(area.min, vis.max));
                            let targets: Vec<Rect> = bdrop.iter()
                                .filter(|(n, _)| n != &g).map(|(_, r)| *r).collect();
                            let (snapped, sh, sv) = crate::app::resolve_move(
                                proposed, &targets, Some(vis),
                                crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE, crate::app::SNAP_RELEASE,
                                app.doc_box_snap_h, app.doc_box_snap_v);
                            app.doc_box_snap_h = sh;
                            app.doc_box_snap_v = sv;
                            let nx = snapped.min.x.clamp(vis.min.x, (vis.max.x - panel.width()).max(vis.min.x)) - area.min.x;
                            let ny = snapped.min.y.clamp(vis.min.y, (vis.max.y - panel.height() - 6.0).max(vis.min.y)) - area.min.y;
                            app.doc_box_pos_set(&g, nx, ny);
                            if app.doc_box_page_get(&g) != Some(app.doc.home_page) {
                                app.doc_box_page_set(&g, app.doc.home_page);
                            }
                            ctx.request_repaint();
                        }
                    }
                }
                if resp.clicked() && collapsed { app.doc_box_toggle(&g); }
                // ZSDesk 雙擊固定：0.4s 內第二次切換不生效（避免雙擊第一下展開被第二下收起）。
                if resp.double_clicked() {
                    let fresh = app.doc.doc_home_toggle_at.as_ref()
                        .map_or(false, |(n, t)| n == &g && now_t - *t < 0.4);
                    if !fresh {
                        app.doc_box_toggle(&g);
                        app.doc.doc_home_toggle_at = Some((g.clone(), now_t));
                        app.doc.doc_home_box_roll = None;
                    }
                } else if collapsed {
                    app.doc.doc_home_toggle_at = Some((g.clone(), now_t));
                }
                if resp.secondary_clicked() {
                    if let Some(q) = ctx.pointer_latest_pos() {
                        if title.contains(q) {
                            doc_close_all_ctx(app);
                            ctx.data_mut(|d| d.insert_temp(egui::Id::new("doc_home_ctx_claimed"), now_t));
                            app.doc.doc_box_menu = Some((g.clone(), q));
                        }
                    }
                }
                let _ = bpg;
                // 四邊四角縮放手柄：拖哪一邊只動那邊，寫回 doc_home_box_size 持久化。
                if !collapsed {
                    let edge = 8.0f32;
                    let strips: [(Rect, u8); 8] = [
                        (Rect::from_min_size(Pos2::new(panel.min.x, panel.min.y), Vec2::new(panel.width(), edge)), 0),
                        (Rect::from_min_size(Pos2::new(panel.min.x, panel.max.y - edge), Vec2::new(panel.width(), edge)), 1),
                        (Rect::from_min_size(Pos2::new(panel.min.x, panel.min.y), Vec2::new(edge, panel.height())), 2),
                        (Rect::from_min_size(Pos2::new(panel.max.x - edge, panel.min.y), Vec2::new(edge, panel.height())), 3),
                        (Rect::from_min_size(panel.min, Vec2::splat(edge)), 4),
                        (Rect::from_min_size(Pos2::new(panel.max.x - edge, panel.min.y), Vec2::splat(edge)), 5),
                        (Rect::from_min_size(Pos2::new(panel.min.x, panel.max.y - edge), Vec2::splat(edge)), 6),
                        (Rect::from_min_size(Pos2::new(panel.max.x - edge, panel.max.y - edge), Vec2::splat(edge)), 7),
                    ];
                    for (strip, code) in strips {
                        let rs = ui.interact(strip, egui::Id::new(("doc_home_box_edge", &g, code)), Sense::click_and_drag());
                        if !app.doc_box_is_locked(&g) && rs.is_pointer_button_down_on() && app.doc.doc_home_box_resize.is_none()
                            && app.doc.doc_home_box_drag.is_none() {
                            if let Some(q) = rs.interact_pointer_pos().or_else(|| ctx.pointer_latest_pos()) {
                                if let Some(c) = doc_hit_box_edge(panel, q, edge) {
                                    if c == code {
                                        app.doc.doc_home_box_resize = Some((g.clone(), code, q.x, q.y, panel.width(), panel.height()));
                                        // 記起拖時的左上角：拖左／上邊要同步改位置，
                                        // 否則看起來像拖到對邊（圖片主葉同口徑）。
                                        ctx.data_mut(|d| d.insert_temp(egui::Id::new(("doc_box_resize_min", &g)), [panel.min.x, panel.min.y]));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // 縮放拖曳：依起始指針與邊界碼現算新尺寸，鉗制後寫回。
            if let Some((dg, code, sx, sy, sw, sh)) = app.doc.doc_home_box_resize.clone() {
                if ctx.input(|i| i.pointer.primary_down()) {
                    // 與圖片主葉同一套縮放公式：左／上邊改 x/y，右／下邊固定；
                    // 八條邊都吃 8px 吸附，整塊面板鉗在可見範圍內。
                    let need = (
                        ctx.pointer_latest_pos(),
                        ctx.data(|d| d.get_temp::<[f32; 2]>(egui::Id::new(("doc_box_resize_min", &dg)))),
                    );
                    if let (Some(q), Some(origin)) = need {
                        let vis = area.intersect(ctx.screen_rect());
                        let (x0, y0) = (origin[0], origin[1]);
                        let (right_edge, bottom_edge) = (x0 + sw, y0 + sh);
                        let (mut x, mut y, mut w, mut h) = crate::app::App::box_resize_geometry(
                            code, origin, Pos2::new(sx, sy), q, sw, sh, bmin_w, bmin_h);
                        let targets: Vec<Rect> = bdrop.iter().filter(|(n, _)| n != &dg).map(|(_, r)| *r).collect();
                        let cur = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
                        if matches!(code, 3 | 5 | 7) {
                            if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Right, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                                w = (m.coordinate - x).max(bmin_w);
                            }
                        }
                        if matches!(code, 2 | 4 | 6) {
                            if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Left, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                                x = m.coordinate;
                                w = (right_edge - x).max(bmin_w);
                            }
                        }
                        if matches!(code, 1 | 6 | 7) {
                            if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Bottom, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                                h = (m.coordinate - y).max(bmin_h);
                            }
                        }
                        if matches!(code, 0 | 4 | 5) {
                            if let Some(m) = crate::app::resolve_resize_edge(cur, crate::app::Edge::Top, &targets, Some(vis), crate::app::SNAP_SPACING, crate::app::SNAP_ENGAGE) {
                                y = m.coordinate;
                                h = (bottom_edge - y).max(bmin_h);
                            }
                        }
                        let nx = x.clamp(vis.min.x, (vis.max.x - w).max(vis.min.x));
                        let ny = y.clamp(vis.min.y, (vis.max.y - h - 6.0).max(vis.min.y));
                        app.doc_box_pos_set(&dg, nx - area.min.x, ny - area.min.y);
                        app.doc_box_size_set(&dg, w, h);
                        ctx.request_repaint();
                    }
                } else {
                    app.doc.doc_home_box_resize = None;
                    ctx.data_mut(|d| d.remove_temp::<[f32; 2]>(egui::Id::new(("doc_box_resize_min", &dg))));
                }
            }
            // 盒子跨頁：拖到內容區左右邊緣停留 0.35 秒翻頁，放手落在哪一頁盒子就住哪。
            if let Some((dg, _, _)) = app.doc.doc_home_box_drag.clone() {
                if let Some(q) = ctx.pointer_latest_pos() {
                    const EDGE: f32 = 34.0;
                    let dir: i8 = if q.x <= area.min.x + EDGE { -1 }
                        else if q.x >= area.max.x - EDGE { 1 } else { 0 };
                    if dir == 0 { app.doc.doc_box_edge_hold = None; }
                    else {
                        let now = ctx.input(|i| i.time);
                        let (since, locked) = match app.doc.doc_box_edge_hold {
                            Some((pg, t, d)) if d == dir && pg == app.doc.home_page => (t, false),
                            Some((usize::MAX, t, d)) if d == dir => (t, true),
                            _ => (now, false),
                        };
                        app.doc.doc_box_edge_hold = Some((if locked { usize::MAX } else { app.doc.home_page }, since, dir));
                        if !locked && now - since >= 0.35 {
                            let np = if dir < 0 { app.doc.home_page.checked_sub(1) }
                                else { Some(app.doc.home_page + 1).filter(|p| *p < pages) };
                            if let Some(np) = np {
                                app.doc.home_page = np;
                                app.doc_box_page_set(&dg, np);
                                app.doc.doc_box_edge_hold = Some((usize::MAX, now, dir));
                            }
                        }
                        ctx.request_repaint();
                    }
                }
            }
            if app.doc.doc_home_box_drag.is_some() && !ctx.input(|i| i.pointer.primary_down()) {
                app.doc.doc_home_box_drag = None;
                app.doc.doc_box_edge_hold = None;
                app.doc_box_snap_h = None;
                app.doc_box_snap_v = None;
            }

            // 內部拖曳放手：①落盒面板＝歸入盒子；②落另一張收藏磚＝調換順序；
            // ③落頁內空白＝記自由座標（圖標自由移動）；④頁外＝回網格原位。
            if ctx.input(|i| i.pointer.any_released()) {
                if let Some((srcs, offx, offy)) = app.doc.home_drag.take() {
                    let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
                    let over_box = q.and_then(|q| bdrop.iter()
                        .find(|(_, r)| r.contains(q)).map(|(n, _)| n.clone()));
                    for (nth, src) in srcs.into_iter().enumerate() {
                        if let Some(bn) = &over_box {
                            // 落進盒子：設歸屬 + 清自由座標，讓成員聽面板網格。
                            app.doc_box_set_member(src, bn);
                            app.doc_home_pos_clear(src);
                        } else if let Some(q) = q {
                            // 多磚一起落位時錯開一點，避免全部堆在同一格被判重疊。
                            let drop_q = q + Vec2::splat(nth as f32 * 8.0);
                            let dst = rects.iter()
                                .find(|(id, r, g)| *id != src && g.is_some() && r.expand(4.0).contains(drop_q))
                                .map(|(_, _, g)| g.unwrap());
                            if let Some(dst) = dst {
                                // 群組磚落到另一張收藏磚＝調序（只動 cfg.doc_home_favs）。
                                let from = app.cfg.doc_home_favs.iter().position(|g| g.id == src);
                                let to = app.cfg.doc_home_favs.iter().position(|g| g.id == dst);
                                if let (Some(a), Some(b)) = (from, to) {
                                    let g = app.cfg.doc_home_favs.remove(a);
                                    app.cfg.doc_home_favs.insert(b, g);
                                    app.doc_home_pos_clear(src);
                                    app.mark_cfg_dirty();
                                }
                            } else if area.contains(drop_q) {
                                // 自由擺放：落點轉成「當前頁畫布座標」，禁重疊。
                                let sz = rects.iter().find(|(id, _, _)| *id == src).map(|(_, r, _)| r.size());
                                let cand = Rect::from_min_size(
                                    Pos2::new(drop_q.x - offx, drop_q.y - offy),
                                    sz.unwrap_or(Vec2::splat(tile)));
                                let blocked = !area.contains(cand.min) || !area.contains(cand.max)
                                    || rects.iter().any(|(id, r, _)| *id != src && r.expand(2.0).intersects(cand))
                                    || bdrop.iter().any(|(_, r)| r.expand(2.0).intersects(cand));
                                if blocked {
                                    app.doc_home_pos_clear(src);
                                } else {
                                    let hx = (drop_q.x - offx - area.min.x + target).max(0.0);
                                    let hy = (drop_q.y - offy - area.min.y).max(0.0);
                                    app.doc_home_pos_set(src, hx, hy);
                                }
                            } else {
                                app.doc_home_pos_clear(src);
                            }
                        }
                    }
                }
            }

            // 空白右鍵（不在任何磚／盒子／手勢帶上）＝新建收藏夾選單。
            // 這一段在磚／盒標題的右鍵之後執行；若那些入口已經認領了這次右鍵，
            // 這裡必須讓開，否則 doc_close_all_ctx 會把盒子選單關掉、或把只讀磚的
            // 「開啟資料夾／加入常用」路徑洗成空白選單（右鍵看起來像失效）。
            let ctx_claimed = ctx.data(|d| d.get_temp::<f64>(egui::Id::new("doc_home_ctx_claimed")))
                .unwrap_or(-1.0) == now_t;
            if home_bg.secondary_clicked() && !ctx_claimed {
                if let Some(pos) = ctx.pointer_interact_pos() {
                    if area.contains(pos) && !band.contains(pos)
                        && !rects.iter().any(|(_, r, _)| r.contains(pos))
                        && !bpanels.iter().any(|(_, panel, _, _, _)| panel.contains(pos))
                    {
                        doc_close_all_ctx(app);
                        app.doc.home_bg_menu = Some(pos);
                        app.doc.home_ctx_path = None;
                    }
                }
            }

            // 頁碼點（Android 桌面小圓點）：手勢／滾輪／點點三種翻頁入口。
            if pages > 1 {
                let cy = row_top - 26.0;
                let total_w = pages as f32 * 20.0;
                let mut x = area.center().x - total_w / 2.0 + 10.0;
                let omitted = pages > 8;
                for pg in 0..pages {
                    let keep = !omitted || pg == 0 || pg == pages - 1
                        || pg == app.doc.home_page || pg == app.doc.home_page.saturating_sub(1)
                        || pg == app.doc.home_page + 1;
                    if !keep { x += 20.0; continue; }
                    let act = pg == app.doc.home_page;
                    let r = Rect::from_center_size(Pos2::new(x, cy), Vec2::new(if act { 16.0 } else { 8.0 }, 8.0));
                    let rp = ui.interact(r, egui::Id::new(("dochome_dot", pg)), Sense::click());
                    ui.painter().rect_filled(r, 4.0,
                        if act { Color32::from_rgb(0x2F, 0x6F, 0xE0) }
                        else if rp.hovered() { Color32::from_rgb(0x8A, 0x93, 0xA6) }
                        else { Color32::from_black_alpha(60) });
                    if rp.clicked() {
                        app.doc.home_flip_dir = if pg > app.doc.home_page { -1.0 } else { 1.0 };
                        app.doc.home_page = pg;
                    }
                    x += 20.0;
                }
            }

            // 壁紙／疊印設定已全數收進設定窗「主頁」羣組，主葉右下「疊印」浮層已移除。

            // 主頁收藏建立入口：多欄瀏覽器（不進 ribbon）。貼右下角純文字；
            // 批量拖資料夾到主頁空白／收藏磚＝建立主頁收藏（寫 cfg.doc_home_favs）。
            {
                let lab = "多欄瀏覽器";
                let bg = ui.painter().layout_no_wrap(lab.to_string(),
                    FontId::proportional(11.0), crate::theme::F60_WHITE);
                let br = Rect::from_min_size(
                    Pos2::new(area.max.x - 16.0 - bg.size().x, area.max.y - 16.0 - bg.size().y), bg.size());
                let bresp = ui.interact(br.expand(6.0), egui::Id::new("dochome_browse_fab"), Sense::click());
                crate::ui::first_hint(ui.ctx(), bresp.clone(), "dochome_browse_fab",
                    "多欄瀏覽器：拖資料夾到主葉即建主葉收藏（門口展示桌）",
                    "第一次用：點一下只挑目標，拖出去才會擺到展示桌。");
                ui.painter().text(br.center(), Align2::CENTER_CENTER, lab,
                    FontId::proportional(11.0),
                    if bresp.hovered() { p.accent } else { crate::theme::F60_WHITE });
                if bresp.clicked() { app.doc.browse.open_from_home(); }
            }

            // 外部檔案拖進主頁：整片壁紙亮起來預告「放開＝新建主頁收藏夾」。
            let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty())
                || app.drag_files.is_some() || app.drag_dir.is_some();
            let over = ctx.pointer_hover_pos().map(|q| area.contains(q)).unwrap_or(false);
            if hovering_files && over {
                ui.painter().rect_filled(area, 0.0, Color32::from_rgba_unmultiplied(0x2F, 0x6F, 0xE0, 18));
                ui.painter().rect_stroke(area.shrink(6.0), 10.0,
                    Stroke::new(2.0_f32, Color32::from_rgb(0x2F, 0x6F, 0xE0)));
            }
        });

    doc_home_ctx_menu(ctx, app, p);
    doc_home_box_menu(ctx, app);
    crate::ui::quick_find_panel(ctx, app, p);
    doc_home_box_rename(ctx, app);
    doc_home_box_new_panel(ctx, app, p);
    draw_doc_home_expand(ctx, app, p);
}

/// 主頁容器磚展開：動效照 draw_doc_fav_expand（300ms 開合／逐格飛入／頁點），
/// 但資料源只讀 cfg.doc_home_favs；放進去的東西也只寫主頁收藏。
fn draw_doc_home_expand(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let now = ctx.input(|i| i.time);
    let (gid, t): (u64, f32) = if let Some(g) = app.doc.home_exp {
        (g, ((now - app.doc.home_exp_t) / 0.30).clamp(0.0, 1.0) as f32)
    } else if let Some((g, t0)) = app.doc.home_exp_close {
        let ct = 1.0 - ((now - t0) / 0.30).clamp(0.0, 1.0) as f32;
        if ct <= 0.0 { app.doc.home_exp_close = None; return; }
        (g, ct)
    } else { return };
    if t > 0.0 && t < 1.0 { ctx.request_repaint(); }
    let snapshot: Option<(String, Vec<String>, [u8; 3])> =
        app.cfg.doc_home_favs.iter().find(|g| g.id == gid).map(|g| {
            let rgb = g.items.first()
                .and_then(|r| doc_tint_rgb(r.tint))
                .unwrap_or_else(|| crate::wairo::alloc_color(&format!("df:grp:{}", gid), None, &[]));
            (g.name.clone(), g.items.iter().map(|r| r.path.clone()).collect(), rgb)
        });
    let Some((name, paths, base_rgb)) = snapshot else {
        app.doc.home_exp = None; app.doc.home_exp_close = None; return;
    };

    const PER: usize = 12;
    const NCOL: usize = 4;
    let pgs = ((paths.len() + PER - 1) / PER).max(1);
    if app.doc.home_exp_pg >= pgs { app.doc.home_exp_pg = pgs - 1; }
    let shown: Vec<String> = paths.into_iter()
        .skip(app.doc.home_exp_pg * PER).take(PER).collect();
    let rows = ((shown.len().max(1) + NCOL - 1) / NCOL) as f32;
    let cell = 76.0f32; let label_h = 18.0f32; let slot_h = cell + label_h;
    let gap = 12.0f32; let pad = 24.0f32; let title_h = 52.0f32;
    let dots = if pgs > 1 { 26.0f32 } else { 0.0 };
    let ro_h = rows * slot_h + (rows - 1.0) * gap;
    let tw = (NCOL as f32 * cell + (NCOL as f32 - 1.0) * gap + pad * 2.0).max(260.0);
    let th = title_h + ro_h + dots + pad;
    let scr = ctx.screen_rect();
    let a = app.doc.home_exp_a.unwrap_or(Rect::NOTHING);
    let gap_to_brick = 10.0f32;
    let target = if a == Rect::NOTHING {
        Rect::from_center_size(scr.center(), Vec2::new(tw, th))
    } else {
        let x = (a.center().x - tw * 0.5)
            .clamp(scr.min.x + 12.0, (scr.max.x - tw - 12.0).max(scr.min.x + 12.0));
        let above_y = a.min.y - gap_to_brick - th;
        let below_y = a.max.y + gap_to_brick;
        let y = if above_y >= scr.min.y + 12.0 { above_y } else { below_y };
        Rect::from_min_size(Pos2::new(x,
            y.clamp(scr.min.y + 12.0, (scr.max.y - th - 12.0).max(scr.min.y + 12.0))),
            Vec2::new(tw, th))
    };
    let k = 1.0 - (1.0 - t).powi(3);
    let from = if a == Rect::NOTHING { target } else { a };
    let c0 = from.center();
    let cur = Rect::from_min_max(
        Pos2::new(from.min.x + (target.min.x - from.min.x) * k,
                  from.min.y + (target.min.y - from.min.y) * k),
        Pos2::new(from.max.x + (target.max.x - from.max.x) * k,
                  from.max.y + (target.max.y - from.max.y) * k));
    let rad = 12.0 * (1.0 - k) + 20.0 * k;
    let nm = crate::opencc::to_traditional(&name);
    let mut hit: Option<String> = None;
    let mut close_panel = false;
    let mut drag_into: Option<Vec<PathBuf>> = None;
    let opening = app.doc.home_exp.is_some();
    egui::Area::new(egui::Id::new("dochome_expand_card"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let pa = ui.painter().with_clip_rect(scr);
            pa.rect_filled(scr, 0.0, Color32::from_black_alpha((0.42 * k * 255.0) as u8));
            pa.rect_filled(cur.translate(Vec2::new(0.0, 10.0)).shrink(2.0), rad, Color32::from_black_alpha((70.0 * k) as u8));
            pa.rect_filled(cur, rad, Color32::from_rgba_unmultiplied(34, 37, 44, (236.0 * k) as u8));
            pa.rect_stroke(cur, rad, Stroke::new(1.0_f32, Color32::from_white_alpha((30.0 * k) as u8)));
            let bg = ui.interact(scr, egui::Id::new("dochome_exp_scrim"), Sense::click());
            let fa = (((t - 0.60) / 0.032).clamp(0.0, 1.0)) as f32;
            if fa > 0.0 {
                pa.text(Pos2::new(target.center().x, target.min.y + title_h * 0.5),
                    Align2::CENTER_CENTER, fit_text(&nm, 17.0, target.width() - pad * 2.0),
                    FontId::proportional(17.0), Color32::from_white_alpha((245.0 * fa) as u8));
            }
            let bb = Rect::from_min_size(Pos2::new(target.min.x + 10.0, target.min.y + 13.0), Vec2::new(58.0, 26.0));
            let bk = ui.interact(bb, egui::Id::new(("dochome_exp_back", gid)), Sense::click());
            if fa > 0.0 {
                pa.rect_filled(bb, 7.0, Color32::from_white_alpha(if bk.hovered() { 52 } else { 26 }));
                pa.text(bb.center(), Align2::CENTER_CENTER, "‹ 返回",
                    FontId::proportional(12.0), Color32::from_white_alpha(235));
            }
            if bk.clicked() { close_panel = true; }
            let content_top = target.min.y + title_h;
            let row_n = (shown.len().min(NCOL)).max(1) as f32;
            let row_w = row_n * cell + (row_n - 1.0) * gap;
            let gx0 = target.center().x - row_w * 0.5;
            let gy0 = content_top;
            for (i, s) in shown.iter().enumerate() {
                let delay = i as f32 * 0.020;
                let ia = egui::emath::easing::cubic_out((((t - delay) / 0.30).clamp(0.0, 1.0)) as f32);
                let r = Rect::from_min_size(
                    Pos2::new(gx0 + (i % NCOL) as f32 * (cell + gap), gy0 + (i / NCOL) as f32 * slot_h),
                    Vec2::splat(cell));
                let label_r = Rect::from_min_size(Pos2::new(r.min.x, r.max.y), Vec2::new(cell, label_h));
                let pc = Pos2::new(c0.x + (r.center().x - c0.x) * (0.72 + 0.28 * ia),
                                   c0.y + (r.center().y - c0.y) * (0.72 + 0.28 * ia));
                let rr = Rect::from_center_size(pc, r.size() * (0.72 + 0.28 * ia));
                let is_dir = std::path::Path::new(s).is_dir();
                let rgb = crate::wairo::alloc_color(&format!("df:homeexp:{s}"), Some(base_rgb), &[]);
                crate::ui::ficon_scene_icon(&pa, rr, rgb, is_dir);
                let file_nm = std::path::Path::new(s).file_stem()
                    .or_else(|| std::path::Path::new(s).file_name())
                    .map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone());
                pa.text(label_r.center(), Align2::CENTER_CENTER,
                    fit_text(&crate::opencc::to_traditional(&file_nm), 10.5, cell - 6.0),
                    FontId::proportional(10.5), Color32::from_white_alpha((220.0 * ia) as u8));
                let slot = r.union(label_r);
                let ci = ui.interact(slot, egui::Id::new(("dochome_exp_cell", gid, app.doc.home_exp_pg, i)), Sense::click());
                if ci.hovered() { pa.rect_filled(r.translate(Vec2::new(0.0, -2.0)), 10.0, Color32::from_white_alpha(26)); }
                // 收藏磚統一：單擊只選中（畫描邊），雙擊才開目標。
                if app.doc.fav_item_sel.as_deref() == Some(s.as_str()) {
                    pa.rect_stroke(rr.expand(2.0), 10.0, Stroke::new(2.0_f32, crate::theme::F60_ACCENT));
                }
                if opening && ci.clicked() { app.doc.fav_item_sel = Some(s.clone()); }
                if opening && ci.double_clicked() { hit = Some(s.clone()); }
            }
            if pgs > 1 {
                let dy = target.max.y - 16.0;
                let dw = 5.0f32; let dgap = 7.0f32;
                let total = (pgs - 1) as f32 * (dw + dgap) + 14.0;
                let mut x = target.center().x - total * 0.5;
                for pg in 0..pgs {
                    let w = if pg == app.doc.home_exp_pg { 14.0 } else { dw };
                    let r = Rect::from_center_size(Pos2::new(x + w * 0.5, dy), Vec2::new(w, dw));
                    let rp = ui.interact(r.expand(5.0), egui::Id::new(("dochome_exp_dot", gid, pg)), Sense::click());
                    pa.rect_filled(r, dw * 0.5,
                        Color32::from_white_alpha(if pg == app.doc.home_exp_pg { 235 } else if rp.hovered() { 190 } else { 110 }));
                    if rp.clicked() { app.doc.home_exp_pg = pg; }
                    x += w + dgap;
                }
            }
            let dragging = app.drag_files.as_ref().map(|v| !v.is_empty()).unwrap_or(false) || app.drag_dir.is_some();
            let q = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            if opening && dragging && ctx.input(|i| i.pointer.any_released())
                && q.map(|q| target.expand(4.0).contains(q)).unwrap_or(false) {
                drag_into = app.drag_files.clone().filter(|v| !v.is_empty())
                    .or_else(|| app.drag_dir.clone().map(|d| vec![d]));
            }
            let settled = (now - app.doc.home_exp_t) > 0.12;
            if opening && ((settled && bg.clicked()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
                && q2_outside(ctx, target) {
                close_panel = true;
            }
            let _ = p;
        });
    if close_panel {
        app.doc.home_exp_close = Some((gid, now));
        app.doc.home_exp = None;
        app.doc.home_exp_pg = 0;
    }
    if let Some(s) = hit {
        let pane = app.doc.active_pane;
        let target_path = if std::path::Path::new(&s).is_dir() { s.clone() } else {
            std::path::Path::new(&s).parent()
                .map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| s.clone())
        };
        doc_open_entry(app, pane, &target_path);
        app.doc.home_exp = None;
    }
    if let Some(fs) = drag_into {
        let empty: Vec<PathBuf> = fs.into_iter()
            .filter(|x| x.is_dir() && crate::app::dir_content_count(x) == 0).collect();
        if !empty.is_empty() {
            let _ = app.doc_home_fav_add_paths(Some(gid), &empty);
        }
        app.drag_files = None; app.drag_dir = None;
    }
}

/// 主葉收藏磚「歸入盒子」飛出層：未分組／現有盒子／＋新建盒子。
/// 只寫 cfg.doc_home_box_*，與瀏覽頁收藏、圖片盒子完全隔離。
fn doc_home_group_fly(ctx: &egui::Context, app: &mut App, parent: Option<Rect>, gid: u64) {
    let fly_id = egui::Id::new("doc_home_group_fly");
    let prev: Rect = ctx.data(|d| d.get_temp::<Option<Rect>>(fly_id))
        .unwrap_or(None).unwrap_or(Rect::NOTHING);
    let Some(pr) = parent else {
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(fly_id));
        return;
    };
    let ptr = ctx.pointer_latest_pos().unwrap_or(Pos2::new(-1.0, -1.0));
    // 母選單與飛出層之間有 2px 縫隙；命中判定各放寬 8px，
    // 否則滑鼠斜著移過去會在縫隙那一幀被判「點外面」，飛出層直接收起。
    if !(pr.expand(8.0).contains(ptr) || prev.expand(8.0).contains(ptr)) {
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(fly_id));
        return;
    }
    let cur = app.doc_box_of(gid).unwrap_or_default();
    let names = app.doc_box_names();
    let mut rows: Vec<String> = vec![String::new()];
    rows.extend(names);
    rows.push("＋ 新建盒子…".into());
    let row_h = 26.0f32;
    let w = 180.0f32;
    let h = 10.0 + rows.len() as f32 * row_h;
    let mut at = Pos2::new(pr.max.x + 2.0, pr.min.y - 4.0);
    let scr = ctx.screen_rect();
    if at.x + w > scr.max.x - 8.0 { at.x = (pr.min.x - w - 2.0).max(8.0); }
    if at.y + h > scr.max.y - 8.0 { at.y = (scr.max.y - h - 8.0).max(8.0); }
    let mut picked: Option<usize> = None;
    let mut flew = Rect::NOTHING;
    egui::Area::new(egui::Id::new("doc_home_group_fly_area"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            flew = r;
            ui.painter().rect_filled(r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            for (i, label) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(r.min.x + 4.0, r.min.y + 5.0 + i as f32 * row_h),
                    Vec2::new(w - 8.0, row_h - 2.0));
                let resp = ui.interact(rr, egui::Id::new(("doc_home_group_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(rr, 5.0, Color32::from_rgb(235, 238, 244)); }
                let mut text = if i == 0 { "未分組".to_string() } else { label.clone() };
                if i > 0 && i + 1 < rows.len() && label == &cur { text = format!("✓ {text}"); }
                ui.painter().text(rr.center(), Align2::CENTER_CENTER,
                    crate::opencc::to_traditional(&text), FontId::proportional(11.0),
                    Color32::from_rgb(40, 40, 46));
                if resp.clicked() { picked = Some(i); }
            }
        });
    ctx.data_mut(|d| d.insert_temp(fly_id, Some(flew)));
    if let Some(i) = picked {
        if i == 0 {
            app.doc_box_set_member(gid, "");
        } else if i + 1 == rows.len() {
            app.doc.doc_box_new_edit = Some(String::new());
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("doc_home_box_new_for"), gid));
        } else if let Some(name) = rows.get(i) {
            app.doc_box_set_member(gid, name);
        }
        app.doc.home_fav_ctx = None;
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(fly_id));
    }
}

/// 主頁收藏磚／空白右鍵選單：展開／開啟／改名／換色／釘選／歸盒／刪除，
/// 所有寫入都只落在 cfg.doc_home_favs、cfg.doc_hot_dirs 或 cfg.doc_home_box_*。
fn doc_home_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    // 母選單已關：把「歸入盒子」飛出層的暫存矩形清掉，
    // 避免下次開選單時舊 prev 還在、飛出層在舊位置閃一下或錯位。
    if app.doc.home_fav_ctx.is_none() {
        ctx.data_mut(|d| d.remove_temp::<Option<Rect>>(egui::Id::new("doc_home_group_fly")));
    }
    if let Some((gid, draft)) = app.doc.home_fav_ren.clone() {
        let mut txt = draft;
        let mut commit = false;
        let mut cancel = false;
        // Windows 式原地改名：貼觸發位置，無遮罩、不置中；位置鎖＋焦點保護。
        let panel = crate::ui::pinned_edit_rect(ctx, "dochome_fav_ren", 280.0, 76.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "dochome_fav_ren");
        egui::Area::new(egui::Id::new("dochome_ren_area"))
            .order(egui::Order::Tooltip)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
                ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                    ui.label("重新命名主葉收藏夾");
                    let ed = ui.text_edit_singleline(&mut txt);
                    ed.request_focus();
                    if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                    if focus_ready && ed.lost_focus() { commit = true; }
                });
            });
        // 每幀把輸入寫回狀態：TextEdit 改的是本幀局部 txt，不寫回下一幀又從舊 draft 重來，
        // 使用者每打一個字就被沖掉（「新建文件名改不了」）。圖片模式同名框向來有這一步。
        app.doc.home_fav_ren = Some((gid, txt.clone()));
        if commit {
            let nm = txt.trim().to_string();
            if !nm.is_empty() {
                if let Some(g) = app.cfg.doc_home_favs.iter_mut().find(|g| g.id == gid) { g.name = nm; }
                app.mark_cfg_dirty();
            }
            app.doc.home_fav_ren = None;
        } else if cancel { app.doc.home_fav_ren = None; }
        let _ = p;
        return;
    }
    if let Some((gid, mx, my)) = app.doc.home_fav_ctx {
        let pinned = app.cfg.doc_home_favs.iter().find(|g| g.id == gid)
            .map(|g| g.pinned_rank > 0).unwrap_or(false);
        let mut picked: Option<usize> = None;
        let mut group_anchor: Option<Rect> = None;
        egui::Area::new(egui::Id::new("dochome_ctx_area"))
            .order(egui::Order::Tooltip)
            .fixed_pos(Pos2::new(mx, my))
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    let labels: [&str; 7] = [
                        "展開收藏夾", "開啟內容（瀏覽葉）", "重新命名", "換磚色",
                        if pinned { "取消釘選" } else { "釘選到收藏欄" }, "歸入盒子", "刪除",
                    ];
                    for (i, label) in labels.iter().enumerate() {
                        let b = ui.button(*label);
                        if i == 5 { group_anchor = Some(b.rect); }
                        if b.clicked() { picked = Some(i); }
                    }
                });
            });
        doc_home_group_fly(ctx, app, group_anchor, gid);
        // 點「歸入盒子」是展開飛出層，不是選中動作，當幀不能收起母選單。
        let opening_group = picked == Some(5);
        if (ctx.input(|i| i.pointer.primary_clicked()) && !opening_group)
            || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.doc.home_fav_ctx = None;
        }
        if let Some(k) = picked {
            match k {
                0 => {
                    app.doc.home_exp = Some(gid);
                    app.doc.home_exp_t = ctx.input(|i| i.time);
                    app.doc.home_exp_pg = 0;
                    app.doc.home_exp_close = None;
                    app.doc.home_exp_a = None;
                }
                1 => doc_home_open_group(app, gid),
                2 => {
                    let nm = app.cfg.doc_home_favs.iter().find(|g| g.id == gid)
                        .map(|g| g.name.clone()).unwrap_or_default();
                    app.doc.home_fav_ren = Some((gid, nm));
                }
                3 => app.doc_home_fav_tint_next(gid),
                4 => app.doc_home_fav_toggle_pin(gid),
                5 => {}
                _ => {
                    app.cfg.doc_home_favs.retain(|g| g.id != gid);
                    // 同步清掉這顆磚的盒子歸屬與選中態，別把孤兒 id 留在盒子成員表。
                    app.doc_box_set_member(gid, "");
                    if app.doc.fav_item_sel.as_deref() == Some(format!("grp:{gid}").as_str()) {
                        app.doc.fav_item_sel = None;
                    }
                    if app.doc.home_fav_open == Some(gid) { app.doc.home_fav_open = None; }
                    if app.doc.home_exp == Some(gid) { app.doc.home_exp = None; }
                    app.mark_cfg_dirty();
                }
            }
            if !opening_group { app.doc.home_fav_ctx = None; }
        }
        return;
    }
    let Some(pos) = app.doc.home_bg_menu else { return; };
    let path = app.doc.home_ctx_path.clone();
    let pane = app.doc.active_pane.min(1);
    let paste_ok = !app.doc.panes[pane].cur_path().is_empty() && crate::dragout::has_files(app.hwnd);
    let mut picked: Option<usize> = None;
    egui::Area::new(egui::Id::new("dochome_bg_ctx_area"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                if path.is_some() {
                    if ui.button("開啟資料夾").clicked() { picked = Some(0); }
                    if ui.button("加入常用資料夾").clicked() { picked = Some(1); }
                } else {
                    if ui.button("新建主葉收藏夾").clicked() { picked = Some(2); }
                    if ui.button("新建文件夾").clicked() { picked = Some(5); }
                    if ui.button("新建盒子").clicked() { picked = Some(3); }
                    if ui.add_enabled(paste_ok, egui::Button::new("貼上")).clicked() { picked = Some(4); }
                    if ui.button("更新 Bing 壁紙（隨機 5 張）").clicked() { picked = Some(8); }
                    if app.cfg.bing_wall_on && !app.cfg.bing_wall_paths.is_empty()
                        && ui.button("下一張 Bing 壁紙").clicked() { picked = Some(9); }
                    if ui.button("設置").clicked() { picked = Some(6); }
                }
            });
        });
    if ctx.input(|i| i.pointer.primary_clicked()) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.home_bg_menu = None;
        app.doc.home_ctx_path = None;
    }
    if let Some(k) = picked {
        match k {
            0 => if let Some(pth) = path.as_ref() { doc_home_navigate(app, pth); },
            1 => if let Some(pth) = path.as_ref() { doc_home_add_hot(app, pth); },
            2 => {
                let gid = doc_home_fav_new_group(app, "新收藏夾");
                app.doc.home_fav_ren = Some((gid, "新收藏夾".into()));
            }
            3 => {
                // 取消命名限制：新建盒子先彈命名框，讓使用者自己命名（對齊圖片模式）。
                // 不再直接用固定名「新盒子 N」；留空取消，輸入即建。
                app.doc.doc_box_new_edit = Some(String::new());
                ctx.data_mut(|d| d.remove_temp::<u64>(egui::Id::new("doc_home_box_new_for")));
            }
            4 => {
                // 貼到作用欄目前資料夾：走共用的安全轉移（衝突對話、撤銷都在裡頭）。
                let dest = app.doc.panes[pane].cur_path();
                let srcs: Vec<String> = crate::dragout::get_files(app.hwnd)
                    .into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let cut = crate::dragout::clipboard_is_cut(app.hwnd);
                doc_transfer_to_path(app, &srcs, &dest, "此欄", cut);
            }
            5 => {
                // 與 ribbon 定案一致：文件模式「新建文件夾」＝新建容器磚，不建空只讀磚。
                let gid = doc_home_fav_new_group(app, "新文件夾");
                app.doc.home_fav_ren = Some((gid, "新文件夾".into()));
            }
            6 => app.doc.doc_set_open = true,
            8 => {
                let t = ctx.input(|i| i.time);
                app.bing_wall_request(t);
            }
            9 => app.bing_wall_step(1),
            _ => {}
        }
        app.doc.home_bg_menu = None;
        app.doc.home_ctx_path = None;
    }
}

/// 文件主頁盒子標題右鍵選單：重新命名／折疊展開／解散。只動 cfg.doc_home_box_*。
fn doc_home_box_menu(ctx: &egui::Context, app: &mut App) {
    if app.doc.doc_box_menu.is_none() { return; }
    let (name, pos) = app.doc.doc_box_menu.clone().unwrap();
    // 與圖片主葉同一套彈層仲裁：同幀已有別的選單認領就不繪，不留雙選單。
    if !app.show_one_popup(crate::menu_hit::PopupId::BoxMenu, None) {
        // 仲裁失敗只代表本幀已有別的彈層：保留狀態，下一幀再畫，不清掉。
        return;
    }
    if !app.doc_box_names().iter().any(|x| x == &name) {
        app.doc.doc_box_menu = None;
        return;
    }
    let mut picked: Option<usize> = None;
    let rows = ["重新命名",
        if app.doc_box_is_collapsed(&name) { "展開盒子" } else { "折疊盒子" },
        if app.doc_box_is_locked(&name) { "解鎖位置" } else { "鎖定位置" },
        "解散盒子"];
    let menu_w = 150.0f32;
    let menu_h = 12.0 + rows.len() as f32 * 28.0;
    let mut rr = Rect::from_min_size(pos, Vec2::new(menu_w, menu_h));
    if rr.max.x > ctx.screen_rect().max.x - 8.0 { rr = rr.translate(Vec2::new(-menu_w, 0.0)); }
    if rr.max.y > ctx.screen_rect().max.y - 8.0 { rr = rr.translate(Vec2::new(0.0, -menu_h)); }
    let ptr = ctx.pointer_latest_pos();
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    let mut close = false;
    egui::Area::new(egui::Id::new("doc_home_box_menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(rr.min)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(menu_w, menu_h), Sense::hover());
            ui.painter().rect_filled(r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            for (i, label) in rows.iter().enumerate() {
                let rr = Rect::from_min_size(
                    Pos2::new(r.min.x + 4.0, r.min.y + 8.0 + i as f32 * 28.0),
                    Vec2::new(menu_w - 8.0, 26.0));
                let resp = ui.interact(rr, egui::Id::new(("doc_home_box_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(rr, 5.0, Color32::from_rgb(235, 238, 244)); }
                ui.painter().text(rr.center(), Align2::CENTER_CENTER, *label,
                    FontId::proportional(12.0), Color32::from_rgb(40, 40, 46));
                if resp.clicked() { picked = Some(i); close = true; }
            }
        });
    // 點選單外才收起（點到自己那一列已由 close 處理）；Esc 同上。
    if close || (clk && !rr.expand(6.0).contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0))))
        || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.doc_box_menu = None;
    }
    if let Some(i) = picked {
        match i {
            0 => { app.doc.doc_box_ren = Some((name.clone(), name.clone())); }
            1 => { app.doc_box_toggle(&name); }
            2 => {
                app.doc_box_lock_toggle(&name);
                app.doc.msg = Some((if app.doc_box_is_locked(&name) { format!("盒子「{}」已鎖定位置", name) } else { format!("盒子「{}」已解鎖位置", name) }, app.tick as f64));
            }
            _ => {
                app.doc_box_dissolve(&name);
                app.doc.msg = Some((format!("已解散盒子「{}」", name), app.tick as f64));
            }
        }
    }
}

/// 文件主頁盒子改名輸入框。
fn doc_home_box_rename(ctx: &egui::Context, app: &mut App) {
    if app.doc.doc_box_ren.is_none() { return; }
    let (old, _) = app.doc.doc_box_ren.clone().unwrap();
    let mut buf = app.doc.doc_box_ren.as_ref().unwrap().1.clone();
    let mut commit = false;
    let mut cancel = false;
    // Windows 式原地改名：貼觸發位置，不再螢幕置中；位置鎖定不跟滑鼠跑、避開頂欄。
    let r = crate::ui::pinned_edit_rect(ctx, "doc_box_ren", 260.0, 72.0);
    let focus_ready = crate::ui::edit_focus_ready(ctx, "doc_box_ren");
    egui::Area::new(egui::Id::new("doc_home_box_ren"))
        .order(egui::Order::Foreground)
        .fixed_pos(r.min)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.label("盒子名稱");
                let resp = ui.text_edit_singleline(&mut buf);
                resp.request_focus();
                if focus_ready && (ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus()) { commit = true; }
                if ui.button("確定").clicked() { commit = true; }
                if ui.button("取消").clicked() { cancel = true; }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
            });
        });
    // 與圖片模式盒改名一致：每幀寫回草稿，否則輸入被下一幀的舊值沖掉、名字改不了。
    app.doc.doc_box_ren = Some((old.clone(), buf.clone()));
    if cancel { app.doc.doc_box_ren = None; return; }
    if commit {
        let n = buf.trim().to_string();
        if n.is_empty() {
            app.doc.msg = Some(("盒子名稱不能空白".into(), app.tick as f64));
        } else if n != old && app.doc_box_names().iter().any(|x| x == &n) {
            app.doc.msg = Some((format!("已有同名盒子「{}」", n), app.tick as f64));
        } else if n != old {
            app.doc_box_rename(&old, &n);
        }
        app.doc.doc_box_ren = None;
    }
}

/// 文件主頁「新建盒子」命名輸入框（取消命名限制：新建即可自己命名，不再固定「新盒子 N」）。
/// Windows 式原地命名：貼觸發位置、無遮罩；Enter／✓ 建立，Esc 取消；空名不建。
fn doc_home_box_new_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if app.doc.doc_box_new_edit.is_none() { return; }
    let mut buf = app.doc.doc_box_new_edit.clone().unwrap_or_default();
    let r = crate::ui::pinned_edit_rect(ctx, "doc_box_new", 320.0, 96.0);
    let focus_ready = crate::ui::edit_focus_ready(ctx, "doc_box_new");
    let mut commit = false;
    let mut cancel = false;
    egui::Area::new(egui::Id::new("doc_box_new_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(r.min)
        .show(ctx, |ui| {
            let _ = ui.allocate_exact_size(r.size(), Sense::hover());
            ui.painter().rect_filled(r.translate(Vec2::new(0.0, 4.0)), 10.0, Color32::from_black_alpha(60));
            ui.painter().rect_filled(r, 10.0, Color32::from_rgb(0xFB, 0xFA, 0xF6));
            ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            ui.painter().text(Pos2::new(r.min.x + 14.0, r.min.y + 16.0), Align2::LEFT_CENTER,
                "輸入盒子名稱", FontId::proportional(11.0), p.weak);
            let ok_r = Rect::from_min_size(Pos2::new(r.max.x - 44.0, r.min.y + 34.0), Vec2::new(30.0, 30.0));
            let te_r = Rect::from_min_size(Pos2::new(r.min.x + 14.0, r.min.y + 34.0), Vec2::new(ok_r.min.x - r.min.x - 20.0, 30.0));
            let resp = ui.put(te_r, egui::TextEdit::singleline(&mut buf)
                .id_salt("doc_boxnew_te").font(FontId::proportional(13.0))
                .margin(Vec2::new(8.0, 6.0)).desired_width(te_r.width()));
            resp.request_focus();
            if ui.interact(ok_r, egui::Id::new("doc_boxnew_ok"), Sense::click()).clicked() {
                commit = true;
            }
            ui.painter().rect_filled(ok_r, 6.0, p.accent);
            ui.painter().text(ok_r.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(16.0), Color32::WHITE);
            ui.painter().text(Pos2::new(r.min.x + 14.0, r.max.y - 14.0), Align2::LEFT_CENTER,
                "Enter／✓ 確認 · Esc 取消", FontId::proportional(9.0), p.weak);
            if focus_ready && (ctx.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus()) { commit = true; }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
        });
    app.doc.doc_box_new_edit = Some(buf.clone());
    let for_id = egui::Id::new("doc_home_box_new_for");
    let for_tile: Option<u64> = ctx.data(|d| d.get_temp::<u64>(for_id));
    if cancel {
        app.doc.doc_box_new_edit = None;
        ctx.data_mut(|d| d.remove_temp::<u64>(for_id));
    } else if commit {
        let n = buf.trim().to_string();
        if n.is_empty() {
            app.doc.msg = Some(("盒子名稱不能空白".into(), app.tick as f64));
        } else if app.doc_box_names().iter().any(|x| x == &n) {
            app.doc.msg = Some((format!("已有同名盒子「{}」", n), app.tick as f64));
        } else {
            app.doc_box_add(&n);
            // 從收藏磚「歸入盒子 › ＋新建盒子…」進來的：建好就直接歸過去。
            if let Some(gid) = for_tile { app.doc_box_set_member(gid, &n); }
            app.doc.msg = Some((format!("已新建盒子「{}」", n), app.tick as f64));
        }
        app.doc.doc_box_new_edit = None;
        ctx.data_mut(|d| d.remove_temp::<u64>(for_id));
    }
}

/// 多欄瀏覽器浮層：欄內下鑽、漏斗、拖放落點與地址欄導航；只存引用，絶不搬檔。
fn doc_browse_window(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let drives = app.drive_list.clone();
    // 只有文件模式這一份 browse 開漏斗／濾鏡；濾鏡存 cfg.doc_pb_lenses。
    app.doc.browse.file_mode = true;
    app.doc.browse.lenses = app.cfg.doc_pb_lenses.clone();
    let lenses_before = app.doc.browse.lenses.clone();
    let dragged = crate::pathbrowse::show(ctx, &mut app.doc.browse, p, &drives, &[]);
    if app.doc.browse.lenses != lenses_before {
        app.cfg.doc_pb_lenses = app.doc.browse.lenses.clone();
        app.mark_cfg_dirty();
    }
    // 多欄每一欄目前的目錄＝拖放落點（移動／複製到該資料夾）。
    for (dir, r) in app.doc.browse.drop_dirs.iter() {
        app.doc.box_targets.push((format!("__doccrumb|{}", dir.display()),
            [r.min.x, r.min.y, r.width(), r.height()]));
    }
    // 地址欄導航模式：點中路徑項＝作用欄跳過去。
    if let Some(target) = app.doc.browse.nav_target.take() {
        let pane = app.doc.active_pane;
        if Path::new(&target).is_dir() {
            doc_open_entry(app, pane, &target);
            doc_scan_async(app);
        } else {
            docbook::open_path(&target);
        }
        return;
    }
    if !dragged { return; }
    let ask = app.doc.browse.drag.ask;
    let paths = std::mem::take(&mut app.doc.browse.drag.paths);
    app.doc.browse.drag = crate::pathbrowse::BrowseDrag::default();
    if paths.is_empty() { return; }
    if ask {
        // 右拖／Alt+拖：改成「動作選擇」那條路徑，讓同一套落點計算與選單替我們問移動／複製／捷徑。
        app.doc.box_drag = Some(docbook::DocBoxDrag {
            paths, from_pane: app.doc.active_pane, ask: true,
        });
        return;
    }
    // 壓縮方案鈕是動作落點，不是收藏／分裝箱：多欄拖出也照「拖哪顆按哪份壓」，
    // 不能在這裡被當成建立主頁收藏或投進當前收藏組。此優先級高於 from_home 隔離。
    let q = ctx.pointer_latest_pos().unwrap_or(Pos2::ZERO);
    if let Some(id) = doc_box_hit_target(app, q) {
        if docbook::zip_preset_drop_index(&id).is_some()
            || docbook::pw_preset_drop_index(&id).is_some() {
            doc_box_apply_drop(app, &id, &paths, app.doc.active_pane);
            return;
        }
    }
    // 主頁「疊印旁」按鈕喚出的多欄瀏覽器：拖出＝建立主頁收藏，
    // 只寫 cfg.doc_home_favs，絶不進瀏覽頁收藏 cfg.doc_groups／分裝箱。
    // 與 ribbon／地址欄入口刻意分開——那些入口拖出是加進當前收藏組／分裝箱。
    if app.doc.browse.from_home {
        let (dirs, _files) = crate::app::split_drop_dirs(&paths.iter().map(PathBuf::from).collect::<Vec<_>>());
        if dirs.is_empty() {
            app.doc.msg = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), app.tick as f64));
            return;
        }
        let base = dirs.first().and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "新收藏夾".to_string());
        let gid = app.doc_home_fav_new_group(&base);
        let vpaths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let _ = app.doc_home_fav_add_paths(Some(gid), &vpaths);
        app.doc.msg = Some((format!("已建立主葉收藏「{}」· {} 項（檔案留在原處）", base, dirs.len()), app.tick as f64));
        return;
    }
    // 拖到分頁旁邊（含 ＋）＝每個資料夾開一個新分頁並開啟；檔案不喫這個動作。
    if let Some(pane) = app.doc.tab_new_drop.take() {
        let dirs: Vec<PathBuf> = paths.iter().map(PathBuf::from)
            .filter(|p| p.is_dir()).collect();
        if !dirs.is_empty() {
            doc_leave_fav(app);
            for d in &dirs {
                app.doc.panes[pane].add_tab(&d.display().to_string());
            }
            doc_scan_async(app);
            app.doc.msg = Some((format!("已開 {} 個新分葉（資料夾）", dirs.len()), app.tick as f64));
            return;
        }
    }
    // 其餘已登記落點（資料夾行／欄／箱子／收藏組）照所見即所得結算；
    // 命中不到才保留原本「分裝箱投第一個可見箱／其他投當前收藏組」的兜底。
    if let Some(id) = doc_box_hit_target(app, q) {
        doc_box_apply_drop(app, &id, &paths, app.doc.active_pane);
        return;
    }
    let pbs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    if app.doc.doc_ribbon_tab == "分裝箱" {
        // 投到第一個可見箱子（若無則提示）。
        let target = app.cfg.doc_boxes.iter().find(|b| b.visible).map(|b| b.id.to_string());
        if let Some(id) = target {
            doc_box_apply_drop(app, &id, &paths, 0);
        } else {
            app.doc.msg = Some(("尚無可見箱子，請先到「管理」新增".into(), app.tick as f64));
        }
    } else {
        // 投進當前收藏組（沒有就新建）。
        let gid = app.doc.active_group;
        app.doc_fav_add_paths(gid, &pbs);
    }
}

/// 覆蓋層主入口：在主頁各浮層之後呼叫。
pub(crate) fn doc_overlay(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.open {
        return;
    }
    // 文件主頁優先：主頁是獨立落地頁，不畫雙視窗功能區；兩套收藏資料完全不通。
    if app.doc.home {
        doc_home_overlay(ctx, app, p);
        doc_browse_window(ctx, app, p);
        return;
    }
    doc_poll_zip(app);
    doc_poll_scan(ctx, app);

    // Ctrl+P＝開文件模式獨立設定框（只在本模式內生效，不與主頁設定框搶）。
    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::P)) {
        app.doc.doc_set_open = true;
    }
    doc_hotkeys(ctx, app);
    // Esc＝先收搜尋浮層／設定框；都沒開才退出文件模式（與右上角 ×、右鍵選單同義）。
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if app.doc.search_open {
            app.doc.search_open = false;
            app.doc.search_focus = false;
            return;
        }
        if app.doc.zip_panel_open {
            app.doc.zip_panel_open = false;
            return;
        }
        if app.doc.doc_set_open {
            app.doc.doc_set_open = false;
            return;
        }
        doc_exit(app);
        return;
    }

    let top_y = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache"))).unwrap_or(0.0);
    let screen = ctx.screen_rect();
    // 訊息列已按作者要求移除，但 doc.msg 仍是所有檔案操作的回饋出口（壓縮完成、
    // 比較結果、暫存盤成敗…）。若不轉送，按了鈕完全沒有可見回饋，看起來就像選單失效。
    // 這裡只在新訊息出現時轉一次 toast，不常駐、不佔雙視窗高度。
    {
        let id = egui::Id::new("doc_msg_toast_t");
        let last: f64 = ctx.data(|d| d.get_temp(id)).unwrap_or(-1.0);
        if let Some((text, t)) = app.doc.msg.as_ref() {
            if *t > last + 0.0001 {
                app.toast = Some((text.clone(), 0.0));
                ctx.data_mut(|d| d.insert_temp(id, *t));
            }
        }
    }
    // 落點每幀重登記：只有當前實際繪出的收藏子標籤帶／箱子會寫入，
    // 先清掉上一幀舊位置，避免系統拖放命中已不存在的標籤。
    app.doc.fav_rects.clear();
    app.doc.fav_blank.clear();
    app.doc.box_targets.clear();
    app.doc.tab_new_drop = None;
    let list = doc_filtered(app);

    // ── Pulse 操作特效：幀時鐘／新列 arrival 偵測／打勾狀態清理 ──────────────
    let fx_now = ctx.input(|i| i.time);
    let fx_frame = app.frame_no;
    {
        let fx = &mut app.doc.fx;
        fx.filter_fade.tick(if app.doc.search.is_empty() { 0.0 } else { 1.0 }, fx_now, 140.0);
        fx.prune_checks(fx_frame);
        // arrival 新列閃爍已隨 Pulse 動畫一併移除：不再記新列時間、不做閃爍高亮。
        fx.prev_visible = list.iter().map(|d| d.path.clone()).collect();
        fx.prev_ready = true;
    }

    // ══ 窗控失效的真正根因（egui 命中機制）═══════════════════════════════
    // egui hit_test 只選「一個 layer」：closest_hit 所在層，其餘層全過濾掉
    // （egui-0.29.1/src/hit_test.rs: close.retain(|w| w.layer_id == top_layer)）。
    // 舊版 overlay 是 Tooltip 層「全螢幕」Area，連最上 28px 窗控條都蓋住；
    // 點窗控鈕時 egui 選中 Tooltip 層、把 TopBottomPanel 層的窗控鈕全過濾 → 點不到。
    // 正確解：Area 本身從窗控條「下方」開始，Tooltip 層在窗控條內沒有任何 widget，
    // 命中自然落到 home 頂層的三顆窗控鈕與標題列拖曳區。子控件仍照常互動。
    let overlay_top = top_y + WIN_CTRL_H;
    // 文件模式選項卡改由 top_bar 的窗控條那一層繪製（見 home.rs top_bar），
    // 與圖片模式／窗控鈕同一行；這裡不再畫選項卡，overlay 只畫功能區本體。
    egui::Area::new(egui::Id::new("docbook_overlay"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(screen.min.x, overlay_top))
        .movable(false)
        .show(ctx, |ui| {
            ui.set_width(screen.width());
            ui.set_height((screen.max.y - overlay_top).max(0.0));

            // 底：蓋住下方主區，避免背後縮圖誤觸。頂列（窗鈕那 28px）完全讓給 home 條。
            let bg = Rect::from_min_max(Pos2::new(0.0, overlay_top), Pos2::new(screen.max.x, screen.max.y));
            ui.painter().rect_filled(bg, 0.0, Color32::from_rgb(244, 244, 244));

            let mut y = overlay_top;
            // ── 功能區（Office 版面：圖示大鈕在上，分組標籤貼底）──
            // 選項卡條已移到 top_bar 窗控條那一層（與窗控鈕同行），overlay 從窗控條下沿開始，
            // 這裡只畫白卡內容，不再預留選項卡列高度——消除 tabs 上方那條多餘空白。
            if app.doc.doc_ribbon_tab.is_empty() || app.doc.doc_ribbon_tab == "工具" {
                // 「工具」主標籤已移除；舊設定／舊工作階段停在這一葉時退回主葉，
                // 否則功能區只畫一顆漢字磚，看起來像「幾種視圖全沒了」。
                app.doc.doc_ribbon_tab = "常用".into();
            }
            let rc = rib_colors(p);
            y += 4.0;

            // 照 deckcraft ribbon.rs::show：收合時 h = 28 + 4，功能區白卡整條不畫，
            // 騰出的高度全讓給下方雙視窗。點當前頁籤／雙擊頁籤切換（見 home.rs top_bar）。
            if !app.doc.rib_collapsed {
            // ── 「會話」主標籤下的子標籤：全部收合、按標題寬度裝箱，裝不下自動多開「會話 2／3…」──
            // 與壓縮方案同一標準：上限就是標題佔滿右側面板，不再固定兩條一頁。
            if app.doc.doc_ribbon_tab == "會話" {
                app.doc.session_page_w = screen.max.x - 28.0;
                let pages = doc_ribbon_session_pages(app);
                let mut subs: Vec<String> = (0..pages.len())
                    .map(|k| if k == 0 { "會話".into() } else { format!("會話 {}", k + 1) })
                    .collect();
                if app.doc.session_sub >= subs.len() {
                    app.doc.session_sub = subs.len().saturating_sub(1);
                }
                let active = subs[app.doc.session_sub].clone();
                let refs: Vec<&str> = subs.iter().map(|s| s.as_str()).collect();
                y = doc_fixed_sub_strip(ui, p, y, screen.max.x, &refs, &active, "doc_session_sub",
                    &mut |sub| {
                        let next = sub.strip_prefix("會話 ")
                            .and_then(|s| s.parse::<usize>().ok())
                            .map(|n| n.saturating_sub(1)).unwrap_or(0);
                        if next != app.doc.session_sub { app.doc.session_tab_off = 0.0; }
                        app.doc.session_sub = next;
                    });
            }

            // ── 「壓縮」主標籤：不再有子標籤條，方案色塊帶直接鋪滿白卡 ──
            // 作者定案 2026-12-04：壓縮＝壓縮方案，所有方案一條帶、滾輪橫移；
            // 其餘加入／輸出／加密／工具全部收進「新增／編輯壓縮方案」對話框。
            if app.doc.doc_ribbon_tab == "壓縮" {
                app.cfg.doc_zip.ensure();
            }

            // ── 「分裝箱」主標籤下的子標籤（FileOrganizer 箱子／管理／回收桶）──
            if app.doc.doc_ribbon_tab == "分裝箱" {
                if app.doc.box_ribbon_sub.is_empty() { app.doc.box_ribbon_sub = "箱子".into(); }
                let active = app.doc.box_ribbon_sub.clone();
                y = doc_fixed_sub_strip(ui, p, y, screen.max.x,
                    &["箱子", "管理", "回收桶"], &active, "doc_box_sub",
                    &mut |sub| { app.doc.box_ribbon_sub = sub.to_string(); });
            }

            // ── 「暫存盤」主標籤下的子標籤（收集／清單／落地；接法同壓縮）──
            if app.doc.doc_ribbon_tab == "暫存盤" {
                if app.doc.stage_ribbon_sub.is_empty() { app.doc.stage_ribbon_sub = "收集".into(); }
                let active = app.doc.stage_ribbon_sub.clone();
                y = doc_fixed_sub_strip(ui, p, y, screen.max.x,
                    &["收集", "清單", "落地"], &active, "doc_stage_sub",
                    &mut |sub| { app.doc.stage_ribbon_sub = sub.to_string(); });
            }

            // 白卡：Office 功能區本體（底色就是 rc.white）。
            // 一般頁 116px：壓縮頁的「行為」6 顆小鈕、「密碼來源」小鈕＋大鈕都要 3 行，
            // 96px 會把最後一行裁掉半截。
            // 收藏頁 152px：同一張白卡內要同時放「山巒卡磚帶」和「子標籤帶」兩層，
            // 子標籤是收藏頁不可或缺的一層，绝不能再畫到白卡外。
            // 新建的收藏主標籤（dfavN）與內建「收藏」共用同一張收藏功能頁；
            // 只是臨時入口，不改 doc_groups 資料來源，也不進關鍵字樹／主頁。
            let fav_page = app.doc.doc_ribbon_tab == "收藏"
                || app.doc.doc_ribbon_tab.starts_with("dfav");
            let session_page = app.doc.doc_ribbon_tab == "會話";
            // 「會話」的色塊子標籤帶畫在白卡「下方」，不算進白板尺寸；展開也不得超過白板高度。
            // 這樣白卡本身仍是固定 96px，子標籤純屬外加的一層（變相給會話面板加高）。
            // 壓縮功能區高度，直接把像素讓給下方雙視窗；收藏頁仍保留磚帶＋子標籤兩層。
            // 白板尺寸固定：會話頁白卡與一般功能頁同高 96px（＝DeckCraft ribbon RIBBON_H=66 的
            // 標準白卡），是設計定案，絶不為塞更多會話／路徑而撐高。
            // 補的缺陷：會話多、路徑長就把白卡越撐越高（曾到 140／184／200px），吃掉下方雙視窗。
            // 容納方式改為「兩張卡左右並排、一張子標籤固定兩條」，超出自動換下一張子標籤。
            let rib_h = if fav_page { 132.0f32 } else { 96.0f32 };
            let rib_rect = Rect::from_min_max(Pos2::new(8.0, y), Pos2::new(screen.max.x - 8.0, y + rib_h));
            crate::theme::pulse_shadow_chip(ui.painter(), rib_rect, 6.0);
            ui.painter().rect_filled(rib_rect, 6.0, rc.white);
            ui.painter().rect_stroke(crate::theme::hairline(rib_rect), 6.0,
                Stroke::new(crate::theme::BORDER_W, rc.line));

            let cap_y = rib_rect.max.y - 15.0;
            // 雙向游標：左側組靠左緣、右側組靠右緣，功能按鈕分靠兩端，
            // 中間留給磚；不再把所有組擠成一條而逼出滾動條。
            let gx = std::cell::Cell::new(rib_rect.min.x + 6.0);
            let rx = std::cell::Cell::new(rib_rect.max.x - 6.0);
            let btn_y = rib_rect.min.y + 6.0;
            let mut group = |ui: &mut Ui, cap: &str, w: f32, f: &mut dyn FnMut(&mut Ui)| {
                let x0 = gx.get();
                let area = Rect::from_min_max(Pos2::new(x0, btn_y), Pos2::new(x0 + w, cap_y - 4.0));
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Min)));
                sub.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                // 每組嚴格裁在自己的格子裡：不然「檢視」的單欄／雙欄會溢到「排序」組，
                // 看起來就像排序欄出現不屬於它的單層／智能樹等文字。
                sub.set_clip_rect(area);
                f(&mut sub);
                if !cap.is_empty() {
                    ui.painter().text(Pos2::new(x0, cap_y + 3.0), Align2::LEFT_TOP, cap,
                        FontId::proportional(10.0), rc.weak);
                }
                let sep = x0 + w + 5.0;
                ui.painter().line_segment([Pos2::new(sep, rib_rect.min.y + 8.0), Pos2::new(sep, rib_rect.max.y - 22.0)],
                    Stroke::new(crate::theme::BORDER_W, rc.line));
                gx.set(sep + 8.0);
            };
            // 靠右緣的組：從右往左退，分隔線畫在組左側，標題同組起點。
            let mut group_r = |ui: &mut Ui, cap: &str, w: f32, f: &mut dyn FnMut(&mut Ui)| {
                let x1 = (rx.get() - w).max(gx.get() + 8.0);
                let area = Rect::from_min_max(Pos2::new(x1, btn_y), Pos2::new(x1 + w, cap_y - 4.0));
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Min)));
                sub.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                sub.set_clip_rect(area);
                f(&mut sub);
                if !cap.is_empty() {
                    ui.painter().text(Pos2::new(x1, cap_y + 3.0), Align2::LEFT_TOP, cap,
                        FontId::proportional(10.0), rc.weak);
                }
                let sep = x1 - 5.0;
                ui.painter().line_segment([Pos2::new(sep, rib_rect.min.y + 8.0), Pos2::new(sep, rib_rect.max.y - 22.0)],
                    Stroke::new(crate::theme::BORDER_W, rc.line));
                rx.set(x1 - 8.0);
            };

            // 「收藏」主標籤＝照圖片模式完整移植的收藏頁三層結構：
            //   ① 頂部主標籤（top_bar 已與窗控同排）
            //   ② 同一張白卡上層：山巒卡收藏磚
            //   ③ 同一張白卡底層：子標籤帶（＋1px 分隔線），绝不在卡外另起一條
            // 兩層共用 cfg.doc_groups 資料與 doc 落點；不讀主頁 custom_tabs／pin_home／圖片 cfg.cols。
            if fav_page {
                let tile_band = Rect::from_min_max(
                    Pos2::new(rib_rect.min.x + 6.0, rib_rect.min.y + 6.0),
                    Pos2::new(rib_rect.max.x - 6.0, rib_rect.max.y - 40.0));
                let sub_band = Rect::from_min_max(
                    Pos2::new(rib_rect.min.x + 10.0, rib_rect.max.y - 36.0),
                    Pos2::new(rib_rect.max.x - 10.0, rib_rect.max.y - 4.0));
                // 照 rib_card 的 F-74：磚排與子帶之間 1px 絹鼠分隔線，帶底沿用卡白。
                ui.painter().line_segment(
                    [Pos2::new(sub_band.min.x, sub_band.min.y - 2.0),
                     Pos2::new(sub_band.max.x, sub_band.min.y - 2.0)],
                    Stroke::new(crate::theme::BORDER_W, rc.line));
                // 收藏頁不顯示「收藏夾」分組標題／分隔線：白卡內留給磚＋子標籤兩層。
                let mut fav_group = |u: &mut Ui, _cap: &str, _w: f32, f: &mut dyn FnMut(&mut Ui)| {
                    f(u);
                };
                ui.allocate_ui_at_rect(tile_band, |ui| {
                    doc_fav_ribbon_content(ui, app, p, &mut fav_group, 0.0);
                });
                ui.allocate_ui_at_rect(sub_band, |ui| {
                    doc_group_tab_strip(ui, app, p, sub_band);
                });
            } else if session_page {
                // 會話頁（作者定案 2026-12-02 · 照效果圖）：白卡裡就是色塊帶、色塊佔滿整張面板。
                // 不再畫「左側／右側」兩卡總覽，也不在白卡外另掛一條色塊帶。
                // 保存入口（右上小圖標，只寫 ribbon 投影）留在這裡——色塊帶只負責展示／載入。
                // 先畫色塊、再畫保存鈕：色塊舖滿時才不會把唯一寫入口的點擊搶走（見 area 右緣留白）。
                doc_session_color_strip(ui, app, p, rib_rect);
                doc_session_board_save(ui, app, p, rib_rect);
            } else if app.doc.doc_ribbon_tab == "採集" {
                doc_collect_ribbon_content(ui, app, p, &mut group, &mut group_r);
            } else if app.doc.doc_ribbon_tab == "分裝箱" {
                doc_box_ribbon_content(ui, app, p, &mut group, &mut group_r);
            } else if app.doc.doc_ribbon_tab == "暫存盤" {
                doc_stage_ribbon_content(ui, app, p, &mut group);
            } else if app.doc.doc_ribbon_tab == "壓縮" {
                // 壓縮＝壓縮方案：白卡裡就是一條方案色塊帶，沒有子標籤。
                // 所有方案都在同一條帶上，排不下靠滾輪橫移到達；參數全收進「新增／編輯壓縮方案」對話框。
                app.cfg.doc_zip.ensure();
                let idxs: Vec<usize> = (0..app.cfg.doc_zip.presets.len()).collect();
                doc_zip_preset_color_strip(ui, app, p, rib_rect, &idxs);
                // 壓縮主標籤只剩方案色塊帶：參數全收進「新增／編輯壓縮方案」對話框。
            } else {
                group(ui, "檢視", 560.0, &mut |ui| {
                    if rb_big(ui, "grid", "大圖示", wa("群青"), app.doc.view == "icons_large", true, p) { app.doc.view = "icons_large".into(); }
                    if rb_big(ui, "thumb", "小圖示", wa("藤紫"), app.doc.view == "icons_small", true, p) { app.doc.view = "icons_small".into(); }
                    if rb_big(ui, "list", "清單", wa("若竹"), app.doc.view == "list", true, p) { app.doc.view = "list".into(); }
                    if rb_big(ui, "detail", "詳細", wa("梔子"), app.doc.view == "details", true, p) { app.doc.view = "details".into(); }
                    // 圖片模式視圖移植：自適應／網格／瀑布流，影片檔一律吃 ffmpeg 縮圖規則。
                    // 使用者定案：文件模式不移植「普通」視圖。
                    if rb_big(ui, "fit", "自適應", wa("青碧"), app.doc.view == "fit", true, p) { app.doc.view = "fit".into(); }
                    if rb_big(ui, "grid", "網格", wa("山吹"), app.doc.view == "grid", true, p) { app.doc.view = "grid".into(); }
                    if rb_big(ui, "layers", "瀑布流", wa("茜色"), app.doc.view == "mason", true, p) { app.doc.view = "mason".into(); }
                    ui.horizontal(|ui| {
                        if rb_small(ui, None, "單欄", wa("銀鼠"), !app.doc.dual, p) { app.doc.dual = false; }
                        if rb_small(ui, None, "雙欄", wa("青碧"), app.doc.dual, p) { app.doc.dual = true; }
                    });
                });
                group(ui, "排序", 244.0, &mut |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        ui.horizontal(|ui| {
                            for (key, label) in [("name", "名稱"), ("type", "類型"), ("size", "大小"), ("modified", "日期")] {
                                if rb_small(ui, None, label, wa("藤紫"), app.doc.sort_key == key, p) { app.doc.sort_key = key.into(); }
                            }
                        });
                        ui.horizontal(|ui| {
                            if rb_small(ui, None, "升序", wa("若竹"), !app.doc.sort_desc, p) { app.doc.sort_desc = false; }
                            if rb_small(ui, None, "降序", wa("若竹"), app.doc.sort_desc, p) { app.doc.sort_desc = true; }
                        });
                    });
                });
                // 「全部／收藏」分頁卡片已移除：切換收藏改由頂部「收藏」頁籤負責
                // （見 home.rs top_bar 的 doc_rib_tab），功能區不再重複佔一組寬度。
                group(ui, "編輯", 260.0, &mut |ui| {
                    if rb_big(ui, "edit", "批次改名", wa("露草"), app.doc.ren_open, true, p) {
                        // 與右鍵「批次重新命名」同一門檻：沒選取就別開空面板，直接給提示。
                        if app.doc.selected().is_empty() {
                            app.toast = Some(("先選取要改名的檔案或資料夾".into(), 0.0));
                        } else {
                            app.doc.ren_open = true;
                        }
                    }
                    if rb_big(ui, "undo", "撤銷", wa("銀鼠"), !app.doc.undo.is_empty(), true, p) {
                        doc_undo_redo(app, false);
                    }
                    if rb_big(ui, "redo", "重做", wa("銀鼠"), !app.doc.redo.is_empty(), true, p) {
                        doc_undo_redo(app, true);
                    }
                });
                // 「常用」頁首顆＝回文件專屬主頁；與頂部「主頁」頁籤同一目的地，
                // 只切 app.doc.home，不碰圖片主頁與兩套收藏資料。
                // Double Commander 常用功能：常用目錄／校驗和／比較目錄／計算空間。
                group(ui, "瀏覽", 280.0, &mut |ui| {
                    if rb_big(ui, "home", "主葉", wa("群青"), false, true, p) {
                        doc_go_home(app);
                    }
                    if rb_big(ui, "star_fill", "常用目錄", wa("山吹"), app.doc.hotdir_open, true, p) {
                        app.doc.hotdir_open = !app.doc.hotdir_open;
                    }
                    if rb_big(ui, "scannew", "比較目錄", wa("青碧"), app.doc.diff_open, true, p) {
                        dc_compare(app);
                    }
                    let session_shown = app.doc.doc_set_open && app.doc.doc_set_tab == "會話";
                    if rb_big(ui, "folder", "會話", wa("露草"), session_shown, true, p) {
                        // 只在同一頁 already 開著時才收起；若設定窗開在別頁，按這顆是「切到會話頁」，
                        // 不能被舊的無條件 toggle 直接關掉。
                        app.doc.doc_set_tab = "會話".into();
                        app.doc.doc_set_open = !session_shown;
                    }
                });
                group(ui, "工具", 280.0, &mut |ui| {
                    if rb_big(ui, "gear", "校驗和", wa("菫"), app.doc.hash_open, true, p) {
                        dc_checksum(app);
                    }
                    ui.horizontal(|ui| {
                        if rb_small(ui, None, "計算空間", wa("露草"), false, p) { dc_dir_stats(app); }
                        if rb_small(ui, None, "重新整理", wa("青碧"), false, p) {
                            doc_scan_async(app);
                        }
                    });
                    // asset-console：重複檔偵測＋操作歷史（只讀歷史、重複檔進回收桶）。
                    ui.horizontal(|ui| {
                        if rb_small(ui, None, "重複檔", wa("珊瑚朱"), app.doc.dup_open, p) { dc_scan_duplicates(app); }
                        if rb_small(ui, None, "操作歷史", wa("藤紫"), app.doc.hist_open, p) { app.doc.hist_open = !app.doc.hist_open; }
                    });
                    if rb_big(ui, "gear", "設定", wa("菫"), app.doc.doc_set_open, true, p) { app.doc.doc_set_open = true; }
                    // 「更多」＝右鍵選單的功能補進 ribbon：新增資料夾／收藏／暫存盤／跨欄／
                    // 回收桶／保存會話／校驗和／比較／計算空間…全都有入口，動作與右鍵共用同一份。
                    let (mr, mresp) = ui.allocate_exact_size(Vec2::new(56.0, 24.0), Sense::click());
                    if mresp.hovered() { ui.painter().rect_filled(mr, 4.0, p.hover); }
                    ui.painter().text(mr.center(), Align2::CENTER_CENTER, "更多 ▾",
                        FontId::proportional(11.0), p.text);
                    if mresp.clicked() {
                        let id = egui::Id::new("doc_rib_more");
                        if ctx.data(|d| d.get_temp::<Pos2>(id).is_some()) {
                            ctx.data_mut(|d| d.remove_temp::<Pos2>(id));
                        } else {
                            ctx.data_mut(|d| d.insert_temp(id, Pos2::new(mr.min.x, mr.max.y + 4.0)));
                        }
                    }
                });
            }
            y += rib_h + 4.0;
            // 會話色塊帶已收進白卡內並鋪滿（見上方 session_page 分支），不再外掛、不再推 y。
            } else {
                // 收合態仍留一條 28px 白卡：可見、可點展開，其餘高度全讓給雙視窗。
                let bar = Rect::from_min_max(
                    Pos2::new(8.0, y), Pos2::new(screen.max.x - 8.0, y + 28.0));
                ui.painter().rect_filled(bar, 6.0, rc.white);
                ui.painter().rect_stroke(crate::theme::hairline(bar), 6.0,
                    Stroke::new(crate::theme::BORDER_W, rc.line));
                ui.painter().text(Pos2::new(bar.min.x + 12.0, bar.center().y),
                    Align2::LEFT_CENTER, "功能區已收合", FontId::proportional(11.0), rc.weak);
                let expand = Rect::from_min_size(
                    Pos2::new(bar.max.x - 28.0, bar.min.y + 4.0), Vec2::new(20.0, 20.0));
                let er = ui.interact(expand, egui::Id::new("doc_rib_expand"), Sense::click());
                if er.hovered() { ui.painter().rect_filled(expand, 4.0, rc.hover); }
                ui.painter().text(expand.center(), Align2::CENTER_CENTER, "⌄",
                    FontId::proportional(13.0), rc.ink);
                if er.clicked() { app.doc.rib_collapsed = false; }
                y = bar.max.y + 4.0;
            } // end if !app.doc.rib_collapsed

            // 子標籤帶已移到白卡內底部（見上方 fav_page 分支），這裡不再畫第二條。

            // ── 主區工具列：訊息列（搜尋框改為 Ctrl+F 浮層，不再常駐；地址欄放大鏡已移除）──
            if app.doc.scan_busy {
                let mr = Rect::from_min_size(Pos2::new(14.0, y + 4.0), Vec2::new(screen.width() - 28.0, 20.0));
                let txt = if app.doc.docs.is_empty() {
                    "正在背景掃描文件…（可以先操作介面，完成後清單會自動出現）".to_string()
                } else {
                    "正在背景更新文件清單…".to_string()
                };
                ui.scope_builder(egui::UiBuilder::new().max_rect(mr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(txt).size(11.0)
                        .color(Color32::from_rgb(90, 130, 170))).truncate());
                });
            }
            // 訊息列（doc.msg）已按使用者要求移除：不再佔用雙視窗上方的 34px。
            // 收藏／刪除等操作仍會寫 doc.msg 供內部記錄，但不再繪製成常駐橫條。
            // 複製成功 ✓ 原位 pop（Pulse CopyFeedback）：接在訊息列右端，240ms 彈入＋1200ms 停留。
            {
                let (scale, on) = app.doc.fx.copy_pop.sample(fx_now);
                if on {
                    let cx = screen.max.x - 44.0;
                    let cy = y + 14.0;
                    let s = 13.0 * scale;
                    ui.painter().circle_filled(Pos2::new(cx, cy), s, Color32::from_rgb(56, 148, 96));
                    ui.painter().line_segment([
                        Pos2::new(cx - s * 0.45, cy),
                        Pos2::new(cx - s * 0.10, cy + s * 0.42),
                    ], Stroke::new(2.0_f32, Color32::WHITE));
                    ui.painter().line_segment([
                        Pos2::new(cx - s * 0.10, cy + s * 0.42),
                        Pos2::new(cx + s * 0.48, cy - s * 0.38),
                    ], Stroke::new(2.0_f32, Color32::WHITE));
                }
            }
            // 訊息列已移除；只剩背景掃描提示時才吃 34px，其餘全還給雙視窗高度。
            if app.doc.scan_busy { y += 34.0; }

            // ── 雙欄：左／右各自獨立標籤與過濾，作用欄點選切換 ──────────────
            let body = Rect::from_min_max(Pos2::new(12.0, y), Pos2::new(screen.max.x - 12.0, screen.max.y - 8.0));
            // 右拖放手那一幀不彈普通右鍵選單：交給 doc_box_drag_tick 的動作選擇層。
            let sec_click = ctx.input(|i| i.pointer.secondary_clicked())
                && app.doc.box_drag.is_none() && app.doc.box_drop_menu.is_none();
            let modifiers = ctx.input(|i| i.modifiers.clone());
            let hover_pos = ctx.input(|i| i.pointer.hover_pos());
            if sec_click {
                if let Some(pos) = hover_pos {
                    if body.contains(pos) {
                        doc_close_all_ctx(app);
                        // 開向鎖定令牌：選單內容高度會變，開向只在「開單那一下」算一次，
                        // 之後鎖死，避免選單在同一檔案上下抖（與圖片模式 ctx_open_at 同口徑）。
                        let opened_at = ctx.input(|i| i.time);
                        ctx.data_mut(|d| d.insert_temp(egui::Id::new("doc_ctx_opened_at"), opened_at));
                        let pane = if app.doc.dual {
                            let gap = 12.0;
                            let pane_w = (body.width() - gap) / 2.0;
                            if pos.x < body.min.x + pane_w + gap / 2.0 { 0 } else { 1 }
                        } else { app.doc.active_pane };
                        app.doc.doc_ctx_pane = pane;
                        // 選取只看右鍵所點的那一欄，不把另一欄的選取帶進來。
                        let sel = app.doc.panes[pane].selected();
                        // 空白處（沒選任何項目）走資源管理器同款菜單；有選取走檔案操作菜單。
                        app.doc.doc_ctx_blank = sel.is_empty();
                        let (paths, background) = if sel.is_empty() {
                            (vec![app.doc.panes[pane].cur_path()], true)
                        } else {
                            (sel, false)
                        };
                        // 預設彈自繪選單；按住 Ctrl 或 Shift 右鍵才切系統原生 Shell 選單
                        // （IContextMenu3）。原生不可用時再退回自繪選單。
                        if modifiers.ctrl || modifiers.shift {
                            app.cfg.doc_zip.ensure();
                            let preset_names: Vec<String> = app
                                .cfg
                                .doc_zip
                                .presets
                                .iter()
                                .map(|p| p.name.clone())
                                .collect();
                            match crate::nativemenu::show(
                                app.hwnd,
                                pos.x as i32,
                                pos.y as i32,
                                &paths,
                                background,
                                &preset_names,
                            ) {
                                crate::nativemenu::NativeResult::Unavailable => {
                                    // 非 Windows 或原生叫起失敗：退回 egui 自繪選單。
                                    app.doc.doc_ctx_open = true;
                                    app.doc.doc_ctx_pos = Some((pos.x, pos.y));
                                }
                                crate::nativemenu::NativeResult::Dismissed => {
                                    app.doc.doc_ctx_open = false;
                                }
                                crate::nativemenu::NativeResult::Compress(idx) => {
                                    // 子選單停用時不會走到這裡，故 paths 必為選取項目。
                                    app.doc.doc_ctx_open = false;
                                    let srcs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
                                    doc_start_zip(app, srcs, idx);
                                }
                            }
                        } else {
                            // 預設路徑：自繪右鍵選單。
                            app.doc.doc_ctx_open = true;
                            app.doc.doc_ctx_pos = Some((pos.x, pos.y));
                        }
                    }
                }
            }

            // 縮圖懸停：每幀重算，沒有格子認領就清掉舊錨點。
            app.doc.thumb_hover_seen = false;
            let gap = 12.0;
            let panes: Vec<usize> = if app.doc.dual { vec![0, 1] } else { vec![app.doc.active_pane] };
            let usable = (body.width() - gap).max(0.0);
            let ratio = app.doc.pane_split.clamp(0.2, 0.8);
            let widths = [usable * ratio, usable * (1.0 - ratio)];
            let pane_x = |n: usize| body.min.x + if n == 0 { 0.0 } else { widths[0] + gap };
            for (n, &i) in panes.iter().enumerate() {
                let pw = if app.doc.dual { widths[n] } else { body.width() };
                let px = pane_x(n);
                let pane_rect = Rect::from_min_max(Pos2::new(px, body.min.y), Pos2::new(px + pw, body.max.y));
                doc_pane(ui, app, p, i, pane_rect, &list);
            }
            doc_draw_thumb_peek(ui.ctx(), app, p);
            // 欄間分割條：拖動調寬，雙擊＝兩欄 dirs/col/sel/scroll 整塊對調。
            if app.doc.dual {
                let sx = body.min.x + widths[0];
                let sr = Rect::from_min_max(Pos2::new(sx, body.min.y), Pos2::new(sx + gap, body.max.y));
                let sresp = ui.interact(sr, egui::Id::new("doc_pane_splitter"), Sense::click_and_drag());
                let sc = if sresp.hovered() || sresp.dragged() { p.accent } else { crate::theme::frame_line(p) };
                ui.painter().rect_filled(sr.shrink2(Vec2::new(gap * 0.35, 0.0)), 3.0, sc);
                if sresp.dragged() {
                    let dx = ui.ctx().input(|i| i.pointer.delta().x);
                    if dx.abs() > 0.0 {
                        app.doc.pane_split = (app.doc.pane_split + dx / usable.max(1.0)).clamp(0.2, 0.8);
                    }
                }
                if sresp.double_clicked() {
                    app.doc.panes.swap(0, 1);
                    while app.doc.doc_view_dir.len() < 2 { app.doc.doc_view_dir.push(String::new()); }
                    app.doc.doc_view_dir.swap(0, 1);
                    app.doc.active_pane = 1 - app.doc.active_pane;
                    app.doc.msg = Some(("兩欄已對調".into(), app.tick as f64));
                }
                sresp.on_hover_text("拖動調寬；雙擊對調左右兩欄");
            }
            // 落點兜底：游標壓在欄體空白（非既有分頁矩形）時，也算落到該欄，追加到尾端。
            if app.doc.tab_drag.is_some() && app.doc.tab_drop_hit.is_none() {
                if let Some(q) = hover_pos {
                    for (n, &i) in panes.iter().enumerate() {
                        let pw = if app.doc.dual { widths[n] } else { body.width() };
                        let pr = Rect::from_min_max(Pos2::new(pane_x(n), body.min.y),
                            Pos2::new(pane_x(n) + pw, body.max.y));
                        if pr.contains(q) {
                            app.doc.tab_drop_hit = Some((i, app.doc.panes[i].tabs.len()));
                            break;
                        }
                    }
                }
            }
            // 分頁拖曳定案：跨幀保留 tab_drag，放開／Escape 才定案。
            // 舊寫法在分頁繪製前先 take()，起拖同幀狀態被消費、後續幀 drag_started 已不觸發，
            // 導致排序與跨欄搬移永遠不落地。
            if app.doc.tab_drag.is_some() {
                let released = ui.ctx().input(|i| i.pointer.any_released());
                let escape = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
                if released || escape {
                    if released {
                        if let (Some((sp, si)), Some((tp, ti))) = (app.doc.tab_drag, app.doc.tab_drop_hit) {
                            if sp == tp {
                                let p = &mut app.doc.panes[sp];
                                let tab = p.tabs.remove(si);
                                let ins = if ti > si { ti - 1 } else { ti };
                                let ins = ins.min(p.tabs.len());
                                p.tabs.insert(ins, tab);
                                p.active = ins;
                            } else {
                                let tab = {
                                    let s = &mut app.doc.panes[sp];
                                    let t = s.tabs.remove(si);
                                    if s.active >= s.tabs.len() { s.active = s.tabs.len().saturating_sub(1); }
                                    t
                                };
                                let t = &mut app.doc.panes[tp];
                                let ins = ti.min(t.tabs.len());
                                t.tabs.insert(ins, tab);
                                t.active = ins;
                            }
                        }
                    }
                    app.doc.tab_drag = None;
                    app.doc.tab_drop_hit = None;
                }
            }
            // 功能主標籤拖進瀏覽標籤區＝複製成一張功能葉；原主標籤留在原位。
            if app.doc.ribbon_tab_drag.is_some() {
                let released = ui.ctx().input(|i| i.pointer.any_released());
                let escape = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
                if released || escape {
                    if released {
                        if let (Some(key), Some((pane, at))) =
                            (app.doc.ribbon_tab_drag.clone(), app.doc.ribbon_tab_drop)
                        {
                            let pane = pane.min(app.doc.panes.len().saturating_sub(1));
                            let tab = DocTab::new(&format!("__fn|{}", key));
                            let ins = at.min(app.doc.panes[pane].tabs.len());
                            app.doc.panes[pane].tabs.insert(ins, tab);
                            app.doc.panes[pane].active = ins;
                            app.doc.home = false;
                            app.doc.msg = Some((format!("已複製「{}」為瀏覽葉", doc_ribbon_label(&key)), app.tick as f64));
                        }
                    }
                    app.doc.ribbon_tab_drag = None;
                    app.doc.ribbon_tab_drop = None;
                }
            }
        });

    // 系統拖放（檔案總管／主葉）：與內部拖曳共用本幀 box_targets 的**全部**落點——
    // 箱子／回收桶／收藏組／麵包屑／分欄／壓縮方案都走同一份 doc_box_apply_drop，
    // 不再只認壓縮方案鈕（原本外部拖檔到分裝箱磚沒反應）。重疊落點按面積最小者取（行優先於欄）。
    {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter()
            .filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            let q = ctx.pointer_hover_pos().or_else(|| ctx.pointer_latest_pos()).unwrap_or(Pos2::ZERO);
            let hit = doc_box_hit_target(app, q);
            if let Some(id) = hit {
                // 上一輪還在壓縮時只擋方案／密碼方案落點，箱子／收藏照常受理。
                let busy = (docbook::zip_preset_drop_index(&id).is_some()
                    || docbook::pw_preset_drop_index(&id).is_some()) && app.doc.zip_busy;
                if !busy {
                    let now = ctx.input(|i| i.time);
                    let key = egui::Id::new("doc_external_drop");
                    let last: (f64, Vec<PathBuf>) = ctx.data(|d| d.get_temp(key)).unwrap_or((-1.0, Vec::new()));
                    if now - last.0 > 0.4 || last.1 != dropped {
                        ctx.data_mut(|d| d.insert_temp(key, (now, dropped.clone())));
                        let sp: Vec<String> = dropped.iter().map(|p| p.display().to_string()).collect();
                        doc_box_apply_drop(app, &id, &sp, app.doc.active_pane);
                    }
                }
            }
        }
    }
    // 三／四欄路徑瀏覽器：點收藏滾動條／箱子「瀏覽檔案」喚出；拖出檔案投進當前目標。
    doc_browse_window(ctx, app, p);
    doc_ribbon_more_menu(ctx, app, p);
    doc_ctx_menu(ctx, app, p);
    doc_box_drop_menu(ctx, app, p);
    doc_group_menu(ctx, app, p);
    doc_tab_ctx_menu(ctx, app);
    doc_session_tile_ctx_menu(ctx, app);
    doc_zip_ren_edit(ctx, app, false);
    doc_zip_ren_edit(ctx, app, true);
    doc_zip_tile_ctx_menu(ctx, app);
    doc_zip_blank_ctx_menu(ctx, app);
    doc_addr_fav_ctx_menu(ctx, app, p);
    doc_fav_item_ctx_menu(ctx, app, p);
    doc_fav_item_rename(ctx, app, p);
    doc_fav_move_popup(ctx, app, p);
    draw_doc_fav_expand(ctx, app, p);
    doc_settings_window(ctx, app, p);
    doc_zip_panel(ctx, app, p);
    doc_rename_panel(ctx, app, p);
    doc_hotdir_panel(ctx, app, p);
    doc_hash_panel(ctx, app, p);
    doc_diff_panel(ctx, app, p);
    // 管理會話已整合進設定窗；舊的 session_open 若被外部置起，這裡轉送到設定窗。
    if app.doc.session_open {
        app.doc.session_open = false;
        app.doc.doc_set_tab = "會話".into();
        app.doc.doc_set_open = true;
    }
    doc_dup_panel(ctx, app, p);
    doc_history_panel(ctx, app, p);
    doc_box_edit_window(ctx, app, p);
    doc_search_popup(ctx, app, p);
    doc_delete_confirm_popup(ctx, app, p);
    // 分裝箱拖曳：只讀本幀的 box_targets，不碰收藏夾 drag_* 狀態。
    doc_box_drag_tick(ctx, app, p);
    // 拖起即高亮所有可投放目標；放在 tick 之後，命中框用的是本幀結果。
    doc_draw_drop_targets(ctx, app, p);
    // 動畫還在跑就繼續要下一幀；結束後自然停止，不空轉 repaint。
    if app.doc.fx.active(fx_now) {
        ctx.request_repaint();
    }
}

/// 收藏群組子標籤帶：照源碼 doc_group_tab_strip 的「全部＋各群組＋＋」，
/// 位置由 doc_overlay 傳進白卡內底部 rect；绝不在白卡外另起一條。
/// 資料源只有 cfg.doc_groups：點籤＝只看那一組；拖資料夾到籤＝進那一組；
/// 拖到＋或右側空白＝新建群組；右鍵＝重新命名／上移／下移／刪除。
/// 與圖片模式 cfg.cols／主頁 custom_tabs／pin_home 完全不通。
/// 固定子標籤條（壓縮／分裝箱／暫存盤）：項目固定但視窗縮小仍可能放不下。
/// 統一是「不縮字、不換行、不 break 丟棄」——超出面板邊緣靠滾輪到達，
/// 偏移每幀按目前可見寬重算並夾回，視窗由大變小時不會卡在已滾出的位置。
fn doc_fixed_sub_strip(
    ui: &mut Ui,
    p: &Pal,
    y: f32,
    right: f32,
    subs: &[&str],
    active: &str,
    id_salt: &'static str,
    on_pick: &mut dyn FnMut(&str),
) -> f32 {
    let sh = 26.0f32;
    let strip = Rect::from_min_max(Pos2::new(0.0, y), Pos2::new(right, y + sh));
    ui.painter().rect_filled(strip, 0.0, Color32::from_rgb(235, 238, 242));
    let widths: Vec<f32> = subs.iter().map(|s| {
        ui.painter().layout_no_wrap((*s).to_string(), FontId::proportional(11.5), p.text)
            .size().x.max(30.0) + 20.0
    }).collect();
    let total_w: f32 = widths.iter().sum::<f32>() + 4.0 * widths.len().saturating_sub(1) as f32;
    let max_off = (total_w - (right - 14.0)).max(0.0);
    let id = egui::Id::new(id_salt);
    let mut off: f32 = ui.ctx().data(|d| d.get_temp(id).unwrap_or(0.0));
    if ui.rect_contains_pointer(strip) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 96.0; }
    }
    off = off.clamp(0.0, max_off);
    ui.ctx().data_mut(|d| d.insert_temp(id, off));

    let area = Rect::from_min_max(strip.min, Pos2::new(right, strip.max.y));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    let mut sx = 14.0 - off;
    for (sub, w) in subs.iter().zip(widths.iter()) {
        let on = active == *sub;
        let ink = if on { p.text } else { Color32::from_rgb(104, 104, 104) };
        let g = child.painter().layout_no_wrap((*sub).to_string(), FontId::proportional(11.5), ink);
        let r = Rect::from_min_size(Pos2::new(sx, y + 2.0), Vec2::new(*w, sh - 4.0));
        let resp = child.interact(r, egui::Id::new((id_salt, *sub)), Sense::click());
        if on { child.painter().rect_filled(r, 4.0, Color32::WHITE); }
        else if resp.hovered() { child.painter().rect_filled(r, 4.0, Color32::from_rgb(246, 246, 246)); }
        child.painter().galley(r.center() - g.size() / 2.0, g, ink);
        if resp.clicked() { on_pick(sub); }
        sx += *w + 4.0;
    }
    y + sh + 4.0
}

fn doc_group_tab_strip(ui: &mut Ui, app: &mut App, p: &Pal, rect: Rect) {
    let rc = rib_colors(p);
    let th = rect.height();
    // 「＋」固定在條尾，滾動可視區先讓出這段；超出面板邊緣的子標籤靠滾輪到達，
    // 不再像舊版直接 break 消失（新建再多也看不見、點不到）。
    let plus_w = 30.0_f32;
    let strip_end = rect.max.x - plus_w - 4.0;

    // 子標籤只代表真正的收藏群組：新建的就是空面板，拖入收藏後才有內容。
    // 「全部」不是群組也不是落點，按使用者定案移除，避免多出一張假卡片。
    let entries: Vec<(String, Option<u64>, usize)> = doc_fav_groups(app)
        .into_iter()
        .map(|(id, name, count)| (name, Some(id), count))
        .collect();
    let mut tab_rects: Vec<(Rect, u64)> = Vec::new();
    let mut end_x = rect.min.x + 4.0;
    let out = crate::scrollkit::scroll_box(ui, crate::scrollkit::Axis::H, "docgrp_sub_strip",
        crate::scrollkit::ScrollOpts {
            max_w: Some((strip_end - rect.min.x).max(60.0)),
            max_h: Some(th),
            hide_bar: true,
            auto_shrink: [false, false],
            ..Default::default()
        },
        |ui| {
        let mut x = ui.max_rect().min.x + 4.0;
        for (name, gid, count) in &entries {
        let g = ui.painter().layout_no_wrap(crate::opencc::to_traditional(name),
            FontId::proportional(12.5), rc.ink);
        let badge_w = if *count > 0 { 18.0 } else { 0.0 };
        // 寬度下限 84，上限放寬到實際文字＋徽標＋留白，長名字不再被 150 截斷而壓到相鄰標籤。
        let w = (g.size().x + 30.0 + badge_w).max(84.0);
        let r = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(w, th));
        let on = match gid {
            Some(id) => app.doc.active_group == Some(*id),
            None => app.doc.active_group.is_none(),
        };
        // 所見即所得：真實群組子標籤本身就是落點；拖到哪一簽就進哪一組。
        // 「全部」只是全部群組的過濾器，不是收藏區域，故意不登記落點，避免串到任一組。
        if let Some(id) = gid {
            let tag = format!("{}{}", crate::app::DOC_FAV_DROP_PREFIX, id);
            app.col_rects.push(app.col_target(*id, r, &tag));
            app.doc.box_targets.push((format!("__fav{id}__"),
                [r.min.x, r.min.y, r.width(), r.height()]));
        }
        let tab_key = gid.map(|id| id.to_string()).unwrap_or_else(|| "all".to_string());
        // 子標籤懸停也列出文件名，和上面收藏磚一致；同樣只讀 doc_groups。
        let file_tips = gid.map(|id| doc_fav_file_names(app, id)).unwrap_or_default();
        let resp = ui.interact(r, egui::Id::new(("docgrp", tab_key)), Sense::click())
            .on_hover_text(if file_tips.is_empty() { name.clone() } else { file_tips.join("\n") });
        if let Some(id) = gid {
            tab_rects.push((r, *id));
            // 拖曳排序起手：只記一次，避免按住期間每幀覆蓋起手點（圖片 Ribbon 同款）。
            if resp.is_pointer_button_down_on() {
                let pid = egui::Id::new("docgrp_tab_press");
                let existing: Option<(u64, Pos2)> = ui.ctx().data(|d| d.get_temp(pid));
                let fresh = existing.as_ref().map(|(k, _)| *k != *id).unwrap_or(true);
                if fresh {
                    if let Some(q) = resp.interact_pointer_pos() {
                        ui.ctx().data_mut(|d| d.insert_temp(pid, (*id, q)));
                    }
                }
            }
        }

        if on {
            ui.painter().rect_filled(r.shrink2(Vec2::new(1.0, 2.0)), 5.0, rc.white);
        } else if resp.hovered() {
            ui.painter().rect_filled(r.shrink2(Vec2::new(1.0, 2.0)), 5.0, rc.hover);
        }
        if on {
            // 下劃線與文字用同一個中心，且寬度不超過標籤本身，避免相鄰標籤底線互相壓到。
            let uw = g.size().x.max(20.0).min(w - 8.0);
            let u = Rect::from_center_size(
                Pos2::new(r.center().x, r.max.y - 3.0),
                Vec2::new(uw, 2.0),
            );
            ui.painter().rect_filled(u, 1.0, p.accent);
        }

        let editing = gid.and_then(|id| {
            app.doc.group_ren.as_ref().and_then(|(rid, _)| if *rid == id { Some(id) } else { None })
        });
        if let Some(rid) = editing {
            let tr = Rect::from_min_max(
                Pos2::new(r.min.x + 6.0, r.min.y + 4.0),
                Pos2::new(r.max.x - 6.0, r.max.y - 4.0),
            );
            crate::ui::arm_edit_focus(ui.ctx(), "doc_group_inline_ren");
            let focus_ready = crate::ui::edit_focus_ready(ui.ctx(), "doc_group_inline_ren");
            let draft = &mut app.doc.group_ren.as_mut().unwrap().1;
            let er = ui.put(tr, egui::TextEdit::singleline(draft)
                .frame(false).desired_width(tr.width()).font(FontId::proportional(12.5)));
            er.request_focus();
            if focus_ready && (er.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                let d = app.doc.group_ren.as_ref().unwrap().1.trim().to_string();
                if !d.is_empty() {
                    docbook::group_rename(&mut app.cfg, rid, &d);
                    app.mark_cfg_dirty();
                }
                app.doc.group_ren = None;
                crate::ui::disarm_edit_focus(ui.ctx(), "doc_group_inline_ren");
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.doc.group_ren = None;
                crate::ui::disarm_edit_focus(ui.ctx(), "doc_group_inline_ren");
            }
        } else {
            let ink = if on { rc.ink }
                else { Color32::from_rgba_unmultiplied(rc.ink.r(), rc.ink.g(), rc.ink.b(), 200) };
            // 文字中心＝標籤中心；有數字徽標時再往左讓出徽標寬度。
            // 之前用 r.min.x+10 當中心，長名字整段往左溢出壓到前一個標籤（使用者截圖的重疊）。
            let text_cx = if *count > 0 { r.center().x - badge_w * 0.5 } else { r.center().x };
            let base = Pos2::new(text_cx, r.center().y) - g.size() / 2.0;
            ui.painter().galley(base, g.clone(), ink);
            if on { ui.painter().galley(base + Vec2::new(0.6, 0.0), g, ink); }
            if *count > 0 {
                let c = Pos2::new(r.max.x - 12.0, r.center().y);
                ui.painter().circle_filled(c, 8.0, p.accent);
                ui.painter().text(c, Align2::CENTER_CENTER, format!("{count}"),
                    FontId::proportional(9.0), Color32::WHITE);
            }
        }

        if resp.clicked() {
            // 投餵型：切子標籤只選 ribbon 面板顯示哪一組收藏磚，絶不把下方雙視窗拉去收藏過濾。
            // 舊碼在這裡設 doc.tab = "fav"，doc_fav_filter_active 立刻讓 doc_filtered 走收藏資料，
            // 雙視窗內容被換掉——這正是「點收藏切子標籤，下面內容變了」的嚴重 bug。
            // 若之前靠右鍵「只看這組」進了收藏過濾態，這裡先退回普通瀏覽，同樣不讓子標籤污染視窗。
            if app.doc.tab == "fav" { doc_leave_fav(app); }
            app.doc.active_group = *gid;
            app.doc.fav_sel = *gid;
            app.doc.group_ren = None;
        }
        if resp.secondary_clicked() {
            if let Some(id) = gid {
                doc_close_all_ctx(app);
                app.doc.group_ctx = Some((*id, r.min.x + 6.0, r.max.y + 3.0));
            }
        }
        x += w + 6.0;
        end_x = x;
        }
        });
    // 垂直滾輪在本橫條上直接橫滾（egui 橫軸不自動吃直滾輪）；純滑鼠，不到達邊界就停。
    {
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
    }

    // 子標籤拖曳調序（瀏覽器式）：與圖片 Ribbon 收藏磚同款 6px 起手，放開落在哪一張就換到那裡。
    // 只調 doc_groups 的顯示順序，不進關鍵字樹、不寫主頁。
    {
        let pid = egui::Id::new("docgrp_tab_press");
        let did = egui::Id::new("docgrp_tab_drag");
        let q_now = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        let released = ui.ctx().input(|i| i.pointer.any_released());
        let press: Option<(u64, Pos2)> = ui.ctx().data(|d| d.get_temp(pid));
        let mut drag: Option<u64> = ui.ctx().data(|d| d.get_temp(did));
        if drag.is_none() {
            if let (Some((from, origin)), Some(q)) = (press, q_now) {
                if (q - origin).length() >= 6.0 { drag = Some(from); }
            }
        }
        if let Some(from) = drag {
            ui.ctx().data_mut(|d| d.insert_temp(did, from));
            if let Some(q) = q_now {
                for (r, id) in &tab_rects {
                    if *id != from && r.contains(q) {
                        ui.painter().rect_stroke(*r, 5.0, Stroke::new(2.0_f32, p.accent));
                    }
                }
                if released {
                    if let Some((_, to)) = tab_rects.iter().find(|(r, _)| r.contains(q)) {
                        crate::docbook::group_reorder(&mut app.cfg, from, *to);
                        app.mark_cfg_dirty();
                    }
                    ui.ctx().data_mut(|d| {
                        d.remove_temp::<(u64, Pos2)>(pid);
                        d.remove_temp::<u64>(did);
                    });
                }
            } else {
                ui.ctx().data_mut(|d| d.remove_temp::<u64>(did));
            }
        } else if released {
            ui.ctx().data_mut(|d| d.remove_temp::<(u64, Pos2)>(pid));
        }
    }

    // 「＋」固定在條尾，不隨捲動跑掉；最後一筆之後到＋之前的空白也照樣新建群組。
    let plus = Rect::from_min_size(Pos2::new(rect.max.x - plus_w, rect.min.y), Vec2::new(26.0, th));
    let new_tag = format!("{}0", crate::app::DOC_FAV_DROP_PREFIX);
    app.col_rects.push(app.col_target(0, plus, &new_tag));
    app.doc.box_targets.push(("__fav_new__".into(),
        [plus.min.x, plus.min.y, plus.width(), plus.height()]));
    let blank_start = (end_x - out.offset.x).max(rect.min.x).min(plus.min.x);
    let blank = Rect::from_min_max(
        Pos2::new(blank_start, rect.min.y),
        Pos2::new((plus.min.x - 2.0).max(blank_start), rect.max.y),
    );
    if blank.width() > 4.0 {
        app.col_blank.push(app.col_target(0, blank, &new_tag));
        app.doc.box_targets.push(("__fav_new__".into(),
            [blank.min.x, blank.min.y, blank.width(), blank.height()]));
    }
    let presp = ui.interact(plus, egui::Id::new("docgrp_plus"), Sense::click());
    if presp.hovered() {
        ui.painter().rect_filled(plus.shrink2(Vec2::new(1.0, 2.0)), 5.0, rc.hover);
    }
    ui.painter().text(plus.center(), Align2::CENTER_CENTER, "＋", FontId::proportional(14.0), rc.ink);
    if presp.clicked() {
        // 與白卡內的＋新建一致：只長出一張空子標籤，絶不切 active_group／fav_sel／tab。
        // 切到新空群組會讓 doc_fav_filter_active 失效、下方雙視窗跳回全部、白卡跳成空白。
        let fav_owner = app.doc_fav_owner();
        let nm = crate::docbook::unique_group_name_in(&app.cfg, &fav_owner, "新收藏組");
        let _nid = crate::docbook::group_add_in(&mut app.cfg, &fav_owner, None, &nm);
        app.mark_cfg_dirty();
        app.doc.msg = Some((format!("已建立空收藏夾「{}」", nm), app.tick as f64));
    }

    // 群組右鍵選單（重新命名／上移／下移／刪除），資料走 doc_groups。
    // ⑦ 與收藏項右鍵共用同一彈層所有權，同幀只准一個-host，避免兩個選單疊在一起。
    if let Some((gid, mx, my)) = app.doc.group_ctx {
        if !app.show_one_popup(crate::menu_hit::PopupId::ColMenu, None) {
            // 本幀已有別的彈層：保留選單狀態，下一幀再繪，避免「右鍵有時不出」。
            return;
        }
        let rows = ["重新命名", "上移", "下移", "刪除群組"];
        let menu_w = 180.0;
        let menu_h = 12.0 + rows.len() as f32 * 30.0;
        let screen = ui.ctx().screen_rect();
        let mxx = mx.min(screen.max.x - menu_w - 8.0).max(screen.min.x + 8.0);
        let myy = my.min(screen.max.y - menu_h - 8.0).max(screen.min.y + 8.0);
        let mut menu_box = Rect::from_min_size(Pos2::new(mxx, myy), Vec2::new(menu_w, menu_h));
        egui::Area::new(egui::Id::new("docgrp_ctx_menu"))
            .order(egui::Order::Tooltip)
            .fixed_pos(Pos2::new(mxx, myy))
            .show(ui.ctx(), |ui| {
                let (box_rect, _) = ui.allocate_exact_size(Vec2::new(menu_w, menu_h), Sense::hover());
                menu_box = box_rect;
                let o = box_rect.min;
                ui.painter().rect_filled(box_rect, 8.0, Color32::from_rgb(255, 255, 255));
                ui.painter().rect_stroke(box_rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                let mut ry = 6.0;
                for label in rows {
                    let r = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 28.0));
                    let ir = ui.interact(r, egui::Id::new(("docgrp_ctx", label)), Sense::click());
                    if ir.hovered() {
                        ui.painter().rect_filled(r, 5.0, Color32::from_rgb(240, 240, 240));
                    }
                    ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                        label, FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
                    if ir.clicked() {
                        app.doc.group_ctx = None;
                        match label {
                            "重新命名" => {
                                let nm = app.cfg.doc_groups.iter().find(|g| g.id == gid)
                                    .map(|g| g.name.clone()).unwrap_or_default();
                                app.doc.group_ren = Some((gid, nm));
                            }
                            "上移" => {
                                docbook::group_move(&mut app.cfg, gid, true);
                                app.mark_cfg_dirty();
                            }
                            "下移" => {
                                docbook::group_move(&mut app.cfg, gid, false);
                                app.mark_cfg_dirty();
                            }
                            _ => {
                                docbook::group_delete(&mut app.cfg, gid);
                                if app.doc.active_group == Some(gid) { app.doc.active_group = None; }
                                if app.doc.fav_sel == Some(gid) { app.doc.fav_sel = None; }
                                app.mark_cfg_dirty();
                            }
                        }
                    }
                    ry += 30.0;
                }
            });
        let outside = ui.input(|i| i.pointer.any_pressed())
            && ui.input(|i| i.pointer.interact_pos()).map_or(true, |pos| !menu_box.contains(pos));
        if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.doc.group_ctx = None;
        }
    }
}

/// 文件地址欄：麵包屑段＋磁碟／層級彈窗＋路徑就地編輯（每欄各自一條）。
/// 不移植主頁鈕／重新整理／全螢幕／⋯選單／收藏下拉／＋／badge。
// ── 地址欄右鍵編輯選單（照圖片模式 dialog.rs::addr_ctx_menu）────────────
// 文件模式地址欄沒有右鍵選單＝「功能沒複製過來」的主要缺口。這裡補上
// Windows 檔案總管地址欄那份：複製／剪下／貼上／刪除／全選／開啟剪貼簿中的路徑，
// 麵包屑態另有「複製完整路徑／在檔案總管顯示／重新整理」。只動本欄 addr_edit 草稿，
// 導航走本欄 panes[idx].cur_mut().push_hist，绝不碰圖片模式的 app.addr_*。
fn doc_addr_sel_load(ctx: &egui::Context, resp: &egui::Response) -> Option<(usize, usize)> {
    let st = egui::text_edit::TextEditState::load(ctx, resp.id)?;
    let r = st.cursor.char_range()?;
    let a = r.primary.index.min(r.secondary.index);
    let b = r.primary.index.max(r.secondary.index);
    if b > a { Some((a, b)) } else { None }
}

fn doc_addr_sel_apply(ctx: &egui::Context, resp: &egui::Response, r: (usize, usize)) {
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

fn doc_addr_cut_chars(text: &str, a: usize, b: usize) -> String {
    text.chars().enumerate().filter(|(i, _)| *i < a || *i >= b).map(|(_, c)| c).collect()
}

/// 畫地址欄右鍵選單並處理点击；回傳是否這幀吃了選單上的點擊。
fn doc_addr_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal) -> bool {
    let Some((idx, anchor)) = app.doc.addr_menu else { return false; };
    let editing = app.doc.addr_menu_edit;
    let draft = app.doc.addr_edit.as_ref().filter(|(i, _)| *i == idx).map(|(_, s)| s.clone())
        .unwrap_or_else(|| app.doc.panes[idx].cur_path());
    let sel = app.doc.addr_sel;
    let sel_text: Option<String> = sel.and_then(|(a, b)| {
        if b > a {
            let s: String = draft.chars().skip(a).take(b - a).collect();
            if s.is_empty() { None } else { Some(s) }
        } else { None }
    });
    let has_sel = sel_text.is_some();

    let items: Vec<(&str, bool)> = if editing {
        vec![
            ("復原", false),
            ("剪下", has_sel),
            ("複製", has_sel),
            ("貼上", true),
            ("刪除", has_sel),
            ("全選", true),
            ("開啟剪貼簿中的路徑", app.doc.addr_clip.as_ref().map(|c| Path::new(c).is_dir()).unwrap_or(false)),
        ]
    } else {
        vec![
            ("在檔案總管顯示", true),
            ("複製完整路徑", true),
            ("重新整理（F5）", true),
        ]
    };
    let mw = 176.0f32;
    let mh = 12.0 + items.len() as f32 * 24.0;
    let scr = ctx.screen_rect();
    let mut at = anchor;
    if at.x + mw + 8.0 > scr.max.x { at.x = (anchor.x - mw - 4.0).max(scr.min.x + 4.0); }
    if at.y + mh > scr.max.y { at.y = (anchor.y - mh).max(scr.min.y + 4.0); }
    let mut clk: Option<usize> = None;
    let mut menu_rect = Rect::NOTHING;
    egui::Area::new(egui::Id::new(format!("doc_addr_menu_{}", idx)))
        .order(egui::Order::Tooltip)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::none().fill(Color32::WHITE)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)))
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::same(4.0))
                .show(ui, |ui| {
                    ui.set_width(mw);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                    for (i, (label, enabled)) in items.iter().enumerate() {
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(mw, 24.0), Sense::click());
                        menu_rect = menu_rect.union(rr);
                        let col = if *enabled { p.text } else { p.weak.gamma_multiply(0.5) };
                        if *enabled && resp.hovered() { ui.painter().rect_filled(rr.shrink2(Vec2::new(2.0, 1.0)), 4.0, p.hover); }
                        ui.painter().text(Pos2::new(rr.min.x + 8.0, rr.center().y), Align2::LEFT_CENTER,
                            *label, FontId::proportional(11.5), col);
                        if *enabled && resp.clicked() { clk = Some(i); }
                    }
                });
        });
    let eaten = clk.is_some();
    if let Some(k) = clk {
        match () {
            _ if !editing => {
                match k {
                    0 => { let _ = docbook::open_path(&draft); }
                    1 => { ctx.copy_text(draft.clone()); }
                    _ => { doc_scan_async(app); }
                }
            }
            _ => {
                let (a, b) = sel.unwrap_or((0, 0));
                match k {
                    1 => { if let Some(t) = &sel_text { ctx.copy_text(t.clone()); } }
                    2 => { if let Some(t) = &sel_text { ctx.copy_text(t.clone()); } }
                    3 => {
                        if let Some(t) = ctx.input(|i| i.events.iter().find_map(|e| match e { egui::Event::Paste(s) => Some(s.clone()), _ => None })) {
                            app.doc.addr_clip = Some(t);
                        }
                        if let Some(t) = app.doc.addr_clip.clone() {
                            if let Some(d) = app.doc.addr_edit.as_mut().filter(|(i, _)| *i == idx) {
                                let before = doc_addr_cut_chars(&d.1, a, b);
                                let cut: String = before.chars().take(a).collect();
                                d.1 = format!("{}{}{}", cut, t, doc_addr_cut_chars(&d.1, a, b));
                            }
                        }
                    }
                    4 => {
                        if let Some(d) = app.doc.addr_edit.as_mut().filter(|(i, _)| *i == idx) {
                            d.1 = doc_addr_cut_chars(&d.1, a, b);
                        }
                    }
                    5 => {
                        if let Some(d) = app.doc.addr_edit.as_ref().filter(|(i, _)| *i == idx) {
                            app.doc.addr_sel = Some((0, d.1.chars().count()));
                        }
                    }
                    6 => {
                        if let Some(t) = app.doc.addr_clip.clone() {
                            if Path::new(&t).is_dir() {
                                doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&t);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        app.doc.addr_menu = None;
    }
    let clicked_out = ctx.input(|i| i.pointer.any_click())
        && ctx.input(|i| i.pointer.interact_pos()).map(|q| !menu_rect.expand(4.0).contains(q)).unwrap_or(true);
    if clicked_out && !eaten { app.doc.addr_menu = None; }
    eaten
}

/// 菜單收藏唯一加入口：右鍵「收藏 ▶ → 保存／訂選收藏」寫入 cfg.doc_addr_favs。
/// 地址欄下拉與設定窗都不再新增收藏項；pinned 只影響下拉排序（訂選置頂），不另立資料源。
fn addr_fav_save_from_ctx(app: &mut App, pane: usize, name: &str, pinned: bool) {
    let name = name.trim();
    if name.is_empty() { return; }
    let cur = app.doc.panes[pane.min(1)].cur_path();
    let add_time = app.tick as f64;
    if app.cfg.doc_addr_favs.is_empty() {
        let gid = app.cfg.doc_addr_next;
        app.cfg.doc_addr_next = app.cfg.doc_addr_next.saturating_add(1);
        app.cfg.doc_addr_favs.push(crate::docbook::DocGroup {
            id: gid, name: "菜單收藏".into(), parent: None, order: 0.0, items: Vec::new(), owner: String::new(),
            tint: 0, pinned_rank: 0,
        });
    }
    let group = &mut app.cfg.doc_addr_favs[0];
    // 同名重存＝更新路徑（保存/訂選共用這份，不產生重複）。
    if let Some(old) = group.items.iter_mut().find(|r| crate::docbook::ref_display_name(r) == name) {
        old.path = cur;
        old.added = add_time;
    } else {
        let id = app.cfg.doc_addr_next;
        app.cfg.doc_addr_next = app.cfg.doc_addr_next.saturating_add(1);
        let mut r = crate::docbook::DocRef {
            path: cur, added: add_time, no_container: true, name: name.to_string(),
            tint: 0, parent: None, id, items: Vec::new(), source_url: String::new(),
        };
        if pinned { r.added = add_time + 1.0; } // 訂選投影置頂：沿用 added 排序，不新增欄位。
        group.items.push(r);
    }
    if app.doc.addr_fav_auto_sort {
        group.items.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    }
    app.mark_cfg_dirty();
    app.save_cfg();
    app.doc.msg = Some((format!("已{}收藏「{}」", if pinned { "訂選" } else { "保存" }, name), app.tick as f64));
}

/// 地址欄「▼」下拉：常用位置＋磁碟＋回收站＋「收藏欄 ▶」飛出視圖。
/// 導航型：點路徑項跳**本欄**（doc_leave_fav＋push_hist），绝不碰縮圖瀏覽區／多欄瀏覽器。
/// 「收藏欄 ▶」唯一資料源＝cfg.doc_addr_favs（第三份隔離收藏），
/// 與 Ribbon 的 cfg.doc_groups、主頁的 cfg.doc_home_favs 三者互不讀寫。
fn doc_addr_dd_menu(ctx: &egui::Context, app: &mut App, p: &Pal, idx: usize,
                    ax: f32, ay: f32, bar: Rect) {
    enum Row { Head(String), Item(String, String, bool), Sep, Fav }
    let mut rows: Vec<Row> = Vec::new();
    rows.push(Row::Head("常用位置".into()));
    // 只收實際存在的系統資料夾（與多欄瀏覽器根欄同一批 dirs 來源）。
    for (label, d) in [
        ("桌面", dirs::desktop_dir()), ("主文件夾", dirs::home_dir()),
        ("下載", dirs::download_dir()), ("文件", dirs::document_dir()),
        ("圖片", dirs::picture_dir()), ("音樂", dirs::audio_dir()),
        ("視頻", dirs::video_dir()),
    ] {
        if let Some(pb) = d {
            if pb.is_dir() { rows.push(Row::Item(label.into(), pb.to_string_lossy().into_owned(), false)); }
        }
    }
    rows.push(Row::Head("此電腦".into()));
    for d in doc_detect_drives() {
        let label = format!("本機磁碟 ({})", d.trim_end_matches('\\'));
        rows.push(Row::Item(label, d, false));
    }
    rows.push(Row::Sep);
    // 回收站是虛擬路徑：只能用 shell: 交給系統總管，不能 push_hist 進本欄。
    rows.push(Row::Item("回收站".into(), "shell:RecycleBinFolder".into(), true));
    rows.push(Row::Sep);
    rows.push(Row::Fav);

    let rh = 24.0f32;
    let row_h = |r: &Row| match r { Row::Head(_) => 20.0, Row::Sep => 9.0, _ => rh };
    let natural: f32 = rows.iter().map(row_h).sum::<f32>() + 8.0;
    let mw = 224.0f32;
    let screen = ctx.screen_rect();
    let mxx = ax.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let avail = (screen.max.y - ay - 12.0).max(80.0);
    let mh = natural.min(avail);
    let myy = ay.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let max_off = (natural - mh).max(0.0);
    let mut off = app.doc.addr_dd_scroll.clamp(0.0, max_off);
    let hover = ctx.input(|i| i.pointer.hover_pos())
        .map(|q| q.x >= mxx && q.x <= mxx + mw && q.y >= myy && q.y <= myy + mh).unwrap_or(false);
    if hover {
        let wheel = ctx.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
        if wheel.abs() > 0.1 { off = (off - wheel.signum() * rh).clamp(0.0, max_off); }
    }
    app.doc.addr_dd_scroll = off;

    // 收藏欄飛出資料：唯讀隔離的第三份，與 ribbon／主頁完全無關。
    let fav_groups: Vec<(String, Vec<(String, String)>)> = app.cfg.doc_addr_favs.iter().map(|g| {
        (g.name.clone(), g.items.iter().filter(|r| !r.path.is_empty())
            .map(|r| (crate::docbook::ref_display_name(r), r.path.clone())).collect())
    }).collect();

    let mut go: Option<(String, bool)> = None;
    let mut fav_click: Option<String> = None;
    let mut fav_y = myy;
    let shown = egui::Area::new(egui::Id::new(format!("doc_addr_dd_{}", idx)))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(mxx, myy))
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(Pos2::new(mxx, myy), Vec2::new(mw, mh));
            let clip = ui.clip_rect().intersect(rect);
            ui.painter().rect_filled(rect, 6.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(208, 208, 208)));
            ui.set_clip_rect(clip);
            let cp = ui.painter().with_clip_rect(clip);
            let mut y = myy + 4.0 - off;
            for row in &rows {
                let h = row_h(row);
                let r = Rect::from_min_size(Pos2::new(mxx + 3.0, y), Vec2::new(mw - 6.0, h));
                match row {
                    Row::Head(s) => {
                        cp.text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
                            crate::opencc::to_traditional(s), FontId::proportional(10.5), p.weak);
                    }
                    Row::Sep => {
                        cp.line_segment([Pos2::new(r.min.x + 8.0, r.center().y), Pos2::new(r.max.x - 8.0, r.center().y)],
                            Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                    }
                    Row::Item(label, path, external) => {
                        let resp = ui.interact(r, egui::Id::new(("doc_addr_dd_item", idx, label.as_str())), Sense::click());
                        if resp.hovered() { cp.rect_filled(r, 4.0, p.hover); }
                        if *external {
                            cp.text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
                                "♲", FontId::proportional(12.0), p.accent);
                        } else {
                            crate::dcui::paint(&cp,
                                Rect::from_min_size(Pos2::new(r.min.x + 5.0, r.center().y - 7.0), Vec2::splat(14.0)),
                                crate::dcui::Icon::Folder, p.accent, false);
                        }
                        cp.text(Pos2::new(r.min.x + 26.0, r.center().y), Align2::LEFT_CENTER,
                            crate::opencc::to_traditional(label), FontId::proportional(12.0), p.text);
                        if resp.clicked() { go = Some((path.clone(), *external)); }
                    }
                    Row::Fav => {
                        fav_y = y;
                        let resp = ui.interact(r, egui::Id::new(("doc_addr_dd_favrow", idx)), Sense::hover());
                        if resp.hovered() || app.doc.addr_dd_fav_open { cp.rect_filled(r, 4.0, p.hover); }
                        cp.text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
                            "菜單收藏", FontId::proportional(12.0), p.text);
                        cp.text(Pos2::new(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER,
                            "▶", FontId::proportional(10.0), p.weak);
                        if resp.hovered() { app.doc.addr_dd_fav_open = true; }
                    }
                }
                y += h;
            }
        });

    // 「收藏欄 ▶」飛出子層：與主選單同構的层级視圖，點路徑跳本欄。
    let mut fly_rect = Rect::NOTHING;
    if app.doc.addr_dd_fav_open {
        let fw = 198.0f32;
        let mut frows: Vec<(bool, String, Option<String>)> = Vec::new();
        for (gname, items) in &fav_groups {
            frows.push((true, gname.clone(), None));
            for (label, path) in items { frows.push((false, label.clone(), Some(path.clone()))); }
        }
        let fh = (frows.len() as f32 * 23.0 + 8.0)
            .min((screen.max.y - (fav_y - 4.0) - 8.0).max(80.0));
        let fx = (mxx + mw + 4.0).min(screen.max.x - fw - 8.0).max(screen.min.x + 8.0);
        let fy = (fav_y - 4.0).min(screen.max.y - fh - 8.0).max(screen.min.y + 8.0);
        fly_rect = Rect::from_min_size(Pos2::new(fx, fy), Vec2::new(fw, fh));
        let shown_f = egui::Area::new(egui::Id::new(format!("doc_addr_dd_fav_{}", idx)))
            .order(egui::Order::Tooltip)
            .fixed_pos(fly_rect.min)
            .show(ctx, |ui| {
                let clip = ui.clip_rect().intersect(fly_rect);
                ui.painter().rect_filled(fly_rect, 6.0, Color32::from_rgb(252, 252, 252));
                ui.painter().rect_stroke(fly_rect, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(208, 208, 208)));
                ui.set_clip_rect(clip);
                let cp = ui.painter().with_clip_rect(clip);
                let mut y = fy + 4.0;
                for (k, (head, label, path)) in frows.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(fx + 3.0, y), Vec2::new(fw - 6.0, 23.0));
                    if *head {
                        cp.text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
                            crate::opencc::to_traditional(label), FontId::proportional(10.5), p.weak);
                    } else if let Some(path) = path {
                        let resp = ui.interact(r, egui::Id::new(("doc_addr_dd_favitem", idx, k)), Sense::click());
                        if resp.hovered() { cp.rect_filled(r, 4.0, p.hover); }
                        crate::dcui::paint(&cp,
                            Rect::from_min_size(Pos2::new(r.min.x + 5.0, r.center().y - 7.0), Vec2::splat(14.0)),
                            crate::dcui::Icon::Folder, p.accent, false);
                        cp.text(Pos2::new(r.min.x + 25.0, r.center().y), Align2::LEFT_CENTER,
                            crate::opencc::to_traditional(label), FontId::proportional(11.5), p.text);
                        if resp.clicked() { fav_click = Some(path.clone()); }
                    } else {
                        // 加入口已撤：菜單收藏只能由右鍵選單寫入。
                    }
                    y += 23.0;
                }
            });
        // 滑鼠飛出主列的「收藏欄」與子層外 → 收起飛出（主選單仍保留）。
        let fav_row = Rect::from_min_size(Pos2::new(mxx + 3.0, fav_y), Vec2::new(mw - 6.0, rh));
        let hp = ctx.input(|i| i.pointer.hover_pos());
        let keep = hp.map(|q| fav_row.contains(q) || shown_f.response.rect.contains(q)).unwrap_or(false);
        if !keep { app.doc.addr_dd_fav_open = false; }
    }

    let menu_rect = shown.response.rect.union(fly_rect).expand(3.0);
    if let Some((path, external)) = go {
        app.doc.addr_dd = None;
        app.doc.addr_dd_fav_open = false;
        if external {
            docbook::open_path(&path);
        } else if Path::new(&path).is_dir() {
            doc_leave_fav(app);
            app.doc.panes[idx].cur_mut().push_hist(&path);
        }
    } else if let Some(path) = fav_click {
        app.doc.addr_dd = None;
        app.doc.addr_dd_fav_open = false;
        if Path::new(&path).is_dir() {
            doc_leave_fav(app);
            app.doc.panes[idx].cur_mut().push_hist(&path);
        }
    } else {
        let clicked = ctx.input(|i| i.pointer.any_click());
        let pos = ctx.input(|i| i.pointer.interact_pos());
        let in_bar = pos.map(|q| bar.expand(2.0).contains(q)).unwrap_or(false);
        if clicked && !in_bar && pos.map(|q| !menu_rect.contains(q)).unwrap_or(true) {
            app.doc.addr_dd = None;
            app.doc.addr_dd_fav_open = false;
        }
    }
}

fn doc_addr_bar(ui: &mut Ui, app: &mut App, p: &Pal, idx: usize, bar: Rect, view: Rect, ink: Color32) {
    // 地址欄已鋪成該欄色：飽和底用白字、淡底用深字；尾段再淡一階。
    let tail_ink = ink.gamma_multiply(0.78);
    let cur = app.doc.panes[idx].cur_path();
    // 功能葉沒有磁碟路徑，地址欄只顯示功能名，不進面包屑拆分。
    if let Some(k) = cur.strip_prefix("__fn|") {
        ui.painter().text(view.min + Vec2::new(6.0, view.height() * 0.5), Align2::LEFT_CENTER,
            format!("功能葉：{}", doc_ribbon_label(k)), FontId::proportional(11.0), ink);
        return;
    }

    // ── 就地編輯模式 ──────────────────────────────────────────────────
    let editing = app.doc.addr_edit.as_ref().map(|(i, _)| *i);
    if let Some(eidx) = editing {
        if eidx == idx {
            // 照圖片模式：進入編輯先全選，直接打字就取代整條路徑。
            let draft0 = app.doc.addr_edit.as_ref().unwrap().1.clone();
            let resp = {
                // 就地編輯框也在實色地址欄上：字色跟飽和/淡底反相，不留深字壓深底。
                let prev_ink = ui.visuals().widgets.inactive.fg_stroke.color;
                ui.style_mut().visuals.widgets.inactive.fg_stroke.color = ink;
                let draft = &mut app.doc.addr_edit.as_mut().unwrap().1;
                let r = ui.put(view, egui::TextEdit::singleline(draft)
                    .frame(false).desired_width(view.width()).font(FontId::proportional(11.0)));
                ui.style_mut().visuals.widgets.inactive.fg_stroke.color = prev_ink;
                r
            };
            if app.doc.addr_focus {
                resp.request_focus();
                let n = draft0.chars().count();
                if let Some(mut st) = egui::text_edit::TextEditState::load(ui.ctx(), resp.id) {
                    use egui::text::{CCursor, CCursorRange};
                    st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(n))));
                    st.store(ui.ctx(), resp.id);
                }
                app.doc.addr_focus = false;
            }
            // 候選清單：照圖片模式 dialog.rs::address_bar —— 基底目錄下同名開頭的資料夾（最多 6 列）。
            let typed = app.doc.addr_edit.as_ref().unwrap().1.trim().to_string();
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
                let list_w = view.width().min(320.0).max(180.0);
                egui::Area::new(egui::Id::new(format!("doc_addr_cand_{}", idx)))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(Pos2::new(view.min.x, view.max.y + 4.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::none().fill(Color32::WHITE)
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)))
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::same(4.0))
                            .show(ui, |ui| {
                                ui.set_width(list_w);
                                for (i, nm) in cands.iter().enumerate() {
                                    let (rr, _) = ui.allocate_exact_size(Vec2::new(list_w - 8.0, 25.0), Sense::click());
                                    let ir = ui.interact(rr, egui::Id::new(("doc_addr_cand", idx, i)), Sense::click());
                                    if ir.hovered() { ui.painter().rect_filled(rr, 5.0, p.hover); }
                                    let shown = crate::opencc::to_traditional(nm);
                                    ui.painter().text(Pos2::new(rr.min.x + 6.0, rr.center().y), Align2::LEFT_CENTER,
                                        shown, FontId::proportional(10.5), p.text);
                                    if ir.clicked() {
                                        let mut np = base.clone();
                                        if tp.is_dir() && tp.file_name().map(|x| x.to_string_lossy().to_string()) == Some(nm.clone()) {
                                            np = tp.to_path_buf();
                                        } else { np.push(nm); }
                                        app.doc.addr_edit.as_mut().unwrap().1 = np.display().to_string();
                                        app.doc.addr_focus = true;
                                    }
                                }
                            });
                    });
            }
            // 選取範圍快取：右鍵當幀 egui 會清掉反白，先記住才能複製／剪下。
            if let Some(r) = doc_addr_sel_load(ui.ctx(), &resp) {
                app.doc.addr_sel_cache = Some(r);
            } else if ui.input(|i| i.pointer.primary_pressed()) {
                app.doc.addr_sel_cache = None;
            }
            // 編輯態右鍵：TextEdit 會吃掉右鍵，這裡自己接一次開選單（照圖片模式）。
            if ui.input(|i| i.pointer.secondary_clicked()) {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    if view.contains(pos) {
                        doc_close_all_ctx(app);
                        app.doc.addr_sel = app.doc.addr_sel_cache.or_else(|| doc_addr_sel_load(ui.ctx(), &resp));
                        app.doc.addr_menu = Some((idx, pos));
                        app.doc.addr_menu_edit = true;
                    }
                }
            }
            // 選單開著時把選取反白釘回去，不然 TextEdit 一掉焦點複製就拿到空。
            if app.doc.addr_menu.is_some() {
                if let Some(r) = app.doc.addr_sel { doc_addr_sel_apply(ui.ctx(), &resp, r); }
                resp.request_focus();
            }
            // 右鍵選單：這個函式自己畫（egui 額外 Area），點選單不算「點框外」。
            if app.doc.addr_menu.is_some() {
                doc_addr_ctx_menu(ui.ctx(), app, p);
                return;
            }
            // Enter 跳轉（含 lost_focus 當幀的 Enter）；Esc 取消；點框外取消。
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter))
                || resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter {
                let d = app.doc.addr_edit.as_ref().unwrap().1.trim().to_string();
                if !d.is_empty() && std::path::Path::new(&d).is_dir() {
                    doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&d);
                }
                app.doc.addr_edit = None;
            } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.doc.addr_edit = None;
            } else if ui.input(|i| i.pointer.any_pressed()) {
                let inside = ui.input(|i| i.pointer.interact_pos()).map_or(false, |pos| view.contains(pos));
                if !inside { app.doc.addr_edit = None; }
            }
            return;
        }
    }

    // ── 拆解麵包屑段（照圖片模式 dialog.rs::address_bar）────────────────
    let mut segs: Vec<(String, PathBuf)> = vec![];
    {
        let mut cur_buf = PathBuf::new();
        for comp in std::path::Path::new(&cur).components() {
            match comp {
                std::path::Component::Prefix(pre) => {
                    cur_buf.push(pre.as_os_str());
                    segs.push((pre.as_os_str().to_string_lossy().trim_end_matches('\\').to_string(), cur_buf.clone()));
                }
                std::path::Component::RootDir => {
                    if cur_buf.as_os_str().is_empty() {
                        cur_buf.push("/");
                        segs.push(("/".into(), cur_buf.clone()));
                    } else {
                        cur_buf.push("\\");
                        if let Some(l) = segs.last_mut() {
                            let code = l.0.trim_end_matches('\\').to_string();
                            l.0 = format!("本機磁碟 ({})", code);
                            l.1 = cur_buf.clone();
                        }
                    }
                }
                std::path::Component::Normal(n) => {
                    cur_buf.push(n);
                    segs.push((crate::opencc::to_traditional(&n.to_string_lossy()), cur_buf.clone()));
                }
                _ => {}
            }
        }
        if segs.is_empty() { segs.push(("此電腦".into(), PathBuf::new())); }
    }

    // 「剛才的位置」灰尾巴：照圖片模式讀本欄標籤歷史的下一筆（XYplorer crumb_next）。
    let mut tail: Vec<(String, PathBuf)> = vec![];
    {
        let tab = app.doc.panes[idx].cur();
        if let Some(nxt) = tab.hist.get(tab.hist_pos + 1) {
            let nxt_p = PathBuf::from(nxt);
            if nxt_p != PathBuf::from(&cur) && nxt_p.starts_with(Path::new(&cur)) {
                let mut buf = PathBuf::from(&cur);
                if let Ok(rel) = nxt_p.strip_prefix(Path::new(&cur)) {
                    for c in rel.components() {
                        buf.push(c.as_os_str());
                        tail.push((crate::opencc::to_traditional(&c.as_os_str().to_string_lossy()), buf.clone()));
                    }
                }
            }
        }
    }

    // 長路徑：整條以滾輪橫移保留全長，不做省略裁切（圖片模式同款）。
    let font = FontId::proportional(11.0);
    let tail_font = FontId::proportional(11.0);
    let seg_w: Vec<f32> = segs.iter()
        .map(|(l, _)| ui.painter().layout_no_wrap(l.clone(), font.clone(), ink).size().x + 6.0).collect();
    let tail_w: Vec<f32> = tail.iter()
        .map(|(l, _)| ui.painter().layout_no_wrap(l.clone(), tail_font.clone(), tail_ink).size().x + 6.0).collect();
    let natural: f32 = seg_w.iter().sum::<f32>() + 16.0 * segs.len() as f32
        + 4.0 * segs.len().saturating_sub(1) as f32
        + tail_w.iter().sum::<f32>() + 12.0 * tail.len() as f32
        + 4.0 * tail.len().saturating_sub(1) as f32;
    let max_off = (natural - view.width()).max(0.0);
    let off_id = egui::Id::new(format!("doc_addr_crumb_off_{}", idx));
    let mut crumb_off = ui.ctx().data(|d| d.get_temp::<f32>(off_id)).unwrap_or(0.0);
    let wheel = ui.input(|i| i.raw_scroll_delta.x + i.raw_scroll_delta.y);
    let hover_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::new(-1.0, -1.0));
    if view.contains(hover_pos) && wheel.abs() > 0.1 {
        crumb_off = (crumb_off - wheel * 24.0).clamp(0.0, max_off);
    } else {
        crumb_off = crumb_off.clamp(0.0, max_off);
    }
    if max_off <= 0.0 { crumb_off = 0.0; }
    ui.ctx().data_mut(|d| d.insert_temp(off_id, crumb_off));

    let old_clip = ui.clip_rect();
    ui.set_clip_rect(view);
    let cp = ui.painter().with_clip_rect(view);
    let mut x = view.min.x - crumb_off;
    let mut chev_consumed = false;
    let mut seg_consumed = false;
    // 背景整條先註冊（下層），麵包屑段與箭頭後註冊在上層，才不會被背景搶走點擊。
    let bar_resp = ui.interact(view, egui::Id::new(format!("doc_addr_bar_{}", idx)), Sense::click());
    for (i, (label, path)) in segs.iter().enumerate() {
        // 前置標記：第一段原本畫「▶」彈磁碟列表，但左端「▼」下拉已含常用位置＋磁碟＋回收站＋菜單收藏，
        // 兩個入口功能重複；照作者定案合成一個，第一段不再畫三角，只保留其餘段的「>」層級彈窗。
        let cr = Rect::from_min_size(Pos2::new(x, bar.center().y - 11.0), Vec2::new(16.0, 22.0));
        let cr_visible = cr.intersect(view).is_positive() && i > 0;
        let base = if i == 0 { String::new() } else { segs[i - 1].1.display().to_string() };
        let open_here = matches!(&app.doc.addr_pop, Some((pid, b, _, _)) if *pid == idx && *b == base);
        let hov = cr_visible && ui.rect_contains_pointer(cr);
        let mcol = if hov { Color32::WHITE } else { tail_ink };
        if cr_visible {
            if open_here { cp.rect_filled(cr, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 40)); }
            let c = Pos2::new(x + 6.0, bar.center().y);
            cp.text(c, Align2::CENTER_CENTER, ">", FontId::proportional(12.0), mcol);
            let chev = ui.interact(cr, egui::Id::new(("doc_addr_chev", idx, i)), Sense::click());
            if chev.clicked() {
                app.doc.addr_pop = if open_here { None } else { Some((idx, base, cr.min.x, bar.max.y + 4.0)) };
                chev_consumed = true;
            }
        }
        // 第一段已無三角，不再留白；其餘段仍要給「>」三角讓位。
        if i > 0 { x += 16.0; }

        let gal = ui.painter().layout_no_wrap(label.clone(), font.clone(), ink);
        let r = Rect::from_min_size(Pos2::new(x, bar.center().y - 11.0), Vec2::new(gal.size().x + 6.0, 22.0));
        // 麵包屑段＝拖放落點：拖到這一段＝移動／複製到該路徑。
        if !path.as_os_str().is_empty() {
            app.doc.box_targets.push((format!("__doccrumb|{}", path.display()),
                [r.min.x, r.min.y, r.width(), r.height()]));
        }
        if r.intersect(view).is_positive() {
            if i == segs.len() - 1 { cp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42)); }
            if ui.rect_contains_pointer(r) { cp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 32)); }
            cp.text(Pos2::new(r.min.x + 3.0, bar.center().y), Align2::LEFT_CENTER,
                label.clone(), font.clone(), ink);
            let seg_resp = ui.interact(r, egui::Id::new(("doc_addr_seg", idx, i)), Sense::click());
            let seg_clicked = seg_resp.clicked();
            seg_resp.on_hover_text(RichText::new(path.display().to_string()).size(11.0));
            if seg_clicked {
                let np = path.display().to_string();
                if !np.is_empty() { doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&np); }
                app.doc.addr_pop = None;
                seg_consumed = true;
            }
        }
        x += gal.size().x + 6.0 + 4.0;
    }

    for (i, (label, path)) in tail.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(x, bar.center().y - 11.0), Vec2::new(12.0, 22.0));
        if cr.intersect(view).is_positive() {
            let hov = ui.rect_contains_pointer(cr);
            cp.text(Pos2::new(x + 6.0, bar.center().y), Align2::CENTER_CENTER, ">",
                FontId::proportional(12.0), tail_ink.gamma_multiply(if hov { 0.9 } else { 0.5 }));
        }
        x += 12.0;
        let gal = ui.painter().layout_no_wrap(label.clone(), tail_font.clone(), tail_ink);
        let r = Rect::from_min_size(Pos2::new(x, bar.center().y - 11.0), Vec2::new(gal.size().x + 6.0, 22.0));
        app.doc.box_targets.push((format!("__doccrumb|{}", path.display()),
            [r.min.x, r.min.y, r.width(), r.height()]));
        if r.intersect(view).is_positive() {
            if ui.rect_contains_pointer(r) { cp.rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 32)); }
            cp.text(Pos2::new(r.min.x + 3.0, bar.center().y), Align2::LEFT_CENTER,
                label.clone(), tail_font.clone(), tail_ink.gamma_multiply(0.85));
            let tr = ui.interact(r, egui::Id::new(("doc_addr_next", idx, i)), Sense::click());
            let tail_clicked = tr.clicked();
            tr.on_hover_text(RichText::new(format!("{}（剛才的位置）", path.display())).size(11.0));
            if tail_clicked {
                doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&path.display().to_string());
                app.doc.addr_pop = None;
                seg_consumed = true;
            }
        }
        x += gal.size().x + 6.0 + 4.0;
    }

    // 點麵包屑空白處進入就地編輯（段／箭頭已吃掉的點擊不進編輯）。
    if bar_resp.clicked() && !chev_consumed && !seg_consumed {
        app.doc.addr_edit = Some((idx, cur.clone()));
        app.doc.addr_focus = true;
        app.doc.addr_pop = None;
        app.doc.addr_dd = None;
        app.doc.addr_dd_fav_open = false;
    }
    // 麵包屑態右鍵：開路徑選單（複製完整路徑／在檔案總管顯示／重新整理）。
    if ui.input(|i| i.pointer.secondary_clicked()) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if bar.contains(pos) || view.contains(pos) {
                doc_close_all_ctx(app);
                app.doc.addr_menu = Some((idx, pos));
                app.doc.addr_menu_edit = false;
            }
        }
    }
    ui.set_clip_rect(old_clip);

    // 非編輯態右鍵選單統一處理（在還原 clip 後、彈窗之前）。
    if app.doc.addr_menu.is_some() {
        doc_addr_ctx_menu(ui.ctx(), app, p);
    }

    // ── 層級／磁碟彈窗：照圖片模式 3 秒快取＋共 N 個資料夾＋捲動清單 ────
    if let Some((pid, base, ax, ay)) = app.doc.addr_pop.clone() {
        if pid == idx {
            let now = ui.input(|i| i.time);
            let cache_id = egui::Id::new(format!("doc_addr_subdirs_{}", base));
            let cached = ui.ctx().data(|d| d.get_temp::<(f64, Vec<PathBuf>)>(cache_id));
            let entries: Vec<PathBuf> = match cached {
                Some((t, v)) if now - t < 3.0 => v,
                _ => {
                    let mut v: Vec<PathBuf> = Vec::new();
                    if base.is_empty() {
                        v = doc_detect_drives().into_iter().map(PathBuf::from).collect();
                    } else if let Ok(rd) = std::fs::read_dir(&base) {
                        for e in rd.flatten() {
                            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { v.push(e.path()); }
                        }
                    }
                    v.sort();
                    ui.ctx().data_mut(|d| d.insert_temp(cache_id, (now, v.clone())));
                    v
                }
            };
            let mut subs: Vec<(String, PathBuf)> = entries.into_iter().take(1000)
                .map(|pth| {
                    let nm = pth.file_name().map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| pth.display().to_string());
                    (crate::opencc::to_traditional(&nm), pth)
                }).collect();
            subs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

            let menu_w = 240.0f32;
            let rows = subs.len().min(14) as f32;
            let menu_h = (54.0 + rows * 23.0).min(380.0);
            let screen = ui.ctx().screen_rect();
            let mxx = ax.min(screen.max.x - menu_w - 8.0).max(screen.min.x + 8.0);
            let myy = ay.min(screen.max.y - menu_h - 8.0).max(screen.min.y + 8.0);

            let mut head = if base.is_empty() { "此電腦".to_string() } else { base.clone() };
            let menu_font = FontId::proportional(11.0);
            while ui.painter().layout_no_wrap(head.clone(), menu_font.clone(), p.weak).size().x > 222.0
                && head.chars().count() > 1 { head.pop(); }

            let shown = egui::Area::new(egui::Id::new(format!("doc_addr_pop_{}", idx)))
                .order(egui::Order::Tooltip)
                .fixed_pos(Pos2::new(mxx, myy))
                .show(ui.ctx(), |ui| {
                    let mut go: Option<PathBuf> = None;
                    egui::Frame::none().fill(Color32::WHITE)
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(4.0))
                        .show(ui, |ui| {
                            ui.set_width(menu_w - 8.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(crate::opencc::to_traditional(&head)).size(11.0).color(p.weak));
                            ui.label(RichText::new(if subs.is_empty() {
                                "（這一層沒有子資料夾）".to_string()
                            } else { format!("共 {} 個資料夾", subs.len()) })
                                .size(11.0).color(p.weak));
                            if !subs.is_empty() {
                                let (lr, _) = ui.allocate_exact_size(Vec2::new(menu_w - 12.0, 1.0), Sense::hover());
                                ui.painter().rect_filled(lr, 0.0, Color32::from_rgb(226, 226, 226));
                            }
                            egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (nm, pth) in subs.iter() {
                                        let (r, resp) = ui.allocate_exact_size(Vec2::new(menu_w - 12.0, 23.0), Sense::click());
                                        if resp.hovered() { ui.painter().rect_filled(r, 4.0, p.hover); }
                                        crate::dcui::paint(ui.painter(),
                                            Rect::from_min_size(Pos2::new(r.min.x + 4.0, r.center().y - 7.0), Vec2::splat(14.0)),
                                            crate::dcui::Icon::Folder, p.accent, false);
                                        let mut label = nm.clone();
                                        while ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), p.text).size().x > 190.0
                                            && label.chars().count() > 1 { label.pop(); }
                                        ui.painter().text(Pos2::new(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER,
                                            label, FontId::proportional(12.0), p.text);
                                        if resp.clicked() { go = Some(pth.clone()); }
                                    }
                                });
                        });
                    go
                });
            if let Some(pth) = shown.inner {
                app.doc.addr_pop = None;
                doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&pth.display().to_string());
            } else {
                let menu_rect = shown.response.rect.expand(3.0);
                let clicked = ui.input(|i| i.pointer.any_click());
                let pos = ui.input(|i| i.pointer.interact_pos());
                let in_bar = pos.map(|q| bar.expand(2.0).contains(q)).unwrap_or(false);
                if clicked && !in_bar && pos.map(|q| !menu_rect.contains(q)).unwrap_or(true) {
                    app.doc.addr_pop = None;
                }
            }
        }
    }

    // ── 地址欄「▼」下拉選單：常用位置＋磁碟＋收藏欄（隔離投影） ──────────
    if let Some((pid, ax, ay)) = app.doc.addr_dd {
        if pid == idx {
            doc_addr_dd_menu(ui.ctx(), app, p, idx, ax, ay, bar);
        }
    }
}

/// 目前這一欄所在資料夾的視圖快照（含多列排序／列寬／分組／折疊）。
fn doc_view_snapshot(app: &App) -> (String, String, bool, Vec<docbook::DocSortRule>, Vec<f32>, String, Vec<String>) {
    (app.doc.view.clone(), app.doc.sort_key.clone(), app.doc.sort_desc,
     app.doc.sort_rules.clone(), app.doc.col_widths.clone(),
     app.doc.group_by.clone(), app.doc.collapsed_groups.clone())
}

fn doc_view_save_to(app: &mut App, dir: &str, snap: &(String, String, bool, Vec<docbook::DocSortRule>, Vec<f32>, String, Vec<String>)) {
    if dir.is_empty() { return; }
    app.doc_view_state_save(Path::new(dir), &snap.0, &snap.1, snap.2, &snap.3, &snap.4, &snap.5, &snap.6);
}

/// 表頭改了排序／列寬／分組當下就落記憶，不必等離開資料夾。
fn doc_save_view_now(app: &mut App, idx: usize) {
    let snap = doc_view_snapshot(app);
    let dir = app.doc.panes[idx].cur_path();
    doc_view_save_to(app, &dir, &snap);
}

/// 進出資料夾時切換視圖：先存舊資料夾，再還原新資料夾；只寫 doc_view 欄。
fn doc_sync_folder_view(app: &mut App, idx: usize) {
    while app.doc.doc_view_dir.len() <= idx { app.doc.doc_view_dir.push(String::new()); }
    let dir = app.doc.panes[idx].cur_path();
    let old = app.doc.doc_view_dir[idx].clone();
    if old == dir { return; }
    let snap = doc_view_snapshot(app);
    doc_view_save_to(app, &old, &snap);
    app.doc_view_state_apply(Path::new(&dir));
    app.doc.doc_view_dir[idx] = dir;
}

/// 有以上就是「浮在上層」的彈層：這類點擊不拿來切作用欄，
/// 否則點右鍵選單／下拉的字，會把游標壓到的另一欄誤當作用欄。
fn doc_popup_overlay_open(app: &App) -> bool {
    let d = &app.doc;
    d.doc_ctx_open
        || d.tab_ctx_open
        || d.addr_dd.is_some()
        || d.addr_pop.is_some()
        || d.addr_menu.is_some()
        || d.addr_fav_ctx.is_some()
        || d.group_menu.is_some()
        || d.group_ctx.is_some()
        || d.fav_item_ctx.is_some()
        || d.doc_box_menu.is_some()
        || d.home_bg_menu.is_some()
        || d.home_fav_ctx.is_some()
        || d.box_drop_menu.is_some()
        || d.session_tile_menu.is_some()
        || d.delete_confirm.is_some()
        || d.zip_panel_open
        || d.search_open
        || d.ren_open
        || d.hotdir_open
        || d.hash_open
        || d.diff_open
        || d.dup_open
        || d.hist_open
        || d.session_import_open
}

fn doc_pane(ui: &mut Ui, app: &mut App, p: &Pal, idx: usize, rect: Rect, list: &[DocEntry]) {
    doc_sync_folder_view(app, idx);
    // 本欄的資料夾行落點每幀重註冊；換欄／換目錄後不留上一幀的舊矩形。
    app.doc.doc_row_targets.retain(|(_, _, pane)| *pane != idx);

    // 作用欄切換：egui 的 interact 是「後畫的控件優先」。
    // 整欄 pane_hit 先註冊，後面的分頁／列／按鈕會把點擊吃掉，
    // 結果點另一欄的檔案或標籤時 active_pane 不改，暖冷色就永遠不對調。
    // 改在按下幀用座標認欄：欄內任何操作都先切到那一欄。
    let q_press = ui.ctx().input(|i| {
        if i.pointer.primary_down() { i.pointer.press_origin() } else { None }
    });
    if let Some(q) = q_press {
        if rect.contains(q) && !doc_popup_overlay_open(app) && app.doc.active_pane != idx {
            app.doc.active_pane = idx;
        }
    }
    let active = app.doc.active_pane == idx;
    // 從主功能區拖來的葉：path 用 __fn|<key> 標記，只畫一張副本說明卡。
    let fn_key = app.doc.panes[idx].cur_path().strip_prefix("__fn|").map(|s| s.to_string());
    // 收藏分頁沿用全域參照清單；其餘分頁各欄獨立瀏覽自己目前資料夾的直接內容。
    let mut pane_list: Vec<DocEntry> = if fn_key.is_some() {
        Vec::new()
    } else if doc_fav_filter_active(app) {
        list.to_vec()
    } else {
        let mut l = docbook::list_dir(
            &app.doc.panes[idx].cur_path(),
            &app.cfg.ignore_dirs,
            app.tick as f64,
        );
        let q = app.doc.search.trim().to_lowercase();
        if !q.is_empty() {
            l.retain(|d| d.name.to_lowercase().contains(&q));
        }
        // 多列排序：Details 表頭 Shift+點可追加次要鍵；空規則時沿用功能區單鍵。
        // doc_cmp_entries 已把「資料夾在前、再按自然名」當作最後一條決定性規則。
        let rules = app.doc.sort_rules.clone();
        let fallback = if rules.is_empty() { app.doc.sort_key.clone() } else { String::new() };
        let desc = app.doc.sort_desc;
        l.sort_by(|a, b| docbook::doc_cmp_entries(a, b, &rules, &fallback, desc));
        if !app.doc.group_by.is_empty() {
            let by = app.doc.group_by.clone();
            l.sort_by(|a, b| doc_group_of(a, &by).cmp(&doc_group_of(b, &by)));
        }
        l
    };
    // 图片模式移植的三視圖（自適應／網格／瀑布流）只給圖片與影片：其餘文件與資料夾一律不顯示。
    if matches!(app.doc.view.as_str(), "fit" | "grid" | "mason") {
        pane_list.retain(|d| {
            if d.is_dir { return false; }
            let ext = Path::new(&d.path)
                .extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            crate::model::is_img_ext(&ext) || crate::vidthumb::is_video_ext(&ext)
        });
    }
    // 分組折疊只作用在清單／詳細兩視圖；其它視圖照舊平鋪，不為分組改排版。
    let grouping = matches!(app.doc.view.as_str(), "list" | "details") && !app.doc.group_by.is_empty();
    let render_rows: Vec<DocListRow> = if grouping {
        doc_build_group_rows(&pane_list, &app.doc.group_by, &app.doc.collapsed_groups)
    } else {
        pane_list.iter().cloned().map(DocListRow::Item).collect()
    };
    // 效果圖定案：左暖棕、右藍，色相跟欄不跟激活；激活 saturated、未激活 lifts。
    let pane_c = doc_pane_color(idx, active);
    let pa = ui.painter();
    // 窗內內容背景維持原樣；色只表現在標籤／地址欄／外框裝飾。
    pa.rect_filled(rect, 6.0, Color32::from_rgb(255, 255, 255));
    if active {
        pa.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            Rounding::ZERO, pane_c);
    }
    // PaneHeaderAnimation（180ms）：邊框跟效果圖同一規律——
    // 激活＝該欄原色框線，未激活＝同色相淡框線，切欄只是淡↔飽和過渡。
    let head = app.doc.fx.head_fade[idx].tick(if active { 1.0 } else { 0.0 }, ui.ctx().input(|i| i.time), 180.0);
    let base_c = doc_pane_base_color(idx);
    let border = crate::theme::mix(doc_pane_inactive(base_c), base_c, head);
    pa.rect_stroke(rect, 6.0, Stroke::new(if active { 2.0_f32 } else { 1.0_f32 }, border));

    // 跨欄拖放落點：與箱子共用 DocUi 自己的 targets，不碰收藏夾 drag_*。
    let pane_id = if idx == 0 { "__pane0__" } else { "__pane1__" };
    app.doc.box_targets.push((pane_id.to_string(), [rect.min.x, rect.min.y, rect.width(), rect.height()]));
    if app.doc.box_drop_hit.as_deref() == Some(pane_id) {
        pa.rect_stroke(rect, 6.0, Stroke::new(2.0_f32, pane_c));
    }

    // 點欄空白處切換作用欄。
    let pane_hit = ui.interact(rect, egui::Id::new(format!("doc_pane_{}", idx)), Sense::click());
    if pane_hit.clicked() {
        app.doc.active_pane = idx;
    }

    // ── 分頁列（DC tabs：點按切換、× 關閉、＋ 開新分頁、拖曳可跨欄搬移）──
    let strip = Rect::from_min_max(Pos2::new(rect.min.x + 8.0, rect.min.y + 4.0), Pos2::new(rect.max.x - 8.0, rect.min.y + 28.0));
    let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
    {
        let n_tabs = app.doc.panes[idx].tabs.len();
        let tab_names: Vec<String> = app.doc.panes[idx].tabs.iter()
            .map(|t| {
                if let Some(k) = t.path.strip_prefix("__fn|") { doc_ribbon_label(k).to_string() }
                else { Path::new(&t.path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| t.path.clone()) }
            })
            .collect();
        // 效果圖：左欄 tab 固定暖棕系、右欄固定藍系；激活＝原色、未激活＝同色相提亮降飽和。
        // key 不含 active，窗口狀態一變只是「飽和 ↔ 淡」對調，不換色系、不重新抽色。
        let mut sib: Vec<[u8; 3]> = Vec::new();
        let tab_rgb: Vec<[u8; 3]> = tab_names.iter().map(|name| {
            let rgb = crate::wairo::pane_tab_color(&format!("doctab::{}::{}", idx, name), idx == 0, &sib);
            sib.push(rgb);
            rgb
        }).collect();
        let mut tx = strip.min.x;
        let tab_w = 116.0f32;
        for ti in 0..n_tabs {
            let active_tab = app.doc.panes[idx].active == ti;
            let r = Rect::from_min_size(Pos2::new(tx, strip.min.y), Vec2::new(tab_w, strip.height()));
            // 分頁也是檔案落點：拖到分頁＝移動／複製到該分頁所在資料夾。
            app.doc.box_targets.push((format!("__doctab_{}_{}", idx, ti),
                [r.min.x, r.min.y, r.width(), r.height()]));
            if app.doc.tab_drag.is_some() && hover_pos.map_or(false, |hp| r.contains(hp)) {
                app.doc.tab_drop_hit = Some((idx, ti));
            }
            if app.doc.ribbon_tab_drag.is_some() && hover_pos.map_or(false, |hp| r.contains(hp)) {
                app.doc.ribbon_tab_drop = Some((idx, ti));
                ui.painter().rect_stroke(r, 5.0, Stroke::new(2.0, p.accent));
            }
            let resp = ui.interact(r, egui::Id::new(format!("doc_tab_{}_{}", idx, ti)), Sense::click_and_drag());
            if resp.drag_started() { app.doc.tab_drag = Some((idx, ti)); }
            // 瀏覽標籤上右鍵 → 開「會話」選單（會話組功能統一稱會話）。
            if resp.secondary_clicked() {
                doc_close_all_ctx(app);
                app.doc.tab_ctx_pos = ui.ctx().input(|i| i.pointer.latest_pos().map(|p| (p.x, p.y)));
                app.doc.tab_ctx_pane = idx;
                app.doc.tab_ctx_tab = Some(ti);
                app.doc.tab_ctx_rename = None;
                app.doc.tab_ctx_scroll = 0.0;
                app.doc.tab_ctx_open = true;
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("doc_tab_ctx_sub_sticky"), (-1.0_f64, false));
                    d.insert_temp(egui::Id::new("doc_tab_ctx_fav_sticky"), (-1.0_f64, false));
                });
            }
            let rgb = tab_rgb[ti];
            // 效果圖定案：色相只跟欄，激活＝該欄原色飽和、未激活＝同色相提亮降飽和；
            // 字色只跟「底色深淺」反相——飽和底才白字，淡底一律深和字（總綱：文字要看得清）。
            // pane_tab_color 取的是淺色池（L≥62），本来就是给深字垫底的，绝不能配白字。
            let (bg, ink) = doc_tab_pair(rgb, active, active_tab, resp.hovered());
            ui.painter().rect_filled(r, 5.0, bg);
            // 鎖定標籤：左側加鎖記號（TC 用 *，這裡用更小的鎖形符），文字區再扣掉標記寬。
            let locked = app.doc.panes[idx].tabs[ti].locked;
            let lx =             if locked {
                ui.painter().text(Pos2::new(r.min.x + 5.0, r.center().y), Align2::LEFT_CENTER,
                    "🔒", FontId::proportional(8.0), ink);
                Some(r.min.x + 15.0)
            } else { None };
            let text_x = lx.unwrap_or(r.min.x + 8.0);
            // 長名裁切省略：文字區寬＝分頁寬減左內距與 × 鈕，超出逐字刪到放得下。
            let avail = r.max.x - 20.0 - text_x - 4.0;
            let mut label = tab_names[ti].clone();
            let mut g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(11.0), ink);
            while g.size().x > avail && label.chars().count() > 1 {
                label.pop();
                g = ui.painter().layout_no_wrap(format!("{}…", label), FontId::proportional(11.0), ink);
            }
            ui.painter().galley(Pos2::new(text_x, r.center().y - g.size().y / 2.0), g, ink);
            // 分頁自身的 × 關閉鈕；鎖定的標籤畫成不可點的鎖，批量關閉也跳過它。
            let xrect = Rect::from_min_size(Pos2::new(r.max.x - 20.0, r.center().y - 8.0), Vec2::new(16.0, 16.0));
            let xresp = ui.interact(xrect, egui::Id::new(format!("doc_tab_x_{}_{}", idx, ti)),
                if locked { Sense::hover() } else { Sense::click() });
            if locked {
                ui.painter().text(xrect.center(), Align2::CENTER_CENTER, "·", FontId::proportional(11.0), ink);
                xresp.on_hover_text("標籤已鎖定，右鍵可解鎖");
            } else {
                ui.painter().text(xrect.center(), Align2::CENTER_CENTER, "×", FontId::proportional(11.0),
                    if xresp.hovered() { wa("銀朱") } else { ink });
                if xresp.clicked() { app.doc.panes[idx].close_tab(ti); }
            }
            if resp.clicked() {
                doc_leave_fav(app);
                app.doc.panes[idx].active = ti;
            }
            tx += tab_w + 4.0;
        }
        // 分頁旁邊的空白（含 ＋）：多欄瀏覽器拖資料夾過來＝開新分頁並開啟它。
        let new_tab_zone = Rect::from_min_max(Pos2::new(tx, strip.min.y), strip.max);
        app.doc.box_targets.push((format!("__doctab_new|{}", idx),
            [new_tab_zone.min.x, new_tab_zone.min.y, new_tab_zone.width(), new_tab_zone.height()]));
        // 標籤旁空白右鍵 → 同一組「會話」選單；作用对象＝這欄，不指向任何單一標籤。
        let blank_resp = ui.interact(new_tab_zone, egui::Id::new(format!("doc_tab_blank_{}", idx)), Sense::click());
        if blank_resp.secondary_clicked() {
            doc_close_all_ctx(app);
            app.doc.tab_ctx_pos = ui.ctx().input(|i| i.pointer.latest_pos().map(|p| (p.x, p.y)));
            app.doc.tab_ctx_pane = idx;
            app.doc.tab_ctx_tab = None;
            app.doc.tab_ctx_rename = None;
            app.doc.tab_ctx_scroll = 0.0;
            app.doc.tab_ctx_open = true;
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new("doc_tab_ctx_sub_sticky"), (-1.0_f64, false));
                d.insert_temp(egui::Id::new("doc_tab_ctx_fav_sticky"), (-1.0_f64, false));
            });
        }
        let drop_q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
        if app.doc.browse.is_dragging()
            && drop_q.map_or(false, |hp| new_tab_zone.contains(hp))
        {
            app.doc.tab_new_drop = Some(idx);
        }
        if app.doc.ribbon_tab_drag.is_some() && drop_q.map_or(false, |hp| new_tab_zone.contains(hp)) {
            app.doc.ribbon_tab_drop = Some((idx, app.doc.panes[idx].tabs.len()));
            ui.painter().rect_stroke(new_tab_zone, 5.0, Stroke::new(2.0, p.accent));
        }
        // ＋ 開新分頁（帶入目前路徑）。
        let plus = Rect::from_min_size(Pos2::new(tx, strip.min.y), Vec2::new(22.0, strip.height()));
        let presp = ui.interact(plus, egui::Id::new(format!("doc_tab_plus_{}", idx)), Sense::click());
        let pbg = if presp.hovered() { Color32::from_rgb(224, 233, 242) } else { Color32::from_rgb(238, 240, 243) };
        ui.painter().rect_filled(plus, 5.0, pbg);
        ui.painter().text(plus.center(), Align2::CENTER_CENTER, "＋", FontId::proportional(14.0), Color32::from_rgb(70, 70, 70));
        if presp.clicked() {
            let cur = app.doc.panes[idx].cur_path();
            doc_leave_fav(app);
            app.doc.panes[idx].add_tab(&cur);
        }
    }

    // ── 地址列 ────────────────────────────────────────────────────────
    let bar = Rect::from_min_max(Pos2::new(rect.min.x + 8.0, rect.min.y + 34.0), Pos2::new(rect.max.x - 8.0, rect.min.y + 60.0));
    // 效果圖：地址欄整條鋪該欄色；激活飽和、未激活淡，字色跟著反相。
    ui.painter().rect_filled(bar, 4.0, pane_c);
    ui.painter().rect_stroke(bar, 4.0, Stroke::new(1.0_f32,
        doc_pane_inactive(pane_c)));
    let back_on = app.doc.panes[idx].cur().can_back();
    let fwd_on = app.doc.panes[idx].cur().can_forward();
    let btn_w = 26.0;
    let mut bx = bar.min.x;
    // 後退
    let b_rect = Rect::from_min_size(Pos2::new(bx, bar.min.y), Vec2::new(btn_w, bar.height()));
    let b_resp = ui.interact(b_rect, egui::Id::new(format!("doc_back_{}", idx)), Sense::click());
    let b_fill = if b_resp.hovered() && back_on { Color32::from_rgb(240, 240, 240) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(b_rect, 4.0, b_fill);
    ui.painter().text(b_rect.center(), Align2::CENTER_CENTER, "←", FontId::proportional(13.0),
        if back_on { Color32::from_rgb(40, 40, 40) } else { Color32::from_rgb(190, 190, 190) });
    if b_resp.clicked() && back_on {
        doc_leave_fav(app);
        app.doc.panes[idx].cur_mut().back();
    }
    bx += btn_w + 4.0;
    // 上層
    let up_rect = Rect::from_min_size(Pos2::new(bx, bar.min.y), Vec2::new(btn_w, bar.height()));
    let up_resp = ui.interact(up_rect, egui::Id::new(format!("doc_up_{}", idx)), Sense::click());
    let up_fill = if up_resp.hovered() { Color32::from_rgb(240, 240, 240) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(up_rect, 4.0, up_fill);
    ui.painter().text(up_rect.center(), Align2::CENTER_CENTER, "↑", FontId::proportional(13.0), Color32::from_rgb(40, 40, 40));
    if up_resp.clicked() {
        let cur = app.doc.panes[idx].cur_path();
        let parent = std::path::Path::new(&cur).parent().map(|p| p.to_string_lossy().into_owned());
        if let Some(parent) = parent {
            if !parent.is_empty() {
                doc_leave_fav(app); app.doc.panes[idx].cur_mut().push_hist(&parent);
            }
        }
    }
    bx += btn_w + 4.0;
    // 前進
    let f_rect = Rect::from_min_size(Pos2::new(bx, bar.min.y), Vec2::new(btn_w, bar.height()));
    let f_resp = ui.interact(f_rect, egui::Id::new(format!("doc_fwd_{}", idx)), Sense::click());
    let f_fill = if f_resp.hovered() && fwd_on { Color32::from_rgb(240, 240, 240) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(f_rect, 4.0, f_fill);
    ui.painter().text(f_rect.center(), Align2::CENTER_CENTER, "→", FontId::proportional(13.0),
        if fwd_on { Color32::from_rgb(40, 40, 40) } else { Color32::from_rgb(190, 190, 190) });
    if f_resp.clicked() && fwd_on {
        doc_leave_fav(app);
        app.doc.panes[idx].cur_mut().forward();
    }
    bx += btn_w + 4.0;
    // 「▼」常用位置下拉：點路徑跳本欄（導航型），收藏欄是隔離的第三份投影。
    let dd_rect = Rect::from_min_size(Pos2::new(bx, bar.min.y), Vec2::new(btn_w, bar.height()));
    let dd_resp = ui.interact(dd_rect, egui::Id::new(format!("doc_addr_dd_{}", idx)), Sense::click());
    let dd_fill = if dd_resp.hovered() || app.doc.addr_dd.map(|(i, _, _)| i) == Some(idx) {
        Color32::from_rgb(224, 233, 242)
    } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(dd_rect, 4.0, dd_fill);
    ui.painter().text(dd_rect.center(), Align2::CENTER_CENTER, "▼", FontId::proportional(9.0),
        Color32::from_rgb(70, 70, 70));
    if dd_resp.clicked() {
        app.doc.addr_dd = if app.doc.addr_dd.map(|(i, _, _)| i) == Some(idx) {
            None
        } else {
            app.doc.addr_dd_scroll = 0.0;
            app.doc.addr_dd_fav_open = false;
            Some((idx, dd_rect.min.x, bar.max.y + 4.0))
        };
    }
    crate::ui::first_hint(ui.ctx(), dd_resp.clone(), "doc_addr_dd",
        "常用位置／磁碟／菜單收藏（手邊小紙條）",
        "第一次用：點一下只跳本欄，不會把你帶到縮圖瀏覽區。");
    bx += btn_w + 8.0;

    // 批量關閉分頁鈕：只作用於本欄，不影響另一欄（DC close left／other／right）。
    let tab_n = app.doc.panes[idx].tabs.len();
    let tab_act = app.doc.panes[idx].active;
    let close_defs: [(&str, f32, bool); 3] = [
        ("tab_close_left", -136.0, tab_act == 0),
        ("tab_close_other", -110.0, tab_n <= 1),
        ("tab_close_right", -84.0, tab_act == tab_n.saturating_sub(1)),
    ];
    let mut leftmost_close: f32 = bar.max.x;
    for (kind, off, disabled) in close_defs {
        let br = Rect::from_min_size(Pos2::new(bar.max.x + off, bar.min.y), Vec2::new(26.0, bar.height()));
        leftmost_close = br.min.x.min(leftmost_close);
        let br_resp = ui.interact(br, egui::Id::new(format!("doc_{}_{}", kind, idx)), Sense::click());
        let fill = if disabled { Color32::from_rgb(242, 242, 242) }
            else if br_resp.hovered() { Color32::from_rgb(248, 210, 204) }
            else { Color32::from_rgb(252, 226, 222) };
        ui.painter().rect_filled(br, 4.0, fill);
        emoji_or_glyph(ui.painter(), br.center(), kind, p.text, 15.0);
        if br_resp.clicked() && !disabled {
            match kind {
                "tab_close_left" => app.doc.panes[idx].close_left(),
                "tab_close_other" => app.doc.panes[idx].close_other(),
                _ => app.doc.panes[idx].close_right(),
            }
        }
    }

    // 地址欄右端「▦」：開三／四欄浮動瀏覽器，點路徑項就跳轉過去。
    // 使用者定案：地址欄移除放大鏡搜尋按鈕，右端只留瀏覽與新增資料夾，搜尋改由 Ctrl+F 喚起。
    let br_rect = Rect::from_min_size(Pos2::new(bar.max.x - 56.0, bar.min.y), Vec2::new(26.0, bar.height()));
    let br_resp = ui.interact(br_rect, egui::Id::new(format!("doc_browse_btn_{}", idx)), Sense::click());
    let br_fill = if br_resp.hovered() { Color32::from_rgb(224, 233, 242) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(br_rect, 4.0, br_fill);
    ui.painter().text(br_rect.center(), Align2::CENTER_CENTER, "▦", FontId::proportional(14.0),
        if br_resp.hovered() { Color32::from_rgb(30, 90, 160) } else { Color32::from_rgb(70, 70, 70) });
    if br_resp.clicked() { app.doc.browse.open_nav(); }
    crate::ui::first_hint(ui.ctx(), br_resp.clone(), "doc_addr_browse",
        "三／四欄瀏覽器：點路徑即跳轉到縮圖瀏覽區",
        "第一次用：只有地址欄這顆「▦」會帶你過去；其他入口只讓你挑東西、拖走才寫。");

    // 地址欄右端「＋」：在目前資料夾新增子資料夾（與右鍵／Ctrl+Shift+N 同義）。
    let n_rect = Rect::from_min_size(Pos2::new(bar.max.x - 30.0, bar.min.y), Vec2::new(26.0, bar.height()));
    let n_resp = ui.interact(n_rect, egui::Id::new(format!("doc_new_folder_btn_{}", idx)), Sense::click());
    let n_fill = if n_resp.hovered() { Color32::from_rgb(224, 233, 242) } else { Color32::from_rgb(248, 248, 248) };
    ui.painter().rect_filled(n_rect, 4.0, n_fill);
    ui.painter().text(n_rect.center(), Align2::CENTER_CENTER, "＋", FontId::proportional(15.0),
        Color32::from_rgb(70, 70, 70));
    if n_resp.clicked() { doc_new_folder(app); }

    // 地址欄麵包屑（裁到右端按鈕左側，避免長路徑壓在按鈕上）。
    let addr_view = Rect::from_min_max(
        Pos2::new(bx, bar.min.y),
        Pos2::new((leftmost_close - 4.0).max(bx), bar.max.y),
    );
    let addr_ink = if active { Color32::WHITE } else { Color32::from_rgb(48, 48, 48) };
    doc_addr_bar(ui, app, p, idx, bar, addr_view, addr_ink);

    // 功能葉：拖進來的是功能主標籤的副本，只畫說明卡；原功能頁仍留在主標籤。
    if let Some(key) = fn_key.clone() {
        let card = Rect::from_min_max(Pos2::new(rect.min.x + 8.0, rect.min.y + 70.0),
            Pos2::new(rect.max.x - 8.0, rect.max.y - 8.0));
        ui.allocate_ui_at_rect(card, |ui| {
            ui.set_clip_rect(card);
            ui.add_space(18.0);
            ui.label(RichText::new(format!("功能葉：{}", doc_ribbon_label(&key))).size(16.0).strong().color(p.accent));
            ui.add_space(8.0);
            ui.label(RichText::new("這是從主功能區拖來的副本；原功能頁仍留在主標籤。").size(11.0).color(p.weak));
            ui.add_space(10.0);
            if ui.button("在主功能區打開").clicked() {
                app.doc.home = false;
                app.doc.home_fav_open = None;
                app.doc.doc_ribbon_tab = key.clone();
                app.doc.rib_collapsed = false;
            }
        });
        return;
    }

    // ── 條目清單（四種通用視圖）─────────────────────────────────────
    // 關鍵：清單必須落在本欄自己的子區，否則 allocate_* 會接在整層游標上、
    // 兩欄的行就疊在一起（曾出現同一份清單畫兩遍、右欄空白）。
    let list_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + 8.0, rect.min.y + 70.0),
        Pos2::new(rect.max.x - 8.0, rect.max.y - 8.0),
    );
    // 拖到清單上下緣自動捲動（長清單不用先放開去滾輪）。
    let dragging = app.doc.box_drag.is_some() || app.doc.browse.is_dragging();
    if dragging {
        if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
            if list_rect.contains(q) {
                let edge = 36.0_f32;
                let speed = 11.0_f32;
                if q.y < list_rect.min.y + edge {
                    app.doc.list_scroll[idx] = (app.doc.list_scroll[idx] - speed).max(0.0);
                    ui.ctx().request_repaint();
                } else if q.y > list_rect.max.y - edge {
                    app.doc.list_scroll[idx] += speed;
                    ui.ctx().request_repaint();
                }
            }
        }
    }
    let scroll_y = app.doc.list_scroll[idx];
    ui.allocate_ui_at_rect(list_rect, |ui| {
        ui.set_clip_rect(list_rect);
        let out = egui::ScrollArea::vertical()
            .id_salt(egui::Id::new(format!("doc_list_{}", idx)))
            .auto_shrink([false, false])
            .scroll_offset(Vec2::new(0.0, scroll_y))
            .show(ui, |ui| {
                // 用實際可用寬度（扣掉捲軸）排版，詳細資料表頭才不會被裁字或越界。
                let w = ui.available_width().max(200.0);
                match app.doc.view.as_str() {
                    "fit" => doc_view_fit(ui, app, &pane_list, idx, w),
                    "grid" => doc_view_grid(ui, app, &pane_list, idx, w),
                    "mason" => doc_view_mason(ui, app, &pane_list, idx, w),
                    "icons_small" => {
                        egui::Grid::new(format!("doc_grid_s_{}", idx)).num_columns(4).spacing(Vec2::new(10.0, 10.0)).show(ui, |ui| {
                            for (k, d) in pane_list.iter().enumerate() {
                                doc_icon_tile(ui, app, d, false, idx, k);
                                // egui::Grid 必須手動 end_row 才會換行；不叫就永遠堆在第一行。
                                if (k + 1) % 4 == 0 { ui.end_row(); }
                            }
                            if pane_list.len() % 4 != 0 { ui.end_row(); }
                        });
                    }
                    "list" => {
                        // 斑馬線只數資料列：群組頭不算，否則兩欄分組不同就一欄有、一欄沒有。
                        let mut data_row = 0usize;
                        for row in render_rows.iter() {
                            match row {
                                DocListRow::Group(g, n) => doc_group_header(ui, app, g, *n, w, idx),
                                DocListRow::Item(d) => {
                                    doc_list_row(ui, app, d, idx, data_row);
                                    data_row += 1;
                                }
                            }
                        }
                    }
                    "details" => {
                        doc_details_header(ui, app, w, idx, app.doc.active_pane == idx);
                        let mut data_row = 0usize;
                        for row in render_rows.iter() {
                            match row {
                                DocListRow::Group(g, n) => doc_group_header(ui, app, g, *n, w, idx),
                                DocListRow::Item(d) => {
                                    doc_details_row(ui, app, d, w, idx, data_row);
                                    data_row += 1;
                                }
                            }
                        }
                    }
                    _ => {
                        egui::Grid::new(format!("doc_grid_l_{}", idx)).num_columns(2).spacing(Vec2::new(10.0, 10.0)).show(ui, |ui| {
                            for (k, d) in pane_list.iter().enumerate() {
                                doc_icon_tile(ui, app, d, true, idx, k);
                                if (k + 1) % 2 == 0 { ui.end_row(); }
                            }
                            if pane_list.len() % 2 != 0 { ui.end_row(); }
                        });
                    }
                }
                if pane_list.is_empty() {
                    ui.add_space(24.0);
                    let msg = if doc_fav_filter_active(app) { "這裡還沒有文件" } else { "這個資料夾是空的" };
                    ui.painter().text(ui.min_rect().min, Align2::LEFT_TOP,
                        msg, FontId::proportional(12.0), Color32::from_rgb(150, 150, 150));
                }
            });
        app.doc.list_scroll[idx] = out.state.offset.y.max(0.0);
    });
}

// ---------------------------------------------------------------------------
// 四種視圖渲染
// ---------------------------------------------------------------------------

const COL_TYPE: f32 = 110.0;
const COL_SIZE: f32 = 90.0;
const COL_DATE: f32 = 100.0;
/// Details 視圖可拖列寬的下限；名稱欄至少留這麼寬。
const COL_MIN: f32 = 56.0;

/// 清單／詳細視圖的一行：真實項目或可折疊的組頭。
#[derive(Clone)]
enum DocListRow {
    Item(DocEntry),
    Group(String, usize),
}

/// 分組鍵：類型／修改日期／副檔名／名稱首字。資料夾永遠自成一組。
fn doc_group_of(d: &DocEntry, by: &str) -> String {
    match by {
        "type" => if d.is_dir { "資料夾".into() } else { d.kind.label().to_string() },
        "ext" => if d.is_dir {
            "資料夾".into()
        } else {
            let ext = Path::new(&d.path).extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext.is_empty() { "其它".into() } else { ext.to_uppercase() }
        },
        "date" => {
            use std::time::{SystemTime, UNIX_EPOCH};
            let days = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
                .saturating_sub(d.modified) / 86400;
            match days {
                0 => "今天",
                1 => "昨天",
                2..=6 => "7 天內",
                7..=29 => "30 天內",
                _ => "更早",
            }.to_string()
        },
        "name" => d.name.chars().next()
            .map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "其它".into()),
        _ => String::new(),
    }
}

/// 依分組鍵插入組頭；已折疊的組只留組頭、不帶項目。
fn doc_build_group_rows(list: &[DocEntry], by: &str, collapsed: &[String]) -> Vec<DocListRow> {
    let mut out = Vec::new();
    let mut last = String::new();
    for d in list {
        let g = doc_group_of(d, by);
        if g != last {
            last = g.clone();
            let count = list.iter().filter(|x| doc_group_of(x, by) == g).count();
            out.push(DocListRow::Group(g.clone(), count));
        }
        if collapsed.iter().any(|x| x == &g) { continue; }
        out.push(DocListRow::Item(d.clone()));
    }
    out
}

/// 可折疊的組頭列：點一下就收／展，狀態隨資料夾視圖記憶落盤。
fn doc_group_header(ui: &mut Ui, app: &mut App, label: &str, count: usize, w: f32, pane: usize) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    let active = app.doc.active_pane == pane;
    let gc = doc_pane_color(pane, active);
    ui.painter().rect_filled(r, 4.0, Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), 52));
    let open = !app.doc.collapsed_groups.iter().any(|x| x == label);
    ui.painter().text(r.min + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER,
        format!("{} {} · {} 項", if open { "▾" } else { "▸" }, label, count),
        FontId::proportional(11.5), Color32::from_rgb(70, 70, 70));
    if resp.hovered() {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), 170)));
    }
    if resp.clicked() {
        if open {
            app.doc.collapsed_groups.push(label.to_string());
        } else {
            app.doc.collapsed_groups.retain(|x| x != label);
        }
        doc_save_view_now(app, pane);
    }
}

/// 畫五角星（收藏星號共用；原定義在已移除的字體簿 UI，移到這裡）。
fn paint_star(ui: &mut Ui, c: Pos2, r: f32, col: Color32) {
    let mut pts = Vec::with_capacity(5);
    for i in 0..5 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    ui.painter().add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

/// 收藏星號（共用）。
fn doc_star(ui: &mut Ui, app: &mut App, d: &DocEntry, rect: Rect, suffix: &str) {
    let fav = docbook::is_favorited(&app.cfg, &d.path);
    let sr = ui.interact(rect, egui::Id::new(format!("doc_star_{}_{}", suffix, d.path)), Sense::click());
    let star_col = if fav { Color32::from_rgb(0xD9, 0x8A, 0x1E) } else { Color32::from_rgb(170, 170, 170) };
    paint_star(ui, rect.center(), 8.0, star_col);
    if sr.clicked() {
        docbook::toggle_favorite(&mut app.cfg, &d.path, app.tick as f64);
        app.mark_cfg_dirty();
    }
}

/// 依效果圖定案：左欄固定暖棕、右欄固定藍，色相不隨激活狀態切換；
/// 激活＝和色表原色，未激活＝同一色相提亮降飽和。兩欄互換時只是「飽和 ↔ 淡」對調。
fn doc_pane_base_color(pane: usize) -> Color32 {
    let rgb = crate::wairo::pane_pair_color(&format!("doc_pane_{pane}"), pane == 0);
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

fn doc_pane_inactive(c: Color32) -> Color32 {
    let muted = doc_wa_mute(c, 0.55);
    crate::theme::mix(muted, Color32::from_rgb(235, 235, 235), 0.45)
}

fn doc_pane_color(pane: usize, active: bool) -> Color32 {
    let base = doc_pane_base_color(pane);
    if active { base } else { doc_pane_inactive(base) }
}

/// 瀏覽標籤的「底色／字色」配對（效果圖 2026-12-03 定案）。
///
/// 色相只跟欄：左欄固定暖棕、右欄固定藍，不跟激活狀態換色系。激活只決定飽和度：
///  - 激活欄的當前分頁：原色飽和底 → 白字；
///  - 其餘（未激活欄、同欄非當前分頁）：同色相提亮降飽和 → 深和字。
///
/// 字色按「底色深淺」反相，不按 `active` 硬編。原因：`tab_rgb` 取自
/// `pane_tab_color` 的**淺色池**（Lab L 62–90，本來就是給深字墊底的），
/// 舊碼只要 `active` 就蓋白字（250,250,250），等於淺底白字、讀不出來——
/// 違反「飽和底白字、淡底深字」與總綱「所有文字一概易於識別」。
fn doc_tab_pair(rgb: [u8; 3], active: bool, active_tab: bool, hovered: bool) -> (Color32, Color32) {
    let base = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    // 同欄非當前分頁再輕微降一階（hover 時不降，維持原本反饋）。
    let mut bg = if !active_tab && !hovered { doc_wa_mute(base, 0.08) } else { base };
    // 未激活欄整片提亮降飽和，色相不變。
    if !active { bg = doc_pane_inactive(bg); }
    // 字色看實際底色明暗：夠深才白字，浅底一律深和字。當前分頁激活時底最飽和，
    // 用門檻判斷而不是信任 active，避免任何取色池变化又把白字蓋回浅底。
    let lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    let ink = if active && active_tab && lum < 150.0 {
        Color32::from_rgb(250, 250, 250)
    } else {
        crate::wairo::kw_ink(rgb)
    };
    (bg, ink)
}

#[cfg(test)]
mod tab_pair_tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32
    }

    #[test]
    fn light_pool_bg_never_gets_white_ink() {
        // pane_tab_color 的浅色池代表色（Lab L 62–90，本为深字垫底）。
        let light = [216, 201, 184];
        // 激活栏 + 当前页：底色浅 → 必须深字，不能白字（旧 bug 就是此处盖白字）。
        let (bg, ink) = doc_tab_pair(light, true, true, false);
        assert!(lum(ink) < 120.0, "浅底要用深字: bg={:?} ink={:?}", bg, ink);
        assert!(lum(bg) > lum(ink), "字要比底深: bg={:?} ink={:?}", bg, ink);
        // 激活栏 + 非当前页：降饱和后更浅 → 深字。
        let (bg, ink) = doc_tab_pair(light, true, false, false);
        assert!(lum(ink) < 120.0, "非当前页浅底要深字: {:?}", ink);
        assert!(lum(bg) > lum(ink), "字要比底深: {:?}/{:?}", bg, ink);
        // 未激活栏（当前/非当前）：再提亮降饱和 → 深字。
        for active_tab in [true, false] {
            let (bg, ink) = doc_tab_pair(light, false, active_tab, false);
            assert!(lum(ink) < 120.0, "未激活栏要深字: {:?}", ink);
            assert!(lum(bg) > lum(ink), "字要比底深: {:?}/{:?}", bg, ink);
        }
    }

    #[test]
    fn saturated_dark_bg_gets_white_ink() {
        // 若某栏取色池含够深的饱和色，当前页激活时仍应白字（保留定案的另一半）。
        let deep = [90, 60, 50];
        let (bg, ink) = doc_tab_pair(deep, true, true, false);
        assert!(lum(ink) > 200.0, "饱和深底要白字: bg={:?} ink={:?}", bg, ink);
        assert!(lum(ink) > lum(bg), "字要比底亮: bg={:?} ink={:?}", bg, ink);
        // 同一深底在非当前页被降饱和、未激活栏被提亮后，按实际深浅改用深字。
        let (bg2, ink2) = doc_tab_pair(deep, false, false, false);
        assert!(lum(bg2) > lum(ink2), "淡化后要深字: bg={:?} ink={:?}", bg2, ink2);
    }
}

/// 清單／詳細／磚視圖共用的斑馬線：同欄色相淡水染色，與地址欄共用一組取色。
/// 只染偶數行（第 2、4…行），原本白底仍保留，避免整片過濃。
/// 未激活欄也要看得見，否則看起來像「其中一欄沒斑馬線」。
fn doc_zebra(ui: &Ui, r: Rect, pane: usize, active: bool, row: usize) {
    if row % 2 == 0 { return; }
    let c = doc_pane_color(pane, active);
    ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(
        c.r(), c.g(), c.b(), if active { 36 } else { 30 }));
}

/// 在一列／一磚上套用 Pulse 操作特效（僅文件模式）：
/// 選取 glide 板、hover glide 板、新列 arrival flash、選取打勾 pop。
/// 命中測試用原本的 rect（不因動畫位移），符合 Pulse「特效不延遲輸入」的原則。
fn fx_row(ui: &Ui, app: &mut App, d: &DocEntry, r: Rect, hovered: bool, selected: bool, pane: usize) {
    let now = ui.ctx().input(|i| i.time);
    let frame = app.frame_no;
    let key = crate::doceffects::path_key(&d.path);
    // 與地址欄／標籤同一欄色相：左暖棕、右藍；激活飽和、未激活淡。
    let active = app.doc.active_pane == pane;
    let accent = doc_pane_color(pane, active);
    let pane_rgb = [accent.r(), accent.g(), accent.b()];
    // 未激活欄的選中行再降一階：Delete／複製落在哪欄一眼可辨。
    let sel_rgb = if active { pane_rgb } else {
        let c = doc_wa_mute(accent, 0.12);
        [c.r(), c.g(), c.b()]
    };

    // 選取高亮滑動板（RectMotion：換列時從舊列滑到新列）
    if selected {
        let plate = app.doc.fx.sel_glide[pane].update(pane as u64, key, r, now, 180.0);
        ui.painter().rect_filled(plate, 5.0, Color32::from_rgba_unmultiplied(
            sel_rgb[0], sel_rgb[1], sel_rgb[2], if active { 58 } else { 34 }));
        ui.painter().rect_stroke(plate, 5.0, Stroke::new(if active { 1.5_f32 } else { 1.0_f32 },
            Color32::from_rgb(sel_rgb[0], sel_rgb[1], sel_rgb[2]).linear_multiply(0.82)));
    }
    // hover 滑動板（較淡；跟著指標在列間滑）
    if hovered && !selected {
        let plate = app.doc.fx.hover_glide[pane].update(pane as u64 + 100, key, r, now, 140.0);
        ui.painter().rect_filled(plate, 5.0, Color32::from_rgba_unmultiplied(
            pane_rgb[0], pane_rgb[1], pane_rgb[2], if active { 28 } else { 16 }));
    }
    // 選取打勾 pop（ItemCheckMotion：未選→選取時 140ms 小勾彈入）
    {
        let st = app.doc.fx.checks.entry(d.path.clone()).or_default();
        if st.selected != selected {
            st.selected = selected;
            if selected { st.pop.trigger(now, 140.0, 0.0); }
        }
        st.seen = frame;
    }
    if let Some((scale, on)) = app.doc.fx.checks.get(&d.path).map(|s| s.pop.sample(now)) {
        if on {
            let c = Pos2::new(r.min.x + 7.0, r.min.y + 7.0);
            let s = 6.0 * scale;
            let check_c = Color32::from_rgb(sel_rgb[0], sel_rgb[1], sel_rgb[2]);
            ui.painter().circle_filled(c, s, check_c.linear_multiply(0.78));
            ui.painter().line_segment([
                Pos2::new(c.x - s * 0.42, c.y), Pos2::new(c.x - s * 0.05, c.y + s * 0.34),
            ], Stroke::new(1.4_f32, Color32::WHITE));
            ui.painter().line_segment([
                Pos2::new(c.x - s * 0.05, c.y + s * 0.34), Pos2::new(c.x + s * 0.44, c.y - s * 0.30),
            ], Stroke::new(1.4_f32, Color32::WHITE));
        }
    }
}

/// 分類圖示佔位磚：非媒體檔與資料夾用，圖片／影片改走共用縮圖管線。
fn doc_kind_tile(ui: &mut Ui, rect: Rect, short: &str, large: bool, is_dir: bool) {
    let bg = Color32::from_rgb(236, 240, 244);
    let ink = Color32::from_rgb(70, 90, 110);
    ui.painter().rect_filled(rect, 4.0, bg);
    if is_dir {
        // 資料夾圖示：上方書籤＋主體，用同一支墨色描邊，不另配色。
        let i = rect.shrink(4.0);
        let tab = Rect::from_min_max(
            Pos2::new(i.min.x, i.min.y),
            Pos2::new(i.min.x + i.width() * 0.42, i.min.y + i.height() * 0.34),
        );
        ui.painter().rect_filled(tab, 2.0, ink);
        let body = Rect::from_min_max(
            Pos2::new(i.min.x, i.min.y + i.height() * 0.22),
            Pos2::new(i.max.x, i.max.y),
        );
        ui.painter().rect_filled(body, 2.0, ink);
    } else {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, short,
            FontId::proportional(if large { 11.0 } else { 9.0 }), ink);
    }
}

/// 圖示磚：large＝大圖示卡片，small＝小圖示緊湊磚。
fn doc_icon_tile(ui: &mut Ui, app: &mut App, d: &DocEntry, large: bool, pane: usize, row: usize) {
    let (w, h) = if large { (200.0, 108.0) } else { (120.0, 64.0) };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let selected = app.doc.panes[pane].sel.as_deref() == Some(d.path.as_str())
        || app.doc.panes[pane].sel_multi.iter().any(|p| p == &d.path);
    ui.painter().rect_filled(r, 6.0, Color32::from_rgb(255, 255, 255));
    doc_zebra(ui, r, pane, app.doc.active_pane == pane, row);
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
    // Pulse 操作特效：選取滑動板／hover 滑動板／新列 flash／打勾 pop。
    fx_row(ui, app, d, r, resp.hovered(), selected, pane);
    if resp.clicked() {
        let multi = ui.ctx().input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if multi { app.doc.panes[pane].select_toggle(d.path.clone()); } else { app.doc.panes[pane].select_one(d.path.clone()); }
    }
    // FileOrganizer 分裝箱拖曳：只用文件模式自己的狀態機。
    if resp.drag_started() {
        let ask = ui.ctx().input(|i| i.modifiers.alt);
        doc_box_drag_begin(app, d, selected, pane, ask);
    }
    doc_right_drag_begin(ui, app, r, d, selected, pane);
    doc_register_row(app, d, r, pane);
    if resp.double_clicked() && app.doc.box_drag.is_none() { doc_open_entry(app, pane, &d.path); }

    if !d.is_dir {
        let star = Rect::from_min_size(Pos2::new(r.max.x - 24.0, r.min.y + 8.0), Vec2::new(16.0, 16.0));
        doc_star(ui, app, d, star, if large { "l" } else { "s" });
    }

    // 圖示視圖：圖示置中在上、檔名緊貼在圖示下方；不再用「資料夾」這種類型佔位字
    // 把檔名擠到右邊。大圖示／小圖示只差圖示大小與格子大小，排版邏輯一致。
    let tile_side = if large { 48.0 } else { 30.0 };
    let tile = Rect::from_center_size(
        Pos2::new(r.center().x, r.min.y + tile_side * 0.5 + 8.0),
        Vec2::new(tile_side, tile_side));
    doc_thumb_or_kind(ui, app, d, tile, large, resp.hovered());

    let name_y = tile.max.y + 5.0;
    let font_size = if large { 12.0 } else { 11.0 };
    let name_s = fit_text(&d.name, font_size, w - 12.0);
    ui.painter().text(Pos2::new(r.center().x, name_y), Align2::CENTER_TOP,
        name_s, FontId::proportional(font_size), Color32::from_rgb(28, 28, 28));
}

// ── 圖片模式視圖移植（自適應／網格／瀑布流；「普通」不移植）──────────────
// 影片檔縮圖統一走 vidthumb 規則：ffmpeg 抽幀、裁黑邊、剔黑屏；
// 圖片檔沿用原有縮圖管線。兩者在這裡都只是 egui 貼圖，三種排版共用同一取圖口。

fn doc_media_tex(app: &mut App, path: &Path, px: f32) -> Option<(egui::TextureId, Vec2)> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !(crate::vidthumb::is_video_ext(&ext) || crate::model::is_img_ext(&ext)) { return None; }
    if !app.thumbs.contains_key(path) && !app.thumb_pending.contains(path) {
        app.want_thumb(path, &ext, (px * 2.0).max(128.0) as u32, 1);
    }
    app.thumbs.get(path).map(|t| (t.tex.id(), t.tex.size_vec2()))
}

/// 覆蓋式畫貼圖（保留比例、裁掉多出的邊），不留變形。
fn doc_paint_cover(painter: &egui::Painter, r: Rect, tex: egui::TextureId, size: Vec2) {
    if size.x <= 0.5 || size.y <= 0.5 || r.width() <= 1.0 || r.height() <= 1.0 { return; }
    let target = r.width() / r.height();
    let src = size.x / size.y;
    let (u0, v0, u1, v1) = if src > target {
        let shown = target / src;
        ((1.0 - shown) * 0.5, 0.0, (1.0 + shown) * 0.5, 1.0)
    } else {
        let shown = src / target;
        (0.0, (1.0 - shown) * 0.5, 1.0, (1.0 + shown) * 0.5)
    };
    painter.image(tex, r, Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1)), Color32::WHITE);
}

/// 完整放入（保留比例、不裁邊、置中）：關鍵幀已去黑邊，逐幀預覽時不許再裁。
fn doc_paint_contain(painter: &egui::Painter, r: Rect, tex: egui::TextureId, size: Vec2) {
    if size.x <= 0.5 || size.y <= 0.5 || r.width() <= 1.0 || r.height() <= 1.0 { return; }
    let target = r.width() / r.height();
    let src = size.x / size.y;
    let (w, h) = if src > target {
        (r.width(), r.width() / src)
    } else {
        (r.height() * src, r.height())
    };
    let img_r = Rect::from_center_size(r.center(), Vec2::new(w, h));
    painter.image(tex, img_r, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// 檔案模式所有視圖共用的格子取圖：圖片／影片顯示縮圖，其它類型退回分類圖示。
/// hovered＝本幀指標是否在這格里；會記下 350ms 後的關鍵幀平鋪預覽錨點。
fn doc_thumb_or_kind(ui: &mut Ui, app: &mut App, d: &DocEntry, tile: Rect, large: bool, hovered: bool) {
    if !d.is_dir {
        let px = tile.width().min(tile.height());
        if let Some((tex, size)) = doc_media_tex(app, Path::new(&d.path), px) {
            doc_paint_cover(ui.painter(), tile, tex, size);
            if hovered {
                let now = ui.ctx().input(|i| i.time);
                let same = app.doc.thumb_hover.as_ref()
                    .map_or(false, |(p, _, _)| p.as_os_str() == std::ffi::OsStr::new(&d.path));
                let since = if same { app.doc.thumb_hover.as_ref().unwrap().1 } else { now };
                app.doc.thumb_hover = Some((PathBuf::from(&d.path), since, tile));
                app.doc.thumb_hover_seen = true;
            }
            return;
        }
    }
    doc_kind_tile(ui, tile, d.kind.short(), large, d.is_dir);
}

/// 縮圖懸停：350ms 後預覽。影片平鋪顯示全部關鍵幀（逐張已去黑邊剔黑屏，
/// 不受拼接檔位影響）；圖片／還沒解出關鍵幀時退回放大單張。只升級快取尺寸，不改檔案。
fn doc_draw_thumb_peek(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.thumb_hover_seen {
        app.doc.thumb_hover = None;
        return;
    }
    let Some((path, since, anchor)) = app.doc.thumb_hover.clone() else { return; };
    let now = ctx.input(|i| i.time);
    if now - since < 0.35 {
        ctx.request_repaint();
        return;
    }
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !crate::vidthumb::is_video_ext(&ext) && !crate::model::is_img_ext(&ext) { return; }
    app.want_thumb(&path, &ext, 360, 1);
    let Some(t) = app.thumbs.get(&path) else {
        ctx.request_repaint();
        return;
    };
    let (tex, size) = (t.tex.id(), t.tex.size_vec2());
    // 影片關鍵幀：TextureId／Vec2 皆 Copy，先取出避免與 app 可變借用衝突。
    let keys: Vec<(egui::TextureId, Vec2)> = t.keyframes.iter()
        .map(|h| (h.id(), h.size_vec2())).collect();
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());

    // 有關鍵幀 → 3 欄平鋪；否則單張放大。
    if keys.is_empty() {
        let w = 360.0_f32;
        let h = (w * size.y / size.x.max(1.0)).clamp(180.0, 280.0);
        let scr = ctx.screen_rect();
        let x = anchor.max.x.min(scr.max.x - w - 8.0).max(scr.min.x + 8.0);
        let y = if anchor.max.y + h + 8.0 <= scr.max.y { anchor.max.y + 6.0 }
                else { (anchor.min.y - h - 6.0).max(scr.min.y + 8.0) };
        let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
        egui::Area::new(egui::Id::new("doc_thumb_hover_preview"))
            .order(egui::Order::Tooltip).fixed_pos(rect.min).interactable(false)
            .show(ctx, |ui| {
                ui.painter().rect_filled(rect, 6.0, crate::theme::popup_fill(p.panel));
                ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0, crate::theme::frame_line(p)));
                let cap = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + 18.0));
                ui.painter().text(cap.center(), Align2::CENTER_CENTER,
                    crate::docbook::nav_trunc(&name, 34), FontId::proportional(10.5), p.accent);
                let img = Rect::from_min_max(Pos2::new(rect.min.x, cap.max.y), rect.max);
                doc_paint_cover(ui.painter(), img, tex, size);
            });
        return;
    }

    let cols = 3usize;
    let rows = (keys.len() + cols - 1) / cols;
    let cell_w = 150.0_f32;
    let cell_h = 104.0_f32;
    let gap = 5.0_f32;
    let pad = 8.0_f32;
    let cap_h = 19.0_f32;
    let w = pad * 2.0 + cols as f32 * cell_w + (cols as f32 - 1.0) * gap;
    let h = cap_h + pad + rows as f32 * cell_h + (rows as f32 - 1.0) * gap + pad;
    let scr = ctx.screen_rect();
    let x = anchor.max.x.min(scr.max.x - w - 8.0).max(scr.min.x + 8.0);
    let y = if anchor.max.y + h + 8.0 <= scr.max.y { anchor.max.y + 6.0 }
            else { (anchor.min.y - h - 6.0).max(scr.min.y + 8.0) };
    let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    egui::Area::new(egui::Id::new("doc_thumb_hover_preview"))
        .order(egui::Order::Tooltip).fixed_pos(rect.min).interactable(false)
        .show(ctx, |ui| {
            ui.painter().rect_filled(rect, 6.0, crate::theme::popup_fill(p.panel));
            ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0, crate::theme::frame_line(p)));
            let cap = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + cap_h));
            let label = format!("{}  ·  {} 幀關鍵幀", crate::docbook::nav_trunc(&name, 22), keys.len());
            ui.painter().text(cap.center(), Align2::CENTER_CENTER,
                label, FontId::proportional(10.5), p.accent);
            for (i, (kt, ksz)) in keys.iter().enumerate() {
                let cx = i % cols;
                let cy = i / cols;
                let cell = Rect::from_min_size(
                    Pos2::new(rect.min.x + pad + cx as f32 * (cell_w + gap),
                              cap.max.y + cy as f32 * (cell_h + gap)),
                    Vec2::new(cell_w, cell_h));
                // 舊碼用深灰(24)墊底，等於把剛裁掉的黑邊又畫回去；改跟浮層同色。
                ui.painter().rect_filled(cell, 3.0, crate::theme::popup_fill(p.panel));
                doc_paint_contain(ui.painter(), cell, *kt, *ksz);
            }
        });
}

/// 四視圖共用的媒體磚：資料夾用山巒卡，圖片／影片用 ffmpeg／圖片縮圖。
fn doc_media_tile(ui: &mut Ui, app: &mut App, d: &DocEntry, w: f32, h: f32, pane: usize, row: usize) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let selected = app.doc.panes[pane].sel.as_deref() == Some(d.path.as_str())
        || app.doc.panes[pane].sel_multi.iter().any(|p| p == &d.path);
    ui.painter().rect_filled(r, 6.0, Color32::WHITE);
    doc_zebra(ui, r, pane, app.doc.active_pane == pane, row);
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
    fx_row(ui, app, d, r, resp.hovered(), selected, pane);
    if resp.clicked() {
        let multi = ui.ctx().input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if multi { app.doc.panes[pane].select_toggle(d.path.clone()); }
        else { app.doc.panes[pane].select_one(d.path.clone()); }
    }
    if resp.drag_started() {
        let ask = ui.ctx().input(|i| i.modifiers.alt);
        doc_box_drag_begin(app, d, selected, pane, ask);
    }
    doc_right_drag_begin(ui, app, r, d, selected, pane);
    doc_register_row(app, d, r, pane);
    if resp.double_clicked() && app.doc.box_drag.is_none() {
        let ext = Path::new(&d.path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if crate::vidthumb::is_video_ext(&ext) {
            crate::vidthumb::open_video(&d.path);
        } else {
            doc_open_entry(app, pane, &d.path);
        }
    }
    let image_r = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.max.y - 22.0));
    let ext = Path::new(&d.path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let media = !d.is_dir && (crate::vidthumb::is_video_ext(&ext) || crate::model::is_img_ext(&ext));
    if media {
        doc_thumb_or_kind(ui, app, d, image_r, false, resp.hovered());
    } else {
        doc_kind_tile(ui, Rect::from_center_size(image_r.center(), Vec2::new(34.0, 34.0)),
            d.kind.short(), false, d.is_dir);
    }
    if !d.is_dir {
        let star = Rect::from_min_size(Pos2::new(r.max.x - 22.0, r.min.y + 5.0), Vec2::new(15.0, 15.0));
        doc_star(ui, app, d, star, if w > 130.0 { "ml" } else { "ms" });
    }
    let label = Rect::from_min_max(Pos2::new(r.min.x + 1.0, r.max.y - 22.0), Pos2::new(r.max.x - 1.0, r.max.y - 1.0));
    ui.painter().rect_filled(label, 0.0, Color32::from_rgba_unmultiplied(28, 30, 38, 205));
    ui.painter().text(label.center(), Align2::CENTER_CENTER,
        fit_text(&d.name, 10.5, w - 8.0), FontId::proportional(10.5), Color32::WHITE);
}

/// 自適應視圖：依可用寬度現算欄數，格子跟著視窗伸縮。
fn doc_view_fit(ui: &mut Ui, app: &mut App, list: &[DocEntry], pane: usize, w: f32) {
    const GAP: f32 = 10.0;
    let cols = ((w + GAP) / (112.0 + GAP)).floor().max(2.0).min(10.0) as usize;
    let cell_w = (w - GAP * (cols - 1) as f32) / cols as f32;
    egui::Grid::new(format!("doc_fit_{}", pane)).num_columns(cols)
        .spacing(Vec2::new(GAP, GAP)).show(ui, |ui| {
            for (k, d) in list.iter().enumerate() {
                doc_media_tile(ui, app, d, cell_w, cell_w * 0.82, pane, k);
                if (k + 1) % cols == 0 { ui.end_row(); }
            }
            if list.len() % cols != 0 { ui.end_row(); }
        });
}

/// 網格視圖：固定正方形大格（影片縮圖亦照原始比例裁切填入）。
fn doc_view_grid(ui: &mut Ui, app: &mut App, list: &[DocEntry], pane: usize, w: f32) {
    const GAP: f32 = 12.0;
    let cols = ((w + GAP) / (168.0 + GAP)).floor().max(2.0).min(6.0) as usize;
    let cell = (w - GAP * (cols - 1) as f32) / cols as f32;
    egui::Grid::new(format!("doc_grid_view_{}", pane)).num_columns(cols)
        .spacing(Vec2::new(GAP, GAP)).show(ui, |ui| {
            for (k, d) in list.iter().enumerate() {
                doc_media_tile(ui, app, d, cell, cell, pane, k);
                if (k + 1) % cols == 0 { ui.end_row(); }
            }
            if list.len() % cols != 0 { ui.end_row(); }
        });
}

/// 瀑布流視圖：欄高依貼圖比例分配，短片縮圖不会被拉成方形。
fn doc_view_mason(ui: &mut Ui, app: &mut App, list: &[DocEntry], pane: usize, w: f32) {
    const GAP: f32 = 10.0;
    let cols = ((w + GAP) / (140.0 + GAP)).floor().max(2.0).min(6.0) as usize;
    let cw = (w - GAP * (cols - 1) as f32) / cols as f32;
    let mut buckets: Vec<Vec<&DocEntry>> = vec![Vec::new(); cols];
    for (i, d) in list.iter().enumerate() { buckets[i % cols].push(d); }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
        for (ci, bucket) in buckets.iter().enumerate() {
            ui.allocate_ui_with_layout(Vec2::new(cw, 0.0),
                egui::Layout::top_down(egui::Align::Min), |ui| {
                    let _ = ci;
                    ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                    for (j, d) in bucket.iter().enumerate() {
                        let ratio = doc_media_tex(app, Path::new(&d.path), cw)
                            .map(|(_, s)| (s.y / s.x).clamp(0.62, 1.55))
                            .unwrap_or(0.78);
                        doc_media_tile(ui, app, d, cw, cw * ratio + 22.0, pane, j * cols + ci);
                    }
                });
        }
    });
}

/// 清單列：圖示＋名稱＋副檔名。
fn doc_list_row(ui: &mut Ui, app: &mut App, d: &DocEntry, pane: usize, row: usize) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click_and_drag());
    let selected = app.doc.panes[pane].sel.as_deref() == Some(d.path.as_str())
        || app.doc.panes[pane].sel_multi.iter().any(|p| p == &d.path);
    // 斑馬線先鋪，Pulse 選取／hover 板再疊上去。
    doc_zebra(ui, r, pane, app.doc.active_pane == pane, row);
    fx_row(ui, app, d, r, resp.hovered(), selected, pane);
    if resp.clicked() {
        let multi = ui.ctx().input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if multi { app.doc.panes[pane].select_toggle(d.path.clone()); } else { app.doc.panes[pane].select_one(d.path.clone()); }
    }
    if resp.drag_started() {
        let ask = ui.ctx().input(|i| i.modifiers.alt);
        doc_box_drag_begin(app, d, selected, pane, ask);
    }
    doc_right_drag_begin(ui, app, r, d, selected, pane);
    doc_register_row(app, d, r, pane);
    if resp.double_clicked() && app.doc.box_drag.is_none() { doc_open_entry(app, pane, &d.path); }

    let tile = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.center().y - 11.0), Vec2::new(22.0, 22.0));
    doc_thumb_or_kind(ui, app, d, tile, false, resp.hovered());
    ui.painter().text(Pos2::new(tile.max.x + 10.0, r.center().y), Align2::LEFT_CENTER,
        &d.name, FontId::proportional(13.0), Color32::from_rgb(28, 28, 28));
    let right = if d.is_dir { "資料夾".into() } else { d.ext.to_uppercase() };
    ui.painter().text(Pos2::new(r.max.x - 90.0, r.center().y), Align2::RIGHT_CENTER,
        right, FontId::proportional(10.0), Color32::from_rgb(130, 130, 130));
}

/// 目前列寬換算成三條分隔線的 x 座標（名稱欄吃掉剩下寬度）。
/// 拖過的列寬存在 DocUi 並隨資料夾視圖記憶持久化；視窗變窄時按比例收回，名稱永不小於 COL_MIN。
fn doc_details_col_x(app: &App, w: f32) -> [f32; 3] {
    let mut widths = [COL_TYPE, COL_SIZE, COL_DATE];
    for (i, v) in app.doc.col_widths.iter().take(3).enumerate() { widths[i] = (*v).max(COL_MIN); }
    let budget = (w - COL_MIN).max(COL_MIN * 3.0);
    let used: f32 = widths.iter().sum();
    if used > budget {
        let k = budget / used;
        for x in &mut widths { *x = (*x * k).max(COL_MIN); }
    }
    [w - widths[0] - widths[1] - widths[2], w - widths[1] - widths[2], w - widths[2]]
}

/// 詳細資訊表頭（以子區原點為基準，不能從 (0,0) 起算，否則畫到螢幕左上角）。
/// 單擊＝設為主鍵（再點反向）；Shift+點＝追加／切換次要鍵，表頭直接顯示優先序與方向。
/// 兩列之間 6px 分隔線可拖寬；右側「分組」鈕開分組選單（這兩樣都不設捲動條）。
#[allow(clippy::too_many_arguments)]
fn doc_details_header(ui: &mut Ui, app: &mut App, w: f32, pane: usize, active: bool) {
    let o = ui.min_rect().min;
    let r = Rect::from_min_size(o, Vec2::new(w, 24.0));
    // 效果圖：列標題整條就是該欄色，激活飽和、未激活淡。
    let head_c = doc_pane_color(pane, active);
    ui.painter().rect_filled(r, 0.0, head_c);

    // ── 列寬拖把：先算新寬度，後面的欄名與資料列都用同一份結果 ─────────
    let xs = doc_details_col_x(app, w);
    let edge_keys = ["type", "size", "modified"];
    for (idx, x) in xs.iter().enumerate() {
        let er = Rect::from_min_size(Pos2::new(o.x + *x - 3.0, r.min.y), Vec2::new(6.0, r.height()));
        let eid = egui::Id::new(("doc_col_edge", pane, edge_keys[idx]));
        let e = ui.interact(er, eid, Sense::click_and_drag());
        if e.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
        if e.dragged() {
            let dx = e.drag_delta().x;
            let mut widths = [COL_TYPE, COL_SIZE, COL_DATE];
            for (i, v) in app.doc.col_widths.iter().take(3).enumerate() { widths[i] = (*v).max(COL_MIN); }
            let other: f32 = widths.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, v)| *v).sum();
            let max_w = (w - COL_MIN - other).max(COL_MIN);
            let new = (widths[idx] - dx).clamp(COL_MIN, max_w);
            while app.doc.col_widths.len() <= idx { app.doc.col_widths.push(0.0); }
            app.doc.col_widths[idx] = new;
        }
        if e.drag_stopped() { doc_save_view_now(app, pane); }
    }
    let xs = doc_details_col_x(app, w);

    let cols: [(&str, &str, f32); 4] = [
        ("name", "名稱", 0.0),
        ("type", "類型", xs[0]),
        ("size", "大小", xs[1]),
        ("modified", "修改日期", xs[2]),
    ];
    // 實色底：激活欄白字、未激活欄深字。
    let col = if active { Color32::from_rgb(245, 245, 245) } else { Color32::from_rgb(70, 70, 70) };
    let cur_key = app.doc.sort_rules.first().map(|r| r.key.clone()).unwrap_or_else(|| app.doc.sort_key.clone());
    let cur_desc = app.doc.sort_rules.first().map(|r| r.desc).unwrap_or(app.doc.sort_desc);
    for (key, label, x) in cols {
        let right = match key {
            "name" => xs[0],
            "type" => xs[1],
            "size" => xs[2],
            _ => w,
        };
        let cr = Rect::from_min_size(Pos2::new(o.x + x, r.min.y), Vec2::new((right - x).max(COL_MIN), r.height()));
        let resp = ui.interact(cr, egui::Id::new(("doc_sort_col", pane, key)), Sense::click());
        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        let mark = if let Some(i) = app.doc.sort_rules.iter().position(|z| z.key == key) {
            format!(" {}{}", if app.doc.sort_rules[i].desc { "↓" } else { "↑" }, i + 1)
        } else if app.doc.sort_rules.is_empty() && cur_key == key {
            format!(" {}", if cur_desc { "↓" } else { "↑" })
        } else { String::new() };
        ui.painter().text(Pos2::new(o.x + x + 8.0, r.center().y), Align2::LEFT_CENTER,
            format!("{}{}", label, mark), FontId::proportional(11.0), col);
        if resp.clicked() {
            let shift = ui.ctx().input(|i| i.modifiers.shift);
            if shift {
                let rules = &mut app.doc.sort_rules;
                if let Some(pos) = rules.iter().position(|z| z.key == key) {
                    rules[pos].desc = !rules[pos].desc;
                } else {
                    rules.push(docbook::DocSortRule { key: key.to_string(), desc: false });
                }
                if let Some(first) = rules.first() {
                    app.doc.sort_key = first.key.clone();
                    app.doc.sort_desc = first.desc;
                }
            } else {
                let desc = if cur_key == key { !cur_desc } else { false };
                app.doc.sort_rules = vec![docbook::DocSortRule { key: key.to_string(), desc }];
                app.doc.sort_key = key.to_string();
                app.doc.sort_desc = desc;
            }
            doc_save_view_now(app, pane);
        }
    }
    // 分組選單入口：放在名稱欄右端，與排序標題同一列，不擠壓資料欄。
    let gr = Rect::from_min_size(Pos2::new(o.x + xs[0] - 46.0, r.min.y + 2.0), Vec2::new(42.0, 20.0));
    let g = ui.interact(gr, egui::Id::new(("doc_group_btn", pane)), Sense::click());
    ui.painter().text(gr.center(), Align2::CENTER_CENTER, "▤ 分組",
        FontId::proportional(10.0), if g.hovered() { Color32::from_rgb(28, 28, 28) } else { col });
    if g.clicked() { app.doc.group_menu = Some((gr.min.x, r.max.y + 2.0)); }

    // 佔位推進，讓後面的列從表頭下方開始。
    let _ = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
}

/// 詳細資訊一列：名稱／類型／大小／修改日期。
fn doc_details_row(ui: &mut Ui, app: &mut App, d: &DocEntry, w: f32, pane: usize, row: usize) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click_and_drag());
    let selected = app.doc.panes[pane].sel.as_deref() == Some(d.path.as_str())
        || app.doc.panes[pane].sel_multi.iter().any(|p| p == &d.path);
    doc_zebra(ui, r, pane, app.doc.active_pane == pane, row);
    fx_row(ui, app, d, r, resp.hovered(), selected, pane);
    if resp.clicked() {
        let multi = ui.ctx().input(|i| i.modifiers.ctrl || i.modifiers.shift);
        if multi { app.doc.panes[pane].select_toggle(d.path.clone()); } else { app.doc.panes[pane].select_one(d.path.clone()); }
    }
    if resp.drag_started() {
        let ask = ui.ctx().input(|i| i.modifiers.alt);
        doc_box_drag_begin(app, d, selected, pane, ask);
    }
    doc_right_drag_begin(ui, app, r, d, selected, pane);
    doc_register_row(app, d, r, pane);
    if resp.double_clicked() && app.doc.box_drag.is_none() { doc_open_entry(app, pane, &d.path); }

    let xs = doc_details_col_x(app, w);
    let (x_type, x_size, x_date) = (xs[0], xs[1], xs[2]);

    let tile = Rect::from_min_size(Pos2::new(r.min.x + 8.0, r.center().y - 11.0), Vec2::new(22.0, 22.0));
    doc_thumb_or_kind(ui, app, d, tile, false, resp.hovered());
    ui.painter().text(Pos2::new(tile.max.x + 10.0, r.center().y), Align2::LEFT_CENTER,
        &d.name, FontId::proportional(13.0), Color32::from_rgb(28, 28, 28));
    let type_label = if d.is_dir { "資料夾" } else { d.kind.label() };
    let size_label = if d.is_dir { "—".into() } else { docbook::fmt_size(d.size_bytes) };
    ui.painter().text(Pos2::new(r.min.x + x_type + 8.0, r.center().y), Align2::LEFT_CENTER,
        type_label, FontId::proportional(11.0), Color32::from_rgb(80, 80, 80));
    ui.painter().text(Pos2::new(r.min.x + x_size + 8.0, r.center().y), Align2::LEFT_CENTER,
        size_label, FontId::proportional(11.0), Color32::from_rgb(80, 80, 80));
    ui.painter().text(Pos2::new(r.min.x + x_date + 8.0, r.center().y), Align2::LEFT_CENTER,
        docbook::fmt_date(d.modified), FontId::proportional(11.0), Color32::from_rgb(80, 80, 80));
}

/// 從落點 id 反查資料夾；只有資料夾落點才提供「建立捷徑」。
fn doc_drop_target_dir(app: &App, id: &str) -> Option<PathBuf> {
    if let Some(p) = id.strip_prefix("__doccrumb|") { return Some(PathBuf::from(p)); }
    if id == "__pane0__" { return Some(PathBuf::from(app.doc.panes[0].cur_path())); }
    if id == "__pane1__" { return Some(PathBuf::from(app.doc.panes[1].cur_path())); }
    if let Ok(n) = id.parse::<u64>() {
        return app.cfg.doc_boxes.iter().find(|b| b.id == n).map(|b| PathBuf::from(&b.path));
    }
    None
}

/// 右拖動作層四種互斥模式：壓縮方案／回收桶／失效箱／一般目錄。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DocDropMenuMode { Zip, Recycle, MissingBox, Dir }

fn doc_drop_menu_mode(is_zip: bool, is_recycle: bool, missing_box: bool) -> DocDropMenuMode {
    if is_zip { DocDropMenuMode::Zip }
    else if is_recycle { DocDropMenuMode::Recycle }
    else if missing_box { DocDropMenuMode::MissingBox }
    else { DocDropMenuMode::Dir }
}

/// 右拖／Alt+拖放手後的動作選択層：移動／複製／建立捷徑／取消。
/// 只在此刻才問，選下去才做事；Esc 或點外面都當取消，改動仍走既有安全守衛。
fn doc_box_drop_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((target, paths, from, x, y)) = app.doc.box_drop_menu.clone() else { return; };
    let target_dir = doc_drop_target_dir(app, &target);
    let can_link = target_dir.as_ref().map(|d| d.is_dir()).unwrap_or(false);
    // 方案鈕／密碼方案色塊不是目錄，右拖到它只問「壓縮」；回收桶只問「送到回收桶」；
    // 失效箱不給移動／複製，免得選了才在落地時才被拒絕。
    let is_zip = docbook::zip_preset_drop_index(&target).is_some()
        || docbook::pw_preset_drop_index(&target).is_some();
    let is_recycle = target == "__recycle__";
    let missing_box = target.parse::<u64>().ok()
        .and_then(|n| app.cfg.doc_boxes.iter().find(|b| b.id == n))
        .map(|b| crate::docbook::box_path_missing(&b.path)).unwrap_or(false);
    let mode = doc_drop_menu_mode(is_zip, is_recycle, missing_box);
    let mut close = false;
    let mut choice: Option<&'static str> = None;
    let resp = egui::Window::new("拖放動作")
        .id(egui::Id::new("doc_box_drop_menu"))
        .order(egui::Order::Tooltip)
        .title_bar(false).resizable(false).collapsible(false).movable(false)
        .fixed_pos(Pos2::new(x, y))
        .min_size(Vec2::new(170.0, 120.0))
        .frame(egui::Frame::none()
            .fill(crate::theme::popup_fill(p.panel))
            .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
            .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
            .inner_margin(egui::Margin::same(8.0))
            .shadow(crate::theme::pulse_frame_shadow()))
        .show(ctx, |ui| {
            ui.set_min_width(170.0);
            match mode {
                DocDropMenuMode::Zip => {
                    if ui.button("按此方案壓縮").clicked() { choice = Some("zip"); }
                }
                DocDropMenuMode::Recycle => {
                    if ui.button("移到資源回收桶").clicked() { choice = Some("recycle"); }
                }
                DocDropMenuMode::MissingBox => {
                    ui.label(RichText::new("箱子路徑失效，請先修正").color(wa("銀朱")).size(11.0));
                }
                DocDropMenuMode::Dir => {
                    if ui.button("移動到此處").clicked() { choice = Some("move"); }
                    if ui.button("複製到此處").clicked() { choice = Some("copy"); }
                    if ui.add_enabled(can_link, egui::Button::new("建立捷徑")).clicked() { choice = Some("link"); }
                }
            }
            ui.separator();
            if ui.button("取消").clicked() { close = true; }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
    if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
        if let (Some(q), Some(r)) = (ctx.pointer_latest_pos(), resp.as_ref()) {
            if !r.response.rect.contains(q) { close = true; }
        }
    }
    if close || choice.is_some() {
        app.doc.box_drop_menu = None;
    }
    match choice {
        Some("zip") => doc_box_apply_drop_copy(app, &target, &paths, from, None),
        Some("recycle") => doc_box_apply_drop_copy(app, &target, &paths, from, None),
        Some("move") => doc_box_apply_drop_copy(app, &target, &paths, from, Some(false)),
        Some("copy") => doc_box_apply_drop_copy(app, &target, &paths, from, Some(true)),
        Some("link") => {
            let mut done = 0usize;
            let mut failed = 0usize;
            if let Some(dir) = target_dir.filter(|d| d.is_dir()) {
                for src in &paths {
                    let p = Path::new(src);
                    if p.exists() && crate::shellmenu::make_shortcut(p, &dir).is_ok() { done += 1; }
                    else { failed += 1; }
                }
            }
            app.doc.panes[from].clear_sel();
            app.doc.msg = Some((format!("已建立捷徑 {} 項，失敗 {} 項", done, failed), app.tick as f64));
            doc_scan_async(app);
        }
        _ => {}
    }
}

#[cfg(test)]
mod box_drop_menu_tests {
    use super::*;

    #[test]
    fn drop_menu_modes_are_mutually_exclusive() {
        // 壓縮方案優先於回收桶與失效箱：方案鈕不是目錄，不能被當成歸檔目標。
        assert_eq!(doc_drop_menu_mode(true, true, true), DocDropMenuMode::Zip);
        // 回收桶優先於失效箱：只問「送到回收桶」，不給移動／複製／捷徑。
        assert_eq!(doc_drop_menu_mode(false, true, true), DocDropMenuMode::Recycle);
        // 失效箱只提示修正路徑，不給會在落地時被拒絕的動作。
        assert_eq!(doc_drop_menu_mode(false, false, true), DocDropMenuMode::MissingBox);
        // 一般目錄才給移動／複製／建立捷徑。
        assert_eq!(doc_drop_menu_mode(false, false, false), DocDropMenuMode::Dir);
    }
}

/// Details 表頭「分組」鈕的選單：只改顯示分組，不碰資料源／nav_mode。
fn doc_group_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((x, y)) = app.doc.group_menu else { return; };
    let mut close = false;
    let mut chosen: Option<&'static str> = None;
    let resp = egui::Window::new("分組")
        .id(egui::Id::new("doc_group_menu"))
        .order(egui::Order::Tooltip)
        .title_bar(false).resizable(false).collapsible(false).movable(false)
        .fixed_pos(Pos2::new(x, y))
        .min_size(Vec2::new(140.0, 160.0))
        .frame(egui::Frame::none()
            .fill(crate::theme::popup_fill(p.panel))
            .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
            .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
            .inner_margin(egui::Margin::same(8.0))
            .shadow(crate::theme::pulse_frame_shadow()))
        .show(ctx, |ui| {
            ui.set_min_width(140.0);
            for (value, label) in [("", "不分組"), ("type", "依類型"), ("date", "依修改日期"),
                ("ext", "依副檔名"), ("name", "依名稱首字")] {
                let on = app.doc.group_by == value;
                if ui.selectable_label(on, label).clicked() { chosen = Some(value); }
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
    if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
        if let (Some(q), Some(r)) = (ctx.pointer_latest_pos(), resp.as_ref()) {
            if !r.response.rect.contains(q) { close = true; }
        }
    }
    if let Some(value) = chosen {
        app.doc.group_by = value.to_string();
        app.doc.group_menu = None;
        let pane = app.doc.active_pane;
        doc_save_view_now(app, pane);
        return;
    }
    if close { app.doc.group_menu = None; }
}

/// 開任一右鍵選單前先關掉其餘所有右鍵浮層，保證同一時刻只有一個選單。
/// 避免舊 Area 壓在最上層吃掉下一次右鍵——這是「右鍵有時彈不出來」的根因之一。
fn doc_close_all_ctx(app: &mut App) {
    app.doc.doc_ctx_open = false;
    app.doc.tab_ctx_open = false;
    app.doc.addr_menu = None;
    app.doc.addr_pop = None;
    app.doc.addr_dd = None;
    app.doc.addr_dd_fav_open = false;
    app.doc.group_ctx = None;
    // 這兩個之前漏清：右鍵會話磚／地址欄收藏時，先前開著的主頁或盒子選單
    // 仍留在畫面上，兩個選單疊在一起。
    app.doc.session_tile_menu = None;
    app.doc.addr_fav_ctx = None;
    app.doc.home_fav_ctx = None;
    app.doc.home_bg_menu = None;
    app.doc.doc_box_menu = None;
    app.doc.fav_item_ctx = None;
    app.doc.box_drop_menu = None;
    app.doc.group_menu = None;
    // 壓縮方案／密碼方案兩條色塊帶的右鍵選單是後來加的，統一關單之前漏了這四個：
    // 切主標籤或點別處只清上面那些，這四個還留著 → 下次開單時舊錨點一起冒出來。
    app.doc.zip_preset_blank_menu = None;
    app.doc.zip_pw_blank_menu = None;
    app.doc.zip_preset_tile_menu = None;
    app.doc.zip_pw_tile_menu = None;
}

/// 文件模式右鍵選單（基礎框架：開啟／收藏切換／重新整理／退出）。
/// 右鍵選單與 ribbon「更多」選單共用的執行體。
/// 兩邊只負責列標題與命中判定，真正動作只有這一份，避免新增一處入口就漏一條邏輯。
/// 回傳 true＝這條標題有對應動作。
fn doc_menu_apply(
    ctx: &egui::Context,
    app: &mut App,
    label: &str,
    sel: &Option<String>,
    sel_all: &[String],
    pane: usize,
) -> bool {
    match label {
        "開啟文件（系統預設程式）" => { if let Some(p) = sel { docbook::open_path(p); } }
        "加入收藏" | "移出收藏" => {
            if let Some(p) = sel {
                docbook::toggle_favorite(&mut app.cfg, p, app.tick as f64);
                app.mark_cfg_dirty();
            }
        }
        "複製完整路徑" => {
            match crate::docops::copy_text(&sel_all.join("\n")) {
                Ok(()) => {
                    app.doc.msg = Some((format!("已複製 {} 條完整路徑", sel_all.len()), app.tick as f64));
                    app.doc.fx.copy_pop.trigger(ctx.input(|i| i.time), 240.0, 1200.0);
                }
                Err(e) => app.doc.msg = Some((format!("複製失敗：{}", e), app.tick as f64)),
            }
        }
        "複製到暫存盤" => doc_stage_add_selected(app, false),
        "剪下到暫存盤" => doc_stage_add_selected(app, true),
        "貼上到此欄（暫存盤）" => {
            let cut = app.doc.stage_cut;
            let paths = app.doc.stage.clone();
            if doc_transfer_to_pane(app, &paths, pane, cut) {
                app.doc.stage.clear();
                app.doc.stage_cut = false;
            }
        }
        "複製到另一欄" | "移動到另一欄" => {
            let target = 1 - app.doc.active_pane;
            let cut = label.contains("移動");
            doc_transfer_to_pane(app, sel_all, target, cut);
            app.doc.panes[pane].clear_sel();
        }
        "新增資料夾" => doc_new_folder(app),
        "批次重新命名" => { app.doc.ren_open = true; }
        "計算校驗和（DC）" => dc_checksum(app),
        "加入常用目錄（DC）" => hotdir_add_current(app),
        "計算目錄空間（DC）" => dc_dir_stats(app),
        "比較兩欄目錄（DC）" => dc_compare(app),
        "保存目前雙欄為會話" => {
            let name = doc_session_auto_name(app);
            session_save_current(app, &name);
        }
        "管理會話（Ctrl+Shift+T）" => {
            app.doc.doc_set_tab = "會話".into();
            app.doc.doc_set_open = true;
        }
        "移到資源回收桶" => doc_delete_sel(app),
        "複製到此欄（暫存盤）" | "移動到此欄（暫存盤）" | "暫存盤：複製到此欄" | "暫存盤：移動到此欄" => {
            let cut = label.contains("移動");
            let dest = app.doc.panes[pane].cur_path();
            if dest.is_empty() {
                app.doc.msg = Some(("這一欄還沒有資料夾".into(), app.tick as f64));
            } else {
                let (pairs, errs) = crate::docops::Stage::drop(&app.doc.stage, &PathBuf::from(&dest), cut);
                let ok = pairs.len();
                if !pairs.is_empty() {
                    let op = if cut { crate::docops::DocUndoOp::moves(pairs) } else { crate::docops::DocUndoOp::copies(pairs) };
                    let name = op.label.clone();
                    crate::docops::push_undo(&mut app.doc.undo, &mut app.doc.redo, op);
                    if errs.is_empty() {
                        app.doc.stage.clear();
                        app.doc.stage_cut = false;
                        app.doc.msg = Some((format!("{}完成，可撤銷", name), app.tick as f64));
                    } else {
                        app.doc.msg = Some((format!("部分{}：成功 {} 項，失敗 {} 項（{}）",
                            name, ok, errs.len(), errs.first().map(String::as_str).unwrap_or("")), app.tick as f64));
                    }
                    doc_scan_async(app);
                } else {
                    app.doc.msg = Some((format!("暫存盤操作失敗：{}", errs.first().map(String::as_str).unwrap_or("未知錯誤")), app.tick as f64));
                }
            }
        }
        "重新整理" => doc_scan_async(app),
        "設定" => { app.doc.doc_set_open = true; }
        _ => return false,
    }
    true
}

/// ribbon「更多」選單：把右鍵選單的功能補進功能區，不另寫一套動作。
/// 只列常用檔案操作；壓縮已有獨立「壓縮」主標籤，不在這裡重複。
fn doc_ribbon_more_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let id = egui::Id::new("doc_rib_more");
    let Some(anchor) = ctx.data(|d| d.get_temp::<Pos2>(id)) else { return };
    let pane = app.doc.active_pane;
    let sel = app.doc.panes[pane].sel.clone();
    let sel_all = app.doc.panes[pane].selected();
    let has_sel = !sel_all.is_empty();
    let fav = sel.as_ref().map(|s| docbook::is_favorited(&app.cfg, s)).unwrap_or(false);
    let mut rows: Vec<(&str, bool)> = vec![
        ("新增資料夾", true),
        (if fav { "移出收藏" } else { "加入收藏" }, sel.is_some()),
        ("複製完整路徑", has_sel),
        ("複製到暫存盤", has_sel),
        ("剪下到暫存盤", has_sel),
        ("貼上到此欄（暫存盤）", !app.doc.stage.is_empty()),
        ("複製到另一欄", has_sel),
        ("移動到另一欄", has_sel),
        ("批次重新命名", has_sel),
        ("移到資源回收桶", has_sel),
        ("保存目前雙欄為會話", true),
        ("加入常用目錄（DC）", true),
        ("計算目錄空間（DC）", true),
        ("計算校驗和（DC）", true),
        ("比較兩欄目錄（DC）", true),
        ("重新整理", true),
        ("設定", true),
    ];
    let menu_w = 218.0f32;
    let row_h = 26.0f32;
    let full_h = 8.0 + rows.len() as f32 * row_h + 6.0;
    let screen = ctx.screen_rect();
    let h = full_h.min((screen.max.y - anchor.y - 10.0).max(80.0));
    let x = anchor.x.min(screen.max.x - menu_w - 8.0).max(screen.min.x + 8.0);
    let y = anchor.y.min(screen.max.y - h - 8.0).max(screen.min.y + 8.0);
    let mut close = false;
    let mut fired: Option<String> = None;
    let shown = egui::Area::new(id.with("area"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(menu_w, h), Sense::hover());
            ui.painter().rect_filled(rect, 8.0, Color32::WHITE);
            ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, Color32::from_rgb(226, 226, 226)));
            let scroll_id = id.with("scroll");
            let mut off: f32 = ctx.data(|d| d.get_temp(scroll_id).unwrap_or(0.0));
            let max_off = (full_h - h).max(0.0);
            if ui.rect_contains_pointer(rect) {
                let w = ctx.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
                if w.abs() > 0.1 { off = (off - w.signum() * 52.0).clamp(0.0, max_off); }
            }
            ctx.data_mut(|d| d.insert_temp(scroll_id, off));
            let clip = Rect::from_min_max(Pos2::new(x + 4.0, y + 4.0), Pos2::new(x + menu_w - 4.0, y + h - 4.0));
            ui.set_clip_rect(clip);
            for (i, (label, enabled)) in rows.drain(..).enumerate() {
                let ry = y + 4.0 + i as f32 * row_h - off;
                let r = Rect::from_min_size(Pos2::new(x + 4.0, ry), Vec2::new(menu_w - 8.0, row_h - 2.0));
                if !r.intersects(clip) { continue; }
                let resp = ui.interact(r, id.with(("row", i)), Sense::click());
                if resp.hovered() && enabled {
                    ui.painter().rect_filled(r, 5.0, Color32::from_rgb(240, 240, 240));
                }
                let ink = if enabled { Color32::from_rgb(40, 40, 40) } else { Color32::from_rgb(180, 180, 180) };
                ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                    label, FontId::proportional(12.0), ink);
                if resp.clicked() && enabled {
                    fired = Some(label.to_string());
                    close = true;
                }
            }
        });
    let mb = shown.response.rect.expand(4.0);
    let ptr = ctx.pointer_latest_pos();
    if ctx.input(|i| i.pointer.primary_clicked())
        && ptr.map(|q| !mb.contains(q)).unwrap_or(false)
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        close = true;
    }
    if let Some(label) = fired {
        let _ = doc_menu_apply(ctx, app, &label, &sel, &sel_all, pane);
    }
    if close {
        ctx.data_mut(|d| { d.remove_temp::<Pos2>(id); d.remove_temp::<f32>(id.with("scroll")); });
    }
    let _ = p;
}

/// 雙視窗檔案清單「空白處」右鍵菜單：照 Windows 資源管理器排列——
/// 貼上（頂端膠囊）｜查看▸／排序方式▸／分組依據▸｜新建▸／內容｜新建資料夾｜顯示更多選項。
/// 每個子選單都改既有的 view／sort_key／sort_desc／group_by 狀態，不是擺設。
fn doc_blank_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal, x: f32, y: f32) {
    let pane = app.doc.doc_ctx_pane.min(1);
    let cur = app.doc.panes[pane].cur_path();
    // 子選單：0 無／1 查看／2 排序／3 分組／4 新建。
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Sub { None, View, Sort, Group, New }
    let sub_id = egui::Id::new("doc_blank_ctx_sub");
    let mut sub: Sub = ctx.data(|d| d.get_temp::<u8>(sub_id).unwrap_or(0)).into();
    impl From<u8> for Sub {
        fn from(v: u8) -> Self {
            match v { 1 => Sub::View, 2 => Sub::Sort, 3 => Sub::Group, 4 => Sub::New, _ => Sub::None }
        }
    }
    impl From<Sub> for u8 {
        fn from(s: Sub) -> Self {
            match s { Sub::None => 0, Sub::View => 1, Sub::Sort => 2, Sub::Group => 3, Sub::New => 4 }
        }
    }

    let menu_w = 226.0f32;
    let rows = 8.0f32; // 文字列數（查看/排序/分組/新建/內容/新建資料夾/顯示更多）
    let menu_h = 12.0 + 42.0 + rows * 25.0 + 12.0;
    let screen = ctx.screen_rect();
    let opened_at: f64 = ctx.data(|d| d.get_temp(egui::Id::new("doc_ctx_opened_at"))).unwrap_or(0.0);
    let flip_id = egui::Id::new("doc_blank_ctx_flip");
    let flip_up: bool = {
        let prev: Option<(f64, bool)> = ctx.data(|d| d.get_temp(flip_id));
        match prev {
            Some((t, f)) if (t - opened_at).abs() < 1e-4 => f,
            _ => {
                let f = y + menu_h + 12.0 > screen.max.y;
                ctx.data_mut(|d| d.insert_temp(flip_id, (opened_at, f)));
                f
            }
        }
    };
    let mx = x.min(screen.max.x - menu_w - 8.0).max(screen.min.x + 8.0);
    let my = if flip_up {
        (y - menu_h - 6.0).max(screen.min.y + 8.0)
    } else {
        y.min(screen.max.y - menu_h - 8.0).max(screen.min.y + 8.0)
    };

    let mut close = false;
    let mut cap_pick: Option<usize> = None;
    let mut menu_box = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
    let cap_items = crate::capsule::capsule_items(crate::capsule::CapsuleScene::Doc);
    // 空白處菜單頂端只放「貼上」等少數：其餘動作都在文字列，避免重複。
    let cap_disabled = vec![false; cap_items.len()];
    let cap_active = vec![false; cap_items.len()];
    let cap_sep = vec![false; cap_items.len()];
    let cap_anchor_y = if flip_up { my + 12.0 + rows * 25.0 } else { my + 6.0 };

    egui::Area::new(egui::Id::new("doc_blank_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(mx, my))
        .show(ctx, |ui| {
            let (box_rect, _) = ui.allocate_exact_size(Vec2::new(menu_w, menu_h), Sense::hover());
            menu_box = box_rect;
            ui.painter().rect_filled(box_rect, 8.0, Color32::from_rgb(255, 255, 255));
            ui.painter().rect_stroke(box_rect, 8.0, Stroke::new(1.0, Color32::from_rgb(226, 226, 226)));
            let o = box_rect.min;

            let mut ry: f32 = if flip_up { 8.0 } else { 48.0 };
            let sep = |ui: &mut Ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(226, 226, 226));
            };
            let _ = &sep;

            // 查看 ▸
            let (r, _) = ui.allocate_exact_size(Vec2::new(menu_w - 12.0, 25.0), Sense::click());
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), r.size());
            let rv = ui.interact(hit, egui::Id::new("dbcm_view"), Sense::click());
            if rv.clicked() || rv.hovered() { sub = Sub::View; }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "查看", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 10.0, hit.center().y), Align2::RIGHT_CENTER, "›", FontId::proportional(13.0), Color32::from_rgb(120, 120, 120));
            ry += 25.0;
            // 排序方式 ▸
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            let rs = ui.interact(hit, egui::Id::new("dbcm_sort"), Sense::click());
            if rs.clicked() || rs.hovered() { sub = Sub::Sort; }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "排序方式", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 10.0, hit.center().y), Align2::RIGHT_CENTER, "›", FontId::proportional(13.0), Color32::from_rgb(120, 120, 120));
            ry += 25.0;
            // 分組依據 ▸
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            let rg = ui.interact(hit, egui::Id::new("dbcm_group"), Sense::click());
            if rg.clicked() || rg.hovered() { sub = Sub::Group; }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "分組依據", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 10.0, hit.center().y), Align2::RIGHT_CENTER, "›", FontId::proportional(13.0), Color32::from_rgb(120, 120, 120));
            ry += 25.0;
            // 新建 ▸
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            let rn = ui.interact(hit, egui::Id::new("dbcm_new"), Sense::click());
            if rn.clicked() || rn.hovered() { sub = Sub::New; }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "新建", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 10.0, hit.center().y), Align2::RIGHT_CENTER, "›", FontId::proportional(13.0), Color32::from_rgb(120, 120, 120));
            ry += 25.0;
            // 內容（Alt+Enter）：目前資料夾的目錄空間統計，跟資源管理器「內容」同一 landing。
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            if ui.interact(hit, egui::Id::new("dbcm_prop"), Sense::click()).clicked() {
                dc_dir_stats(app);
                close = true;
            }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "內容", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 22.0, hit.center().y), Align2::RIGHT_CENTER, "Alt+Enter", FontId::proportional(10.0), Color32::from_rgb(130, 130, 130));
            ry += 25.0;
            // 新建資料夾（N）
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            if ui.interact(hit, egui::Id::new("dbcm_newfolder"), Sense::click()).clicked() {
                doc_new_folder(app);
                close = true;
            }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "新建資料夾", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ui.painter().text(Pos2::new(hit.max.x - 10.0, hit.center().y), Align2::RIGHT_CENTER, "N", FontId::proportional(10.0), Color32::from_rgb(130, 130, 130));
            ry += 25.0;
            // 顯示更多選項：切系統原生 Shell 選單（IContextMenu3），跟 Win11 同義。
            let hit = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 25.0));
            if ui.interact(hit, egui::Id::new("dbcm_more"), Sense::click()).clicked() {
                app.cfg.doc_zip.ensure();
                let names: Vec<String> = app.cfg.doc_zip.presets.iter().map(|p| p.name.clone()).collect();
                let paths = if cur.is_empty() { Vec::new() } else { vec![cur.clone()] };
                if let crate::nativemenu::NativeResult::Compress(i) =
                    crate::nativemenu::show(app.hwnd, mx as i32, my as i32, &paths, true, &names)
                {
                    let srcs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
                    doc_start_zip(app, srcs, i);
                }
                close = true;
            }
            ui.painter().text(Pos2::new(hit.min.x + 10.0, hit.center().y), Align2::LEFT_CENTER, "顯示更多選項", FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
            ry += 25.0;

            // 頂端膠囊磚：貼上＋常用（圖標條），動作走與檔案右鍵同一套落地。
            let cap_rect = Rect::from_min_size(Pos2::new(o.x, cap_anchor_y), Vec2::new(menu_w, 42.0));
            let cap_bg = cap_rect.shrink2(Vec2::new(0.0, 1.0));
            ui.painter().rect_filled(cap_bg, 10.0, crate::theme::lighten(p.card, 9));
            ui.painter().rect_stroke(cap_bg, 10.0, Stroke::new(1.0, crate::theme::frame_line(p)));
            let has_stage = !app.doc.stage.is_empty();
            let dis = vec![true, true, true, !has_stage, true]; // 空白處只有「貼上」可用
            ui.allocate_ui_at_rect(cap_rect, |ui| {
                capsule_bar(ui, p, cap_items, &dis, &cap_active, &cap_sep, &mut |i| cap_pick = Some(i));
            });
        });

    // 膠囊「貼上」＋子選單動作。
    if let Some(i) = cap_pick {
        app.doc.doc_ctx_open = false;
        if i == 3 { let _ = doc_menu_apply(ctx, app, "貼上到此欄（暫存盤）", &None, &[], pane); }
    }
    // 子選單飛出層：貼著對應父列右緣，點一項就改狀態並收起。
    if sub != Sub::None {
        let (row_i, items): (usize, Vec<(&str, String)>) = match sub {
            Sub::View => (0, [
                ("詳細資料", "details"), ("清單", "list"), ("大圖示", "icons_large"),
                ("小圖示", "icons_small"), ("自適應", "fit"), ("網格", "grid"), ("瀑布流", "mason"),
            ].iter().map(|(l, v)| (*l, v.to_string())).collect()),
            Sub::Sort => (1, [
                ("名稱", "name"), ("類型", "type"), ("大小", "size"), ("修改日期", "modified"),
            ].iter().map(|(l, v)| (*l, v.to_string())).collect()),
            Sub::Group => (2, [
                ("不分組", ""), ("依類型", "type"), ("依修改日期", "date"),
                ("依副檔名", "ext"), ("依名稱首字", "name"),
            ].iter().map(|(l, v)| (*l, v.to_string())).collect()),
            Sub::New => (3, [("資料夾", "folder")].iter().map(|(l, v)| (*l, v.to_string())).collect()),
            Sub::None => unreachable!(),
        };
        let sub_w = 132.0f32;
        let sub_h = 12.0 + items.len() as f32 * 25.0;
        let base_y = if flip_up { my + 8.0 } else { my + 48.0 };
        let sx = (mx + menu_w - 6.0).min(screen.max.x - sub_w - 8.0);
        let sy = (base_y + row_i as f32 * 25.0).min(screen.max.y - sub_h - 8.0).max(screen.min.y + 8.0);
        let mut sub_close = false;
        let mut chosen: Option<String> = None;
        egui::Area::new(sub_id.with("area"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(sx, sy))
            .show(ctx, |ui| {
                let (box_rect, _) = ui.allocate_exact_size(Vec2::new(sub_w, sub_h), Sense::hover());
                ui.painter().rect_filled(box_rect, 8.0, Color32::from_rgb(255, 255, 255));
                ui.painter().rect_stroke(box_rect, 8.0, Stroke::new(1.0, Color32::from_rgb(226, 226, 226)));
                for (i, (label, value)) in items.iter().enumerate() {
                    let r = Rect::from_min_size(Pos2::new(box_rect.min.x + 4.0, box_rect.min.y + 6.0 + i as f32 * 25.0), Vec2::new(sub_w - 8.0, 24.0));
                    let resp = ui.interact(r, sub_id.with(("row", i)), Sense::click());
                    if resp.hovered() { ui.painter().rect_filled(r, 5.0, Color32::from_rgb(240, 240, 240)); }
                    ui.painter().text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, *label, FontId::proportional(12.0), Color32::from_rgb(40, 40, 40));
                    if resp.clicked() { chosen = Some(value.clone()); }
                }
            });
        if let Some(value) = chosen {
            app.doc.doc_ctx_open = false;
            match sub {
                Sub::View => app.doc.view = value,
                Sub::Sort => { app.doc.sort_key = value; app.doc.sort_desc = false; app.doc.sort_rules.clear(); }
                Sub::Group => app.doc.group_by = value,
                Sub::New => { doc_new_folder(app); }
                Sub::None => {}
            }
            if sub != Sub::New {
                let p = app.doc.active_pane;
                doc_save_view_now(app, p);
            }
            ctx.data_mut(|d| d.insert_temp(sub_id, 0u8));
        } else if ctx.input(|i| i.pointer.primary_clicked()) {
            let ptr = ctx.pointer_latest_pos();
            let in_sub = ptr.map(|q| Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(sub_w, sub_h)).contains(q)).unwrap_or(false);
            if !in_sub { sub_close = true; }
        }
        if sub_close { ctx.data_mut(|d| d.insert_temp(sub_id, 0u8)); }
    } else {
        // 滑鼠移開主選單列時收掉子選單，避免飛出層一直掛著。
        let ptr = ctx.pointer_latest_pos();
        if ptr.map(|q| !menu_box.contains(q)).unwrap_or(true) {
            sub = Sub::None;
        }
    }
    ctx.data_mut(|d| d.insert_temp(sub_id, u8::from(sub)));

    let ptr = ctx.pointer_latest_pos();
    let outside = !menu_box.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0)));
    if (outside && ctx.input(|i| i.pointer.primary_clicked())) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.doc_ctx_open = false;
        ctx.data_mut(|d| d.insert_temp(sub_id, 0u8));
    }
    if close { app.doc.doc_ctx_open = false; }
}

fn doc_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.doc_ctx_open {
        return;
    }
    let Some((x, y)) = app.doc.doc_ctx_pos else {
        app.doc.doc_ctx_open = false;
        return;
    };
    // 空白處右鍵＝Windows 資源管理器同款菜單（貼上／查看／排序／分組／新建…）。
    if app.doc.doc_ctx_blank {
        doc_blank_ctx_menu(ctx, app, p, x, y);
        return;
    }
    // 選單作用於右鍵當下所點的欄，選取也只看那一欄，不跨欄。
    let cp = app.doc.doc_ctx_pane;
    let sel = app.doc.panes[cp].sel.clone();
    let sel_all = app.doc.panes[cp].selected();
    let has_sel = !sel_all.is_empty();
    let fav = sel.as_ref().map(|p| docbook::is_favorited(&app.cfg, p)).unwrap_or(false);

    // 壓縮選項＝設定框裡的方案名稱；改了名字這裡就跟著變。
    app.cfg.doc_zip.ensure();
    let mut rows: Vec<(String, bool)> = Vec::from([
        ("開啟文件（系統預設程式）".into(), sel.is_some()),
        (if fav { "移出收藏".into() } else { "加入收藏".into() }, sel.is_some()),
        ("複製完整路徑".into(), has_sel),
        ("複製到暫存盤".into(), has_sel),
        ("剪下到暫存盤".into(), has_sel),
        ("貼上到此欄（暫存盤）".into(), !app.doc.stage.is_empty()),
        ("複製到另一欄".into(), has_sel),
        ("移動到另一欄".into(), has_sel),
        ("新增資料夾".into(), true),
        ("批次重新命名".into(), has_sel),
        ("計算校驗和（DC）".into(), true),
        ("移到資源回收桶".into(), has_sel),
    ]);
    rows.push(("加入常用目錄（DC）".into(), true));
    rows.push(("計算目錄空間（DC）".into(), true));
    rows.push(("比較兩欄目錄（DC）".into(), true));
    rows.push(("保存目前雙欄為會話".into(), true));
    rows.push(("管理會話（Ctrl+Shift+T）".into(), true));
    rows.push(("壓縮".into(), has_sel));
    rows.push(("暫存盤：複製到此欄".into(), !app.doc.stage.is_empty()));
    rows.push(("暫存盤：移動到此欄".into(), !app.doc.stage.is_empty()));
    rows.push(("重新整理".into(), true));
    rows.push(("設定".into(), true));

    // ── Win11 膠囊磚操作列 + 開向自動翻轉（照圖片模式 draw_ctx_menu）──
    // 頂端一條膠囊磚：主葉／開啟／複製／貼上／刪除；點「主葉」直接回文件主葉。
    // 開向只在開單那一下算一次並鎖死：檔案在視窗下半部就整張往上開，磚跟著貼底端，
    // 跟 Win11 一樣；之後即使內容高度變化也不再翻，避免選單在檔案上下抖。
    let menu_w = 240.0f32;
    let cap_h = 42.0f32; // 膠囊條高（按鈕 32 + 上下留白）。
    let rows_h = rows.len() as f32 * 30.0;
    let menu_h = 12.0 + cap_h + rows_h + 28.0;
    let screen = ctx.screen_rect();
    let opened_at: f64 = ctx.data(|d| d.get_temp(egui::Id::new("doc_ctx_opened_at"))).unwrap_or(0.0);
    let flip_id = egui::Id::new("doc_ctx_flip_state");
    let flip_up: bool = {
        let prev: Option<(f64, bool)> = ctx.data(|d| d.get_temp(flip_id));
        match prev {
            Some((t, f)) if (t - opened_at).abs() < 1e-4 => f,
            _ => {
                let f = y + menu_h + 12.0 > screen.max.y;
                ctx.data_mut(|d| d.insert_temp(flip_id, (opened_at, f)));
                f
            }
        }
    };
    let mx = x.min(screen.max.x - menu_w - 8.0).max(screen.min.x + 8.0);
    let my = if flip_up {
        (y - menu_h - 6.0).max(screen.min.y + 8.0)
    } else {
        y.min(screen.max.y - menu_h - 8.0).max(screen.min.y + 8.0)
    };
    // 「壓縮」分級子選單：父列矩形與 hover 在 Area 閉包內記，閉包外再繪飛出層。
    let mut zip_parent: Option<Rect> = None;
    let mut zip_hover = false;
    // 膠囊磚被點中時記索引，閉包外統一執行（閉包內還要 &mut app 給 doc_menu_apply）。
    let mut cap_pick: Option<usize> = None;
    // 選單實際矩形（閉包內回填），供閉包外判定「點外部／再右鍵／Esc」收起。
    let mut menu_box = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
    let cap_items = crate::capsule::capsule_items(crate::capsule::CapsuleScene::Doc);
    let cap_disabled = vec![
        false,                       // 主葉：永遠可用
        !sel.is_some(),              // 開啟文件
        !has_sel,                    // 複製
        app.doc.stage.is_empty(),    // 貼上
        !has_sel,                    // 刪除
    ];
    let cap_active = vec![false; cap_items.len()];
    let cap_sep = vec![false; cap_items.len()];
    let cap_anchor_y = if flip_up { my + 8.0 + rows_h + 20.0 } else { my + 6.0 };
    egui::Area::new(egui::Id::new("doc_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(mx, my))
        .show(ctx, |ui| {
            // 先佔位，Area 才有尺寸；之後所有繪製都以這個矩形為原點，
            // 不能用 Pos2::ZERO（那是螢幕原點，選單會跑到左上角）。
            let (box_rect, _) = ui.allocate_exact_size(Vec2::new(menu_w, menu_h), Sense::hover());
            menu_box = box_rect;
            let o = box_rect.min;
            let bg = Color32::from_rgb(255, 255, 255);
            let line = Color32::from_rgb(226, 226, 226);
            ui.painter().rect_filled(box_rect, 8.0, bg);
            ui.painter().rect_stroke(box_rect, 8.0f32, Stroke::new(1.0f32, line));

            let mut ry: f32 = if flip_up { 8.0 } else { cap_h + 10.0 };
            for (label, enabled) in rows {
                let r = Rect::from_min_size(Pos2::new(o.x + 6.0, o.y + ry), Vec2::new(menu_w - 12.0, 28.0));
                let resp = ui.interact(r, egui::Id::new(format!("doc_ctx_{}", label)), Sense::click());
                if label == "壓縮" {
                    zip_parent = Some(r);
                    zip_hover = resp.hovered();
                    if resp.hovered() && enabled {
                        ui.painter().rect_filled(r, 5.0, Color32::from_rgb(240, 240, 240));
                    }
                    let tcol = if enabled { Color32::from_rgb(40, 40, 40) } else { Color32::from_rgb(180, 180, 180) };
                    ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                        "壓縮", FontId::proportional(12.0), tcol);
                    // 分級箭頭，提示右側還有一層。
                    ui.painter().text(Pos2::new(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER,
                        "▶", FontId::proportional(10.0), tcol);
                } else {
                if resp.hovered() && enabled {
                    ui.painter().rect_filled(r, 5.0, Color32::from_rgb(240, 240, 240));
                }
                let tcol = if enabled { Color32::from_rgb(40, 40, 40) } else { Color32::from_rgb(180, 180, 180) };
                ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                    &label, FontId::proportional(12.0), tcol);
                if resp.clicked() && enabled {
                    app.doc.doc_ctx_open = false;
                    let _ = doc_menu_apply(ctx, app, &label, &sel, &sel_all, cp);
                }
                }
                ry += 30.0;
            }

            // 膠囊磚條：往下開貼頂端、往上開貼底端，中間留一條分隔線。
            let cap_rect = Rect::from_min_size(Pos2::new(o.x, cap_anchor_y), Vec2::new(menu_w, cap_h));
            let cap_bg = cap_rect.shrink2(Vec2::new(0.0, 1.0));
            ui.painter().rect_filled(cap_bg, 10.0, crate::theme::lighten(p.card, 9));
            ui.painter().rect_stroke(cap_bg, 10.0, Stroke::new(1.0_f32, crate::theme::frame_line(p)));
            ui.allocate_ui_at_rect(cap_rect, |ui| {
                capsule_bar(ui, p, cap_items, &cap_disabled, &cap_active, &cap_sep, &mut |i| {
                    cap_pick = Some(i);
                });
            });
        });

    // 膠囊磚動作：主葉回文件主葉，其餘照右鍵文字列的同一套落地。
    if let Some(i) = cap_pick {
        app.doc.doc_ctx_open = false;
        match i {
            0 => doc_go_home(app),
            1 => { let _ = doc_menu_apply(ctx, app, "開啟文件（系統預設程式）", &sel, &sel_all, cp); }
            2 => { let _ = doc_menu_apply(ctx, app, "複製到暫存盤", &sel, &sel_all, cp); }
            3 => { let _ = doc_menu_apply(ctx, app, "貼上到此欄（暫存盤）", &sel, &sel_all, cp); }
            4 => { let _ = doc_menu_apply(ctx, app, "移到資源回收桶", &sel, &sel_all, cp); }
            _ => {}
        }
    }

    // ── 「壓縮」分級飛出層：父列 hover，或游標已在飛出層內時保持開啟 ──
    if let Some(zr) = zip_parent {
        let sub_w = 180.0;
        let zip_names: Vec<String> =
            app.cfg.doc_zip.presets.iter().map(|p| p.name.clone()).collect();
        let full_h = 12.0 + zip_names.len() as f32 * 30.0;
        // 方案多了不能長出螢幕：限高在可用範圍內，超出靠滾輪到達，不 break 丟棄後面的方案。
        let sub_h = full_h.min((ctx.screen_rect().max.y - zr.min.y - 12.0).max(90.0));
        // 與父列右緣相接、稍微重疊，不留滑鼠會掉出去的空隙。
        let sub_rect = Rect::from_min_size(
            Pos2::new(zr.max.x - 6.0, zr.min.y),
            Vec2::new(sub_w, sub_h),
        );
        let pointer_in = ctx
            .input(|i| i.pointer.hover_pos())
            .map(|p| sub_rect.contains(p))
            .unwrap_or(false);
        let fly_id = egui::Id::new("doc_zip_fly_off");
        let mut fly_off = ctx.data(|d| d.get_temp::<f32>(fly_id).unwrap_or(0.0));
        if pointer_in {
            let wheel = ctx.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
            if wheel.abs() > 0.1 { fly_off += wheel.signum() * 60.0; }
        }
        fly_off = fly_off.clamp(0.0, (full_h - sub_h).max(0.0));
        ctx.data_mut(|d| d.insert_temp(fly_id, fly_off));
        let enabled = has_sel;
        let open = enabled && (zip_hover || pointer_in);
        if open {
            egui::Area::new(egui::Id::new("doc_zip_flyout"))
                .order(egui::Order::Tooltip)
                .fixed_pos(sub_rect.min)
                .show(ctx, |ui| {
                    let (box_rect, _) = ui.allocate_exact_size(sub_rect.size(), Sense::hover());
                    let so = box_rect.min;
                    ui.painter().rect_filled(box_rect, 8.0, Color32::from_rgb(255, 255, 255));
                    ui.painter().rect_stroke(box_rect, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                    let mut fy = 6.0 - fly_off;
                    for (i, name) in zip_names.iter().enumerate() {
                        if fy + 28.0 < 0.0 || fy > sub_h { fy += 30.0; continue; }
                        let rr = Rect::from_min_size(
                            Pos2::new(so.x + 6.0, so.y + fy),
                            Vec2::new(sub_w - 12.0, 28.0),
                        );
                        let resp = ui.interact(
                            rr,
                            egui::Id::new(("doc_zip_fly", i)),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.painter().rect_filled(rr, 5.0, Color32::from_rgb(240, 240, 240));
                        }
                        ui.painter().text(
                            Pos2::new(rr.min.x + 10.0, rr.center().y),
                            Align2::LEFT_CENTER,
                            &name,
                            FontId::proportional(12.0),
                            Color32::from_rgb(40, 40, 40),
                        );
                        if resp.clicked() {
                            let srcs: Vec<PathBuf> =
                                sel_all.iter().map(PathBuf::from).collect();
                            if !srcs.is_empty() {
                                app.doc.doc_ctx_open = false;
                                doc_start_zip(app, srcs, i);
                            }
                        }
                        fy += 30.0;
                    }
                });
        }
    }
    // 點選單外部左鍵、或 Esc → 收起；避免舊 Area 壓在最上層吃掉下一次右鍵。
    // 右鍵不再此處收起：觸發路徑（上方 sec_click）會自行開新選單或關閉。
    let ptr = ctx.pointer_latest_pos();
    let outside = !menu_box.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0)));
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    if (outside && clk) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.doc_ctx_open = false;
    }
}

/// 文件模式瀏覽標籤右鍵選單：標籤上／標籤旁空白兩處共用。
/// 一級「會話 ▶」子層照 Directory Opus 標籤頁組結構，但按作者定案統一叫「會話」，
/// 讀寫同一份 cfg.doc_sessions——白板負責看，這裡負責就近存／載。
fn doc_tab_ctx_menu(ctx: &egui::Context, app: &mut App) {
    if !app.doc.tab_ctx_open { return; }
    let Some((x, y)) = app.doc.tab_ctx_pos else {
        app.doc.tab_ctx_open = false;
        return;
    };
    let pane = app.doc.tab_ctx_pane.min(1);
    if let Some(tip) = crate::ui::first_notice(ctx, "doc_tab_ctx",
        "第一次用：保存收藏和會話只在這個右鍵選單裡；設定窗只整理，不幫你存。") {
        app.doc.msg = Some((tip, app.tick as f64));
    }
    let mtext = Color32::from_rgb(40, 40, 40);
    let mhover = Color32::from_rgb(240, 240, 240);
    let locked = app.doc.tab_ctx_tab.and_then(|ti| app.doc.panes[pane].tabs.get(ti))
        .map(|t| t.locked).unwrap_or(false);
    let lock_label = if locked { "解鎖標籤葉(K)" } else { "鎖定標籤葉(K)" };
    // 兩版選單去重整合：① 新建／打開新標籤頁合一 ② 克隆／建立副本合一
    // ③ 重命名合一 ④ 鎖定位置／鎖定標籤頁合一；色項依作者定案不加。
    // 空字串＝分隔線；「會話 ▶」保持在頂，其餘照兩圖並集排列。
    // 「會話 ▶」「收藏 ▶」兩條飛出子層並列：收藏＝收藏管理員（設定窗同頁），
    // 與地址欄下拉共用同一份 cfg.doc_addr_favs；與 ribbon doc_groups／主頁 doc_home_favs 隔離。
    let rows: [&str; 17] = [
        "菜單會話", "菜單收藏", "",
        "開啟新標籤葉(N)", "克隆標籤葉(D)", "在另一欄建立副本(L)",
        "在上層資料夾開啟新標籤葉(P)", "在新視窗中開啟(O)", "",
        "默認標籤葉(D)", "重新命名標籤(R)...", "",
        lock_label, "",
        "關閉所有其它標籤葉(C)", "關閉右邊所有標籤葉(R)", "關閉標籤葉(C)",
    ];
    let mw = 208.0f32;
    let rh = 26.0f32;
    let screen = ctx.screen_rect();
    // 選單高度不超過可用螢幕；溢出靠滾輪到達（與全軟體兩排標籤／磚帶同一口徑），不縮字不換行。
    let view_h = (screen.height() - 24.0).max(rh * 3.0);
    let mh = (12.0 + rows.len() as f32 * rh).min(view_h);
    let mx = x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let max_off = (12.0 + rows.len() as f32 * rh - mh).max(0.0);
    let mut off = app.doc.tab_ctx_scroll;
    let menu_area = Rect::from_min_size(Pos2::new(mx - mw, my - mh), Vec2::new(mw * 3.0, mh * 3.0));
    if ctx.input(|i| i.pointer.hover_pos().map_or(false, |hp| menu_area.contains(hp))) {
        let wheel = ctx.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
        if wheel.abs() > 0.1 { off -= wheel.signum() * rh; }
    }
    off = off.clamp(0.0, max_off);
    app.doc.tab_ctx_scroll = off;
    let mut box_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    let mut sub_parent: Option<Rect> = None;
    let mut sub_hover = false;
    let mut fav_parent: Option<Rect> = None;
    let mut fav_hover = false;
    // 子層黏滯：父行 hover 時點亮；子層 Area 自身 hover 時續命；兩者都不在才熄火。
    // 鼠標從父行移向右侧子層要跨一段縫隙，若只認父行 hover 會在過渡幀停畫、永遠點不到。
    let sub_sticky_id = egui::Id::new("doc_tab_ctx_sub_sticky");
    let fav_sticky_id = egui::Id::new("doc_tab_ctx_fav_sticky");
    let now_t = ctx.input(|i| i.time);
    // 最近一次「父行或子層」hover 時刻；寬限期 0.3s 覆蓋兩者間的縫隙與短暫移出。
    let (mut sub_stamp, mut sub_lit) = ctx.data(|d| d.get_temp::<(f64, bool)>(sub_sticky_id).unwrap_or((-1.0, false)));
    let (mut fav_stamp, mut fav_lit) = ctx.data(|d| d.get_temp::<(f64, bool)>(fav_sticky_id).unwrap_or((-1.0, false)));
    // 用上一幀末尾寫回的時刻判定本幀是否續畫；本幀 hover 刷新時刻供下一幀用。
    let sub_on = sub_lit && now_t - sub_stamp < 0.30;
    let fav_on = fav_lit && now_t - fav_stamp < 0.30;

    egui::Area::new(egui::Id::new("doc_tab_ctx_menu"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(mx, my))
        .show(ctx, |ui| {
            (box_rect, _) = ui.allocate_exact_size(Vec2::new(mw, mh), Sense::hover());
            let o = box_rect.min;
            ui.painter().rect_filled(box_rect, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_rect, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let mut picked: Option<String> = None;
            for (i, label) in rows.iter().enumerate() {
                let ry = o.y + 6.0 + i as f32 * rh - off;
                if ry + rh < o.y || ry > o.y + mh { continue; } // 滾出可視區的項不繪不響應。
                if label.is_empty() {
                    // 分隔線：細線，不吃點擊。
                    ui.painter().line_segment(
                        [Pos2::new(o.x + 8.0, ry + rh * 0.5),
                         Pos2::new(o.x + mw - 8.0, ry + rh * 0.5)],
                        Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                    continue;
                }
                let r = Rect::from_min_size(Pos2::new(o.x + 4.0, ry), Vec2::new(mw - 8.0, rh - 2.0));
                let resp = ui.interact(r, egui::Id::new(("doc_tab_ctx_row", i)), Sense::click());
                let hovered = resp.hovered();
                if hovered { ui.painter().rect_filled(r, 5.0, mhover); }
                if *label == "菜單會話" {
                    sub_parent = Some(r);
                    sub_hover = hovered;
                    if hovered { sub_stamp = now_t; sub_lit = true; }
                } else if *label == "菜單收藏" {
                    fav_parent = Some(r);
                    fav_hover = hovered;
                    if hovered { fav_stamp = now_t; fav_lit = true; }
                }
                ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                    *label, FontId::proportional(12.0), mtext);
                if *label == "菜單會話" || *label == "菜單收藏" {
                    ui.painter().text(Pos2::new(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER,
                        "▶", FontId::proportional(10.0), mtext);
                }
                if *label == lock_label && locked {
                    ui.painter().text(Pos2::new(r.min.x + 2.0, r.center().y), Align2::LEFT_CENTER,
                        "✓", FontId::proportional(11.0), mtext);
                }
                // 「菜單會話／菜單收藏」是飛出子層的父行：點它只該讓 hover 把子層帶出來，
                // 絶不能當成選中動作關掉母選單。舊碼這裡對父行也 set picked，
                // 下一行立刻 tab_ctx_open=false，子層永遠來不及出現——「保存會話秒消失」的根因。
                if resp.clicked() && *label != "菜單會話" && *label != "菜單收藏" {
                    picked = Some((*label).to_string());
                }
            }
            if let Some(label) = picked {
                app.doc.tab_ctx_open = false;
                if label != "菜單會話" && label != "菜單收藏" {
                    match label.as_str() {
                        "開啟新標籤葉(N)" => app.doc.panes[pane].add_tab(&app.doc.panes[pane].cur_path()),
                        "克隆標籤葉(D)" => {
                            // 克隆＝在「同一欄」複製目前標籤（與「在另一欄建立副本」區分）。
                            if let Some(ti) = app.doc.tab_ctx_tab {
                                if let Some(t) = app.doc.panes[pane].tabs.get(ti).cloned() {
                                    app.doc.panes[pane].tabs.push(t);
                                    app.doc.panes[pane].active = app.doc.panes[pane].tabs.len() - 1;
                                }
                            }
                        }
                        "在另一欄建立副本(L)" => {
                            let tabs = app.doc.panes[pane].tabs.clone();
                            let p2 = 1 - pane;
                            for t in tabs { app.doc.panes[p2].add_tab(&t.path); }
                        }
                        "在上層資料夾開啟新標籤葉(P)" => {
                            let cur = app.doc.panes[pane].cur_path();
                            if let Some(parent) = Path::new(&cur).parent() {
                                app.doc.panes[pane].add_tab(&parent.to_string_lossy().into_owned());
                            }
                        }
                        "在新視窗中開啟(O)" => {
                            let cur = app.doc.panes[pane].cur_path();
                            docbook::open_path(&cur);
                        }
                        "默認標籤葉(D)" => {
                            // 還原成預設瀏覽根目錄（系統預設，不用自訂 home）。
                            let root = app.cfg.roots.first()
                                .map(|r| r.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "此電腦".into());
                            if let Some(ti) = app.doc.tab_ctx_tab {
                                let p = &mut app.doc.panes[pane];
                                if let Some(t) = p.tabs.get_mut(ti) {
                                    t.path = root.clone();
                                    t.hist = vec![root];
                                    t.hist_pos = 0;
                                }
                            }
                        }
                        "重新命名標籤(R)..." => {
                            if let Some(ti) = app.doc.tab_ctx_tab {
                                let t = &app.doc.panes[pane].tabs[ti];
                                app.doc.tab_ctx_rename = Some(Path::new(&t.path)
                                    .file_name().map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| t.path.clone()));
                            }
                        }
                        // 鎖定只管「不被關」：點選、拖到別欄照常，批量關閉跳過它。
                        "鎖定標籤葉(K)" | "解鎖標籤葉(K)" => {
                            if let Some(ti) = app.doc.tab_ctx_tab {
                                if let Some(t) = app.doc.panes[pane].tabs.get_mut(ti) {
                                    t.locked = !t.locked;
                                }
                                app.mark_cfg_dirty();
                                app.save_cfg();
                            }
                        }
                        // 批量關閉：全部走 DocPane 的方法，鎖定頁在方法內被保留。
                        "關閉所有其它標籤葉(C)" => app.doc.panes[pane].close_other(),
                        "關閉右邊所有標籤葉(R)" => app.doc.panes[pane].close_right(),
                        "關閉標籤葉(C)" => {
                            if let Some(ti) = app.doc.tab_ctx_tab { app.doc.panes[pane].close_tab(ti); }
                        }
                        _ => {}
                    }
                }
            }
        });

    // 「菜單會話 ▶」飛出子層：管理／保存／訂選（投影到 ribbon）／已儲存的會話（點一筆直接還原雙欄）。
    let mut sub_clicked: Option<Option<usize>> = None;
    if sub_hover || sub_on {
        if let Some(par) = sub_parent {
            let sx = par.max.x + 2.0;
            let sy = par.min.y;
            // 與 ribbon 投影同源（cfg.doc_sessions），清單列出全部會話，不另設過濾。
            let names: Vec<String> = app.cfg.doc_sessions.iter()
                .map(|s| s.name.clone()).collect();
            let sub_rows = 3 + names.len().max(1);
            let sh = 10.0 + sub_rows as f32 * 24.0;
            let sw = 176.0f32;
            let adj_y = sy.min(screen.max.y - sh - 8.0).max(screen.min.y + 8.0);
            let adj_x = sx.min(screen.max.x - sw - 8.0);
            let mut sr = Rect::from_min_size(Pos2::new(adj_x, adj_y), Vec2::new(sw, sh));
            egui::Area::new(egui::Id::new("doc_tab_ctx_session_sub"))
                .order(egui::Order::Tooltip)
                .fixed_pos(sr.min)
                .show(ctx, |ui| {
                    let sub_resp;
                    (sr, sub_resp) = ui.allocate_exact_size(Vec2::new(sw, sh), Sense::hover());
                    // 鼠標仍在子層內（或正 press）就刷新時刻續命，避免跨縫隙時熄火。
                    if sub_resp.hovered() { sub_stamp = now_t; sub_lit = true; }
                    ui.painter().rect_filled(sr, 7.0, Color32::from_rgb(252, 252, 252));
                    ui.painter().rect_stroke(sr, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                    let o = sr.min;
                    for (i, label) in ["管理會話", "保存菜單會話(S)...", "保存ribbon會話(R)..."].iter().enumerate() {
                        let r = Rect::from_min_size(Pos2::new(o.x + 4.0, o.y + 5.0 + i as f32 * 24.0), Vec2::new(sw - 8.0, 22.0));
                        let resp = ui.interact(r, egui::Id::new(("doc_tab_ctx_sub", i)), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 4.0, mhover); }
                        ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                            *label, FontId::proportional(11.5), mtext);
                        if resp.clicked() {
                            app.doc.tab_ctx_open = false;
                            if i == 0 {
                                app.doc.doc_set_tab = "會話".into();
                                app.doc.doc_set_open = true;
                            } else {
                                // i=1 保存（寫會話管理）；i=2 訂選（同份資料＋pinned 標記，投影到 ribbon）。
                                app.doc.tab_ctx_rename_pin = i == 2;
                                let root = app.doc.panes[pane].cur_path();
                                let name = Path::new(&root).file_name()
                                    .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "會話".into());
                                app.doc.tab_ctx_rename = Some(name);
                            }
                        }
                    }
                    if !names.is_empty() {
                        ui.painter().line_segment(
                            [Pos2::new(o.x + 8.0, o.y + 5.0 + 3.0 * 24.0), Pos2::new(o.x + sw - 8.0, o.y + 5.0 + 3.0 * 24.0)],
                            Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                    }
                    for (k, name) in names.iter().enumerate() {
                        let r = Rect::from_min_size(Pos2::new(o.x + 4.0, o.y + 5.0 + (k + 3) as f32 * 24.0), Vec2::new(sw - 8.0, 22.0));
                        let resp = ui.interact(r, egui::Id::new(("doc_tab_ctx_sess", k)), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 4.0, mhover); }
                        ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                            name, FontId::proportional(11.5), mtext);
                        if resp.clicked() {
                            app.doc.tab_ctx_open = false;
                            let idx = app.cfg.doc_sessions.iter().position(|s| s.name == *name);
                            if let Some(i) = idx { sub_clicked = Some(Some(i)); }
                        }
                    }
                });
        }
        ctx.data_mut(|d| d.insert_temp(sub_sticky_id, (sub_stamp, sub_lit)));
    }
    if let Some(Some(i)) = sub_clicked { session_load(app, i); }

    // 「菜單收藏 ▶」飛出子層：管理／保存／訂選＋已儲存的收藏（點一筆跳本欄）。
    // 與收藏管理員、地址欄下拉共用 cfg.doc_addr_favs；與 ribbon／主頁隔離。
    let mut fav_load: Option<(usize, usize)> = None;
    if fav_hover || fav_on {
        if let Some(par) = fav_parent {
            let sx = par.max.x + 2.0;
            let sy = par.min.y;
            // 已存收藏＝攤平各群組的收藏項（群組名當分隔標籤）。
            let mut flat: Vec<(usize, usize, String)> = Vec::new();
            for (gi, g) in app.cfg.doc_addr_favs.iter().enumerate() {
                for (ii, it) in g.items.iter().enumerate() {
                    flat.push((gi, ii, crate::docbook::ref_display_name(it)));
                }
            }
            let sub_rows = 3 + flat.len().max(1);
            let sh = 10.0 + sub_rows as f32 * 24.0;
            let sw = 176.0f32;
            let adj_y = sy.min(screen.max.y - sh - 8.0).max(screen.min.y + 8.0);
            let adj_x = sx.min(screen.max.x - sw - 8.0);
            let mut sr = Rect::from_min_size(Pos2::new(adj_x, adj_y), Vec2::new(sw, sh));
            egui::Area::new(egui::Id::new("doc_tab_ctx_fav_sub"))
                .order(egui::Order::Tooltip)
                .fixed_pos(sr.min)
                .show(ctx, |ui| {
                    let fav_resp;
                    (sr, fav_resp) = ui.allocate_exact_size(Vec2::new(sw, sh), Sense::hover());
                    if fav_resp.hovered() { fav_stamp = now_t; fav_lit = true; }
                    ui.painter().rect_filled(sr, 7.0, Color32::from_rgb(252, 252, 252));
                    ui.painter().rect_stroke(sr, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                    let o = sr.min;
                    for (i, label) in ["管理菜單收藏", "保存菜單收藏(S)...", "訂選菜單收藏(R)..."].iter().enumerate() {
                        let r = Rect::from_min_size(Pos2::new(o.x + 4.0, o.y + 5.0 + i as f32 * 24.0), Vec2::new(sw - 8.0, 22.0));
                        let resp = ui.interact(r, egui::Id::new(("doc_tab_ctx_fav_sub", i)), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 4.0, mhover); }
                        ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                            *label, FontId::proportional(11.5), mtext);
                        if resp.clicked() {
                            app.doc.tab_ctx_open = false;
                            if i == 0 {
                                app.doc.doc_set_tab = "菜單收藏".into();
                                app.doc.doc_set_open = true;
                            } else {
                                // i=1 保存（寫收藏管理）；i=2 訂選（同份資料，供地址欄下拉投影）。
                                app.doc.tab_ctx_fav_rename = true;
                                app.doc.tab_ctx_rename_pin = i == 2;
                                let root = app.doc.panes[pane].cur_path();
                                let name = Path::new(&root).file_name()
                                    .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "菜單收藏".into());
                                app.doc.tab_ctx_rename = Some(name);
                            }
                        }
                    }
                    if !flat.is_empty() {
                        ui.painter().line_segment(
                            [Pos2::new(o.x + 8.0, o.y + 5.0 + 3.0 * 24.0), Pos2::new(o.x + sw - 8.0, o.y + 5.0 + 3.0 * 24.0)],
                            Stroke::new(1.0_f32, Color32::from_rgb(226, 226, 226)));
                    }
                    for (k, (gi, ii, name)) in flat.iter().enumerate() {
                        let r = Rect::from_min_size(Pos2::new(o.x + 4.0, o.y + 5.0 + (k + 3) as f32 * 24.0), Vec2::new(sw - 8.0, 22.0));
                        let resp = ui.interact(r, egui::Id::new(("doc_tab_ctx_favitem", k)), Sense::click());
                        if resp.hovered() { ui.painter().rect_filled(r, 4.0, mhover); }
                        ui.painter().text(Pos2::new(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER,
                            crate::opencc::to_traditional(name), FontId::proportional(11.5), mtext);
                        if resp.clicked() {
                            app.doc.tab_ctx_open = false;
                            fav_load = Some((*gi, *ii));
                        }
                    }
                });
        }
        ctx.data_mut(|d| d.insert_temp(fav_sticky_id, (fav_stamp, fav_lit)));
    }
    if let Some((gi, ii)) = fav_load {
        if let Some(path) = app.cfg.doc_addr_favs.get(gi).and_then(|g| g.items.get(ii)).map(|r| r.path.clone()) {
            if Path::new(&path).is_dir() {
                doc_leave_fav(app);
                app.doc.panes[pane].cur_mut().push_hist(&path);
            } else {
                docbook::open_path(&path);
            }
        }
    }

    // 保存菜單會話／保存菜單收藏的原地命名：貼著右鍵點，Enter 提交／Esc 取消／失焦提交。
    if let Some(name) = app.doc.tab_ctx_rename.clone() {
        let panel = crate::ui::pinned_edit_rect(ctx, "doc_tab_ctx_rename", 240.0, 76.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "doc_tab_ctx_rename");
        let mut txt = name;
        let mut commit = false;
        let mut cancel = false;
        egui::Area::new(egui::Id::new("doc_tab_ctx_rename"))
            .order(egui::Order::Tooltip)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
                ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                    ui.label(if app.doc.tab_ctx_fav_rename { "菜單收藏名稱" } else if app.doc.tab_ctx_rename_pin { "保存ribbon會話名稱" } else { "保存菜單會話名稱" });
                    let ed = ui.text_edit_singleline(&mut txt);
                    ed.request_focus();
                    if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                    if focus_ready && ed.lost_focus() { commit = true; }
                });
            });
        if commit {
            let nm = txt.trim().to_string();
            if !nm.is_empty() {
                if app.doc.tab_ctx_fav_rename {
                    // 收藏：與收藏管理員／地址欄下拉共用 cfg.doc_addr_favs。
                    // pin=false 存進隔離收藏；pin=true 同份資料標記為訂選（供下拉投影置頂）。
                    addr_fav_save_from_ctx(app, pane, &nm, app.doc.tab_ctx_rename_pin);
                } else if app.doc.tab_ctx_rename_pin { session_pin_current(app, &nm); }
                else { session_save_current(app, &nm); }
            }
            app.doc.tab_ctx_rename = None;
            app.doc.tab_ctx_fav_rename = false;
        } else if cancel {
            app.doc.tab_ctx_rename = None;
            app.doc.tab_ctx_fav_rename = false;
        }
    }

    let ptr = ctx.pointer_latest_pos();
    let outside = !box_rect.contains(ptr.unwrap_or(Pos2::new(-1.0, -1.0)));
    let clk = ctx.input(|i| i.pointer.primary_clicked());
    if (outside && clk) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        // 只關選單本體。保存菜單會話／收藏的命名框在飛出子層右側，點它必然落在
        // box_rect 外；若在這裡一併清掉 tab_ctx_rename，點了那四項就等於沒反應。
        // 命名框自己處理 Enter／Esc／失焦提交，別在這裡替它關。
        app.doc.tab_ctx_open = false;
    }
}

/// 文件模式獨立設定框（與圖片模式、字體簿、影片簿的設定視窗隔離）。
/// 本批只放已定案的說明，不加圖片模式那套外觀欄位；可調欄位待使用者點名後再接。
///
/// 層級注意：文件模式覆蓋層用 Order::Tooltip，而 egui::Window 屬 Order::Middle，
/// 直接開 Window 會被覆蓋層壓在下面（看起來像點不動）。所以這裡改用同層 Area，
/// 且在覆蓋層之後建立，才會浮在最上面。
/// 「壓縮方案」子標籤：照 ribbon 會話色塊帶——色塊佔滿整張白卡、按方案名穩定取和色，
/// 懸停只鋪開一塊（其餘降飽和），直排分類名＋橫排具體壓縮參數。
/// 每塊同時是拖放落點：拖資料夾到哪一塊就照那份方案壓縮（與方案鈕同一套 id）。
/// 色塊帶「空白處」判定：pos 落在面板可用區內、但不在任何收合色塊上。
/// 收合幾何＝與懸停判定同一套 base_w/off/gap，展開區不計入（避免展開時把空白吃掉）。
fn doc_strip_blank_at(pos: egui::Pos2, area: Rect, base_w: &[f32], off: f32, gap: f32) -> bool {
    if !area.contains(pos) { return false; }
    let mut sx = area.min.x - off;
    for &w in base_w {
        if pos.x >= sx && pos.x <= sx + w { return false; }
        sx += w + gap;
    }
    true
}

/// 取本幀「右鍵按下位置」；egui 只在按下那一幀給 secondary_click_pos。
fn doc_strip_secondary_pos(ctx: &egui::Context) -> Option<egui::Pos2> {
    ctx.input(|i| if i.pointer.secondary_clicked() { i.pointer.latest_pos() } else { None })
}

/// 方案是否真的會加密：池模式要看池裡那條是否非空，手填看密碼是否非空，
/// 隨機永遠算加密。與 `DocZip::job()` 取出 password 的口徑一致，避免「設了池但池空」還亮鎖。
fn zip_preset_locked(cfg: &docbook::ZipCfg, pool: &[docbook::PwEntry]) -> bool {
    match cfg.pw_mode.as_str() {
        "pool" => pool.get(docbook::zip_pool_clamp(cfg.pw_idx, pool.len()))
            .map(|e| !e.pw.is_empty()).unwrap_or(false),
        "random" => true,
        "manual" => !cfg.password.is_empty(),
        _ => false,
    }
}

fn doc_zip_preset_color_strip(ui: &mut Ui, app: &mut App, p: &Pal, panel: Rect, idxs: &[usize]) {
    let rc = rib_colors(p);
    app.cfg.doc_zip.ensure();
    // 只畫這一張子標籤分到的方案；id 用真實索引（不是頁內序），拖放／點擊都落到對的方案。
    let presets: Vec<(usize, docbook::ZipPreset)> = idxs.iter().filter_map(|&i| {
        app.cfg.doc_zip.presets.get(i).cloned().map(|p| (i, p))
    }).collect();
    let name_font = FontId::proportional(11.5);
    let base_w: Vec<f32> = presets.iter().map(|(_, s)| {
        let name_w = ui.painter().layout_no_wrap(shorten(&s.name, 18), name_font.clone(), rc.ink).size().x.max(48.0) + 16.0;
        if zip_preset_locked(&s.cfg, &app.cfg.doc_zip.pool) { name_w + 22.0 } else { name_w }
    }).collect();
    let gap = 4.0_f32;
    // 右緣留 30px 給「編輯方案」齒輪：點開「新增／編輯壓縮方案」對話框（全部參數在那裡設）。
    let area = Rect::from_min_max(
        Pos2::new(panel.min.x + 6.0, panel.min.y + 4.0),
        Pos2::new(panel.max.x - 36.0, panel.max.y - 4.0));
    // 唯一的參數入口：齒輪鈕＝開對話框編輯目前方案；空白右鍵＝新建方案。
    let gear_r = Rect::from_min_size(
        Pos2::new(panel.max.x - 30.0, panel.min.y + 6.0), Vec2::new(20.0, 20.0));
    let gear = ui.interact(gear_r, egui::Id::new("doc_zip_open_settings"), Sense::click())
        .on_hover_text("新增／編輯壓縮方案：格式／算法／級別／密碼／輸出／工具都在對話框裡設");
    if gear.hovered() { ui.painter().rect_filled(gear_r, 3.0, rc.hover); }
    ui.painter().text(gear_r.center(), Align2::CENTER_CENTER, "⚙",
        FontId::proportional(14.0), rc.ink);
    if gear.clicked() {
        app.doc.zip_dialog_tab = "加入".into();
        app.doc.zip_panel_open = true;
        app.doc.doc_set_open = false; // 與獨立設定窗互斥，避免兩份草稿互相蓋。
    }
    if presets.is_empty() {
        ui.painter().text(Pos2::new(area.min.x + 6.0, area.center().y), Align2::LEFT_CENTER,
            "還沒有壓縮方案：點右鍵「新建壓縮方案」，或按右側齒輪開對話框新增。",
            FontId::proportional(11.5), rc.weak);
        if let Some(sp) = doc_strip_secondary_pos(ui.ctx()) {
            if area.contains(sp) { app.doc.zip_preset_blank_menu = Some(sp); }
        }
        return;
    }

    // 分頁上限按收合標題佔滿面板；滾動上限仍加展開寬度——
    // 作者定案「前提不影響展開」：末塊懸停時四欄參數要能完整滾到，不能被裁。
    let expand_w = 416.0_f32; // 四欄 × 104px
    let total_base: f32 = base_w.iter().sum::<f32>() + gap * presets.len().saturating_sub(1) as f32;
    let max_off = (total_base + expand_w - area.width()).max(0.0);
    let mut off = app.doc.zip_preset_tab_off;
    if ui.rect_contains_pointer(area) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 96.0; }
    }
    off = off.clamp(0.0, max_off);
    app.doc.zip_preset_tab_off = off;

    // 空白處右鍵：錨點記在面板可用區內、但沒落在任何收合色塊上 → 就近「新建壓縮方案」。
    if let Some(sp) = doc_strip_secondary_pos(ui.ctx()) {
        if doc_strip_blank_at(sp, area, &base_w, off, gap) {
            app.doc.zip_preset_blank_menu = Some(sp);
        }
    }

    // 懸停判定用收合幾何：展開會推後面的塊，不能在判定時就算進去。
    let mut hover: Option<usize> = None;
    if let Some(hp) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        if area.contains(hp) {
            let mut sx = area.min.x - off;
            for (i, w) in base_w.iter().enumerate() {
                if hp.x >= sx && hp.x <= sx + w { hover = Some(i); break; }
                sx += *w + gap;
            }
        }
    }

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    let mut sx = area.min.x - off;
    let mut picked: Option<usize> = None;
    let mut dbl: Option<usize> = None;
    let detail_font = FontId::proportional(10.0);

    for (i, (real, preset)) in presets.iter().enumerate() {
        let expanded = hover == Some(i);
        let bw = base_w[i] + if expanded { expand_w } else { 0.0 };
        let r = Rect::from_min_size(Pos2::new(sx, area.min.y), Vec2::new(bw, area.height()));
        let rgb = crate::wairo::alloc_kw_top(&format!("zip_preset::{}", preset.name), &[]);
        let bg = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let ink = crate::wairo::kw_ink(rgb);
        let fill = if hover.is_some() && !expanded { doc_wa_dim(bg) } else { bg };
        child.painter().rect_filled(r, 4.0, fill);
        child.painter().rect_stroke(r, 4.0, Stroke::new(if expanded { 2.0 } else { 1.0 }, rc.line));
        // 一眼分辨加密：只有「真會加密」的方案才掛鎖；未加密磚不畫任何鎖標記。
        // 圖示照 dcui::Icon::Lock 原生畫法（24 格線性描邊＋橘色鎖體），不手畫簡筆。
        let locked = zip_preset_locked(&preset.cfg, &app.cfg.doc_zip.pool);
        let mut tx = r.min.x + 8.0;
        if locked {
            let lr = Rect::from_min_size(Pos2::new(tx, r.center().y - 9.0), Vec2::new(18.0, 18.0));
            crate::dcui::paint(child.painter(), lr, crate::dcui::Icon::Lock, ink, false);
            tx += 22.0;
        }
        child.painter().text(Pos2::new(tx, r.center().y), Align2::LEFT_CENTER,
            shorten(&preset.name, 18), name_font.clone(), ink);
        // 色塊本身也是拖放落點（含展開區）：拖資料夾到此＝按這份方案壓縮。
        app.doc.box_targets.push((format!("__zip_preset|{}", real),
            [r.min.x, r.min.y, r.width(), r.height()]));
        let resp = child.interact(r, egui::Id::new(("doc_zip_preset_block", real)), Sense::click())
            .on_hover_text(format!("{} · 懸停看方案／壓縮參數／密碼 · 點擊＝設為目前方案 · 雙擊＝立即壓縮作用欄 · 右鍵＝編輯／刪除／新建 · 拖檔案／資料夾到此＝按此方案壓縮",
                if locked { "已加密（磚上有鎖）" } else { "未加密（無鎖）" }));
        if resp.clicked() { picked = Some(*real); }
        if resp.double_clicked() { dbl = Some(*real); }
        // 磚上右鍵：就近編輯／刪除／新建方案（與空白處新增分開，互斥不打架）。
        if resp.secondary_clicked() {
            app.doc.zip_preset_blank_menu = None;
            app.doc.zip_preset_tile_menu = Some((*real, ui.ctx().pointer_hover_pos().unwrap_or(r.min)));
        }

        if expanded {
            // 作者定案：展開只給有用的值——方案名／壓縮參數／密碼（名稱在上、明文在下）。
            // 不再用「概覽／打包／輸出／保密」這種標題欄位佔位；列間仍保留貫通分割線。
            let mut cx = r.min.x + base_w[i] + 10.0;
            let col = |cx: f32| cx + 8.0;
            // ① 方案名＋壓縮參數（格式／算法／級別）。
            let fmt = if preset.cfg.format.eq_ignore_ascii_case("7z") { "7Z" } else { "ZIP" };
            let param = format!("{} · {} · 級別 {}", fmt, preset.cfg.method.to_uppercase(), preset.cfg.level);
            child.painter().text(Pos2::new(col(cx), r.min.y + 6.0), Align2::LEFT_TOP,
                shorten(&preset.name, 14), detail_font.clone(), rc.ink);
            child.painter().text(Pos2::new(col(cx), r.min.y + 22.0), Align2::LEFT_TOP,
                shorten(&param, 16), detail_font.clone(), rc.weak);
            cx += 150.0;
            // ② 密碼：名稱上行、明文下行。池模式取 pool[clamp(pw_idx)]，手填取方案自帶 password。
            child.painter().line_segment(
                [Pos2::new(cx - 5.0, r.min.y + 4.0), Pos2::new(cx - 5.0, r.max.y - 4.0)],
                Stroke::new(1.0_f32, rc.line));
            let (pw_name, pw_plain) = match preset.cfg.pw_mode.as_str() {
                "pool" if app.cfg.doc_zip.pool.is_empty() => ("（池空）".to_string(), String::new()),
                "pool" => {
                    let pi = docbook::zip_pool_clamp(preset.cfg.pw_idx, app.cfg.doc_zip.pool.len());
                    let e = &app.cfg.doc_zip.pool[pi];
                    let nm = if e.name.trim().is_empty() { format!("密碼 {}", pi + 1) } else { e.name.clone() };
                    (nm, e.pw.clone())
                }
                "manual" => ("手填密碼".to_string(), preset.cfg.password.clone()),
                "random" => ("隨機密碼".to_string(), "（每壓一次重新生成）".into()),
                _ => ("不加密".to_string(), String::new()),
            };
            child.painter().text(Pos2::new(col(cx), r.min.y + 6.0), Align2::LEFT_TOP,
                shorten(&pw_name, 14), detail_font.clone(), rc.ink);
            child.painter().text(Pos2::new(col(cx), r.min.y + 22.0), Align2::LEFT_TOP,
                shorten(&pw_plain, 18), detail_font.clone(), rc.weak);
        }
        sx += bw + gap;
    }

    if let Some(i) = picked {
        app.cfg.doc_zip.active = i;
        app.mark_cfg_dirty();
    }
    if let Some(i) = dbl {
        let cur = app.doc.panes[app.doc.active_pane].cur_path();
        if cur.is_empty() {
            app.doc.msg = Some(("作用欄沒有可壓縮的資料夾".into(), app.tick as f64));
        } else {
            doc_start_zip(app, vec![PathBuf::from(cur)], i);
        }
    }
}

/// 「方案切換」條：方案多了靠滾輪橫移，不 break 丟棄（同固定子標籤條口徑）。
/// 白卡高度固定 96px，所以方案不能再往下堆一排；超出可視寬靠滾輪到達。
fn doc_zip_preset_strip(ui: &mut Ui, app: &mut App, p: &Pal, rect: Rect) {
    let id = egui::Id::new("doc_zip_preset_strip_off");
    let names: Vec<String> = app.cfg.doc_zip.presets.iter().map(|x| x.name.clone()).collect();
    let widths: Vec<f32> = names.iter().map(|s| {
        ui.painter().layout_no_wrap(s.clone(), FontId::proportional(11.0), p.text).size().x + 20.0
    }).collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0 * widths.len().saturating_sub(1) as f32;
    let mut off = ui.ctx().data(|d| d.get_temp::<f32>(id).unwrap_or(0.0));
    if ui.rect_contains_pointer(rect) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 48.0; }
    }
    let max_off = (total - rect.width()).max(0.0);
    off = off.clamp(0.0, max_off);
    ui.ctx().data_mut(|d| d.insert_temp(id, off));

    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    child.set_clip_rect(rect);
    child.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
    let mut x = rect.min.x - off;
    for (i, nm) in names.iter().enumerate() {
        let w = widths[i];
        if x + w >= rect.min.x && x <= rect.max.x {
            let r = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(w, 24.0));
            let resp = child.interact(r, egui::Id::new(("doc_zip_preset", i)), Sense::click());
            let on = i == app.cfg.doc_zip.active;
            if on { child.painter().rect_filled(r, 4.0, p.sel); }
            else if resp.hovered() { child.painter().rect_filled(r, 4.0, p.hover); }
            child.painter().text(r.center(), Align2::CENTER_CENTER, nm,
                FontId::proportional(11.0), if on { wa("若竹") } else { p.text });
            // 每顆方案鈕都是拖放落點：從多欄拖資料夾／檔案到哪一顆，就照那份方案壓縮。
            // 只登記可見磚（滾出來的與畫面外的不收）；拖曳描邊由 doc_draw_drop_targets 統一畫。
            app.doc.box_targets.push((format!("__zip_preset|{}", i),
                [r.min.x, r.min.y, r.width(), r.height()]));
            let picked = resp.clicked();
            resp.on_hover_text(format!("拖資料夾到此按「{}」壓縮 · 點擊＝切為目前方案", nm));
            if picked {
                app.cfg.doc_zip.active = i;
                app.mark_cfg_dirty();
            }
        }
        x += w + 4.0;
    }
}

/// 「加密」頁中段的密碼池速選條：點哪條就把目前方案改成「密碼池＋該條」。
/// 與「密碼方案」子標籤的色塊帶共用同一份 cfg.doc_zip.pool，只是這條是矮版。
fn doc_pw_pool_strip(ui: &mut Ui, app: &mut App, p: &Pal, rect: Rect) {
    let id = egui::Id::new("doc_pw_pool_strip_off");
    let names: Vec<String> = app.cfg.doc_zip.pool.iter().enumerate()
        .map(|(i, e)| if e.name.trim().is_empty() { format!("密碼 {}", i + 1) } else { e.name.clone() })
        .collect();
    if names.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER,
            "池子是空的 · 到「密碼方案」子標籤新增", FontId::proportional(10.5), rib_colors(p).weak);
        return;
    }
    let widths: Vec<f32> = names.iter().map(|s| {
        ui.painter().layout_no_wrap(s.clone(), FontId::proportional(11.0), p.text).size().x + 20.0
    }).collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0 * widths.len().saturating_sub(1) as f32;
    let mut off = ui.ctx().data(|d| d.get_temp::<f32>(id).unwrap_or(0.0));
    if ui.rect_contains_pointer(rect) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 48.0; }
    }
    off = off.clamp(0.0, (total - rect.width()).max(0.0));
    ui.ctx().data_mut(|d| d.insert_temp(id, off));

    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    child.set_clip_rect(rect);
    child.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
    let mut x = rect.min.x - off;
    for (i, nm) in names.iter().enumerate() {
        let w = widths[i];
        if x + w >= rect.min.x && x <= rect.max.x {
            let r = Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(w, 24.0));
            let resp = child.interact(r, egui::Id::new(("doc_pw_pool_pick", i)), Sense::click());
            let on = app.cfg.doc_zip.cur().pw_mode == "pool" && app.cfg.doc_zip.cur().pw_idx == i;
            if on { child.painter().rect_filled(r, 4.0, p.sel); }
            else if resp.hovered() { child.painter().rect_filled(r, 4.0, p.hover); }
            child.painter().text(r.center(), Align2::CENTER_CENTER, nm,
                FontId::proportional(11.0), if on { wa("若竹") } else { p.text });
            let picked = resp.clicked();
            resp.on_hover_text(format!("點這條＝用「{}」加密 · 詳細管理到「密碼方案」子標籤", nm));
            if picked {
                let c = app.cfg.doc_zip.cur_mut();
                c.pw_mode = "pool".into();
                c.pw_idx = i;
                app.mark_cfg_dirty();
            }
        }
        x += w + 4.0;
    }
}

/// 「密碼方案」子標籤色塊帶：與 `doc_zip_preset_color_strip` 同一套和色表色、
/// 懸停展開、滾輪橫移、點擊選取、拖放落點，只是資料源換成 `cfg.doc_zip.pool`。
/// 點一塊＝用這條密碼；雙擊＝立即對作用欄壓縮；拖資料夾到此＝按這條密碼壓縮。
fn doc_zip_pw_color_strip(ui: &mut Ui, app: &mut App, p: &Pal, panel: Rect, idxs: &[usize]) {
    let rc = rib_colors(p);
    let entries: Vec<(usize, docbook::PwEntry)> = idxs.iter().filter_map(|&i| {
        app.cfg.doc_zip.pool.get(i).cloned().map(|e| (i, e))
    }).collect();
    let name_font = FontId::proportional(11.5);
    let base_w: Vec<f32> = entries.iter().map(|(_, e)| {
        let nm = if e.name.trim().is_empty() { "未命名密碼".into() } else { shorten(&e.name, 18) };
        ui.painter().layout_no_wrap(nm, name_font.clone(), rc.ink).size().x.max(48.0) + 16.0
    }).collect();
    let gap = 4.0_f32;
    let area = Rect::from_min_max(
        Pos2::new(panel.min.x + 6.0, panel.min.y + 4.0),
        Pos2::new(panel.max.x - 6.0, panel.max.y - 4.0));
    if entries.is_empty() {
        ui.painter().text(Pos2::new(area.min.x + 6.0, area.center().y), Align2::LEFT_CENTER,
            "密碼池是空的。點右鍵選「新增密碼」，或到「新增／編輯壓縮方案」對話框的「加密」頁新增。",
            FontId::proportional(11.5), rc.weak);
        if let Some(sp) = doc_strip_secondary_pos(ui.ctx()) {
            if area.contains(sp) { app.doc.zip_pw_blank_menu = Some(sp); }
        }
        return;
    }

    let expand_w = 300.0_f32; // 三欄：條目／強度／用途
    let total_base: f32 = base_w.iter().sum::<f32>() + gap * entries.len().saturating_sub(1) as f32;
    let max_off = (total_base + expand_w - area.width()).max(0.0);
    let mut off = app.doc.zip_pw_tab_off;
    if ui.rect_contains_pointer(area) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 96.0; }
    }
    off = off.clamp(0.0, max_off);
    app.doc.zip_pw_tab_off = off;

    // 空白處右鍵：錨點記在面板可用區內、但沒落在任何收合色塊上 → 就近「新增密碼」。
    if let Some(sp) = doc_strip_secondary_pos(ui.ctx()) {
        if doc_strip_blank_at(sp, area, &base_w, off, gap) {
            app.doc.zip_pw_blank_menu = Some(sp);
        }
    }

    let mut hover: Option<usize> = None;
    if let Some(hp) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        if area.contains(hp) {
            let mut sx = area.min.x - off;
            for (i, w) in base_w.iter().enumerate() {
                if hp.x >= sx && hp.x <= sx + w { hover = Some(i); break; }
                sx += *w + gap;
            }
        }
    }

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    let mut sx = area.min.x - off;
    let mut picked: Option<usize> = None;
    let mut dbl: Option<usize> = None;
    let detail_font = FontId::proportional(10.0);
    for (i, (real, e)) in entries.iter().enumerate() {
        let nm = if e.name.trim().is_empty() { format!("密碼 {}", real + 1) } else { e.name.clone() };
        let expanded = hover == Some(i);
        let bw = base_w[i] + if expanded { expand_w } else { 0.0 };
        let r = Rect::from_min_size(Pos2::new(sx, area.min.y), Vec2::new(bw, area.height()));
        let rgb = crate::wairo::alloc_kw_top(&format!("zip_pw::{}", nm), &[]);
        let bg = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let ink = crate::wairo::kw_ink(rgb);
        let fill = if hover.is_some() && !expanded { doc_wa_dim(bg) } else { bg };
        child.painter().rect_filled(r, 4.0, fill);
        child.painter().rect_stroke(r, 4.0, Stroke::new(if expanded { 2.0 } else { 1.0 }, rc.line));
        child.painter().text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
            shorten(&nm, 18), name_font.clone(), ink);
        // 拖資料夾到此＝用這條密碼壓縮（落點 id 與壓縮方案分開，避免誤按方案壓縮）。
        app.doc.box_targets.push((format!("__pw_preset|{}", real),
            [r.min.x, r.min.y, r.width(), r.height()]));
        let resp = child.interact(r, egui::Id::new(("doc_zip_pw_block", real)), Sense::click())
            .on_hover_text("懸停看詳情 · 點擊／雙擊＝把這條密碼綁到目前方案 · 右鍵＝編輯／刪除／新建 · 壓縮請拖到壓縮方案磚");
        if resp.clicked() { picked = Some(*real); }
        // 不再有「雙擊＝立即壓縮」：壓縮入口只有壓縮方案磚（一個動作只在一處）。
        if resp.double_clicked() { dbl = Some(*real); }
        // 磚上右鍵：就近編輯／刪除／新建密碼。
        if resp.secondary_clicked() {
            app.doc.zip_pw_blank_menu = None;
            app.doc.zip_pw_tile_menu = Some((*real, ui.ctx().pointer_hover_pos().unwrap_or(r.min)));
        }

        if expanded {
            let mut cx = r.min.x + base_w[i] + 2.0;
            let strength = if e.pw.len() >= 16 { "強（16+）" }
                else if e.pw.len() >= 8 { "中（8–15）" }
                else if e.pw.is_empty() { "空（等於不加密）" }
                else { "弱（<8）" };
            for (gi, (cap, lines)) in [
                ("條目", vec![format!("第 {} 條", real + 1), nm.clone()]),
                ("強度", vec![strength.to_string(), format!("長度 {} 字元", e.pw.len())]),
                ("用途", vec!["點擊＝綁到目前方案".into(), "拖資料夾＝綁這條密碼".into()]),
            ].iter().enumerate() {
                if gi > 0 {
                    child.painter().line_segment(
                        [Pos2::new(cx - 4.0, r.min.y + 4.0), Pos2::new(cx - 4.0, r.max.y - 4.0)],
                        Stroke::new(1.0_f32, rc.line));
                }
                doc_session_vlabel(&mut child, cx, r.min.y + 4.0, cap, ink, rc.weak);
                let tx = cx + 13.0;
                for (k, line) in lines.iter().enumerate() {
                    child.painter().text(Pos2::new(tx, r.min.y + 5.0 + k as f32 * 13.0),
                        Align2::LEFT_TOP, shorten(line, 13), detail_font.clone(), rc.ink);
                }
                cx += 100.0;
            }
        }
        sx += bw + gap;
    }

    if let Some(i) = picked {
        let c = app.cfg.doc_zip.cur_mut();
        c.pw_mode = "pool".into();
        c.pw_idx = i;
        app.mark_cfg_dirty();
    }
    if let Some(i) = dbl {
        // 雙擊＝綁定＋跳回「壓縮」主標籤改參數，不啟動壓縮。
        // 舊碼寫 zip_ribbon_sub（子標籤已砍，無人讀）＝跳頁根本沒生效，改寫真正的主標籤。
        let c = app.cfg.doc_zip.cur_mut();
        c.pw_mode = "pool".into();
        c.pw_idx = i;
        app.doc.doc_ribbon_tab = "壓縮".into();
    }
}

/// 方案／密碼磚「重命名」就地命名框：只改名稱，名稱重複時給提示不靜默。
/// 和會話命名框同一套 pinned_edit_rect＋focus_ready＋每幀寫回草稿，0.12s 內 lost_focus 不提交。
fn doc_zip_ren_edit(ctx: &egui::Context, app: &mut App, is_pw: bool) {
    let taken = if is_pw { app.doc.zip_pw_ren.is_some() } else { app.doc.zip_preset_ren.is_some() };
    if !taken { return; }
    let (idx, draft) = if is_pw {
        app.doc.zip_pw_ren.clone().unwrap()
    } else {
        app.doc.zip_preset_ren.clone().unwrap()
    };
    let tag = if is_pw { "doc_zip_pw_ren" } else { "doc_zip_preset_ren" };
    let mut txt = draft;
    let mut commit = false;
    let mut cancel = false;
    let panel = crate::ui::pinned_edit_rect(ctx, tag, 240.0, 78.0);
    let focus_ready = crate::ui::edit_focus_ready(ctx, tag);
    egui::Area::new(egui::Id::new(tag))
        .order(egui::Order::Tooltip)
        .fixed_pos(panel.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0, Color32::from_rgb(198, 198, 198)));
            ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                ui.label(if is_pw { "重新命名密碼" } else { "重新命名壓縮方案" });
                let ed = ui.text_edit_singleline(&mut txt);
                ed.request_focus();
                if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                if focus_ready && ed.lost_focus() { commit = true; }
            });
        });
    // 每幀寫回草稿，打字不被下一幀舊值沖掉。
    if is_pw { app.doc.zip_pw_ren = Some((idx, txt.clone())); }
    else { app.doc.zip_preset_ren = Some((idx, txt.clone())); }
    if cancel {
        if is_pw { app.doc.zip_pw_ren = None; } else { app.doc.zip_preset_ren = None; }
        return;
    }
    if commit {
        let nm = txt.trim().to_string();
        let dup = if is_pw {
            app.cfg.doc_zip.pool.iter().enumerate().any(|(i, e)| i != idx && e.name == nm)
        } else {
            app.cfg.doc_zip.presets.iter().enumerate().any(|(i, x)| i != idx && x.name == nm)
        };
        if nm.is_empty() || dup {
            // 空名／重名不靜默：給 toast，命名框保留讓使用者改。
            app.toast = Some((if nm.is_empty() {
                "名稱不能是空的".into()
            } else {
                format!("已有同名{}，請換一個", if is_pw { "密碼" } else { "方案" })
            }, 0.0));
        } else if is_pw {
            if let Some(e) = app.cfg.doc_zip.pool.get_mut(idx) { e.name = nm; app.mark_cfg_dirty(); }
            app.doc.zip_pw_ren = None;
        } else {
            if let Some(x) = app.cfg.doc_zip.presets.get_mut(idx) { x.name = nm; app.mark_cfg_dirty(); }
            app.doc.zip_preset_ren = None;
        }
    }
}

/// 壓縮方案／密碼方案「色塊磚右鍵」選單：重命名／編輯／刪除／新建。
/// 選中哪塊就對哪塊操作；重命名只改名稱不碰內容；刪除走 DocZip 共用方法（密碼連帶修正所有方案的 pw_idx）。
/// 編輯＝開設定窗對應頁並定位：方案切 active、密碼切 pw_mode=pool＋pw_idx。
fn doc_zip_tile_ctx_menu(ctx: &egui::Context, app: &mut App) {
    // 命名框優先：正在改名時不畫右鍵選單，避免兩層打架。
    if app.doc.zip_preset_ren.is_some() || app.doc.zip_pw_ren.is_some() { return; }
    let (idx, anchor, is_pw) = if let Some((i, a)) = app.doc.zip_preset_tile_menu {
        (i, a, false)
    } else if let Some((i, a)) = app.doc.zip_pw_tile_menu {
        (i, a, true)
    } else { return; };

    // 壓縮主標籤已無子標籤：方案磚右鍵不再依賴子標籤名（舊守衛會讓右鍵失效）。
    // 密碼方案帶已砍，密碼磚選單不再有來源；舊狀態直接清掉，避免幽靈選單。
    if is_pw { app.doc.zip_pw_tile_menu = None; return; }
    let total = app.cfg.doc_zip.presets.len();
    if idx >= total { app.doc.zip_preset_tile_menu = None; app.doc.zip_pw_tile_menu = None; return; }

    let name = if is_pw {
        let e = &app.cfg.doc_zip.pool[idx];
        if e.name.trim().is_empty() { format!("密碼 {}", idx + 1) } else { e.name.clone() }
    } else {
        app.cfg.doc_zip.presets[idx].name.clone()
    };
    // 重命名只改名稱、不碰方案內容／密碼值——與「編輯」（進設定窗改內容）分開。
    let labels: [&str; 4] = if is_pw {
        ["重命名", "編輯密碼", "刪除密碼", "新建密碼"]
    } else {
        ["重命名", "編輯壓縮方案", "刪除壓縮方案", "新建壓縮方案"]
    };

    let mut picked: Option<usize> = None;
    let mw = 176.0_f32;
    let rh = 28.0_f32;
    let mh = 34.0 + labels.len() as f32 * rh + 6.0;
    let screen = ctx.screen_rect();
    let mx = anchor.x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = anchor.y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let box_r = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    egui::Area::new(egui::Id::new("doc_zip_tile_ctx"))
        .order(egui::Order::Tooltip)
        .fixed_pos(box_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(box_r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_r, 7.0, Stroke::new(1.0, Color32::from_rgb(198, 198, 198)));
            ui.painter().text(Pos2::new(box_r.min.x + 10.0, box_r.min.y + 16.0),
                Align2::LEFT_CENTER, shorten(&name, 16), FontId::proportional(10.5),
                Color32::from_rgb(140, 140, 146));
            for (i, label) in labels.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(box_r.min.x + 4.0, box_r.min.y + 34.0 + i as f32 * rh),
                    Vec2::new(mw - 8.0, rh - 2.0));
                let resp = ui.interact(r, egui::Id::new(("doc_zip_tile_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 4.0, Color32::from_rgb(235, 238, 244)); }
                let col = if i == 2 { Color32::from_rgb(0xB0, 0x3A, 0x2E) } else { Color32::from_rgb(40, 40, 46) };
                ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER,
                    *label, FontId::proportional(12.0), col);
                if resp.clicked() { picked = Some(i); }
            }
        });
    let outside = ctx.input(|i| i.pointer.primary_clicked())
        && !ctx.pointer_hover_pos().map_or(false, |q| box_r.contains(q));
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.zip_preset_tile_menu = None;
        app.doc.zip_pw_tile_menu = None;
    }
    if let Some(k) = picked {
        match (is_pw, k) {
            (false, 0) => {
                // 重命名：就地命名框，只改 name、不碰方案內容。
                let old = app.cfg.doc_zip.presets[idx].name.clone();
                app.doc.zip_preset_ren = Some((idx, old));
            }
            (false, 1) => {
                // 編輯方案：開獨立「新增／編輯壓縮方案」對話框（與設定窗分離），active 指向這份。
                app.cfg.doc_zip.active = idx;
                app.doc.zip_dialog_tab = "加入".into();
                app.doc.zip_panel_open = true;
                app.doc.doc_set_open = false;
            }
            (false, 2) => {
                app.cfg.doc_zip.remove_preset(idx);
            }
            (false, _) => {
                // 新增方案滾到末尾的新磚（帶上不分頁，靠偏移 clamp 到達）。
                app.cfg.doc_zip.add_preset();
                app.doc.zip_preset_tab_off = 100_000.0;
            }
            (true, 0) => {
                // 重命名：就地命名框，只改 name、不碰密碼值。
                let e = &app.cfg.doc_zip.pool[idx];
                let old = if e.name.trim().is_empty() { format!("密碼 {}", idx + 1) } else { e.name.clone() };
                app.doc.zip_pw_ren = Some((idx, old));
            }
            (true, 1) => {
                // 編輯密碼：開獨立對話框「加密」頁，pw_mode=pool＋pw_idx 指到這條。
                {
                    let c = app.cfg.doc_zip.cur_mut();
                    c.pw_mode = "pool".into();
                    c.pw_idx = idx;
                }
                app.doc.zip_dialog_tab = "加密".into();
                app.doc.zip_panel_open = true;
                app.doc.doc_set_open = false;
            }
            (true, 2) => {
                app.cfg.doc_zip.remove_pw(idx);
            }
            (true, _) => {
                let _ = app.cfg.doc_zip.add_pw();
                // 新增永遠落在池尾；滾到最右（clamp 到 max_off）就能直接看到新磚。
                // 舊碼寫 zip_ribbon_sub（子標籤已砍，無人讀）＋ off=0，反而跳回第一頁看不到。
                app.doc.zip_pw_tab_off = f32::MAX;
            }
        }
        app.mark_cfg_dirty();
        app.doc.zip_preset_tile_menu = None;
        app.doc.zip_pw_tile_menu = None;
    }
}

/// 壓縮方案／密碼方案色塊帶「空白處右鍵」選單：就近新增方案／密碼。
/// 與「方案」子標籤、設定窗同源新增，只補就近入口；點外面或 Esc 收起。
/// 兩個狀態互斥（同一子標籤只顯示一條帶），切頁後殘留的那個直接清掉。
fn doc_zip_blank_ctx_menu(ctx: &egui::Context, app: &mut App) {
    let (anchor, is_pw) = if let Some(a) = app.doc.zip_preset_blank_menu {
        (a, false)
    } else if let Some(a) = app.doc.zip_pw_blank_menu {
        (a, true)
    } else { return; };

    // 壓縮主標籤已無子標籤：空白右鍵新增方案不再依賴子標籤名。
    // 密碼池空白選單已無頁面來源（密碼改在對話框「加密」頁管理），清掉舊狀態。
    if is_pw { app.doc.zip_pw_blank_menu = None; return; }

    let label = "＋ 新建壓縮方案";
    let count = if is_pw { app.cfg.doc_zip.pool.len() } else { app.cfg.doc_zip.presets.len() };
    let tip = if is_pw { format!("密碼池 · 目前 {} 條", count) }
        else { format!("壓縮方案 · 目前 {} 份", count) };

    let mut picked = false;
    let mw = 182.0_f32;
    let rh = 28.0_f32;
    let mh = 32.0 + rh + 6.0;
    let screen = ctx.screen_rect();
    let mx = anchor.x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = anchor.y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let box_r = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    egui::Area::new(egui::Id::new("doc_zip_blank_ctx"))
        .order(egui::Order::Tooltip)
        .fixed_pos(box_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(box_r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_r, 7.0, Stroke::new(1.0, Color32::from_rgb(198, 198, 198)));
            ui.painter().text(Pos2::new(box_r.min.x + 10.0, box_r.min.y + 15.0),
                Align2::LEFT_CENTER, tip, FontId::proportional(10.0), Color32::from_rgb(140, 140, 146));
            let r = Rect::from_min_size(Pos2::new(box_r.min.x + 4.0, box_r.min.y + 32.0),
                Vec2::new(mw - 8.0, rh));
            let resp = ui.interact(r, egui::Id::new(("doc_zip_blank_add", is_pw)), Sense::click());
            if resp.hovered() { ui.painter().rect_filled(r, 4.0, Color32::from_rgb(235, 238, 244)); }
            ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER,
                label, FontId::proportional(12.0), Color32::from_rgb(40, 40, 46));
            if resp.clicked() { picked = true; }
        });
    let outside = ctx.input(|i| i.pointer.primary_clicked())
        && !ctx.pointer_hover_pos().map_or(false, |q| box_r.contains(q));
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.zip_preset_blank_menu = None;
        app.doc.zip_pw_blank_menu = None;
    }
    if picked {
        let avail = screen.max.x - 28.0;
        if is_pw {
            // 密碼改在對話框「加密」頁管理，此分支已無頁面來源（上方守衛已 return）。
            app.cfg.doc_zip.add_pw();
        } else {
            // 方案追加到末尾：帶上不再分頁，給足夠大的偏移讓繪製時 clamp 自動滾到新磚。
            app.cfg.doc_zip.add_preset();
            app.doc.zip_preset_tab_off = 100_000.0;
        }
        let _ = avail;
        app.mark_cfg_dirty();
        app.doc.zip_preset_blank_menu = None;
        app.doc.zip_pw_blank_menu = None;
    }
}

/// 功能區「壓縮選項」浮層：跟設定框同一套欄位，貼在功能區下面。
/// 不收面板常駐按鈕、不佔功能區版面；高度自動貼合內容，超過視窗才走覆蓋式滾動條。
fn doc_zip_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.zip_panel_open {
        return;
    }
    // 懶偵測 7z：只有真的打開壓縮面板才付出子行程成本（進入模式時不再同步跑）。
    // 關鍵：找不到 7z 時 detect_sevenz() 回 None，原本每一幀都重跑（每幀 5 次 where），
    // 就算加了 CREATE_NO_WINDOW 也白白浪費。用 ctx.data 記「已探過」，失敗也只探一次。
    let probe_id = egui::Id::new("doc_zip_sevenz_probed");
    let probed = ctx.data(|d| d.get_temp::<bool>(probe_id).unwrap_or(false));
    if !probed && app.cfg.doc_zip.sevenz.trim().is_empty() {
        if let Some(p) = crate::doczip::detect_sevenz() {
            app.cfg.doc_zip.sevenz = p.display().to_string();
            app.mark_cfg_dirty();
        }
        ctx.data_mut(|d| d.insert_temp(probe_id, true));
    }
    let screen = ctx.screen_rect();
    let top_y = ctx.data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache"))).unwrap_or(0.0);
    let w = 600.0f32.min(screen.width() - 60.0).max(420.0);
    let ax = 820.0f32.min(screen.width() - w - 20.0).max(12.0);
    let ay = top_y + 40.0 + 92.0 + 8.0;
    // 標題下多一層五葉切換條，列表可用高度相應讓出（避免浮層長出視窗底）。
    let max_list = (screen.max.y - ay - 92.0).max(200.0);
    let active = app.cfg.doc_zip.active;
    let name = app.cfg.doc_zip.presets.get(active).map(|x| x.name.clone()).unwrap_or_default();
    let mut close = false;

    egui::Area::new(egui::Id::new("doc_zip_panel"))
        .order(egui::Order::Tooltip)
        .fixed_pos(Pos2::new(ax, ay))
        .show(ctx, |ui| {
            let frame = egui::Frame::popup(ui.style())
                .fill(Color32::from_rgb(252, 252, 252))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)))
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(14.0, 10.0));
            frame.show(ui, |ui| {
                ui.set_width(w - 28.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("新增／編輯壓縮方案　·　{}　·　{}", app.doc.zip_dialog_tab, name))
                        .size(13.0).color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(egui::RichText::new("×").size(14.0))
                            .frame(false)).clicked() {
                            close = true;
                        }
                    });
                });
                ui.separator();
                // 對話框自己的分類頁（zip_dialog_tab）：與設定窗的 zip_set_tab 分離，兩邊切頁互不干擾。
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    ui.label(RichText::new("分類").size(10.0).color(p.weak));
                    for key in DOC_ZIP_NAV {
                        if doc_chip(ui, key, app.doc.zip_dialog_tab == key) {
                            app.doc.zip_dialog_tab = key.to_string();
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("doc_zip_panel_scroll").max_height(max_list).show(ui, |ui| {
                    doc_zip_settings(ui, app, p, true);
                });
                ui.add_space(2.0);
            });
        });
    if close {
        app.doc.zip_panel_open = false;
        app.doc.zip_pw_edit = None;
        app.mark_cfg_dirty();
        app.save_cfg();
    }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_zip_panel")));
}

/// 文件模式設定框固定尺寸（與圖片模式設定窗同一套 880×600；小螢幕只收進可用範圍，不跟內容長高）。
const DOC_SET_W: f32 = 880.0;
const DOC_SET_H: f32 = 600.0;
/// 左側壓縮樹的葉（PeaZip 任務順序；與功能區壓縮子標籤共用同一份 key）。
const DOC_ZIP_NAV: [&str; 5] = ["加入", "輸出", "加密", "方案", "工具"];

fn doc_zip_page_name(tab: &str) -> &'static str {
    match tab {
        "輸出" => "輸出",
        "加密" => "加密",
        "方案" => "方案",
        "工具" => "工具",
        _ => "加入",
    }
}

/// 設定窗左側一級功能羣組：壓縮／會話／收藏夾／介面。舊寫死的「壓縮」現在只是其中之一。
fn doc_set_group(tab: &str) -> &'static str {
    if tab == "會話" { "會話" }
    else if tab == "菜單收藏" { "菜單收藏" }
    else if tab == "介面" { "介面" }
    else { "壓縮" }
}

/// 文件模式設定框左側分類樹：一級功能羣組（壓縮／會話），二級是具體設置葉。
/// 和圖片模式設定窗同構——左邊只選功能，右邊才放具體控制項；舊設定葉號失效就夾回第一葉。
fn doc_set_nav_tree(ui: &mut Ui, app: &mut App, p: &Pal, h: f32) {
    let w = 170.0;
    let id = egui::Id::new("doc_set_nav_open_v1");
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(true));
    egui::Frame::none()
        .fill(p.card)
        .rounding(egui::Rounding::same(crate::theme::R_CONTROL))
        .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin { left: 3.0, right: 3.0, top: 4.0, bottom: 4.0 })
        .show(ui, |ui| {
            ui.set_width(w);
            ui.set_height(h - 8.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (gr, resp) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(gr, 3.0, p.hover); }
                let bx = Rect::from_center_size(Pos2::new(gr.min.x + 12.5, gr.center().y), Vec2::splat(11.0));
                ui.painter().rect_stroke(bx, 1.5, Stroke::new(1.0_f32, p.weak));
                let col = if resp.hovered() { p.text } else { p.weak };
                ui.painter().line_segment([Pos2::new(bx.center().x - 3.0, bx.center().y), Pos2::new(bx.center().x + 3.0, bx.center().y)], Stroke::new(1.0_f32, col));
                if !open {
                    ui.painter().line_segment([Pos2::new(bx.center().x, bx.center().y - 3.0), Pos2::new(bx.center().x, bx.center().y + 3.0)], Stroke::new(1.0_f32, col));
                }
                ui.painter().text(Pos2::new(gr.min.x + 23.0, gr.center().y), Align2::LEFT_CENTER,
                    "壓縮", FontId::proportional(12.0), if resp.hovered() { p.accent } else { p.text });
                if resp.clicked() {
                    open = !open;
                    ui.ctx().data_mut(|d| d.insert_temp(id, open));
                    app.doc.doc_set_tab = "壓縮".into();
                }
                if open {
                    let first = ui.cursor().min;
                    for key in DOC_ZIP_NAV {
                        let (r, cresp) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                        let on = app.doc.doc_set_tab == "壓縮" && app.doc.zip_set_tab == key;
                        if on { ui.painter().rect_filled(r, 3.0, p.accent_soft); }
                        else if cresp.hovered() { ui.painter().rect_filled(r, 3.0, p.hover); }
                        ui.painter().text(Pos2::new(r.min.x + 30.0, r.center().y), Align2::LEFT_CENTER,
                            key, FontId::proportional(12.0), if on { p.accent } else { p.text });
                        if cresp.clicked() {
                            app.doc.zip_set_tab = key.to_string();
                            app.doc.doc_set_tab = "壓縮".into();
                        }
                    }
                    let bot_y = ui.cursor().min.y - 3.0;
                    ui.painter().line_segment(
                        [Pos2::new(first.x + 12.5, first.y), Pos2::new(first.x + 12.5, bot_y)],
                        Stroke::new(1.0_f32, crate::theme::frame_line(p)));
                }

                // 二級功能羣組「會話」——管理會話組視窗已整合進來，不再是獨立浮窗。
                let id2 = egui::Id::new("doc_set_nav_session_open_v1");
                let mut open2 = ui.ctx().data(|d| d.get_temp::<bool>(id2).unwrap_or(true));
                let (gr2, resp2) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                if resp2.hovered() { ui.painter().rect_filled(gr2, 3.0, p.hover); }
                let bx2 = Rect::from_center_size(Pos2::new(gr2.min.x + 12.5, gr2.center().y), Vec2::splat(11.0));
                ui.painter().rect_stroke(bx2, 1.5, Stroke::new(1.0_f32, p.weak));
                let col2 = if resp2.hovered() { p.text } else { p.weak };
                ui.painter().line_segment([Pos2::new(bx2.center().x - 3.0, bx2.center().y), Pos2::new(bx2.center().x + 3.0, bx2.center().y)], Stroke::new(1.0_f32, col2));
                if !open2 {
                    ui.painter().line_segment([Pos2::new(bx2.center().x, bx2.center().y - 3.0), Pos2::new(bx2.center().x, bx2.center().y + 3.0)], Stroke::new(1.0_f32, col2));
                }
                ui.painter().text(Pos2::new(gr2.min.x + 23.0, gr2.center().y), Align2::LEFT_CENTER,
                    "會話", FontId::proportional(12.0), if resp2.hovered() { p.accent } else { p.text });
                if resp2.clicked() {
                    open2 = !open2;
                    ui.ctx().data_mut(|d| d.insert_temp(id2, open2));
                    app.doc.doc_set_tab = "會話".into();
                }
                if open2 {
                    let (r2, cresp2) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                    let on2 = app.doc.doc_set_tab == "會話";
                    if on2 { ui.painter().rect_filled(r2, 3.0, p.accent_soft); }
                    else if cresp2.hovered() { ui.painter().rect_filled(r2, 3.0, p.hover); }
                    ui.painter().text(Pos2::new(r2.min.x + 30.0, r2.center().y), Align2::LEFT_CENTER,
                        "管理", FontId::proportional(12.0), if on2 { p.accent } else { p.text });
                    if cresp2.clicked() { app.doc.doc_set_tab = "會話".into(); }
                }

                // 二級功能羣組「收藏夾」——地址欄「▼ → 收藏欄 ▶」那份隔離投影的管理頁。
                // 與 Ribbon 的 doc_groups、主頁的 doc_home_favs 三者完全隔離。
                let id3 = egui::Id::new("doc_set_nav_fav_open_v1");
                let mut open3 = ui.ctx().data(|d| d.get_temp::<bool>(id3).unwrap_or(true));
                let (gr3, resp3) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                if resp3.hovered() { ui.painter().rect_filled(gr3, 3.0, p.hover); }
                let bx3 = Rect::from_center_size(Pos2::new(gr3.min.x + 12.5, gr3.center().y), Vec2::splat(11.0));
                ui.painter().rect_stroke(bx3, 1.5, Stroke::new(1.0_f32, p.weak));
                let col3 = if resp3.hovered() { p.text } else { p.weak };
                ui.painter().line_segment([Pos2::new(bx3.center().x - 3.0, bx3.center().y), Pos2::new(bx3.center().x + 3.0, bx3.center().y)], Stroke::new(1.0_f32, col3));
                if !open3 {
                    ui.painter().line_segment([Pos2::new(bx3.center().x, bx3.center().y - 3.0), Pos2::new(bx3.center().x, bx3.center().y + 3.0)], Stroke::new(1.0_f32, col3));
                }
                ui.painter().text(Pos2::new(gr3.min.x + 23.0, gr3.center().y), Align2::LEFT_CENTER,
                    "收藏夾", FontId::proportional(12.0), if resp3.hovered() { p.accent } else { p.text });
                if resp3.clicked() {
                    open3 = !open3;
                    ui.ctx().data_mut(|d| d.insert_temp(id3, open3));
                    app.doc.doc_set_tab = "菜單收藏".into();
                }
                if open3 {
                    let (r3, cresp3) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                    let on3 = app.doc.doc_set_tab == "菜單收藏";
                    if on3 { ui.painter().rect_filled(r3, 3.0, p.accent_soft); }
                    else if cresp3.hovered() { ui.painter().rect_filled(r3, 3.0, p.hover); }
                    ui.painter().text(Pos2::new(r3.min.x + 30.0, r3.center().y), Align2::LEFT_CENTER,
                        "管理", FontId::proportional(12.0), if on3 { p.accent } else { p.text });
                    if cresp3.clicked() { app.doc.doc_set_tab = "菜單收藏".into(); }
                }

                // 二級功能羣組「介面」——字形替換（與圖片模式設定窗同一份頁面，各自呼叫）。
                let id4 = egui::Id::new("doc_set_nav_ui_open_v1");
                let mut open4 = ui.ctx().data(|d| d.get_temp::<bool>(id4).unwrap_or(true));
                let (gr4, resp4) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                if resp4.hovered() { ui.painter().rect_filled(gr4, 3.0, p.hover); }
                let bx4 = Rect::from_center_size(Pos2::new(gr4.min.x + 12.5, gr4.center().y), Vec2::splat(11.0));
                ui.painter().rect_stroke(bx4, 1.5, Stroke::new(1.0_f32, p.weak));
                let col4 = if resp4.hovered() { p.text } else { p.weak };
                ui.painter().line_segment([Pos2::new(bx4.center().x - 3.0, bx4.center().y), Pos2::new(bx4.center().x + 3.0, bx4.center().y)], Stroke::new(1.0_f32, col4));
                if !open4 {
                    ui.painter().line_segment([Pos2::new(bx4.center().x, bx4.center().y - 3.0), Pos2::new(bx4.center().x, bx4.center().y + 3.0)], Stroke::new(1.0_f32, col4));
                }
                ui.painter().text(Pos2::new(gr4.min.x + 23.0, gr4.center().y), Align2::LEFT_CENTER,
                    "介面", FontId::proportional(12.0), if resp4.hovered() { p.accent } else { p.text });
                if resp4.clicked() {
                    open4 = !open4;
                    ui.ctx().data_mut(|d| d.insert_temp(id4, open4));
                    app.doc.doc_set_tab = "介面".into();
                }
                if open4 {
                    let (r4, cresp4) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                    let on4 = app.doc.doc_set_tab == "介面";
                    if on4 { ui.painter().rect_filled(r4, 3.0, p.accent_soft); }
                    else if cresp4.hovered() { ui.painter().rect_filled(r4, 3.0, p.hover); }
                    ui.painter().text(Pos2::new(r4.min.x + 30.0, r4.center().y), Align2::LEFT_CENTER,
                        "字形替換", FontId::proportional(12.0), if on4 { p.accent } else { p.text });
                    if cresp4.clicked() { app.doc.doc_set_tab = "介面".into(); }
                }

                // 二級功能羣組「主頁」——與圖片模式設定窗同一組：壁紙／盒子／磚塊／翻葉／主葉內容。
                // 盒子＝文件主頁上歸類收藏磚的盒子（doc_home_box_*），不是這個程式的「分裝箱」。
                let id5 = egui::Id::new("doc_set_nav_home_open_v1");
                let mut open5 = ui.ctx().data(|d| d.get_temp::<bool>(id5).unwrap_or(true));
                let (gr5, resp5) = ui.allocate_exact_size(Vec2::new(w - 8.0, 24.0), Sense::click());
                if resp5.hovered() { ui.painter().rect_filled(gr5, 3.0, p.hover); }
                let bx5 = Rect::from_center_size(Pos2::new(gr5.min.x + 12.5, gr5.center().y), Vec2::splat(11.0));
                ui.painter().rect_stroke(bx5, 1.5, Stroke::new(1.0_f32, p.weak));
                let col5 = if resp5.hovered() { p.text } else { p.weak };
                ui.painter().line_segment([Pos2::new(bx5.center().x - 3.0, bx5.center().y), Pos2::new(bx5.center().x + 3.0, bx5.center().y)], Stroke::new(1.0_f32, col5));
                if !open5 {
                    ui.painter().line_segment([Pos2::new(bx5.center().x, bx5.center().y - 3.0), Pos2::new(bx5.center().x, bx5.center().y + 3.0)], Stroke::new(1.0_f32, col5));
                }
                ui.painter().text(Pos2::new(gr5.min.x + 23.0, gr5.center().y), Align2::LEFT_CENTER,
                    "主頁", FontId::proportional(12.0), if resp5.hovered() { p.accent } else { p.text });
                if resp5.clicked() {
                    open5 = !open5;
                    ui.ctx().data_mut(|d| d.insert_temp(id5, open5));
                    app.doc.doc_set_tab = "主頁·壁紙".into();
                }
                if open5 {
                    for (key, lab) in [
                        ("主頁·壁紙", "壁紙"), ("主頁·盒子", "盒子"), ("主頁·磚塊", "磚塊"),
                        ("主頁·翻葉", "翻葉"), ("主頁·主葉內容", "主葉內容"),
                    ] {
                        let (r5, cresp5) = ui.allocate_exact_size(Vec2::new(w - 8.0, 23.0), Sense::click());
                        let on5 = app.doc.doc_set_tab == key;
                        if on5 { ui.painter().rect_filled(r5, 3.0, p.accent_soft); }
                        else if cresp5.hovered() { ui.painter().rect_filled(r5, 3.0, p.hover); }
                        ui.painter().text(Pos2::new(r5.min.x + 30.0, r5.center().y), Align2::LEFT_CENTER,
                            lab, FontId::proportional(12.0), if on5 { p.accent } else { p.text });
                        if cresp5.clicked() { app.doc.doc_set_tab = key.into(); }
                    }
                }
            });
        });
}

/// 文件設定窗「主頁」羣組的內容：壁紙／盒子／磚塊／翻葉／主葉內容。
/// 與圖片模式共用同一份 cfg 壁紙／磚塊／翻葉欄位；盒子用文件主頁自己的 doc_box_*（與分裝箱無關）。
fn doc_home_settings_body(ui: &mut Ui, app: &mut App, p: &Pal, w: f32) {
    let leaf = app.doc.doc_set_tab.clone();
    fn doc_home_row(ui: &mut Ui, p: &Pal, w: f32, lab: &str, desc: &str, ctl: impl FnOnce(&mut Ui)) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.set_width(w);
            ui.allocate_ui_with_layout(Vec2::new((w * 0.5).max(170.0), 40.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.label(RichText::new(lab).size(13.0).color(p.text));
                ui.label(RichText::new(desc).size(10.0).color(p.weak));
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ctl(ui));
        });
    }

    if leaf == "主頁·壁紙" {
        let now = ui.ctx().input(|i| i.time);
        doc_home_row(ui, p, w, "Bing 每日壁紙", "開＝用 Bing 每日圖（隨機 5 張）；關＝用自訂照片", |ui| {
            if ui.checkbox(&mut app.cfg.bing_wall_on, "启用").changed() { app.mark_cfg_dirty(); }
        });
        doc_home_row(ui, p, w, "換一批", "背景抓一批新的 Bing 壁紙（隨機 5 張、去重）", |ui| {
            if ui.button(if app.bing_running { "下載中…" } else { "換一批 5 張" }).clicked() { app.bing_wall_request(now); }
        });
        doc_home_row(ui, p, w, "自動輪播", "每隔一段時間換下一張", |ui| {
            if ui.checkbox(&mut app.cfg.wall_slide, "启用").changed() { app.mark_cfg_dirty(); }
        });
        doc_home_row(ui, p, w, "自訂照片路徑", "關掉 Bing 後用這張", |ui| {
            let mut t = app.cfg.fav_wall_path.clone();
            if ui.add(egui::TextEdit::singleline(&mut t).desired_width(180.0).hint_text("未設定")).changed() {
                app.cfg.fav_wall_path = t; app.mark_cfg_dirty();
            }
        });
        doc_home_row(ui, p, w, "背景模糊／暗化", "自訂照片的模糊半徑與壓暗程度", |ui| {
            if ui.add(egui::Slider::new(&mut app.cfg.fav_wall_blur, 0.0..=20.0).fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
            if ui.add(egui::Slider::new(&mut app.cfg.fav_wall_dim, 0.0..=45.0).fixed_decimals(0)).changed() { app.mark_cfg_dirty(); }
        });
    } else if leaf == "主頁·盒子" {
        doc_home_row(ui, p, w, "新建盒子", "盒子用來歸類主頁收藏磚（與分裝箱無關）", |ui| {
            if ui.button("＋ 新建").clicked() { app.doc.doc_box_new_edit = Some(String::new()); }
        });
        let names = app.doc_box_names();
        for name in &names {
            let collapsed = app.doc_box_is_collapsed(name);
            doc_home_row(ui, p, w, name, if collapsed { "已折疊" } else { "展開中" }, |ui| {
                if ui.button(if collapsed { "展開" } else { "折疊" }).clicked() { app.doc_box_toggle(name); }
                if ui.button(if app.doc_box_is_locked(name) { "解鎖" } else { "鎖定" }).clicked() { app.doc_box_lock_toggle(name); }
                if ui.button("改名").clicked() { app.doc.doc_box_ren = Some((name.clone(), name.clone())); }
                if ui.button("解散").clicked() { app.doc_box_dissolve(name); }
            });
        }
    } else if leaf == "主頁·磚塊" {
        doc_home_row(ui, p, w, "主頁磚塊大小", "主頁收藏磚的邊長（88–176 px）", |ui| {
            if ui.add(egui::Slider::new(&mut app.cfg.home_tile, 88.0..=176.0).suffix(" px")).changed() { app.mark_cfg_dirty(); }
        });
    } else if leaf == "主頁·翻葉" {
        doc_home_row(ui, p, w, "翻葉轉場", "主葉跨葉切換的轉場（含安卓 Launcher3／ViewPager 全系）", |ui| {
            for (key, lab) in [
                ("slide","滑動"),("cube","立方"),("depth","深度"),
                ("stack","堆疊"),("accordion","手風琴"),("spin","旋轉"),
                ("spring","彈性"),("parallax","視差"),("bgfg","背景→前景"),
                ("fgbg","前景→背景"),("fadeout","淡入淡出"),("flipcard","翻卡"),
                ("coverflow","封面流"),("sheet","底部上滑"),("popup","彈出"),
            ] {
                if ui.selectable_label(app.cfg.page_fx == key, lab).clicked() {
                    app.cfg.page_fx = key.to_string(); app.mark_cfg_dirty();
                }
            }
        });
    } else if leaf == "主頁·主葉內容" {
        doc_home_row(ui, p, w, "每葉幾顆磚", "自動＝依可用寬度現算；指定值夾在 3–6", |ui| {
            for (val, lab) in [(0usize,"自動"),(3,"3"),(4,"4"),(5,"5"),(6,"6")] {
                if ui.selectable_label(app.cfg.home_per_page == val, lab).clicked() {
                    app.cfg.home_per_page = val; app.mark_cfg_dirty();
                }
            }
        });
        doc_home_row(ui, p, w, "最少葉數", "磚不足時仍保留的葉數下限（1–10）", |ui| {
            if ui.add(egui::Slider::new(&mut app.cfg.home_pages_min, 1..=10).step_by(1.0)).changed() { app.mark_cfg_dirty(); }
        });
    }
}

fn doc_settings_window(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.doc_set_open {
        return;
    }
    let screen = ctx.screen_rect();
    let w = DOC_SET_W.min((screen.width() - 56.0).max(600.0));
    let h = DOC_SET_H.min((screen.height() - 80.0).max(420.0));
    // 設定窗尺寸固定：左側樹收功能羣組（壓縮／會話），右側只放該葉的具體設定，不跟內容長高。
    // 失效的分類／葉號夾回第一項，不讓右側空白。
    if doc_set_group(&app.doc.doc_set_tab) == "壓縮" && app.doc.doc_set_tab != "會話" {
        app.doc.doc_set_tab = "壓縮".into();
    }
    if !DOC_ZIP_NAV.contains(&app.doc.zip_set_tab.as_str()) {
        app.doc.zip_set_tab = DOC_ZIP_NAV[0].into();
    }
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);

    let mut close_now = false;
    egui::Area::new(egui::Id::new("doc_set_win"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));

            // 標題列
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 34.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 15.0, hb.center().y), Align2::LEFT_CENTER,
                "文件模式設定", FontId::proportional(14.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 31.0, hb.center().y - 10.0), Vec2::new(22.0, 20.0));
            let xresp = ui.interact(xr, egui::Id::new("doc_set_close"), Sense::click());
            if xresp.hovered() { ui.painter().rect_filled(xr, 3.0, Color32::from_rgb(0xC4, 0x2B, 0x1C)); }
            let xcol = if xresp.hovered() { Color32::WHITE } else { p.text };
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.0f32, xcol));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.0f32, xcol));
            if xresp.clicked() { close_now = true; }

            let body = Rect::from_min_max(
                Pos2::new(full.min.x + 14.0, full.min.y + 44.0),
                Pos2::new(full.max.x - 14.0, full.max.y - 48.0),
            );
            let body_h = body.height();
            let nav_w = 170.0;
            let gap = 12.0;
            let cw = (body.width() - nav_w - gap).max(360.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
                doc_set_nav_tree(ui, app, p, body_h);
                ui.add_space(gap);
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    let session_leaf = app.doc.doc_set_tab == "會話";
                    let fav_leaf = app.doc.doc_set_tab == "菜單收藏";
                    let glyph_leaf = app.doc.doc_set_tab == "介面";
                    let home_leaf = app.doc.doc_set_tab.starts_with("主頁·");
                    let title = if session_leaf {
                        "會話　·　管理".to_string()
                    } else if fav_leaf {
                        "菜單收藏　·　管理".to_string()
                    } else if glyph_leaf {
                        "介面　·　字形替換".to_string()
                    } else if home_leaf {
                        format!("主頁　·　{}", app.doc.doc_set_tab.trim_start_matches("主頁·"))
                    } else {
                        format!("壓縮　·　{}", doc_zip_page_name(&app.doc.zip_set_tab))
                    };
                    ui.label(RichText::new(title).size(15.5).strong().color(p.text));
                    ui.label(RichText::new("左側選功能羣組，右側只顯示該葉的具體設定。")
                        .size(10.0).color(p.weak));
                    ui.add_space(3.0);
                    let (r0, _) = ui.allocate_exact_size(Vec2::new(cw, 1.0), Sense::hover());
                    ui.painter().rect_filled(r0, 0.0, crate::theme::frame_line(p));
                    ui.add_space(4.0);
                    scroll_box(ui, Axis::V, "doc_set_scroll", ScrollOpts {
                        max_h: Some((body_h - 44.0).max(120.0)),
                        auto_shrink: [false, false],
                        ..Default::default()
                    }, |ui| {
                        ui.set_width(cw - 10.0);
                        if session_leaf {
                            doc_session_manage_body(ui, app, p, cw - 10.0);
                        } else if fav_leaf {
                            doc_addr_fav_manage_body(ui, app, p, cw - 10.0);
                        } else if glyph_leaf {
                            // 字形替換：與圖片模式共用同一份視窗／資料，文件模式各自呼叫。
                            ui.label(RichText::new("字形替換表").size(13.0).strong().color(p.text));
                            ui.label(RichText::new("最高優先：所有強制繁體轉完後才套這張表，只換單字字形、不換詞彙。")
                                .size(10.0).color(p.weak));
                            ui.add_space(6.0);
                            let wb = ui.allocate_exact_size(Vec2::new(140.0, 30.0), Sense::click()).0;
                            ui.painter().rect_filled(wb, 6.0, p.accent_soft);
                            ui.painter().text(wb.center(), Align2::CENTER_CENTER, "開啟字形替換…",
                                FontId::proportional(12.0), p.text);
                            if ui.interact(wb, egui::Id::new("doc_set_glyph_open"), Sense::click()).clicked() {
                                app.dialog = crate::app::Dialog::GlyphSub;
                            }
                            ui.add_space(8.0);
                            ui.label(RichText::new(format!("目前生效 {} 組 · 狀態與圖片模式共用",
                                crate::glyphsub::pairs_count())).size(11.0).color(p.weak));
                        } else if home_leaf {
                            doc_home_settings_body(ui, app, p, cw - 10.0);
                        } else {
                            doc_zip_settings(ui, app, p, false);
                        }
                    });
                });
            });

            // 底部：分隔線＋完成鈕
            let sep_y = full.max.y - 46.0;
            ui.painter().line_segment([Pos2::new(full.min.x + 1.0, sep_y), Pos2::new(full.max.x - 1.0, sep_y)],
                Stroke::new(1.0_f32, Color32::from_rgb(232, 232, 232)));
            let br = Rect::from_min_size(Pos2::new(full.max.x - 18.0 - 88.0, full.max.y - 40.0), Vec2::new(88.0, 28.0));
            let bresp = ui.interact(br, egui::Id::new("doc_set_done"), Sense::click());
            let fill = if bresp.hovered() { p.accent } else { p.accent_soft };
            ui.painter().rect_filled(br, 6.0, fill);
            let tcol = if bresp.hovered() { Color32::WHITE } else { p.text };
            ui.painter().text(br.center(), Align2::CENTER_CENTER, "完成", FontId::proportional(12.0), tcol);
            if bresp.clicked() { close_now = true; }
        });
    if close_now {
        app.doc.doc_set_open = false;
        // 「完成」＝這份設定要留下來，右鍵菜單之後直接用。
        app.mark_cfg_dirty();
        app.save_cfg();
    }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_set_win")));
}

/// 設定窗「菜單收藏 · 管理」葉：地址欄「▼ → 菜單收藏 ▶」那份隔離資料的管理。
/// 只讀寫 cfg.doc_addr_favs，绝不碰 Ribbon 的 doc_groups／主頁的 doc_home_favs。
/// 收藏項只能由右鍵選單加入；本頁只建群組、改名、排序、拖曳改層級。
/// toolbar：菜單收藏(B): ＋新建群組(C)／編輯／刪除／上移／下移／排序；
/// 樹形清單（群組→收藏項→容器子項），底部自動排序複選。兩層鎖死，不准孫容器。
fn doc_addr_fav_manage_body(ui: &mut Ui, app: &mut App, p: &Pal, width: f32) {
    if crate::docbook::addr_fav_ensure_ids(&mut app.cfg.doc_addr_favs, &mut app.cfg.doc_addr_next) {
        app.mark_cfg_dirty();
    }
    let mut new_group = false;
    let mut edit = false;
    let mut delete = false;
    let mut move_up = false;
    let mut move_down = false;
    let mut sort_now = false;
    let mut ren_click: Option<(usize, Option<usize>)> = None;

    // ── 工具列 ────────────────────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.label(RichText::new("菜單收藏(B)｜手邊小紙條:").size(11.5).color(p.text));
        if ui.button("＋ 新建群組(C)").on_hover_text("只建群組；收藏項請用右鍵選單加入").clicked() {
            new_group = true;
        }
        if ui.button("✎ 編輯(D)").clicked() { edit = true; }
        if ui.button("⊘ 刪除(E)").clicked() { delete = true; }
        if ui.button("↑ 上移").clicked() { move_up = true; }
        if ui.button("↓ 下移").clicked() { move_down = true; }
        if ui.button("⇅ 排序").clicked() { sort_now = true; }
    });
    ui.add_space(3.0);
    ui.separator();

    // ── 樹形清單 ──────────────────────────────────────────────────────
    let row_h = 24.0f32;
    let mut y = ui.cursor().min.y;
    let list_x = ui.cursor().min.x;
    let list_r = Rect::from_min_size(Pos2::new(list_x, y), Vec2::new(width - 4.0, 300.0f32.max(row_h * 6.0)));
    ui.painter().rect_filled(list_r, 4.0, Color32::from_rgb(250, 250, 251));
    ui.painter().rect_stroke(list_r, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(214, 214, 214)));
    ui.allocate_exact_size(list_r.size(), Sense::hover());

    // 群組展開狀態（按 id 存 transient，不進 cfg）；落點每幀重算，放開才寫資料。
    let open_id = egui::Id::new("doc_addr_fav_tree_open");
    let mut opens: Vec<u64> = ui.ctx().data(|d| d.get_temp::<Vec<u64>>(open_id).unwrap_or_default());
    if opens.is_empty() && !app.cfg.doc_addr_favs.is_empty() {
        opens.push(app.cfg.doc_addr_favs[0].id);
    }
    let mut drag = app.doc.addr_fav_drag;
    app.doc.addr_fav_drop = None;

    for gi in 0..app.cfg.doc_addr_favs.len() {
        let gid = app.cfg.doc_addr_favs[gi].id;
        let gname = app.cfg.doc_addr_favs[gi].name.clone();
        let top_n = app.cfg.doc_addr_favs[gi].items.iter().filter(|r| {
            r.parent.map_or(true, |pid| !app.cfg.doc_addr_favs[gi].items.iter().any(|x| x.id == pid))
        }).count();
        let r = Rect::from_min_size(Pos2::new(list_r.min.x + 4.0, y + 2.0), Vec2::new(list_r.width() - 8.0, row_h));
        let sel = app.doc.addr_fav_sel == Some((gi, None));
        if sel { ui.painter().rect_filled(r, 4.0, p.accent_soft); }
        let resp = ui.interact(r, egui::Id::new(("doc_addr_fav_g", gi)), Sense::click());
        if resp.hovered() && !sel { ui.painter().rect_filled(r, 4.0, p.hover); }
        let is_open = opens.contains(&gid);
        if drag.is_some() && drag.map(|d| d.2) != Some(gid) && resp.hovered() {
            app.doc.addr_fav_drop = Some(crate::docbook::AddrFavDrop::Group(gid));
            ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0_f32, p.accent));
        }
        ui.painter().text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
            if is_open { "▾" } else { "▸" }, FontId::proportional(10.0), p.weak);
        ui.painter().text(Pos2::new(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER,
            format!("📁 {}", crate::opencc::to_traditional(&gname)), FontId::proportional(12.0), p.text);
        ui.painter().text(Pos2::new(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER,
            format!("{} 項", top_n), FontId::proportional(10.0), p.weak);
        if resp.clicked() {
            app.doc.addr_fav_sel = Some((gi, None));
            if is_open { opens.retain(|&x| x != gid); } else { opens.push(gid); }
        }
        if resp.double_clicked() { ren_click = Some((gi, None)); }
        // 就近右鍵：與工具列同源的群組操作（改名／上移／下移／排序／刪除／新建群組）。
        if resp.secondary_clicked() {
            let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
                .unwrap_or(r.left_bottom());
            app.doc.addr_fav_sel = Some((gi, None));
            app.doc.addr_fav_ctx = Some((gi, None, q.x, q.y));
        }
        resp.on_hover_text("拖收藏項到此＝改掛這個群組");
        y += row_h;
        if !is_open { continue; }

        // 頂層項在先，容器子項緊跟其後；孤兒 parent 照頂層畫，避免因手改 cfg 而消失。
        let mut rows: Vec<usize> = Vec::new();
        {
            let items = &app.cfg.doc_addr_favs[gi].items;
            for ii in 0..items.len() {
                let pid = items[ii].parent;
                if pid.is_none() || !items.iter().any(|x| x.id == pid.unwrap()) {
                    rows.push(ii);
                    if !items[ii].no_container && pid.is_none() {
                        let cid = items[ii].id;
                        for k in 0..items.len() {
                            if items[k].parent == Some(cid) { rows.push(k); }
                        }
                    }
                }
            }
        }
        for ii in rows {
            let (label, path, nid, is_container, has_parent) = {
                let rf = &app.cfg.doc_addr_favs[gi].items[ii];
                (crate::docbook::ref_display_name(rf), rf.path.clone(), rf.id, !rf.no_container, rf.parent.is_some())
            };
            let indent = if has_parent { 38.0 } else { 22.0 };
            let ir = Rect::from_min_size(Pos2::new(list_r.min.x + indent, y + 2.0),
                Vec2::new(list_r.width() - indent - 4.0, row_h));
            let isel = app.doc.addr_fav_sel == Some((gi, Some(ii)));
            if isel { ui.painter().rect_filled(ir, 4.0, p.accent_soft); }
            let iresp = ui.interact(ir, egui::Id::new(("doc_addr_fav_i", gi, ii)), Sense::click_and_drag());
            if iresp.hovered() && !isel { ui.painter().rect_filled(ir, 4.0, p.hover); }
            if iresp.drag_started() {
                drag = Some((gi, ii, nid));
                app.doc.addr_fav_drag = drag;
                app.doc.addr_fav_drag_origin =
                    ui.ctx().input(|i| i.pointer.latest_pos().map(|q| (q.x, q.y)));
            }
            if iresp.clicked() { app.doc.addr_fav_sel = Some((gi, Some(ii))); }
            if iresp.double_clicked() { ren_click = Some((gi, Some(ii))); }
            // 就近右鍵：與工具列同源的收藏項操作（改名／上移／下移／刪除／開啟）。
            if iresp.secondary_clicked() {
                let q = ui.ctx().input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
                    .unwrap_or(ir.left_bottom());
                app.doc.addr_fav_sel = Some((gi, Some(ii)));
                app.doc.addr_fav_ctx = Some((gi, Some(ii), q.x, q.y));
            }
            let can_receive = is_container && !has_parent
                && drag.map(|d| d.2) != Some(nid)
                && drag.map(|d| !crate::docbook::addr_fav_has_children(&app.cfg.doc_addr_favs, d.2)).unwrap_or(false);
            if drag.is_some() && can_receive && iresp.hovered() {
                app.doc.addr_fav_drop = Some(crate::docbook::AddrFavDrop::Container(gid, nid));
                ui.painter().rect_stroke(ir, 3.0, Stroke::new(2.0_f32, p.accent));
            }
            let mut shown = crate::opencc::to_traditional(&label);
            while ui.painter().layout_no_wrap(shown.clone(), FontId::proportional(11.5), p.text).size().x > ir.width() - 16.0
                && shown.chars().count() > 1 { shown.pop(); }
            let icon = if has_parent { "·" } else if is_container { "📁" } else { "◇" };
            ui.painter().text(Pos2::new(ir.min.x + 6.0, ir.center().y), Align2::LEFT_CENTER,
                icon, FontId::proportional(10.5), p.weak);
            ui.painter().text(Pos2::new(ir.min.x + 22.0, ir.center().y), Align2::LEFT_CENTER,
                shown, FontId::proportional(11.5), p.text);
            iresp.on_hover_text(path);
            y += row_h;
        }
    }

    // 清單最後一行的空白＝移回目前群組頂層（照會話管理「拖到空白回頂層」）。
    let blank_r = Rect::from_min_size(Pos2::new(list_r.min.x + 4.0, y + 2.0),
        Vec2::new(list_r.width() - 8.0, row_h));
    let blank = ui.interact(blank_r, egui::Id::new("doc_addr_fav_blank"), Sense::hover());
    if drag.is_some() && blank.hovered() {
        let target = app.doc.addr_fav_sel.and_then(|(g, _)| app.cfg.doc_addr_favs.get(g).map(|x| x.id))
            .or_else(|| app.cfg.doc_addr_favs.first().map(|x| x.id));
        if let Some(gid) = target {
            app.doc.addr_fav_drop = Some(crate::docbook::AddrFavDrop::Top(gid));
            ui.painter().rect_stroke(blank_r, 3.0, Stroke::new(1.0_f32, p.weak));
            ui.painter().text(Pos2::new(blank_r.min.x + 8.0, blank_r.center().y), Align2::LEFT_CENTER,
                "拖到此處＝移回該群組頂層", FontId::proportional(10.0), p.weak);
        }
    }

    // 放開才定案；拖到容器時自動展開其群組，让結果可見。
    if ui.ctx().input(|i| i.pointer.primary_released()) {
        if let (Some((_, _, from)), Some(drop)) = (app.doc.addr_fav_drag, app.doc.addr_fav_drop) {
            if crate::docbook::addr_fav_reparent(&mut app.cfg.doc_addr_favs, from, drop) {
                app.doc.addr_fav_sel = crate::docbook::addr_fav_find_item(&app.cfg.doc_addr_favs, from)
                    .map(|(g, i)| (g, Some(i)));
                let gid = match drop {
                    crate::docbook::AddrFavDrop::Group(g) | crate::docbook::AddrFavDrop::Top(g)
                    | crate::docbook::AddrFavDrop::Container(g, _) => Some(g),
                };
                if let Some(gid) = gid { if !opens.contains(&gid) { opens.push(gid); } }
                app.mark_cfg_dirty();
                app.save_cfg();
            }
        }
        app.doc.addr_fav_drag = None;
        app.doc.addr_fav_drop = None;
        app.doc.addr_fav_drag_origin = None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(open_id, opens));
    ui.allocate_exact_size(Vec2::new(1.0, (y - list_r.min.y - 4.0).max(0.0)), Sense::hover());
    ui.label(RichText::new("拖收藏項到群組列＝改掛群組；到容器項＝收入容器；到空白＝回頂層。")
        .size(10.0).color(p.weak));

    // 底部自動排序複選（右鍵加入時生效）。
    ui.add_space(6.0);
    ui.checkbox(&mut app.doc.addr_fav_auto_sort, "自動對新增收藏夾項目進行排序(G)");

    // ── 動作 ──────────────────────────────────────────────────────────
    if new_group {
        let gid = app.cfg.doc_addr_next;
        app.cfg.doc_addr_next = app.cfg.doc_addr_next.saturating_add(1);
        app.cfg.doc_addr_favs.push(crate::docbook::DocGroup {
            id: gid, name: "新菜單收藏".into(), parent: None, order: gid as f64, items: Vec::new(), owner: String::new(),
            tint: 0, pinned_rank: 0,
        });
        app.doc.addr_fav_sel = Some((app.cfg.doc_addr_favs.len() - 1, None));
        app.mark_cfg_dirty();
    }
    if let Some((sel_g, sel_i)) = app.doc.addr_fav_sel {
        if edit || delete || move_up || move_down || sort_now {
            match sel_i {
                None if sel_g < app.cfg.doc_addr_favs.len() => {
                    if edit { ren_click = Some((sel_g, None)); }
                    if delete {
                        let gone: Vec<u64> = app.cfg.doc_addr_favs[sel_g].items.iter().map(|r| r.id).collect();
                        app.cfg.doc_addr_favs.remove(sel_g);
                        // 組刪除＝連同其收藏項；其他群組若指到被刪容器，提升為頂層。
                        for g in app.cfg.doc_addr_favs.iter_mut() {
                            for r in g.items.iter_mut() {
                                if r.parent.map_or(false, |pid| gone.contains(&pid)) { r.parent = None; }
                            }
                        }
                        app.doc.addr_fav_sel = None;
                    }
                    if move_up && sel_g > 0 { app.cfg.doc_addr_favs.swap(sel_g, sel_g - 1); app.doc.addr_fav_sel = Some((sel_g - 1, None)); }
                    if move_down && sel_g + 1 < app.cfg.doc_addr_favs.len() { app.cfg.doc_addr_favs.swap(sel_g, sel_g + 1); app.doc.addr_fav_sel = Some((sel_g + 1, None)); }
                    if sort_now { app.cfg.doc_addr_favs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())); }
                    app.mark_cfg_dirty();
                }
                Some(ii) if sel_g < app.cfg.doc_addr_favs.len() && ii < app.cfg.doc_addr_favs[sel_g].items.len() => {
                    if edit { ren_click = Some((sel_g, Some(ii))); }
                    if delete {
                        let gone = app.cfg.doc_addr_favs[sel_g].items[ii].id;
                        app.cfg.doc_addr_favs[sel_g].items.remove(ii);
                        for r in app.cfg.doc_addr_favs[sel_g].items.iter_mut() {
                            if r.parent == Some(gone) { r.parent = None; }
                        }
                        app.doc.addr_fav_sel = Some((sel_g, None));
                    }
                    if move_up && ii > 0 { app.cfg.doc_addr_favs[sel_g].items.swap(ii, ii - 1); app.doc.addr_fav_sel = Some((sel_g, Some(ii - 1))); }
                    if move_down && ii + 1 < app.cfg.doc_addr_favs[sel_g].items.len() { app.cfg.doc_addr_favs[sel_g].items.swap(ii, ii + 1); app.doc.addr_fav_sel = Some((sel_g, Some(ii + 1))); }
                    if sort_now {
                        app.cfg.doc_addr_favs[sel_g].items.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
                    }
                    app.mark_cfg_dirty();
                }
                _ => {}
            }
        }
    }

    // 原地改名：貼著被改那行，Enter 提交／Esc 取消／失焦提交。
    if let Some((g, i)) = ren_click {
        let text = match i {
            None => app.cfg.doc_addr_favs.get(g).map(|x| x.name.clone()).unwrap_or_default(),
            Some(ii) => app.cfg.doc_addr_favs.get(g).and_then(|x| x.items.get(ii)).map(|x| crate::docbook::ref_display_name(x)).unwrap_or_default(),
        };
        app.doc.addr_fav_ren = Some((g, i, text));
    }
    if let Some((g, i, _)) = app.doc.addr_fav_ren {
        if g >= app.cfg.doc_addr_favs.len()
            || i.map_or(false, |ii| ii >= app.cfg.doc_addr_favs[g].items.len()) {
            app.doc.addr_fav_ren = None;
        } else {
            let mut txt = app.doc.addr_fav_ren.as_ref().unwrap().2.clone();
            let panel = crate::ui::pinned_edit_rect(ui.ctx(), "doc_set_addr_fav_ren", 260.0, 84.0);
            let focus_ready = crate::ui::edit_focus_ready(ui.ctx(), "doc_set_addr_fav_ren");
            let mut commit = false;
            let mut cancel = false;
            egui::Area::new(egui::Id::new("doc_set_addr_fav_rename"))
                .order(egui::Order::Tooltip)
                .fixed_pos(panel.min)
                .show(ui.ctx(), |ui| {
                    ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
                    ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                    ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                        ui.label("重新命名收藏");
                        let ed = ui.text_edit_singleline(&mut txt);
                        ed.request_focus();
                        if focus_ready && ui.input(|k| k.key_pressed(egui::Key::Enter)) { commit = true; }
                        if ui.input(|k| k.key_pressed(egui::Key::Escape)) { cancel = true; }
                        if focus_ready && ed.lost_focus() { commit = true; }
                    });
                });
            app.doc.addr_fav_ren.as_mut().unwrap().2 = txt.clone();
            if commit {
                let nm = txt.trim().to_string();
                if !nm.is_empty() {
                    match i {
                        None => app.cfg.doc_addr_favs[g].name = nm,
                        Some(ii) => app.cfg.doc_addr_favs[g].items[ii].name = nm,
                    }
                    app.mark_cfg_dirty();
                }
                app.doc.addr_fav_ren = None;
            } else if cancel {
                app.doc.addr_fav_ren = None;
            }
        }
    }
}

/// 設定窗「菜單收藏 · 管理」樹的就近右鍵選單：與工具列同源，不新增資料源。
///   群組列 → 重新命名／新建群組／上移／下移／排序／刪除群組
///   收藏項 → 開啟該路徑／重新命名／上移／下移／刪除
/// 與工具列、拖曳層級共用 cfg.doc_addr_favs；改名交回本頁既有原地改名框。
fn doc_addr_fav_ctx_menu(ctx: &egui::Context, app: &mut App, p: &Pal) {
    let Some((gi, ii, x, y)) = app.doc.addr_fav_ctx else { return; };
    if gi >= app.cfg.doc_addr_favs.len() { app.doc.addr_fav_ctx = None; return; }
    if ii.map_or(false, |k| k >= app.cfg.doc_addr_favs[gi].items.len()) {
        app.doc.addr_fav_ctx = None; return;
    }
    let rows: Vec<&str> = if ii.is_none() {
        vec!["重新命名", "新建群組", "上移", "下移", "排序", "刪除群組"]
    } else {
        let path = &app.cfg.doc_addr_favs[gi].items[ii.unwrap()].path;
        if path.is_empty() {
            vec!["重新命名", "上移", "下移", "刪除"]
        } else {
            vec!["開啟路徑", "重新命名", "上移", "下移", "刪除"]
        }
    };
    let mw = 152.0f32;
    let rh = 26.0f32;
    let mh = 12.0 + rows.len() as f32 * rh;
    let screen = ctx.screen_rect();
    let mx = x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let box_r = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    let mut picked: Option<usize> = None;
    egui::Area::new(egui::Id::new("doc_addr_fav_ctx"))
        .order(egui::Order::Tooltip)
        .fixed_pos(box_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(box_r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_r, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            for (i, label) in rows.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(box_r.min.x + 4.0, box_r.min.y + 6.0 + i as f32 * rh),
                    Vec2::new(mw - 8.0, rh - 2.0));
                let resp = ui.interact(r, egui::Id::new(("doc_addr_fav_ctx_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 4.0, p.hover); }
                let danger = label.starts_with("刪除");
                ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER,
                    *label, FontId::proportional(12.0),
                    if danger { Color32::from_rgb(0xC0, 0x3B, 0x30) } else { p.text });
                if resp.clicked() { picked = Some(i); }
            }
        });
    let outside = ctx.input(|i| i.pointer.primary_clicked())
        && !ctx.pointer_hover_pos().map_or(false, |q| box_r.contains(q));
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.addr_fav_ctx = None;
    }
    if let Some(k) = picked {
        match ii {
            None => match k {
                0 => {
                    let nm = app.cfg.doc_addr_favs[gi].name.clone();
                    app.doc.addr_fav_ren = Some((gi, None, nm));
                }
                1 => {
                    let gid = app.cfg.doc_addr_next;
                    app.cfg.doc_addr_next = app.cfg.doc_addr_next.saturating_add(1);
                    app.cfg.doc_addr_favs.push(crate::docbook::DocGroup {
                        id: gid, name: "新菜單收藏".into(), parent: None, order: gid as f64,
                        items: Vec::new(), owner: String::new(), tint: 0, pinned_rank: 0,
                    });
                    app.doc.addr_fav_sel = Some((app.cfg.doc_addr_favs.len() - 1, None));
                    app.mark_cfg_dirty();
                }
                2 => { if gi > 0 { app.cfg.doc_addr_favs.swap(gi, gi - 1); app.doc.addr_fav_sel = Some((gi - 1, None)); app.mark_cfg_dirty(); } }
                3 => { if gi + 1 < app.cfg.doc_addr_favs.len() { app.cfg.doc_addr_favs.swap(gi, gi + 1); app.doc.addr_fav_sel = Some((gi + 1, None)); app.mark_cfg_dirty(); } }
                4 => { app.cfg.doc_addr_favs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())); app.doc.addr_fav_sel = None; app.mark_cfg_dirty(); }
                _ => {
                    let gone: Vec<u64> = app.cfg.doc_addr_favs[gi].items.iter().map(|r| r.id).collect();
                    app.cfg.doc_addr_favs.remove(gi);
                    for g in app.cfg.doc_addr_favs.iter_mut() {
                        for r in g.items.iter_mut() {
                            if r.parent.map_or(false, |pid| gone.contains(&pid)) { r.parent = None; }
                        }
                    }
                    app.doc.addr_fav_sel = None;
                    app.mark_cfg_dirty();
                }
            },
            Some(item) => {
                let has_path = !app.cfg.doc_addr_favs[gi].items[item].path.is_empty();
                if k == 0 && has_path {
                    let path = app.cfg.doc_addr_favs[gi].items[item].path.clone();
                    crate::docbook::open_path(&path);
                } else {
                    match k.saturating_sub(if has_path { 1 } else { 0 }) {
                        0 => {
                            let nm = crate::docbook::ref_display_name(&app.cfg.doc_addr_favs[gi].items[item]);
                            app.doc.addr_fav_ren = Some((gi, Some(item), nm));
                        }
                        1 => { if item > 0 { app.cfg.doc_addr_favs[gi].items.swap(item, item - 1); app.doc.addr_fav_sel = Some((gi, Some(item - 1))); app.mark_cfg_dirty(); } }
                        2 => { if item + 1 < app.cfg.doc_addr_favs[gi].items.len() { app.cfg.doc_addr_favs[gi].items.swap(item, item + 1); app.doc.addr_fav_sel = Some((gi, Some(item + 1))); app.mark_cfg_dirty(); } }
                        _ => {
                            let gone = app.cfg.doc_addr_favs[gi].items[item].id;
                            app.cfg.doc_addr_favs[gi].items.remove(item);
                            for r in app.cfg.doc_addr_favs[gi].items.iter_mut() {
                                if r.parent == Some(gone) { r.parent = None; }
                            }
                            app.doc.addr_fav_sel = Some((gi, None));
                            app.mark_cfg_dirty();
                        }
                    }
                }
            }
        }
        app.doc.addr_fav_ctx = None;
    }
}

/// 設定窗「會話 · 管理」葉的內容：會話樹（拖曳改層級）＋載入／固定／改名／刪除。
/// 保存只走右鍵選單與 ribbon 白板的按鈕（後者只存 ribbon 投影）；本頁不再提供保存入口。
/// 管理會話組視窗已整合進來；改名走全軟體原地改名（貼著被改那行）。
fn doc_session_manage_body(ui: &mut Ui, app: &mut App, p: &Pal, width: f32) {
    doc_session_ensure_ids(app);
    let mut add_group = false;
    let mut load_idx: Option<usize> = None;
    let mut del_idx: Option<usize> = None;
    let mut pin_idx: Option<usize> = None;
    let mut ren_click: Option<(usize, (f32, f32))> = None;
    let mut drop_to: Option<Option<u64>> = None;
    let mut focus_click: Option<usize> = None;

    ui.horizontal(|ui| {
        if ui.button("新增群組").clicked() { add_group = true; }
        if ui.button("導入").clicked() { app.doc.session_import_open = !app.doc.session_import_open; }
        if ui.button("導出").clicked() { doc_session_export_all(app); }
    });
    ui.label(RichText::new("保存會話請用瀏覽標籤右鍵選單；本葉只管理、拖曳層級。")
        .size(10.0).color(p.weak));
    ui.horizontal(|ui| {
        let trash_n = app.cfg.doc_session_trash.len();
        if ui.button(format!("回收桶（{}）{}", trash_n,
            if app.doc.session_trash_open { "▾" } else { "▸" })).clicked() {
            app.doc.session_trash_open = !app.doc.session_trash_open;
        }
        if !app.doc.session_io_msg.is_empty() {
            let msg = app.doc.session_io_msg.clone();
            ui.label(&msg);
        }
    });
    ui.add_space(3.0);
    ui.separator();

    // 導入面板：貼上 JSON 檔路徑（不引 rfd 依賴，沿用設定窗既有輸入習慣）。
    if app.doc.session_import_open {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.doc.session_import_path)
                .desired_width((width - 150.0).max(90.0)).hint_text("會話檔 JSON 路徑"));
            if ui.button("導入到此").clicked() { doc_session_import_from(app); }
            if ui.button("取消").clicked() { app.doc.session_import_open = false; }
        });
        ui.add_space(2.0);
        ui.separator();
    }

    egui::ScrollArea::vertical().id_salt("doc_set_session_list")
        .max_height((ui.available_height() - 8.0).max(120.0))
        .show(ui, |ui| {
            ui.set_width((width - 10.0).max(120.0));
            let drag = app.doc.session_drag_id;
            // 每行一筆：idx、縮排、是否群組、是否末筆（末筆才能當落點）。
            let mut rows: Vec<(usize, f32, bool)> = Vec::new();
            {
                let s = &app.cfg.doc_sessions;
                let top: Vec<usize> = (0..s.len()).filter(|&i| s[i].parent.is_none()).collect();
                for &i in &top {
                    rows.push((i, 0.0, s[i].is_group));
                    if s[i].is_group && app.doc.session_open_groups.contains(&s[i].id) {
                        for k in 0..s.len() {
                            if s[k].parent == Some(s[i].id) { rows.push((k, 16.0, false)); }
                        }
                    }
                }
            }
            for (ri, (idx, indent, is_group)) in rows.into_iter().enumerate() {
                let sid = app.cfg.doc_sessions[idx].id;
                let (r, resp) = ui.allocate_exact_size(
                    Vec2::new((width - 16.0).max(120.0), 26.0), Sense::click_and_drag());
                let dragging = drag == Some(sid);
                if dragging { ui.painter().rect_filled(r, 3.0, p.accent_soft); }
                else if resp.hovered() { ui.painter().rect_filled(r, 3.0, p.hover); }
                // 拖曳起手：6px 以上才算，避免誤觸。
                if resp.drag_started() {
                    app.doc.session_drag_id = Some(sid);
                    app.doc.session_drag_origin = ui.ctx().input(|i| i.pointer.latest_pos().map(|q| (q.x, q.y)));
                }
                // 點群組展開／收合；點一般會話＝選中（帶出下方的恢復策略編輯面板）。
                if resp.clicked() {
                    if is_group {
                        let open = app.doc.session_open_groups.contains(&sid);
                        if open { app.doc.session_open_groups.retain(|&g| g != sid); }
                        else { app.doc.session_open_groups.push(sid); }
                    } else {
                        focus_click = Some(idx);
                    }
                }
                // 選中行畫一圈邊框，讓策略面板對應哪一眼可見。
                if app.doc.session_focus_idx == Some(idx) && !is_group {
                    ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0_f32, p.accent));
                }
                // 落點：拖曳中懸停在群組上（不可是自己）。只有群組能當落點。
                if drag.is_some() && drag != Some(sid) && resp.hovered() && is_group {
                    app.doc.session_drop_id = Some(Some(sid));
                    ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0_f32, p.accent));
                }
                let icon = if is_group {
                    if app.doc.session_open_groups.contains(&sid) { "▾" } else { "▸" }
                } else { "·" };
                let col = if app.cfg.doc_sessions[idx].color_rgb != 0 {
                    let c = app.cfg.doc_sessions[idx].color_rgb;
                    Color32::from_rgb(((c >> 16) & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, (c & 0xFF) as u8)
                } else { p.accent };
                ui.painter().text(Pos2::new(r.min.x + 6.0 + indent, r.center().y), Align2::LEFT_CENTER,
                    icon, FontId::proportional(11.0), col);
                ui.painter().text(Pos2::new(r.min.x + 22.0 + indent, r.center().y), Align2::LEFT_CENTER,
                    &app.cfg.doc_sessions[idx].name, FontId::proportional(11.0),
                    if is_group { p.text } else { col });
                if app.cfg.doc_sessions[idx].pinned {
                    ui.painter().text(Pos2::new(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER,
                        "★", FontId::proportional(11.0), Color32::from_rgb(0xE0, 0xA0, 0x20));
                }
                // 操作鈕：載入／固定／重新命名／刪除（群組沒有載入）。
                let bx = r.max.x - 148.0;
                let by = r.min.y + 2.0;
                if !is_group {
                    ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(bx, by), Vec2::new(32.0, 22.0)), |ui| {
                        if ui.button("載入").clicked() { load_idx = Some(idx); }
                    });
                }
                ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(bx + 34.0, by), Vec2::new(32.0, 22.0)), |ui| {
                    // 訂選＝打 pinned 標記投到 ribbon；與「保存」是兩個動作。
                    if ui.button(if app.cfg.doc_sessions[idx].pinned { "取消" } else { "訂選" }).clicked() { pin_idx = Some(idx); }
                });
                ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(bx + 68.0, by), Vec2::new(38.0, 22.0)), |ui| {
                    if ui.button("改名").clicked() { ren_click = Some((idx, (r.min.x, r.min.y))); }
                });
                ui.allocate_ui_at_rect(Rect::from_min_size(Pos2::new(bx + 108.0, by), Vec2::new(32.0, 22.0)), |ui| {
                    if ui.button("刪除").clicked() { del_idx = Some(idx); }
                });
            }
            // 頂層空白是「移回頂層」落點。
            let blank = ui.allocate_exact_size(Vec2::new((width - 16.0).max(120.0), 26.0), Sense::hover());
            if drag.is_some() && blank.1.hovered() {
                drop_to = Some(None);
                ui.painter().rect_stroke(blank.0, 3.0, Stroke::new(1.0_f32, p.weak));
            }
        });


    // 原地改名：貼著被改那行，Enter 提交／Esc 取消／失焦提交。
    if let Some((idx, _anchor)) = ren_click {
        app.doc.session_ren_idx = Some(idx);
        app.doc.session_ren_text = app.cfg.doc_sessions.get(idx).map(|s| s.name.clone()).unwrap_or_default();
    }
    if let Some(idx) = app.doc.session_ren_idx {
        if app.cfg.doc_sessions.get(idx).is_none() {
            app.doc.session_ren_idx = None;
        } else {
            let mut txt = app.doc.session_ren_text.clone();
            let panel = crate::ui::pinned_edit_rect(ui.ctx(), "doc_set_session_ren", 240.0, 76.0);
            let focus_ready = crate::ui::edit_focus_ready(ui.ctx(), "doc_set_session_ren");
            let mut commit = false;
            let mut cancel = false;
            egui::Area::new(egui::Id::new("doc_set_session_rename"))
                .order(egui::Order::Tooltip)
                .fixed_pos(panel.min)
                .show(ui.ctx(), |ui| {
                    ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
                    ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                    ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                        ui.label("重新命名會話");
                        let ed = ui.text_edit_singleline(&mut txt);
                        ed.request_focus();
                        if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                        if focus_ready && ed.lost_focus() { commit = true; }
                    });
                });
            app.doc.session_ren_text = txt.clone();
            if commit {
                let nm = txt.trim().to_string();
                if !nm.is_empty() {
                    if let Some(s) = app.cfg.doc_sessions.get_mut(idx) { s.name = nm; }
                    app.mark_cfg_dirty();
                }
                app.doc.session_ren_idx = None;
                app.doc.session_ren_text.clear();
            } else if cancel {
                app.doc.session_ren_idx = None;
                app.doc.session_ren_text.clear();
            }
        }
    }

    // 拖曳鬆手：把來源掛到落點（或移回頂層）；同時清掉拖曳狀態。
    let released = ui.ctx().input(|i| i.pointer.primary_released());
    if released {
        if let (Some(from), Some(to)) = (app.doc.session_drag_id, app.doc.session_drop_id) {
            if doc_session_reparent(&mut app.cfg.doc_sessions, from, to) {
                app.mark_cfg_dirty();
                app.save_cfg();
            }
            // 拖到群組底下時自動展開該群組，让结果可见。
            if let Some(gid) = to { app.doc.session_open_groups.push(gid); }
        }
        app.doc.session_drag_id = None;
        app.doc.session_drop_id = None;
        app.doc.session_drag_origin = None;
    }

    if add_group {
        doc_session_ensure_ids(app);
        let id = app.cfg.doc_sessions.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let mut g = docbook::DocSession::default();
        g.id = id;
        g.name = format!("群組 {}", app.cfg.doc_sessions.iter().filter(|s| s.is_group).count() + 1);
        g.is_group = true;
        app.cfg.doc_sessions.push(g);
        app.doc.session_open_groups.push(id);
        app.mark_cfg_dirty();
        app.save_cfg();
    }
    if let Some(i) = load_idx { session_load(app, i); }
    if let Some(i) = focus_click {
        app.doc.session_focus_idx = Some(i);
        app.doc.session_io_msg.clear();
    }
    if let Some(i) = del_idx {
        // 刪群組時，其子會話提升到頂層，不留下指向不存在父的孤兒。
        // Pulse closedWindows：刪除的會話進回收桶（最多 5 筆），仍可還原。
        let gid = app.cfg.doc_sessions[i].id;
        let mut gone = app.cfg.doc_sessions.remove(i);
        gone.deleted_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        gone.parent = None; // 回收桶是扁平的，不帶層級。
        app.cfg.doc_session_trash.insert(0, gone);
        while app.cfg.doc_session_trash.len() > 5 { app.cfg.doc_session_trash.pop(); }
        for s in app.cfg.doc_sessions.iter_mut() {
            if s.parent == Some(gid) { s.parent = None; }
        }
        app.doc.session_open_groups.retain(|&g| g != gid);
        if app.doc.session_focus_idx == Some(i) { app.doc.session_focus_idx = None; }
        app.mark_cfg_dirty(); app.save_cfg();
    }
    if let Some(i) = pin_idx {
        let v = !app.cfg.doc_sessions[i].pinned;
        app.cfg.doc_sessions[i].pinned = v;
        app.mark_cfg_dirty();
        app.save_cfg();
    }

    // ── 選中會話的恢復策略面板（DC DestLeft/DestRight/ExistingKeep/SaveDirHistory）──
    if let Some(i) = app.doc.session_focus_idx {
        if i < app.cfg.doc_sessions.len() && !app.cfg.doc_sessions[i].is_group {
            ui.add_space(4.0);
            ui.separator();
            ui.label(egui::RichText::new(format!("恢復策略 · {}", app.cfg.doc_sessions[i].name))
                .size(11.0).color(p.accent));
            const DEST: [&str; 7] = ["", "left", "right", "active", "inactive", "both", "none"];
            let dest_label = |v: &str| match v.trim() {
                "" => "預設（左→左、右→右）", "left" => "左欄", "right" => "右欄",
                "active" => "作用欄", "inactive" => "非作用欄", "both" => "兩欄都灌",
                "none" => "不灌入", _ => "預設",
            };
            let keep_label = |v: &str| match v.trim() {
                "" | "none" => "全替換", "left" => "保留左欄", "right" => "保留右欄",
                "active" => "保留作用欄", "inactive" => "保留非作用欄",
                "both" | "all" => "保留兩欄", _ => "全替換",
            };
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("左快照 →");
                let cur = app.cfg.doc_sessions[i].dest_left.clone();
                egui::ComboBox::from_id_salt(format!("dest_left_{}", i))
                    .selected_text(dest_label(&cur)).show_ui(ui, |ui| {
                        for d in DEST {
                            if ui.selectable_value(&mut app.cfg.doc_sessions[i].dest_left, (*d).to_string(), dest_label(d)).clicked() { changed = true; }
                        }
                    });
                ui.label("右快照 →");
                let cur = app.cfg.doc_sessions[i].dest_right.clone();
                egui::ComboBox::from_id_salt(format!("dest_right_{}", i))
                    .selected_text(dest_label(&cur)).show_ui(ui, |ui| {
                        for d in DEST {
                            if ui.selectable_value(&mut app.cfg.doc_sessions[i].dest_right, (*d).to_string(), dest_label(d)).clicked() { changed = true; }
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("載入時");
                let cur = app.cfg.doc_sessions[i].existing_keep.clone();
                egui::ComboBox::from_id_salt(format!("keep_{}", i))
                    .selected_text(keep_label(&cur)).show_ui(ui, |ui| {
                        for d in ["", "left", "right", "active", "inactive", "both", "all"] {
                            if ui.selectable_value(&mut app.cfg.doc_sessions[i].existing_keep, d.to_string(), keep_label(d)).clicked() { changed = true; }
                        }
                    });
                if ui.checkbox(&mut app.cfg.doc_sessions[i].save_hist, "保存瀏覽歷史").clicked() { changed = true; }
            });
            if changed { app.mark_cfg_dirty(); app.save_cfg(); }
        } else {
            app.doc.session_focus_idx = None;
        }
    }

    doc_session_trash_body(ui, app, p, width);
}

/// 回收桶區（Pulse closedWindows）：展開後列出最近刪除的最多 5 筆會話，可還原。
fn doc_session_trash_body(ui: &mut Ui, app: &mut App, p: &Pal, width: f32) {
    if !app.doc.session_trash_open { return; }
    ui.add_space(4.0);
    ui.separator();
    ui.label(egui::RichText::new("回收桶 · 最近刪除（最多 5 筆，重啟後仍在）").size(11.0).color(p.weak));
    let n = app.cfg.doc_session_trash.len();
    if n == 0 {
        ui.label(egui::RichText::new("（空）").size(11.0).color(p.weak));
        return;
    }
    let mut restore: Option<usize> = None;
    let mut purge: Option<usize> = None;
    egui::ScrollArea::vertical().id_salt("doc_session_trash_list").max_height(110.0).show(ui, |ui| {
        for i in 0..n {
            let s = &app.cfg.doc_session_trash[i];
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{}  · {}", s.name, s.deleted_at)).size(11.0));
                if ui.button("還原").clicked() { restore = Some(i); }
                if ui.button("清除").clicked() { purge = Some(i); }
            });
        }
    });
    if let Some(i) = restore {
        let mut s = app.cfg.doc_session_trash.remove(i);
        docbook::normalize_doc_session(&mut s);
        s.deleted_at.clear();
        // id 若與現有衝突，重新分配。
        if s.id == 0 || app.cfg.doc_sessions.iter().any(|x| x.id == s.id) {
            s.id = app.cfg.doc_sessions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        }
        app.cfg.doc_sessions.push(s);
        app.mark_cfg_dirty(); app.save_cfg();
    }
    if let Some(i) = purge {
        app.cfg.doc_session_trash.remove(i);
        app.mark_cfg_dirty(); app.save_cfg();
    }
}

/// 導出全部會話到設定檔路徑旁的 JSON 檔（檔名固定 sessions-export.json）。
/// 避免引入 rfd 依賴：寫在使用者資料夾（與 config.json 同目錄），提示文字給出路徑。
fn doc_session_export_all(app: &mut App) {
    match docbook::export_sessions_json(&app.cfg.doc_sessions) {
        Ok(json) => {
            let path = crate::app::config_path().with_file_name("sessions-export.json");
            match std::fs::write(&path, json) {
                Ok(_) => app.doc.session_io_msg = format!("已導出 {} 筆 → {}",
                    app.cfg.doc_sessions.len(), path.to_string_lossy()),
                Err(e) => app.doc.session_io_msg = format!("導出失敗：{}", e),
            }
        }
        Err(e) => app.doc.session_io_msg = format!("導出失敗：{}", e),
    }
}

/// 從使用者貼入的路徑導入會話 JSON（DC ImportFromLegacyTabsFile 語意）。
fn doc_session_import_from(app: &mut App) {
    let path = std::path::PathBuf::from(app.doc.session_import_path.trim());
    let json = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => { app.doc.session_io_msg = format!("導入失敗：{}", e); return; }
    };
    match docbook::import_sessions_json(&json, &app.cfg.doc_sessions) {
        Ok((mut incoming, skipped)) => {
            let added = incoming.len(); // append 會清空 incoming，先記實際導入筆數（不是導入後總數）
            app.cfg.doc_sessions.append(&mut incoming);
            app.doc.session_io_msg = format!("已導入 {} 筆（略過 {}）", added, skipped);
            app.doc.session_import_open = false;
            app.doc.session_import_path.clear();
            app.mark_cfg_dirty(); app.save_cfg();
        }
        Err(e) => app.doc.session_io_msg = format!("導入失敗：{}", e),
    }
}

/// 設定框「壓縮」分類的內容：依 zip_set_tab 分類顯示，常用項已在功能區可直接按。
/// 分類導覽已搬到左側設定樹，這裡只畫右側具體功能。
fn doc_zip_settings(ui: &mut egui::Ui, app: &mut App, p: &Pal, dialog: bool) {
    app.cfg.doc_zip.ensure();
    // 獨立對話框與設定窗各記各的分類頁：dialog=true 讀 zip_dialog_tab，false 讀 zip_set_tab。
    let nav = if dialog { &app.doc.zip_dialog_tab } else { &app.doc.zip_set_tab };
    if !DOC_ZIP_NAV.contains(&nav.as_str()) {
        if dialog { app.doc.zip_dialog_tab = DOC_ZIP_NAV[0].into(); }
        else { app.doc.zip_set_tab = DOC_ZIP_NAV[0].into(); }
    }
    let tab = if dialog { app.doc.zip_dialog_tab.clone() } else { app.doc.zip_set_tab.clone() };

    let active = app.cfg.doc_zip.active;

    // ── 方案（PeaZip 的 profile）：方案管理 ──────────────────────────────
    if tab == "方案" {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("方案＝右鍵菜單的壓縮選項；新增後改名，菜單就跟著改")
            .size(11.0).color(p.weak));
        let mut pick: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("doc_presets").max_height(150.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for i in 0..app.cfg.doc_zip.presets.len() {
                    let nm = app.cfg.doc_zip.presets[i].name.clone();
                    if doc_chip(ui, &nm, i == active) { pick = Some(i); }
                }
            });
        });
        if let Some(i) = pick { app.cfg.doc_zip.active = i; }

        let active = app.cfg.doc_zip.active;
        let mut add = false;
        let mut del = false;
        let mut dup = false;
        ui.horizontal(|ui| {
            if doc_chip(ui, "新增方案", false) { add = true; }
            if doc_chip(ui, "複製方案", false) { dup = true; }
            if doc_chip(ui, "刪除方案", false) { del = true; }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("名稱").size(11.0).color(p.weak));
            let mut nm = app.cfg.doc_zip.presets[active].name.clone();
            if ui.add(egui::TextEdit::singleline(&mut nm).desired_width(240.0)).changed() {
                if nm.trim().is_empty() { nm = "方案".into(); }
                app.cfg.doc_zip.presets[active].name = nm;
            }
        });
        if add {
            let cfg = crate::docbook::ZipCfg::default();
            let n = crate::docbook::DocZip::unique_zip_preset_name(
                &app.cfg.doc_zip.presets, "方案 1");
            app.cfg.doc_zip.presets.push(crate::docbook::ZipPreset { name: n, cfg });
            app.cfg.doc_zip.active = app.cfg.doc_zip.presets.len() - 1;
        }
        if dup {
            let cfg = app.cfg.doc_zip.presets[active].cfg.clone();
            let base = format!("{} 副本", app.cfg.doc_zip.presets[active].name);
            let n = crate::docbook::DocZip::unique_zip_preset_name(
                &app.cfg.doc_zip.presets, &base);
            app.cfg.doc_zip.presets.push(crate::docbook::ZipPreset { name: n, cfg });
            app.cfg.doc_zip.active = app.cfg.doc_zip.presets.len() - 1;
        }
        if del {
            if app.cfg.doc_zip.presets.len() > 1 {
                // 共用 remove_preset：active 指向被刪項時夾到末項、之後的 -1，
                // 不再無腦跳回 0，讓「正在編輯的方案」與右鍵／功能區同一口徑。
                app.cfg.doc_zip.remove_preset(active);
            } else {
                app.doc.msg = Some(("至少要留一個方案".into(), app.tick as f64));
            }
        }
        ui.label(egui::RichText::new("高度客製：格式／算法／密碼等細項在功能區直接按，或到上面各分類葉")
            .size(10.5).color(Color32::from_rgb(130, 130, 130)));
        return;
    }

    // ── 工具（PeaZip 的 Tools：7z 內核 + 壓縮記錄合併在同一頁）────────────
    if tab == "工具" {
        let mut sevenz = app.cfg.doc_zip.sevenz.clone();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("7z 內核（7z.exe）").size(12.0).strong().color(p.weak));
        let ok7z = docbook::zip_sevenz_exists(&sevenz);
        ui.add(egui::TextEdit::singleline(&mut sevenz).hint_text("留空＝只用內建 ZIP 引擎").desired_width(460.0));
        let st = if sevenz.trim().is_empty() { "未設定：只能用 ZIP／store／deflate".to_string() }
                 else if ok7z { "已找到 7z.exe：全部欄位可用".to_string() }
                 else { "路徑不存在：格式／密碼等 7z 欄位會報錯".to_string() };
        ui.add(egui::Label::new(egui::RichText::new(st).size(11.0)
            .color(if ok7z { Color32::from_rgb(60, 120, 70) } else { Color32::from_rgb(150, 110, 40) })).wrap());
        ui.add(egui::Label::new(egui::RichText::new(
            "格式／算法／級別的可用範圍取決於內核；內建引擎不解压、不轉檔，只寫 ZIP。")
            .size(11.0).color(Color32::from_rgb(130, 130, 130))).wrap());
        app.cfg.doc_zip.sevenz = sevenz;

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(4.0);
        if app.cfg.doc_zip.log.is_empty() {
            ui.label(egui::RichText::new("還沒有壓縮記錄；隨機密碼靠這裡找回。")
                .size(11.0).color(p.weak));
        } else {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("最近壓縮記錄").size(12.0).strong().color(p.weak));
                if doc_chip(ui, "清空記錄", false) { app.cfg.doc_zip.log.clear(); }
            });
            egui::ScrollArea::vertical().id_salt("doc_zip_log").max_height(300.0).show(ui, |ui| {
                // 舊版只畫最近 40 筆，其餘永遠看不到；記錄上限本來就是 100，交給滾輪全量到達。
                for r in app.cfg.doc_zip.log.iter().rev() {
                    let nm = Path::new(&r.out).file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&r.time).size(10.5).color(Color32::from_rgb(120, 120, 120)));
                        ui.label(egui::RichText::new(nm).size(10.5));
                        if !r.pw.is_empty() {
                            ui.label(egui::RichText::new(format!("密碼 {}", r.pw)).size(10.5)
                                .color(Color32::from_rgb(0x2F, 0x6B, 0x49)));
                        }
                    });
                }
            });
        }
        return;
    }

    // ── 參數（編輯副本，收尾一次寫回）──────────────────────────────────
    let mut cfg = app.cfg.doc_zip.presets[active].cfg.clone();
    let mut run_now = false;

    // 加入頁（PeaZip Add）：格式／方法／級別／固實／子夾各包／刪來源／額外參數
    if tab == "加入" {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("格式").size(11.0).color(p.weak));
            if doc_chip(ui, "ZIP", cfg.format.eq_ignore_ascii_case("zip")) {
                cfg.format = "zip".into();
                cfg.method = docbook::zip_normalize_method("zip", &cfg.method);
            }
            if doc_chip(ui, "7Z", cfg.format.eq_ignore_ascii_case("7z")) {
                cfg.format = "7z".into();
                cfg.method = docbook::zip_normalize_method("7z", &cfg.method);
            }
        });
        let is7z = cfg.format.eq_ignore_ascii_case("7z");
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("方法").size(11.0).color(p.weak));
            if is7z {
                for (key, label) in [("lzma2", "LZMA2"), ("lzma", "LZMA"), ("zstd", "Zstd"),
                                     ("bzip2", "BZip2"), ("deflate", "Deflate"), ("ppmd", "PPMd"), ("copy", "僅打包")] {
                    if doc_chip(ui, label, cfg.method == key) { cfg.method = key.into(); }
                }
            } else {
                for (key, label) in [("deflate", "Deflate"), ("store", "僅打包")] {
                    if doc_chip(ui, label, cfg.method == key) { cfg.method = key.into(); }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("級別").size(11.0).color(p.weak));
            for n in 0..=9u32 {
                if doc_chip(ui, &n.to_string(), cfg.level == n) { cfg.level = n; }
            }
        });
        ui.add(egui::Label::new(egui::RichText::new("級別 0＝只打包，9＝最小最慢").size(11.0)
            .color(Color32::from_rgb(130, 130, 130))).wrap());
        ui.horizontal_wrapped(|ui| {
            if doc_chip(ui, "固實", cfg.solid) { cfg.solid = !cfg.solid; }
            if doc_chip(ui, "子夾各包", cfg.sub_each) { cfg.sub_each = !cfg.sub_each; }
            if doc_chip(ui, "壓縮後刪除來源", cfg.del_src) { cfg.del_src = !cfg.del_src; }
            if cfg.del_src {
                ui.label(egui::RichText::new("會直接刪掉原檔，不可復原")
                    .size(11.0).color(Color32::from_rgb(0xB0, 0x3A, 0x2E)));
            }
        });
        ui.add(egui::Label::new(egui::RichText::new(if is7z { "固實：7Z 有效" } else { "固實只有 7Z 有效；ZIP 下會被忽略" })
            .size(11.0).color(Color32::from_rgb(130, 130, 130))).wrap());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("額外參數").size(11.0).color(p.weak));
            ui.add(egui::TextEdit::singleline(&mut cfg.extra).desired_width(300.0)
                .hint_text("追加給 7z，例如 -mmt=on"));
        });
    }

    // 輸出頁（PeaZip Output / naming）：自訂檔名／模板／輸出目錄／過濾
    // 「子夾各包／刪來源」屬打包行為，已移到「加入」頁。
    if tab == "輸出" {
        ui.horizontal(|ui| {
            if doc_chip(ui, "自訂檔名", cfg.use_template) { cfg.use_template = !cfg.use_template; }
            ui.add_enabled_ui(cfg.use_template, |ui| {
                ui.add(egui::TextEdit::singleline(&mut cfg.template).desired_width(280.0)
                    .hint_text("${NAME}.zip"));
            });
        });
        ui.add(egui::Label::new(egui::RichText::new(
            "${NAME} 主名　${EXT} 副檔名　${DATE} YYYY-MM-DD　${TIME} HH-MM-SS；重名自動 -New1")
            .size(11.0).color(Color32::from_rgb(130, 130, 130))).wrap());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("輸出目錄").size(11.0).color(p.weak));
            ui.add(egui::TextEdit::singleline(&mut cfg.out_dir).desired_width(400.0)
                .hint_text("留空＝與來源同資料夾"));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("只收").size(11.0).color(p.weak));
            ui.add(egui::TextEdit::singleline(&mut cfg.include).desired_width(180.0)
                .hint_text("*.jpg,*.png（空＝全收）"));
            ui.label(egui::RichText::new("排除").size(11.0).color(p.weak));
            ui.add(egui::TextEdit::singleline(&mut cfg.exclude).desired_width(180.0)
                .hint_text("*.tmp,thumbs.db"));
        });
    }

    // 加密頁（PeaZip Encryption）：來源四選一＋檔名上的密碼＋隱藏檔名
    if tab == "加密" {
        ui.horizontal_wrapped(|ui| {
            for (k, l) in [("none", "不加密"), ("manual", "手填"), ("pool", "密碼池"), ("random", "隨機")] {
                if doc_chip(ui, l, cfg.pw_mode == k) { cfg.pw_mode = k.into(); }
            }
        });
        // 「目前選用」條：這份方案到底用哪條密碼，不用靠序号底色猜。
        // 與方案磚上的鎖共用 zip_preset_locked 口徑，池空／空密碼不會亮鎖。
        {
            let pool = &app.cfg.doc_zip.pool;
            let sel_i = if cfg.pw_mode == "pool" && !pool.is_empty() {
                Some(docbook::zip_pool_clamp(cfg.pw_idx, pool.len()))
            } else { None };
            let locked = zip_preset_locked(&cfg, pool);
            let avail = ui.available_rect_before_wrap();
            let bar = Rect::from_min_size(avail.min, Vec2::new(avail.width(), 40.0));
            ui.allocate_rect(bar, Sense::hover());
            ui.painter().rect_filled(bar, 4.0, if locked { p.sel } else { p.hover });
            ui.painter().rect_stroke(bar, 4.0, Stroke::new(0.5, p.border));
            let mut x = bar.min.x + 10.0;
            if locked {
                let lr = Rect::from_min_size(Pos2::new(x, bar.center().y - 9.0), Vec2::splat(18.0));
                crate::dcui::paint(ui.painter(), lr, crate::dcui::Icon::Lock, p.text, false);
                x += 22.0;
            }
            ui.painter().text(Pos2::new(x, bar.min.y + 10.0), Align2::LEFT_TOP,
                "目前選用", FontId::proportional(11.0), p.weak);
            let (nm, plain, right) = match cfg.pw_mode.as_str() {
                "none" => ("不加密".to_string(), "這份方案不使用密碼".to_string(), String::new()),
                "manual" => (
                    "手填密碼".to_string(),
                    if cfg.password.trim().is_empty() { "密碼空白＝等於不加密".to_string() }
                    else { "只給這份方案用".to_string() },
                    String::new(),
                ),
                "random" => ("隨機密碼".to_string(), "每壓一次重新生成一組".to_string(), String::new()),
                "pool" => match sel_i {
                    Some(i) => {
                        let e = &pool[i];
                        let n = if e.name.trim().is_empty() { format!("密碼 {}", i + 1) } else { e.name.clone() };
                        let pw = if e.pw.trim().is_empty() { "（空白＝不加密）".to_string() } else { e.pw.clone() };
                        (n, pw, format!("第 {} 條 / 共 {} 條", i + 1, pool.len()))
                    }
                    None => ("密碼池是空的".to_string(), "先加一條，否則等於不加密".to_string(), String::new()),
                },
                _ => (String::new(), String::new(), String::new()),
            };
            ui.painter().text(Pos2::new(x, bar.min.y + 24.0), Align2::LEFT_TOP,
                shorten(&nm, 14), FontId::proportional(11.5), p.text);
            let nw = ui.painter().layout_no_wrap(shorten(&nm, 14), FontId::proportional(11.5), p.text).size().x;
            ui.painter().text(Pos2::new(x + nw + 10.0, bar.min.y + 24.0), Align2::LEFT_TOP,
                shorten(&plain, 24), FontId::monospace(11.0), p.weak);
            if !right.is_empty() {
                ui.painter().text(Pos2::new(bar.max.x - 10.0, bar.center().y), Align2::RIGHT_CENTER,
                    right, FontId::proportional(11.0), p.weak);
            }
        }
        match cfg.pw_mode.as_str() {
            "manual" => {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut cfg.password).password(true).desired_width(220.0)
                        .hint_text("打一次就一直用這個"));
                    ui.label(egui::RichText::new("只給這份方案用").size(11.0).color(Color32::from_rgb(130, 130, 130)));
                });
            }
            "pool" => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("用第幾條").size(11.0).color(p.weak));
                });
                // 密碼池表格：列表態只讀（序號選用／名稱／密碼／編輯・刪除），
                // 點「編輯」該行就地展開成名稱＋密碼兩個輸入框（完成／取消）。
                // 密碼列鋪低彩度中性灰斑馬線（和色表取色，只鋪淡底不碰字色）。
                let zebra = {
                    let rgb = crate::wairo::neutral_browse_color("doc_pw_zebra");
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 30)
                };
                egui::ScrollArea::vertical().id_salt("doc_pw_pool").max_height(180.0).show(ui, |ui| {
                    let mut del: Option<usize> = None;
                    let mut pick_i: Option<usize> = None;
                    let mut edit_i: Option<usize> = None;
                    let mut done_i: Option<usize> = None;
                    let mut cancel_edit = false;
                    let editing = app.doc.zip_pw_edit.as_ref().map(|(i, _, _)| *i);
                    let pool_len = app.cfg.doc_zip.pool.len();
                    let sel_i = if cfg.pw_mode == "pool" && pool_len > 0 {
                        Some(docbook::zip_pool_clamp(cfg.pw_idx, pool_len))
                    } else { None };
                    for i in 0..pool_len {
                        let row = ui.available_rect_before_wrap();
                        let selected = sel_i == Some(i);
                        if selected {
                            // 選中列整行高亮＋左側豎條，不用再盯著序號底色找。
                            let rr = Rect::from_min_size(row.min, Vec2::new(row.width(), 22.0));
                            ui.painter().rect_filled(rr, 3.0, p.sel);
                            ui.painter().rect_filled(
                                Rect::from_min_size(row.min, Vec2::new(3.0, 22.0)), 0.0, p.accent);
                        } else if i % 2 == 1 {
                            ui.painter().rect_filled(
                                Rect::from_min_size(row.min, Vec2::new(row.width(), 22.0)), 0.0, zebra);
                        }
                        ui.horizontal(|ui| {
                            if doc_chip(ui, &format!("{}", i + 1), selected) { pick_i = Some(i); }
                            if editing == Some(i) {
                                // 就地編輯：從狀態 clone 出草稿，每幀寫回（否則打字被下一幀沖掉）。
                                let (_, ref mut nm, ref mut pw) = *app.doc.zip_pw_edit.as_mut().unwrap();
                                ui.add(egui::TextEdit::singleline(nm).desired_width(104.0).hint_text("名稱"));
                                ui.add(egui::TextEdit::singleline(pw).password(true).desired_width(150.0)
                                    .hint_text("密碼"));
                                if doc_chip(ui, "完成", false) {
                                    if nm.trim().is_empty() {
                                        app.doc.msg = Some(("名稱不能空白".into(), app.tick as f64));
                                    } else {
                                        done_i = Some(i);
                                    }
                                }
                                if doc_chip(ui, "取消", false) { cancel_edit = true; }
                            } else {
                                let e = &app.cfg.doc_zip.pool[i];
                                let shown = if e.name.trim().is_empty() { format!("密碼 {}", i + 1) } else { e.name.clone() };
                                ui.add(egui::Label::new(RichText::new(shown).size(11.0)).truncate());
                                if selected {
                                    // 選中列直接顯示明文，和上方「目前選用」同一口徑。
                                    let pw = if e.pw.trim().is_empty() { "（空白）".to_string() } else { e.pw.clone() };
                                    ui.label(RichText::new(shorten(&pw, 24)).size(11.0).color(p.text));
                                    ui.label(RichText::new("目前使用").size(11.0).color(p.accent));
                                } else {
                                    ui.label(RichText::new("••••••").size(11.0).color(p.weak));
                                }
                                if doc_chip(ui, "編輯", false) { edit_i = Some(i); }
                                if doc_chip(ui, "刪除", false) { del = Some(i); }
                            }
                        });
                    }
                    if cancel_edit { app.doc.zip_pw_edit = None; }
                    if let Some(i) = edit_i {
                        let e = &app.cfg.doc_zip.pool[i];
                        app.doc.zip_pw_edit = Some((i, e.name.clone(), e.pw.clone()));
                    }
                    if let Some(i) = done_i {
                        if let Some((_, nm, pw)) = app.doc.zip_pw_edit.take() {
                            app.cfg.doc_zip.pool[i].name = nm;
                            app.cfg.doc_zip.pool[i].pw = pw;
                            if app.cfg.doc_zip.pool[i].pw.trim().is_empty() {
                                app.doc.msg = Some(("密碼空白＝這條等於不加密".into(), app.tick as f64));
                            }
                        }
                    }
                    if let Some(i) = pick_i { cfg.pw_idx = i; }
                    if let Some(i) = del {
                        // 統一走 remove_pw：連帶修正「所有」用密碼池的方案 pw_idx，
                        // 不再只 clamp 目前方案——否則刪中間一條，後面方案的密碼全指錯。
                        app.cfg.doc_zip.remove_pw(i);
                        // 關鍵：cfg 是本幀克隆的舊副本，收尾 11494 會整份寫回。
                        // 必須把 remove_pw 修正後的 pw_idx／pw_mode 同步回草稿，
                        // 否則「正在編輯的這份方案」被舊值蓋回，仍指到錯的密碼（bug：只有別的方案修正正確）。
                        cfg.pw_idx = app.cfg.doc_zip.presets[active].cfg.pw_idx;
                        if app.cfg.doc_zip.pool.is_empty() {
                            cfg.pw_mode = "none".into();
                        }
                        // 正在編輯的條目被刪－清掉就地編輯草稿，避免下標錯位。
                        if app.doc.zip_pw_edit.as_ref().map(|(j, _, _)| *j >= i).unwrap_or(false) {
                            app.doc.zip_pw_edit = None;
                        }
                    }
                    if doc_chip(ui, "＋ 加一條密碼", false) {
                        // 共用 add_pw：避開「刪中間再新增」造成的重名。
                        app.cfg.doc_zip.add_pw();
                    }
                });
                if app.cfg.doc_zip.pool.is_empty() {
                    ui.label(egui::RichText::new("池子是空的：先加一條，否則等於不加密")
                        .size(11.0).color(Color32::from_rgb(0xB0, 0x3A, 0x2E)));
                }
            }
            "random" => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("長度").size(11.0).color(p.weak));
                    for n in [8u32, 16, 32] {
                        if doc_chip(ui, &n.to_string(), cfg.pw_len == n) { cfg.pw_len = n; }
                    }
                    ui.label(egui::RichText::new("每壓一次都重新生成一組；成品檔名會帶密碼，記錄也留一份")
                        .size(11.0).color(Color32::from_rgb(130, 130, 130)));
                });
            }
            _ => {
                ui.label(egui::RichText::new("不加密：成品任何人都能直接開").size(11.0).color(Color32::from_rgb(130, 130, 130)));
            }
        }
        ui.horizontal_wrapped(|ui| {
            if doc_chip(ui, "把密碼寫進檔名", cfg.pw_to_name) { cfg.pw_to_name = !cfg.pw_to_name; }
            ui.add(egui::TextEdit::singleline(&mut cfg.pw_open).desired_width(34.0).hint_text("【"));
            ui.add(egui::TextEdit::singleline(&mut cfg.pw_close).desired_width(34.0).hint_text("】"));
            if doc_chip(ui, "從檔名抽密碼", cfg.pw_strip) { cfg.pw_strip = !cfg.pw_strip; }
        });
        ui.add(egui::Label::new(egui::RichText::new(
            "寫進檔名：相簿【pass】.zip，檔名公開看得到密碼；從檔名抽：來源名有【pass】就自動拿它加密，成品名去掉這段")
            .size(11.0).color(Color32::from_rgb(130, 130, 130))).wrap());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if doc_chip(ui, "隱藏壓縮檔內容（7Z）", cfg.hide_names) { cfg.hide_names = !cfg.hide_names; }
        });
        ui.add(egui::Label::new(egui::RichText::new("同 PeaZip 的 Encrypt also filenames；ZIP 下會被忽略")
            .size(11.0).color(Color32::from_rgb(130, 130, 130))).wrap());
    }

    ui.add_space(8.0);
    ui.separator();
    if app.doc.zip_busy {
        ui.label(egui::RichText::new("正在壓縮，先等這批做完").size(11.0).color(p.weak));
    } else if ui.button("用這份方案壓縮目前資料夾").clicked() {
        run_now = true;
    }
    ui.add_space(10.0);

    // 寫回
    app.cfg.doc_zip.presets[active].cfg = cfg;
    let _ = p;
    if run_now {
        let cur = app.doc.panes[app.doc.active_pane].cur_path();
        if cur.is_empty() {
            app.doc.msg = Some(("這一欄還沒有資料夾".into(), app.tick as f64));
        } else {
            doc_start_zip(app, vec![PathBuf::from(cur)], active);
        }
    }
}

// ---------------------------------------------------------------------------
// 批次重新命名面板（融合 Rove 即時預覽／Pulse 方案語意）
// ---------------------------------------------------------------------------

/// 重新計算預覽：把目前草稿交給 docops 產生計畫表。
fn ren_rebuild(app: &mut App) {
    let files: Vec<PathBuf> = app.doc.selected().into_iter().map(PathBuf::from).collect();
    if files.is_empty() {
        app.doc.ren_plans.clear();
        return;
    }
    app.doc.ren_plans = crate::docops::plan_rename(
        &files,
        &app.doc.ren_find,
        &app.doc.ren_repl,
        app.doc.ren_ignore_case,
        if app.doc.ren_tpl.trim().is_empty() { "${NAME}" } else { &app.doc.ren_tpl },
        app.doc.ren_start,
        app.doc.ren_width,
        app.doc.ren_scope_name,
        app.doc.ren_scope_ext,
    );
    // Double Commander fMultiRename 的大小寫轉換：套在產生出來的新檔名上。
    if app.doc.ren_case != crate::docops::CaseMode::None {
        for plan in &mut app.doc.ren_plans {
            if plan.err.is_some() { continue; }
            let newp = PathBuf::from(&plan.new);
            if let Some(name) = newp.file_name() {
                let converted = crate::docops::convert_case(&name.to_string_lossy(), app.doc.ren_case);
                plan.new = newp.with_file_name(converted);
            }
        }
    }
}

/// 批次重新命名浮層：左邊規則、右邊即時預覽，確認才真的改。
fn doc_rename_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.ren_open {
        return;
    }
    // 每次來源選取可能變了，進面板就重算一次預覽。
    ren_rebuild(app);

    let screen = ctx.screen_rect();
    let w = 760.0f32.min(screen.width() - 60.0).max(560.0);
    let h = 560.0f32.min(screen.height() - 60.0).max(380.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut run = false;

    egui::Area::new(egui::Id::new("doc_ren_win"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));

            // 標題列
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 34.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 15.0, hb.center().y), Align2::LEFT_CENTER,
                "批次重新命名", FontId::proportional(14.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 31.0, hb.center().y - 10.0), Vec2::new(22.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_ren_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            let body = Rect::from_min_max(Pos2::new(full.min.x + 14.0, full.min.y + 44.0),
                Pos2::new(full.max.x - 14.0, full.max.y - 52.0));
            let left_w = 300.0f32.min(body.width() * 0.45);
            let left = Rect::from_min_max(body.min, Pos2::new(body.min.x + left_w, body.max.y));
            let right = Rect::from_min_max(Pos2::new(left.max.x + 12.0, body.min.y), body.max);

            // 左：規則
            ui.scope_builder(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(left.width() - 6.0);
                ui.add_space(2.0);
                ui.label(egui::RichText::new("尋找").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(&mut app.doc.ren_find).desired_width(left.width() - 12.0).hint_text("要替換的文字，留空＝只套用範本"));
                ui.label(egui::RichText::new("取代為").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(&mut app.doc.ren_repl).desired_width(left.width() - 12.0));
                if doc_chip(ui, "忽略大小寫", app.doc.ren_ignore_case) { app.doc.ren_ignore_case = !app.doc.ren_ignore_case; }
                ui.add_space(6.0);
                ui.separator();
                ui.label(egui::RichText::new("名字範本").size(11.0).color(p.weak));
                ui.add(egui::TextEdit::singleline(&mut app.doc.ren_tpl).desired_width(left.width() - 12.0).hint_text("${NAME}"));
                ui.label(egui::RichText::new("${N} 序號　${NAME} 原名　${EXT} 副檔名").size(10.0).color(Color32::from_rgb(130, 130, 130)));
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("起始").size(11.0).color(p.weak));
                    ui.add(egui::DragValue::new(&mut app.doc.ren_start).speed(1.0).range(0..=99999));
                    ui.label(egui::RichText::new("補零").size(11.0).color(p.weak));
                    ui.add(egui::DragValue::new(&mut app.doc.ren_width).speed(1.0).range(1..=6));
                });
                ui.add_space(4.0);
                if doc_chip(ui, "改檔名", app.doc.ren_scope_name) { app.doc.ren_scope_name = !app.doc.ren_scope_name; }
                if doc_chip(ui, "改副檔名", app.doc.ren_scope_ext) { app.doc.ren_scope_ext = !app.doc.ren_scope_ext; }
                ui.label(egui::RichText::new("只勾一邊就只改那一邊；都不勾＝只用範本").size(10.0).color(Color32::from_rgb(130, 130, 130)));
                ui.add_space(2.0);
                // Double Commander 大小寫轉換（點選即切換，Preview 即時更新）。
                ui.label(egui::RichText::new("大小寫").size(11.0).color(p.weak));
                ui.horizontal_wrapped(|ui| {
                    for m in crate::docops::CaseMode::all() {
                        let on = app.doc.ren_case == m;
                        if doc_chip(ui, m.label(), on) { app.doc.ren_case = m; }
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                let ok = app.doc.ren_plans.iter().filter(|x| x.err.is_none()).count();
                let bad = app.doc.ren_plans.len() - ok;
                ui.label(egui::RichText::new(format!("將改 {} 項，{} 項有問題", ok, bad))
                    .size(11.0).color(if bad > 0 { Color32::from_rgb(0xB0, 0x3A, 0x2E) } else { Color32::from_rgb(60, 120, 70) }));
                ui.add(egui::Label::new(egui::RichText::new("有問題的項目會被跳過，其餘照改；完成後可 Ctrl+Z 一次撤銷。")
                    .size(10.0).color(Color32::from_rgb(130, 130, 130))).wrap());
            });

            // 右：即時預覽
            ui.scope_builder(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(right.width() - 6.0);
                ui.label(egui::RichText::new("預覽（確認前不會動到檔案）").size(12.0).strong().color(p.weak));
                egui::ScrollArea::vertical().id_salt("doc_ren_preview").max_height(right.height() - 30.0)
                    .show(ui, |ui| {
                        for plan in &app.doc.ren_plans {
                            let old = Path::new(&plan.old).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            let new = Path::new(&plan.new).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&old).size(10.5).color(Color32::from_rgb(130, 130, 130)));
                                ui.label(egui::RichText::new("→").size(10.5).color(p.weak));
                                let col = if plan.err.is_some() { Color32::from_rgb(0xB0, 0x3A, 0x2E) } else { p.text };
                                ui.label(egui::RichText::new(&new).size(10.5).color(col));
                            });
                            if let Some(e) = &plan.err {
                                ui.label(egui::RichText::new(format!("　{}", e)).size(10.0).color(Color32::from_rgb(0xB0, 0x3A, 0x2E)));
                            }
                        }
                        if app.doc.ren_plans.is_empty() {
                            ui.label(egui::RichText::new("先選取要用新名字的檔案").size(11.0).color(p.weak));
                        }
                    });
            });

            // 底部：取消／執行
            let sep_y = full.max.y - 46.0;
            ui.painter().line_segment([Pos2::new(full.min.x + 1.0, sep_y), Pos2::new(full.max.x - 1.0, sep_y)],
                Stroke::new(1.0_f32, Color32::from_rgb(232, 232, 232)));
            let by = full.max.y - 40.0;
            let cancel_r = Rect::from_min_size(Pos2::new(full.max.x - 218.0, by), Vec2::new(88.0, 28.0));
            let run_r = Rect::from_min_size(Pos2::new(full.max.x - 18.0 - 100.0, by), Vec2::new(100.0, 28.0));
            if ui.interact(cancel_r, egui::Id::new("doc_ren_cancel"), Sense::click()).clicked() { close = true; }
            ui.painter().rect_filled(cancel_r, 6.0, Color32::from_rgb(238, 238, 238));
            ui.painter().text(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::proportional(12.0), p.text);
            if ui.interact(run_r, egui::Id::new("doc_ren_run"), Sense::click()).clicked() { run = true; }
            ui.painter().rect_filled(run_r, 6.0, p.accent_soft);
            ui.painter().text(run_r.center(), Align2::CENTER_CENTER, "確認改名", FontId::proportional(12.0), p.text);
        });

    if close {
        app.doc.ren_open = false;
    }
    if run {
        let plans = app.doc.ren_plans.clone();
        let (done, err) = crate::docops::run_rename(&plans);
        if !done.is_empty() {
            let op = crate::docops::DocUndoOp::renames(done);
            let n = op.pairs.len();
            crate::docops::push_undo(&mut app.doc.undo, &mut app.doc.redo, op);
            app.doc.clear_sel();
            doc_scan_async(app);
            app.doc.msg = Some((format!("已改名 {} 項（可撤銷）", n), app.tick as f64));
        }
        if let Some(e) = err {
            let msg = format!("改名部分失敗：{}", e);
            if app.doc.msg.is_none() { app.doc.msg = Some((msg, app.tick as f64)); }
        }
        app.doc.ren_open = false;
    }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_ren_win")));
}

// ---------------------------------------------------------------------------
// 常用目錄面板（融合 Double Commander Hot Directories）
// ---------------------------------------------------------------------------

fn doc_hotdir_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.hotdir_open { return; }
    let screen = ctx.screen_rect();
    let w = 420.0f32.min(screen.width() - 40.0).max(300.0);
    let h = 460.0f32.min(screen.height() - 60.0).max(300.0);
    let pos = Pos2::new(screen.min.x + 16.0, screen.min.y + 120.0);
    let mut close = false;
    let mut goto: Option<String> = None;
    let mut remove: Option<usize> = None;

    egui::Area::new(egui::Id::new("doc_hotdir_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                format!("常用目錄（{}）· Ctrl+D 加入目前資料夾", app.cfg.doc_hot_dirs.len()),
                FontId::proportional(12.5), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_hotdir_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            let body = Rect::from_min_max(Pos2::new(full.min.x + 12.0, full.min.y + 40.0),
                Pos2::new(full.max.x - 12.0, full.max.y - 50.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(body.width() - 6.0);
                egui::ScrollArea::vertical().id_salt("doc_hotdir_list").max_height(body.height()).show(ui, |ui| {
                    let cur = app.doc.panes[app.doc.active_pane].cur_path();
                    for (i, d) in app.cfg.doc_hot_dirs.iter().enumerate() {
                        let on = d.path == cur;
                        let r = ui.horizontal(|ui| {
                            let name = egui::RichText::new(&d.name).size(11.5).color(if on { p.accent } else { p.text });
                            if ui.add(egui::Button::new(name).frame(false)).clicked() { goto = Some(d.path.clone()); }
                            ui.label(egui::RichText::new(&d.path).size(9.5).color(Color32::from_rgb(150, 150, 150)));
                        });
                        let _ = r;
                        if ui.add(egui::Button::new(egui::RichText::new(format!("× 移除 {}", d.name)).size(10.0)).frame(false)).clicked() {
                            remove = Some(i);
                        }
                    }
                    if app.cfg.doc_hot_dirs.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new("還沒有常用目錄。進入一個資料夾後按 Ctrl+D，或右鍵「加入常用目錄」。")
                            .size(11.0).color(p.weak)).wrap());
                    }
                });
            });
            let by = full.max.y - 40.0;
            if ui.add(egui::Button::new("加入目前資料夾（Ctrl+D）")).clicked() { hotdir_add_current(app); }
            let _ = by;
        });
    if let Some(i) = remove { app.cfg.doc_hot_dirs.remove(i); app.mark_cfg_dirty(); }
    if let Some(path) = goto {
        doc_leave_fav(app); app.doc.panes[app.doc.active_pane].cur_mut().push_hist(&path);
        app.doc.hotdir_open = false;
    }
    if close { app.doc.hotdir_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_hotdir_win")));
}

// ---------------------------------------------------------------------------
// 校驗和面板（融合 Double Commander checksum / uHash）
// ---------------------------------------------------------------------------

fn doc_hash_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.hash_open { return; }
    let screen = ctx.screen_rect();
    let w = 700.0f32.min(screen.width() - 40.0).max(480.0);
    let h = 440.0f32.min(screen.height() - 60.0).max(300.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut copy_all = false;

    egui::Area::new(egui::Id::new("doc_hash_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                "校驗和（Double Commander）", FontId::proportional(13.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_hash_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            let body = Rect::from_min_max(Pos2::new(full.min.x + 12.0, full.min.y + 68.0),
                Pos2::new(full.max.x - 12.0, full.max.y - 50.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(full.min.x + 12.0, full.min.y + 38.0), Vec2::new(w - 24.0, 26.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.label(egui::RichText::new("演算法").size(11.0).color(p.weak));
                let algos = crate::docops::HashAlgo::all();
                for (i, a) in algos.iter().enumerate() {
                    if doc_chip(ui, a.label(), app.doc.hash_algo == i) {
                        app.doc.hash_algo = i;
                        dc_checksum(app);
                    }
                }
                if ui.button("重新計算").clicked() { dc_checksum(app); }
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(body.width() - 6.0);
                egui::ScrollArea::vertical().id_salt("doc_hash_list").max_height(body.height()).show(ui, |ui| {
                    for r in &app.doc.hash_results {
                        ui.label(egui::RichText::new(&r.name).size(11.0).strong().color(p.text));
                        if let Some(e) = &r.err {
                            ui.label(egui::RichText::new(format!("  錯誤：{}", e)).size(10.0).color(Color32::from_rgb(0xB0, 0x3A, 0x2E)));
                        } else {
                            let mut txt = r.hex.clone();
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut txt).desired_width(body.width() - 70.0).font(egui::TextStyle::Monospace));
                                if ui.button("複製").clicked() { let _ = crate::docops::copy_text(&r.hex); }
                            });
                        }
                    }
                    if app.doc.hash_results.is_empty() {
                        ui.add(egui::Label::new(egui::RichText::new("選取檔案後按「重新計算」；沒選取則算兩欄目前資料夾。")
                            .size(11.0).color(p.weak)).wrap());
                    }
                });
            });
            if ui.add(egui::Button::new("複製全部（每行一個）")).clicked() { copy_all = true; }
        });
    if copy_all {
        let lines: Vec<String> = app.doc.hash_results.iter()
            .filter(|r| r.err.is_none())
            .map(|r| format!("{}  {}", r.hex, r.name)).collect();
        match crate::docops::copy_text(&lines.join("\n")) {
            Ok(()) => app.doc.msg = Some((format!("已複製 {} 筆校驗和", lines.len()), app.tick as f64)),
            Err(e) => app.doc.msg = Some((format!("複製失敗：{}", e), app.tick as f64)),
        }
    }
    if close { app.doc.hash_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_hash_win")));
}

// ---------------------------------------------------------------------------
// 目錄比較面板（融合 Double Commander Synced dirs 比較視圖）
// ---------------------------------------------------------------------------

fn doc_diff_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.diff_open { return; }
    let screen = ctx.screen_rect();
    let w = 760.0f32.min(screen.width() - 40.0).max(520.0);
    let h = 500.0f32.min(screen.height() - 60.0).max(320.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut refresh = false;

    egui::Area::new(egui::Id::new("doc_diff_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                "目錄比較（Double Commander Synced dirs）", FontId::proportional(13.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_diff_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            let left = app.doc.panes[0].cur_path();
            let right = app.doc.panes[1].cur_path();
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(full.min.x + 12.0, full.min.y + 38.0), Vec2::new(w - 24.0, 22.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.label(egui::RichText::new(format!("左：{}", shorten(&left, 30))).size(10.0).color(p.weak));
                ui.label(egui::RichText::new("⇄").size(11.0).color(p.accent));
                ui.label(egui::RichText::new(format!("右：{}", shorten(&right, 30))).size(10.0).color(p.weak));
            });

            let cur_filter = app.doc.diff_filter.clone();
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(full.min.x + 12.0, full.min.y + 62.0), Vec2::new(w - 24.0, 24.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                for (val, label) in [("", "全部"), ("left", "僅左"), ("right", "僅右"), ("differ", "不同")] {
                    if doc_chip(ui, label, cur_filter == val) { app.doc.diff_filter = val.to_string(); }
                }
                if ui.button("重新比較").clicked() { refresh = true; }
            });

            let body = Rect::from_min_max(Pos2::new(full.min.x + 12.0, full.min.y + 92.0),
                Pos2::new(full.max.x - 12.0, full.max.y - 16.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(body.width() - 6.0);
                egui::ScrollArea::vertical().id_salt("doc_diff_list").max_height(body.height()).show(ui, |ui| {
                    let filt = app.doc.diff_filter.clone();
                    let mut shown = 0usize;
                    for r in &app.doc.diff_rows {
                        if !filt.is_empty() {
                            let hit = match filt.as_str() {
                                "left" => r.side == crate::docops::DiffSide::LeftOnly,
                                "right" => r.side == crate::docops::DiffSide::RightOnly,
                                "differ" => r.side == crate::docops::DiffSide::Differ,
                                _ => true,
                            };
                            if !hit { continue; }
                        }
                        shown += 1;
                        let col = match r.side {
                            crate::docops::DiffSide::LeftOnly => Color32::from_rgb(0x2E, 0x74, 0xB0),
                            crate::docops::DiffSide::RightOnly => Color32::from_rgb(0xB0, 0x6A, 0x2E),
                            crate::docops::DiffSide::Differ => Color32::from_rgb(0xB0, 0x3A, 0x2E),
                        };
                        let fmt_t = |sec: u64| -> String {
                            if sec == 0 { return "—".into(); }
                            chrono::DateTime::from_timestamp(sec as i64, 0)
                                .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
                                .unwrap_or_else(|| "—".into())
                        };
                        let path_tip = format!("左：{}\n右：{}",
                            if r.left_path.is_empty() { "（無）".into() } else { r.left_path.clone() },
                            if r.right_path.is_empty() { "（無）".into() } else { r.right_path.clone() });
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(r.side.label()).size(10.0).strong().color(col));
                            ui.label(egui::RichText::new(&r.name).size(11.0).color(p.text))
                                .on_hover_text(&path_tip);
                            ui.label(egui::RichText::new(format!("左 {} / 右 {}", docbook::fmt_size(r.left_size), docbook::fmt_size(r.right_size)))
                                .size(9.5).color(Color32::from_rgb(140, 140, 140)));
                            ui.label(egui::RichText::new(format!("改 {} / {}", fmt_t(r.left_modified), fmt_t(r.right_modified)))
                                .size(9.5).color(Color32::from_rgb(140, 140, 140)))
                                .on_hover_text(&path_tip);
                        });
                    }
                    if shown == 0 {
                        ui.label(egui::RichText::new("沒有符合的差異（或兩欄內容一致）").size(11.0).color(p.weak));
                    }
                });
            });
        });
    if refresh { dc_compare(app); }
    if close { app.doc.diff_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_diff_win")));
}

// ---------------------------------------------------------------------------
// 「會話」主標籤：白板固定 96px 列兩卡總覽；白板下方外掛「色塊子標籤帶」——
// 一等會話一塊、只顯示會話名、大小隨名長；懸停橫向鋪開三欄詳情，同時只展開一塊、
// 其餘降飽和。子標籤不算白板尺寸，展開高度也不得超過白板。
// ---------------------------------------------------------------------------

/// 色塊降飽和：把和色原色往自身的灰度靠攏（不混進黑白、不改尺寸）。
/// 只用在「同時只展開一塊」時壓低未展開塊的存在感，不進色表本身。
fn doc_wa_mute(c: Color32, t: f32) -> Color32 {
    let r = c.r() as f32;
    let g = c.g() as f32;
    let b = c.b() as f32;
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    let k = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (r + (lum - r) * k) as u8,
        (g + (lum - g) * k) as u8,
        (b + (lum - b) * k) as u8,
    )
}

/// 色塊帶「展開一塊時其餘塊退到背景」：同時降飽和（saturate≈.62）＋降透明度（alpha≈.45）。
/// 只降飽和會整片變灰、失去原色相；降透明讓底色透出，仍認得出原本的青／紫／藍。移出即復原。
fn doc_wa_dim(c: Color32) -> Color32 {
    let muted = doc_wa_mute(c, 0.38);
    Color32::from_rgba_premultiplied(
        (muted.r() as f32 * 0.45) as u8,
        (muted.g() as f32 * 0.45) as u8,
        (muted.b() as f32 * 0.45) as u8,
        (255.0 * 0.45) as u8,
    )
}

/// 會話「色塊子標籤帶」：畫在白卡下方，不計入白板 96px，自身展開也不得超過白板高度。
/// 一等會話一塊，只顯示會話名、寬度照名字實寬；懸停橫向鋪開，具體資訊橫向分類排版
/// （概覽／左欄／右欄，分類名直排省位），同時只展開一塊、其餘降飽和；排不下靠滾輪。
/// 色塊和色走 `wairo` 465 色表淺階原色＋深和色字，同一會話名每次同色、不裸寫 RGB。
/// 會話色塊帶（作者定案 2026-12-02 · 照效果圖）：色塊佔滿整張 ribbon 面板。
/// 畫在傳入的白卡矩形 `panel` 內——面板就是唯一的一張卡，不再外掛第二條、不再推 `y`。
/// 高度永遠等於面板高度：收合／展開同一高度，展開只在卡內橫向鋪開，絶不擠壓下方雙視窗。
fn doc_session_color_strip(ui: &mut Ui, app: &mut App, p: &Pal, panel: Rect) {
    let rc = rib_colors(p);
    // ribbon 走投影：只顯示被「訂選」（pinned）的會話，資料本身仍在 cfg.doc_sessions。
    // 分頁只畫目前「會話 N」子標籤那一頁，索引仍是 doc_sessions 真實下標。
    let pages = doc_ribbon_session_pages(app);
    let idxs = pages.get(app.doc.session_sub).cloned().unwrap_or_default();
    // 與方案色塊同一口徑：一起帶著真實下標，跳過失效項時不會與 idxs 錯位。
    let sessions: Vec<(usize, docbook::DocSession)> = idxs.iter()
        .filter_map(|&i| app.cfg.doc_sessions.get(i).cloned().map(|s| (i, s))).collect();

    let name_font = FontId::proportional(11.5);
    let base_w: Vec<f32> = sessions.iter().map(|(_, s)| {
        ui.painter().layout_no_wrap(s.name.clone(), name_font.clone(), rc.ink).size().x.max(48.0) + 16.0
    }).collect();
    let gap = 4.0_f32;
    // 面板內緣＝色塊可鋪滿的範圍（上下留 4px、左留 6px；右緣留 30px 給右上保存鈕，
    // 否則色塊舖滿時會把唯一寫入口的點擊搶走）。
    let area = Rect::from_min_max(
        Pos2::new(panel.min.x + 6.0, panel.min.y + 4.0),
        Pos2::new(panel.max.x - 30.0, panel.max.y - 4.0));

    if sessions.is_empty() {
        ui.painter().text(Pos2::new(area.min.x + 6.0, area.center().y), Align2::LEFT_CENTER,
            "牆上還沒貼會話。右上小圖標只把目前雙欄「貼到牆上」；要存進會話相冊，請在瀏覽標籤右鍵選「保存菜單會話」。",
            FontId::proportional(11.5), rc.weak);
        return;
    }

    // 分頁按收合標題佔滿面板；但滾動上限必須把展開寬度算進去——
    // 作者定案「前提不影響展開」：最末一塊懸停也要能完整看到小時數／路徑，不能被裁。
    let total_base: f32 = base_w.iter().sum::<f32>() + gap * sessions.len().saturating_sub(1) as f32;
    let max_off = (total_base + 320.0 - area.width()).max(0.0);
    let mut off = app.doc.session_tab_off;
    if ui.rect_contains_pointer(area) {
        let wheel = ui.ctx().input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y + i.raw_scroll_delta.x);
        if wheel.abs() > 0.1 { off -= wheel.signum() * 96.0; }
    }
    off = off.clamp(0.0, max_off);
    app.doc.session_tab_off = off;

    // 懸停判定用收合幾何：展開會推後面的塊，不能在判定時就算進去。
    let mut hover: Option<usize> = None;
    if let Some(hp) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        if area.contains(hp) {
            let mut sx = area.min.x - off;
            for (i, w) in base_w.iter().enumerate() {
                if hp.x >= sx && hp.x <= sx + w { hover = Some(i); break; }
                sx += *w + gap;
            }
        }
    }
    app.doc.session_hover = hover;

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area);
    let mut sx = area.min.x - off;
    let mut load_idx: Option<usize> = None;
    let detail_font = FontId::proportional(10.0);
    let path_font = FontId::proportional(9.5);

    for (i, (real, s)) in sessions.iter().enumerate() {
        let expanded = hover == Some(i);
        let bw = base_w[i] + if expanded { 312.0 } else { 0.0 };
        let r = Rect::from_min_size(Pos2::new(sx, area.min.y), Vec2::new(bw, area.height()));
        let rgb = crate::wairo::alloc_kw_top(&format!("session::{}", s.name), &[]);
        let bg = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let ink = crate::wairo::kw_ink(rgb);
        // 展開一塊時，其餘塊降飽和退到後景；全部收合時維持原色。
        let fill = if hover.is_some() && !expanded { doc_wa_dim(bg) } else { bg };
        child.painter().rect_filled(r, 4.0, fill);
        child.painter().rect_stroke(r, 4.0, Stroke::new(1.0_f32, rc.line));
        child.painter().text(Pos2::new(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER,
            &s.name, name_font.clone(), ink);

        // widget id 用真實會話下標：切頁後同序號已是別條會話，用頁內序號會串交互狀態。
        let resp = child.interact(r, egui::Id::new(("doc_session_block", *real)), Sense::click());
        if resp.double_clicked() { load_idx = Some(*real); }
        // 右鍵就近操作：載入／訂選／改名／刪除／管理（與瀏覽標籤右鍵、設定窗同源）。
        if resp.secondary_clicked() {
            app.doc.session_tile_menu = Some((*real, ui.ctx().pointer_hover_pos().unwrap_or(r.min)));
        }

        if expanded {
            // 展開區：三欄橫向分類，分類名直排（照效果圖省橫向空間）。
            let dx = r.min.x + base_w[i] + 2.0;
            let col_w = 104.0_f32;
            let mut cx = dx;

            // 欄 1：概覽（會話名／次數／儲存時間）。
            doc_session_vlabel(&mut child, cx, r.min.y + 4.0, "概覽", ink, rc.weak);
            child.painter().text(Pos2::new(cx + 13.0, r.min.y + 5.0), Align2::LEFT_TOP,
                shorten(&s.name, 13), detail_font.clone(), rc.ink);
            child.painter().text(Pos2::new(cx + 13.0, r.min.y + 18.0), Align2::LEFT_TOP,
                format!("{} 次 · {}", s.visits, shorten(&s.saved_at, 10)), path_font.clone(), rc.weak);
            cx += col_w - 8.0;

            // 欄 2／3：左右欄標籤頁與路徑；真正顯示不下才靠懸停浮層補全。
            for (pane, lab) in [(&s.left, "左欄"), (&s.right, "右欄")] {
                child.painter().line_segment(
                    [Pos2::new(cx - 4.0, r.min.y + 4.0), Pos2::new(cx - 4.0, r.max.y - 4.0)],
                    Stroke::new(1.0_f32, rc.line));
                doc_session_vlabel(&mut child, cx, r.min.y + 4.0, lab, ink, rc.weak);
                let tx = cx + 13.0;
                let mut ty = r.min.y + 5.0;
                if pane.tabs.is_empty() {
                    child.painter().text(Pos2::new(tx, ty), Align2::LEFT_TOP,
                        "（無標籤葉）", path_font.clone(), rc.weak);
                }
                for (k, t) in pane.tabs.iter().take(DOC_SESSION_TAB_LINES).enumerate() {
                    let mark = if k == pane.active { "● " } else { "· " };
                    let shown = format!("{}{}", mark, shorten(&t.path, 13));
                    child.painter().text(Pos2::new(tx, ty), Align2::LEFT_TOP, shown, path_font.clone(), rc.ink);
                    // 路徑顯示不下：懸停整行補完整路徑。
                    let hr = Rect::from_min_size(Pos2::new(tx, ty), Vec2::new(90.0, 11.0));
                    let hresp = child.interact(hr, egui::Id::new(("doc_session_path", *real, lab, k)), Sense::hover());
                    let _ = hresp.on_hover_text(&t.path);
                    ty += 11.0;
                }
                if pane.tabs.len() > DOC_SESSION_TAB_LINES {
                    child.painter().text(Pos2::new(tx, ty), Align2::LEFT_TOP,
                        format!("另有 {} 葉", pane.tabs.len() - DOC_SESSION_TAB_LINES),
                        path_font.clone(), rc.weak);
                }
                cx += col_w;
            }
        }
        sx += bw + gap;
    }

    if let Some(i) = load_idx { session_load(app, i); }
}

/// ribbon 會話色塊右鍵選單：載入／訂選（投影）／重新命名／刪除（進回收桶）／管理會話。
/// 與瀏覽標籤右鍵「菜單會話」、設定窗管理樹同讀一份 cfg.doc_sessions，只補「就近」入口，
/// 不新增資料源。色塊是投影（pinned && !is_group），所以下標必是cfg.doc_sessions 真實索引。
fn doc_session_tile_ctx_menu(ctx: &egui::Context, app: &mut App) {
    // 原地改名框（Windows 式，貼觸發點，無遮罩）：與設定窗那份改名框各自獨立。
    if let Some((idx, draft)) = app.doc.session_tile_ren.clone() {
        let mut txt = draft;
        let mut commit = false;
        let mut cancel = false;
        let panel = crate::ui::pinned_edit_rect(ctx, "doc_session_tile_ren", 240.0, 76.0);
        let focus_ready = crate::ui::edit_focus_ready(ctx, "doc_session_tile_ren");
        egui::Area::new(egui::Id::new("doc_session_tile_ren"))
            .order(egui::Order::Tooltip)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(panel, 8.0, Color32::from_rgb(252, 252, 252));
                ui.painter().rect_stroke(panel, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
                ui.allocate_ui_at_rect(panel.shrink(10.0), |ui| {
                    ui.label("重新命名會話");
                    let ed = ui.text_edit_singleline(&mut txt);
                    ed.request_focus();
                    if focus_ready && ui.input(|i| i.key_pressed(egui::Key::Enter)) { commit = true; }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
                    if focus_ready && ed.lost_focus() { commit = true; }
                });
            });
        // 每幀寫回草稿，否則使用者打字被下一幀舊值沖掉。
        app.doc.session_tile_ren = Some((idx, txt.clone()));
        if commit {
            let nm = txt.trim().to_string();
            if !nm.is_empty() {
                if let Some(s) = app.cfg.doc_sessions.get_mut(idx) { s.name = nm; app.mark_cfg_dirty(); }
            }
            app.doc.session_tile_ren = None;
        } else if cancel { app.doc.session_tile_ren = None; }
        return;
    }
    let Some((idx, anchor)) = app.doc.session_tile_menu else { return; };
    if idx >= app.cfg.doc_sessions.len() { app.doc.session_tile_menu = None; return; }
    let pinned = app.cfg.doc_sessions[idx].pinned;
    let labels: [&str; 5] = [
        "載入會話",
        if pinned { "取消訂選（離牆）" } else { "訂選到牆上" },
        "重新命名", "刪除會話", "管理會話",
    ];
    let mut picked: Option<usize> = None;
    let mw = 168.0f32;
    let rh = 27.0f32;
    let mh = 12.0 + labels.len() as f32 * rh;
    let screen = ctx.screen_rect();
    let mx = anchor.x.min(screen.max.x - mw - 8.0).max(screen.min.x + 8.0);
    let my = anchor.y.min(screen.max.y - mh - 8.0).max(screen.min.y + 8.0);
    let box_r = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(mw, mh));
    egui::Area::new(egui::Id::new("doc_session_tile_ctx"))
        .order(egui::Order::Tooltip)
        .fixed_pos(box_r.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(box_r, 7.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(box_r, 7.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            for (i, label) in labels.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(box_r.min.x + 4.0, box_r.min.y + 6.0 + i as f32 * rh),
                    Vec2::new(mw - 8.0, rh - 2.0));
                let resp = ui.interact(r, egui::Id::new(("doc_session_tile_row", i)), Sense::click());
                if resp.hovered() { ui.painter().rect_filled(r, 4.0, Color32::from_rgb(235, 238, 244)); }
                ui.painter().text(r.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER,
                    *label, FontId::proportional(12.0), Color32::from_rgb(40, 40, 46));
                if resp.clicked() { picked = Some(i); }
            }
        });
    let outside = ctx.input(|i| i.pointer.primary_clicked())
        && !ctx.pointer_hover_pos().map_or(false, |q| box_r.contains(q));
    if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.doc.session_tile_menu = None;
    }
    if let Some(k) = picked {
        match k {
            0 => session_load(app, idx),
            1 => {
                let v = !app.cfg.doc_sessions[idx].pinned;
                app.cfg.doc_sessions[idx].pinned = v;
                app.mark_cfg_dirty();
                app.save_cfg();
            }
            2 => {
                let nm = app.cfg.doc_sessions[idx].name.clone();
                app.doc.session_tile_ren = Some((idx, nm));
            }
            3 => {
                // 與設定窗管理樹同一口徑：刪掉的會話進回收桶（最多 5 筆），子會話提升頂層。
                let gid = app.cfg.doc_sessions[idx].id;
                let mut gone = app.cfg.doc_sessions.remove(idx);
                gone.deleted_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                gone.parent = None;
                app.cfg.doc_session_trash.insert(0, gone);
                while app.cfg.doc_session_trash.len() > 5 { app.cfg.doc_session_trash.pop(); }
                for s in app.cfg.doc_sessions.iter_mut() {
                    if s.parent == Some(gid) { s.parent = None; }
                }
                app.doc.session_open_groups.retain(|&g| g != gid);
                if app.doc.session_focus_idx == Some(idx) { app.doc.session_focus_idx = None; }
                // 訂選投影少一筆：目前子頁越界就拉回，避免空白頁。
                let pages = doc_ribbon_session_pages(app).len();
                if app.doc.session_sub >= pages { app.doc.session_sub = pages.saturating_sub(1); }
                app.mark_cfg_dirty();
                app.save_cfg();
            }
            _ => {
                app.doc.doc_set_tab = "會話".into();
                app.doc.doc_set_open = true;
            }
        }
        app.doc.session_tile_menu = None;
    }
}

/// 直排分類名：逐字往下排，只佔一條窄位，留更多橫向空間給內容。
fn doc_session_vlabel(ui: &mut Ui, x: f32, y: f32, label: &str, ink: Color32, _weak: Color32) {
    for (i, ch) in label.chars().enumerate() {
        ui.painter().text(Pos2::new(x, y + i as f32 * 11.0), Align2::LEFT_TOP,
            ch.to_string(), FontId::proportional(9.5), ink);
    }
}

/// 會話白板唯一的寫入口：右上小圖標，點一下只存 ribbon 投影（pinned），不寫菜單會話。
/// 兩卡總覽版式已按作者定案移除（見 `doc_session_color_strip`），這裡只保留這枚保存鈕。
fn doc_session_board_save(ui: &mut Ui, app: &mut App, p: &Pal, rib_rect: Rect) {
    let rc = rib_colors(p);
    let side = 18.0_f32;
    let save_r = Rect::from_min_size(
        Pos2::new(rib_rect.max.x - side - 6.0, rib_rect.min.y + 4.0), Vec2::splat(side));
    let save_resp = ui.interact(save_r, egui::Id::new("doc_session_board_save"), Sense::click())
        .on_hover_text("保存會話（只保存 ribbon 會話）");
    ui.painter().rect_filled(save_r, 4.0, if save_resp.hovered() { rc.hover } else { rc.white });
    ui.painter().rect_stroke(save_r, 4.0, Stroke::new(1.0, rc.line));
    crate::dcui::paint(ui.painter(),
        Rect::from_center_size(save_r.center(), Vec2::splat(13.0)),
        crate::dcui::Icon::Save, rc.ink, false);
    if save_resp.clicked() {
        let name = doc_session_auto_name(app);
        session_pin_current(app, &name);
    }
}

/// 相容殼：舊的兩卡總覽入口已移除，保留函式名避免其他呼叫點失效。
/// 刻意不繪製任何內容——實際繪製由會話主標籤分支直接呼叫
/// doc_session_board_save／doc_session_color_strip；若誤呼叫本殼不會重畫兩套。
#[allow(dead_code)]
fn doc_session_board(_ui: &mut Ui, _app: &mut App, _p: &Pal, _rib_rect: Rect) {}

// ---------------------------------------------------------------------------
// 會話面板（融合 Double Commander session + Pulse Workspace）
// ---------------------------------------------------------------------------

/// 相容殼：管理會話已整合進設定窗（見 doc_settings_window 的「會話 · 管理」葉），此處不再繪獨立浮窗。
#[allow(dead_code)]
fn doc_session_panel(_ctx: &egui::Context, app: &mut App, _p: &Pal) {
    if app.doc.session_open {
        app.doc.session_open = false;
        app.doc.doc_set_tab = "會話".into();
        app.doc.doc_set_open = true;
    }
}

// ---------------------------------------------------------------------------
// asset-console 融合：重複檔面板 + 操作歷史面板
// ---------------------------------------------------------------------------

/// 重複檔面板：列出取樣指紋相同的檔案群組；展開後可「保留第一個，其餘進回收桶」。
/// 只處理目前可見清單掃出來的結果；刪除走 docops::dedupe_keep_first（SHFileOperation，
/// FOF_ALLOWUNDO），永不直接 rm。
fn doc_dup_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.dup_open { return; }
    let screen = ctx.screen_rect();
    let w = 680.0f32.min(screen.width() - 40.0).max(440.0);
    let h = 460.0f32.min(screen.height() - 60.0).max(320.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut dedupe_idx: Option<usize> = None;

    egui::Area::new(egui::Id::new("doc_dup_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                "重複檔案（asset-console 取樣指紋）", FontId::proportional(13.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_dup_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(full.min.x + 12.0, full.min.y + 38.0), Vec2::new(w - 24.0, 24.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.label(egui::RichText::new(format!("{} 組 · 指紋＝附檔名＋大小＋頭尾 256KB 的 SHA-256",
                    app.doc.dup_groups.len())).size(10.5).color(p.weak));
                if ui.button("重新掃描").clicked() { dc_scan_duplicates(app); }
            });

            let body = Rect::from_min_max(Pos2::new(full.min.x + 12.0, full.min.y + 68.0),
                Pos2::new(full.max.x - 12.0, full.max.y - 12.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(body.width() - 6.0);
                egui::ScrollArea::vertical().id_salt("doc_dup_list").max_height(body.height()).show(ui, |ui| {
                    if app.doc.dup_groups.is_empty() {
                        ui.add_space(28.0);
                        ui.label(egui::RichText::new("目前清單中沒有重複檔（按重新掃描或 Ctrl+Shift+D）")
                            .size(11.0).color(p.weak));
                    }
                    for (gi, g) in app.doc.dup_groups.iter().enumerate() {
                        let open = app.doc.dup_expanded == Some(gi);
                        let head = format!("▌ {} 個相同檔 · {} · {}", g.files.len(),
                            docbook::fmt_size(g.files.first().map(|f| f.size).unwrap_or(0)),
                            &g.fingerprint[..g.fingerprint.len().min(12)]);
                        if ui.button(&head).clicked() {
                            app.doc.dup_expanded = if open { None } else { Some(gi) };
                        }
                        if open {
                            ui.indent("doc_dup_indent", |ui| {
                                for f in &g.files {
                                    ui.label(egui::RichText::new(&f.name).size(11.0).strong().color(p.text));
                                    ui.label(egui::RichText::new(&f.path).size(9.5).color(p.weak));
                                }
                                if ui.button("保留第一個，其餘移到資源回收桶").clicked() {
                                    dedupe_idx = Some(gi);
                                }
                            });
                        }
                    }
                });
            });
        });
    if let Some(gi) = dedupe_idx {
        if let Some(g) = app.doc.dup_groups.get(gi).cloned() {
            let victims = g.files.iter().skip(1).map(|f| PathBuf::from(&f.path)).collect::<Vec<_>>();
            match crate::docops::delete_to_trash(&victims) {
                Ok(()) => {
                    app.doc.msg = Some((format!("已將 {} 個重複檔移到資源回收桶", victims.len()), app.tick as f64));
                    app.doc.dup_groups.remove(gi);
                    app.doc.dup_expanded = None;
                    let _now = app.tick as f64;
                    doc_scan_async(app);
                }
                Err(e) => app.doc.msg = Some((format!("去重失敗：{}", e), app.tick as f64)),
            }
        }
    }
    if close { app.doc.dup_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_dup_win")));
}

/// 操作歷史面板（asset-console operation history 的唯讀版）：
/// 顯示最近的撤銷／重做堆疊，點「復原至上一步」等價 Ctrl+Z；不搬檔、不另存歷史檔。
fn doc_history_panel(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.hist_open { return; }
    let screen = ctx.screen_rect();
    let w = 520.0f32.min(screen.width() - 40.0).max(360.0);
    let h = 400.0f32.min(screen.height() - 60.0).max(300.0);
    let pos = Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);
    let mut close = false;
    let mut undo = false;

    egui::Area::new(egui::Id::new("doc_hist_win"))
        .order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            ui.set_width(w); ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 32.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 13.0, hb.center().y), Align2::LEFT_CENTER,
                format!("操作歷史（最近 {} 筆）", app.doc.undo.len()), FontId::proportional(13.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 29.0, hb.center().y - 10.0), Vec2::new(20.0, 20.0));
            if ui.interact(xr, egui::Id::new("doc_hist_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(full.min.x + 12.0, full.min.y + 38.0), Vec2::new(w - 24.0, 24.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                if ui.button("↑ 復原上一步（Ctrl+Z）").clicked() { undo = true; }
                ui.label(egui::RichText::new(format!("可重做 {} 筆", app.doc.redo.len())).size(10.5).color(p.weak));
            });

            let body = Rect::from_min_max(Pos2::new(full.min.x + 12.0, full.min.y + 68.0),
                Pos2::new(full.max.x - 12.0, full.max.y - 12.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_width(body.width() - 6.0);
                egui::ScrollArea::vertical().id_salt("doc_hist_list").max_height(body.height()).show(ui, |ui| {
                    if app.doc.undo.is_empty() {
                        ui.add_space(28.0);
                        ui.label(egui::RichText::new("尚無操作紀錄").size(11.0).color(p.weak));
                    }
                    // 越新的在越上面（undo 棧尾是最近一筆）。
                    for (i, op) in app.doc.undo.iter().rev().enumerate() {
                        let n = app.doc.undo.len() - i;
                        ui.label(egui::RichText::new(format!("{:>2}. {}", n, op.label))
                            .size(11.0).strong().color(p.text));
                        ui.label(egui::RichText::new(format!("    {} 個動作{}", op.pairs.len(),
                            if op.is_copy { "（複製）" } else { "" })).size(9.5).color(p.weak));
                    }
                });
            });
        });
    if undo { doc_undo_redo(app, false); }
    if close { app.doc.hist_open = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_hist_win")));
}

// ---------------------------------------------------------------------------
// Ctrl+F 喚起的關鍵字搜尋浮層（只屬文件模式，不常駐功能區；地址欄放大鏡已移除）
// ---------------------------------------------------------------------------

/// 由 Ctrl+F 喚起；Esc 先收此浮層，不會直接退出文件模式。
fn doc_search_popup(ctx: &egui::Context, app: &mut App, p: &Pal) {
    if !app.doc.open || !app.doc.search_open { return; }
    let screen = ctx.screen_rect();
    let w = 300.0f32.min(screen.width() - 24.0).max(240.0);
    let h = 94.0f32;
    let anchor = app.doc.search_anchor.unwrap_or((screen.min.x + 24.0, screen.min.y + 68.0));
    let x = anchor.0.clamp(screen.min.x + 12.0, screen.max.x - w - 12.0);
    let y = anchor.1.clamp(screen.min.y + 12.0, screen.max.y - h - 12.0);
    let pos = Pos2::new(x, y);
    let matches = doc_filtered(app).len();
    let mut close = false;
    let mut clear = false;

    egui::Area::new(egui::Id::new("doc_search_pop"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            ui.set_width(w);
            ui.set_height(h);
            let full = Rect::from_min_size(ui.min_rect().min, Vec2::new(w, h));
            ui.painter().rect_filled(full, 8.0, Color32::from_rgb(252, 252, 252));
            ui.painter().rect_stroke(full, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 198, 198)));
            let hb = Rect::from_min_size(full.min, Vec2::new(w, 28.0));
            ui.painter().rect_filled(hb, 8.0, Color32::from_rgb(245, 246, 248));
            ui.painter().text(Pos2::new(hb.min.x + 12.0, hb.center().y), Align2::LEFT_CENTER,
                "關鍵字搜尋", FontId::proportional(12.0), p.text);
            let xr = Rect::from_min_size(Pos2::new(hb.max.x - 27.0, hb.center().y - 9.0), Vec2::new(18.0, 18.0));
            if ui.interact(xr, egui::Id::new("doc_search_close"), Sense::click()).clicked() { close = true; }
            let xc = xr.center();
            ui.painter().line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.2_f32, p.text));
            ui.painter().line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.2_f32, p.text));

            let tr = Rect::from_min_size(Pos2::new(full.min.x + 12.0, full.min.y + 34.0), Vec2::new(w - 24.0, 26.0));
            ui.allocate_ui_at_rect(tr, |ui| {
                let resp = ui.add_sized(Vec2::new(w - 24.0, 24.0),
                    egui::TextEdit::singleline(&mut app.doc.search).hint_text("檔名／副檔名／拼音"));
                if app.doc.search_focus {
                    resp.request_focus();
                    app.doc.search_focus = false;
                }
            });

            let fr = Rect::from_min_size(Pos2::new(full.min.x + 12.0, full.min.y + 64.0), Vec2::new(w - 24.0, 22.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(fr)
                .layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                if ui.small_button("清除").clicked() { clear = true; }
                ui.label(RichText::new(format!("符合 {} 項 · Esc 收起", matches))
                    .size(10.0).color(p.weak));
            });
        });
    if clear { app.doc.search.clear(); }
    if close { app.doc.search_open = false; app.doc.search_focus = false; }
    ctx.move_to_top(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("doc_search_pop")));
}
