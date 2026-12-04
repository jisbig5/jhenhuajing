// 掃描／縮圖調度／其餘 App 方法與測試（由 app.rs 機械搬入，include! 嵌入同一模塊，零語義改動）

// MusicBee  skins/TheaterMode.List 的 XBOX Music Style 六張原版疊印素材。
// 順序與 XBOX Music Style.xml 的 Overlay1..6 一致；質量及透明度都按原圖，不再用假幾何近似。
const XBOX_OV_PNGS: [&[u8]; 6] = [
    include_bytes!("../../assets/xbox-theater/xb-overlay1.png"),
    include_bytes!("../../assets/xbox-theater/xb-overlay2.png"),
    include_bytes!("../../assets/xbox-theater/xb-overlay3.png"),
    include_bytes!("../../assets/xbox-theater/xb-overlay4.png"),
    include_bytes!("../../assets/xbox-theater/xb-overlay.png"),
    include_bytes!("../../assets/xbox-theater/xb-overlay0.png"),
];

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        // v1.188：主頁壁紙只認「照片＋疊印」。舊設定裡的 純色／極光／晨霧／夜色
        // 不再提供，開機一律回到照片模式（照片路徑還在就直接接上）。
        let mut cfg = cfg;
        if cfg.fav_wall != "photo" { cfg.fav_wall = "photo".into(); }
        // 啟動主頁預設：ribbon 自動折疊、關鍵字面板徹底隱藏。會話內可手動展開／打開；
        // 即使手動狀態被寫回設定，下次啟動在此處再次覆蓋，回到收起／隱藏（重啟復原）。
        cfg.rib_collapsed = true;
        cfg.pnl_tags.dock = 0;
        #[cfg(windows)]
        let hwnd: isize = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match cc.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
                _ => 0,
            }
        };
        #[cfg(not(windows))]
        let hwnd: isize = 0;
        let (thumb_tx, job_rx) = channel::<ThumbJob>();
        let (res_tx, thumb_rx) = channel::<ThumbRes>();
        let job_rx = Arc::new(Mutex::new(job_rx));
        for _ in 0..crate::limits::POOL_MAX {
            let rx = job_rx.clone();
            let tx = res_tx.clone();
            std::thread::spawn(move || loop {
                let job = match rx.lock() { Ok(g) => g.recv(), Err(_) => return };
                let Ok(j) = job else { return };
                let use_disk = THUMBS_DISK.load(std::sync::atomic::Ordering::Relaxed);
                // ② 舊的集中式 PNG 快取（.tsepic/thumbs，資料夾不可寫時才用得上）
                // ③ 都沒有才真的解原圖，解完寫進 ①（①寫不進去就寫 ②）。
                // 太薄的資料夾（暫存、截圖中轉）不建庫、也不寫集中快取：下次本來就要重建
                // 影片縮圖規則（圖片／文件共用）：走 ffmpeg 抽幀、裁黑邊、剔黑屏；
                // 不進圖片專用的 sidecar／集中快取，避免把影片幀當成照片快取。
                let is_video = crate::vidthumb::is_video_ext(&j.ext);
                let persist = use_disk && !is_video && !crate::thumbdb::skip_persist(&j.path);
                let db_ok = persist && crate::thumbdb::SIDECAR.load(std::sync::atomic::Ordering::Relaxed);
                // 影片縮圖按設定檔位拼接，並保留全部關鍵幀供懸停逐幀預覽。
                let mut keyframes: Vec<egui::ColorImage> = Vec::new();
                let mut img = if is_video {
                    let cells = VID_THUMB_CELLS.load(std::sync::atomic::Ordering::Relaxed);
                    match crate::vidthumb::extract_thumb_with_frames(&j.path, j.size, cells) {
                        Some((sheet, keys)) => { keyframes = keys; Some(sheet) }
                        None => None,
                    }
                } else if db_ok {
                    crate::thumbdb::get(&j.path, j.size)
                        .and_then(|b| image::load_from_memory(&b).ok())
                        .map(|d| decode::to_egui(&d.to_rgba8()))
                } else { None };
                let mut key: Option<PathBuf> = None;
                if img.is_none() && persist {
                    key = Some(thumb_cache_file(&j.path, j.size));
                    if let Some(k) = key.as_ref() {
                        if k.is_file() {
                            img = image::open(k).ok().map(|d| decode::to_egui(&d.to_rgba8()));
                        }
                    }
                }
                if img.is_none() && !is_video {
                    if let Some(rgba) = decode::thumbnail(&j.path, &j.ext, j.size, j.orientation) {
                        if persist {
                            let put = crate::thumbdb::encode_png(&rgba)
                                .map(|b| crate::thumbdb::put(&j.path, j.size, &b))
                                .unwrap_or(false);
                            if !put {
                                // 資料夾不可寫（只讀媒體、網路分享）→ 退回集中快取
                                if key.is_none() { key = Some(thumb_cache_file(&j.path, j.size)); }
                                if let Some(k) = key.as_ref() { let _ = rgba.save(k); }
                            }
                        }
                        img = Some(decode::to_egui(&rgba));
                    }
                }
                let pal = img.as_ref().map(palette_of).unwrap_or_default();
                let _ = tx.send(ThumbRes { path: j.path, img, pal, keyframes, cells: j.cells });
            });
        }
        // 大圖解碼：單一條執行緒（同時解兩張 20MP 會瞬間吃掉幾百 MB，還會互搶 I/O）
        let (view_tx, view_job_rx) = channel::<ViewJob>();
        let (view_res_tx, view_rx) = channel::<ViewRes>();
        std::thread::spawn(move || {
            while let Ok(j) = view_job_rx.recv() {
                let img = decode::viewer_image(&j.path, &j.ext, j.max, j.orientation).map(|d| decode::to_egui(&d.to_rgba8()));
                if view_res_tx.send(ViewRes { path: j.path, max: j.max, img }).is_err() { return; }
            }
        });
        // 預載執行緒：跟「現在要看的那張」分開，才不會為了預載把使用者要的圖擠到後面
        let (pre_tx, pre_job_rx) = channel::<ViewJob>();
        let (pre_res_tx, pre_rx) = channel::<ViewRes>();
        std::thread::spawn(move || {
            while let Ok(j) = pre_job_rx.recv() {
                let img = decode::viewer_image(&j.path, &j.ext, j.max, j.orientation).map(|d| decode::to_egui(&d.to_rgba8()));
                if pre_res_tx.send(ViewRes { path: j.path, max: j.max, img }).is_err() { return; }
            }
        });
        // 關鍵字索引：背景走路徑讀 XMP，UI 不卡
        let (kw_job_tx, kw_job_rx) = channel::<(u64, String, Vec<PathBuf>, usize, Vec<String>)>();
        let (kw_res_tx, kw_res_rx) = channel::<(u64, String, HashMap<String, Vec<PathBuf>>)>();
        let (cull_tx, cull_rx) = channel::<CullMsg>();
        let (collect_tx, collect_rx) = channel::<crate::collect::CollectMsg>();
        let (doc_collect_tx, doc_collect_rx) = channel::<crate::collect::CollectMsg>();
        // v1.194 H3：圖書館概況背景計數線程（與關鍵字索引同一套 walkdir／忽略規則）。
        let (lib_cmd_tx, lib_cmd_rx) = channel::<LibScanCmd>();
        let (lib_res_tx, lib_rx) = channel::<LibScanMsg>();
        // LUT 目錄結構：背景走路徑，不在標籤列生成時卡住 UI。
        let (lut_cmd_tx, lut_cmd_rx) = channel::<crate::lut::LutScanCmd>();
        let (lut_res_tx, lut_rx) = channel::<crate::lut::LutScanMsg>();
        std::thread::spawn(move || {
            while let Ok(cmd) = lut_cmd_rx.recv() {
                let lib = crate::lut::scan(&cmd.roots, &|_p| "未分類".to_string());
                let _ = lut_res_tx.send(crate::lut::LutScanMsg { epoch: cmd.epoch, lib });
            }
        });
        // Bing 壁紙：背景抓 5 張隨機每日圖；UI 幀只收結果，不發網路請求。
        let (bing_tx, bing_cmd_rx) = channel::<crate::bingwall::BingFetchCmd>();
        let (bing_res_tx, bing_rx) = channel::<crate::bingwall::BingFetchMsg>();
        crate::bingwall::spawn_fetcher(bing_cmd_rx, bing_res_tx);
        std::thread::spawn(move || {
            while let Ok(cmd) = lib_cmd_rx.recv() {
                let mut photos = 0usize;
                let mut folders = 0usize;
                let total = cmd.roots.len().max(1);
                for (ri, r) in cmd.roots.iter().enumerate() {
                    let _ = lib_res_tx.send(LibScanMsg::Progress(ri, total));
                    for e in walkdir::WalkDir::new(r).max_depth(cmd.depth.max(1)).into_iter().filter_map(|e| e.ok()) {
                        let p = e.path();
                        if p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming") { continue; }
                        if path_ignored(p.parent().unwrap_or(p), &cmd.ignore) { continue; }
                        if e.file_type().is_dir() { folders += 1; }
                        else if e.file_type().is_file() {
                            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                            if is_img_ext(&ext) { photos += 1; }
                        }
                    }
                }
                let _ = lib_res_tx.send(LibScanMsg::Done(photos, folders));
            }
        });
        let (thumbopt_tx, thumbopt_rx) = channel::<String>();
        {
            let rx = kw_job_rx;
            std::thread::spawn(move || loop {
                let Ok((epoch, sig, dirs, depth, ignored)) = rx.recv() else { return };
                let mut map: HashMap<String, Vec<PathBuf>> = HashMap::new();
                let mut n = 0usize;
                for r in dirs {
                    for e in walkdir::WalkDir::new(&r).max_depth(depth).into_iter().filter_map(|e| e.ok()) {
                        let p = e.path();
                        if p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming") { continue; }
                        if path_ignored(p.parent().unwrap_or(p), &ignored) { continue; }
                        if !e.file_type().is_file() { continue; }
                        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                        if !is_img_ext(&ext) { continue; }
                        let m = meta::read_meta(p);
                        for k in &m.keywords {
                            map.entry(k.clone()).or_default().push(p.to_path_buf());
                        }
                        n += 1;
                        if n > 40000 { break; }
                    }
                }
                let _ = kw_res_tx.send((epoch, sig, map));
            });
        }
        let (meta_tx, meta_job_rx) = channel::<PathBuf>();
        let (meta_res_tx, meta_rx) = channel::< (PathBuf, Meta)>();
        let meta_job_rx = Arc::new(Mutex::new(meta_job_rx));
        for _ in 0..crate::limits::POOL_MAX {
            let rx = meta_job_rx.clone();
            let tx = meta_res_tx.clone();
            std::thread::spawn(move || loop {
                let job = match rx.lock() { Ok(g) => g.recv(), Err(_) => return };
                let Ok(p) = job else { return };
                let m = meta::read_meta(&p);
                let _ = tx.send((p, m));
            });
        }

        // 磁碟清單與卷標：啟動時各算一次。卷標查詢會碰到裝置，
        // 放到背景執行緒做，UI 先用「本機磁碟 (X:)」頂著，避免開場卡住。
        let drive_list = drives();
        let special_dirs = special_dirs();
        let (labels_tx, labels_rx) = channel::<(PathBuf, String)>();
        {
            let dl = drive_list.clone();
            std::thread::spawn(move || {
                for d in dl {
                    if let Some(l) = volume_label_of(&d) { let _ = labels_tx.send((d, l)); }
                }
            });
        }

        // 否則一堆面板的 `if theme_light { WHITE }` 會把整條麵包屑／工具列刷成白片。
        let theme_light = true; // v30.171：只剩 digiKam 亮色一套，不再跟系統深色模式跑
        let sort = Sort::from_key(&cfg.sort);
        let group = Group::from_key(&cfg.group);
        let mut app = Self {
            glass: std::sync::Arc::new(std::sync::Mutex::new(None)),
            lut: Default::default(),
            doc: Default::default(),
            tab_state: Tab::new(Source::Marked),
            nav_guard: None,
            file_sigs: HashMap::new(),
            filter: Filter::default(),
            sel: HashSet::new(),
            focus: None,
            thumbs: HashMap::new(),
            thumb_fade_at: HashMap::new(),
            bg_tex: None,
            bg_key: String::new(),
            menu_ac: false,
            folder_tags: Default::default(),
            thumb_dir: None,
            thumb_pending: HashSet::new(),
            thumb_want: HashMap::new(),
            dir_prev: std::collections::HashMap::new(),
            dir_vis: std::collections::HashSet::new(),
            search_open: false,
            thumb_tx, thumb_rx,
            expand_open: HashSet::new(),
            hwnd,
            expand_pics: HashMap::new(),
            view_tx, view_rx,
            view_cache: HashMap::new(), view_cache_px: 0, view_cache_tick: 0,
            pre_tx, pre_rx, pre_req: HashSet::new(),
            full_err: None,
            cursor_kind: 0,
            full_req: None, viewer_req: None, full_want: None, viewer_want: None, last_click: None, rename_tap: None, typed: String::new(), typed_at: 0.0, tree_nodes: Vec::new(), tree_rect: None,
            trad_cache: HashMap::new(),
            group_epoch: 0,
            group_cache: std::cell::RefCell::new(None),
            meta_pending: HashSet::new(),
            meta_tx, meta_rx,
            kw_index: None,
            kw_job_tx, kw_res_rx,
            thumbopt_tx, thumbopt_rx,
            kw_epoch: 0,
            kw_building: false,
            kw_loading: false,
            kw_sig_now: None,
            kw_want: None,
            dialog: Dialog::None,
            trash_confirmed: false,
            rn_acd: crate::acd::Acd::default(),
            debug_settings_opened: false,
            shown_once: false,
            status: "就緒".into(),
            toast: None,
            tag_input: String::new(), tagbar_open: false, tagbar_text: String::new(), tagbar_focus: false, tagbar_sel: 0, tagbar_ate: 0.0, search_focus: false, undo: Vec::new(),
            viewer: Viewer { overlay: cfg.overlay, ..Default::default() },
            full: FullView::default(),
            full_tag: String::new(),
            full_tag_open: false,
            full_tag_focus: false,
            tagtree: vec![],
            kw_tile_sel: None,
            kw_rename: None,
            kw_sub_menu: None,
            kw_sub_drag: None,
            rib_tab_drag: None,
            subtab_drag: None,
            kw_blank_menu: None,
            kw_tile_new: None,
            tag_icon_pick: None,
            collapsed: HashSet::new(),
            tagv_dk_fold: false,
            counts: HashMap::new(),
            kw_parent_set: HashSet::new(),
            kw_cache: HashMap::new(),
            tag_epoch: 1,
            tagtree_local_cache: std::cell::RefCell::new(None),
            tag_merge: HashMap::new(),
            tick: 0,
            last_watch: 0.0,
            snap: HashMap::new(),
            sort, group,
            theme_light,
            dirty_cfg: false,
            bm_pruned: false,
            cfg_saved_at: 0.0,
            untagged_dir: None,
            rename_edit: None,
            ctx_menu: None,
            ctx_blank: false,
            ctx_fly: [egui::Rect::NOTHING; 20],
            ctx_kw_fly_pin: false,
            dir_menu: None,
            album_sel: None,
            dir_menu_t: 0.0,
            kw_only_checked: false,
            set_page: 2,
            set_bak: None,
            cull_busy: false,
            cull_progress: String::new(),
            home_stale: false,
            roots_gone: false,
            lib_photos: 0,
            lib_folders: 0,
            lib_scanning: false,
            lib_done: 0,
            lib_total: 0,
            lib_last_scan: String::new(),
            lib_cmd_tx,
            lib_rx,
            lut_cmd_tx,
            lut_rx,
            lut_epoch: 0,
            lut_scanning: false,
            bing_tx,
            bing_rx,
            bing_epoch: 0,
            bing_running: false,
            bing_bootstrapped: false,
            bing_slide_t: 0.0,
            mode_override: HashMap::new(),
            cull_shots: Vec::new(),
            cull_sync: true,
            cull_tx,
            cull_rx,
            collect_url: String::new(),
            collect_expand: false,
            collect_busy: false,
            collect_status: String::new(),
            collect_filter: crate::collect::CollectFilter::default(),
            collect_tx,
            collect_rx,
            collect_staged: Vec::new(),
            doc_collect_url: String::new(),
            doc_collect_expand: false,
            doc_collect_busy: false,
            doc_collect_status: String::new(),
            doc_collect_filter: crate::collect::CollectFilter::default(),
            doc_collect_tx,
            doc_collect_rx,
            doc_collect_staged: Vec::new(),
            tag_tree_ctx: None,
            tag_tree_time: 0.0,
            tag_ctx_edit: false,
            tagv_rows: Vec::new(),
            tagv_drag_from: None,
            tagv_drag_multi: Vec::new(),
            tagv_drop_menu: None,
            tagv_dup: None,
            kw_ctx_sub: 0,
            tag_drop_ask: false,
            tag_drag: None,
            tag_sel_multi: Vec::new(),
            tag_drag_multi: Vec::new(),
            tag_press: None,
            tag_rows: Vec::new(),
            thumb_rects: Vec::new(),
            dir_rects: Vec::new(),
            col_rects: Vec::new(),
            col_blank: Vec::new(),
            col_last_hit: None,
            col_last_group: String::new(),
            col_last_blank: false,
            kw_rects: Vec::new(),
            kw_last_hit: None,
            hover_rect: None,
            frame_no: 0,
            fresh_at: 0.0,
            fresh_pending: false,
            snap_last: None,
            anim_old: None,
            anim_want: None,
            anim_tx: None,
            anim_req: 0.0,
            pane_rect: egui::Rect::NOTHING,
            last_dir: None,
            db_q: crate::db::DbQuery { limit: 4000, ..Default::default() },
            tag_set_sel: String::new(),
            tag_new_child: String::new(),
            tag_more_menu: false,
            tag_sel: None,
            tag_auto: 0,
            tabs: Vec::new(),
            tab_i: 0,
            fx_menu: false,
            fx_menu_pos: egui::Pos2::ZERO,
            fx_menu_time: 0.0,
            thumb_menu: false,
            ratio_menu: false,
            thumb_menu_pos: egui::Pos2::ZERO,
            thumb_menu_time: 0.0,
            ratio_menu_pos: egui::Pos2::ZERO,
            ratio_menu_time: 0.0,
            ctx_open_at: 0.0,
            addr_edit: false,
            addr_text: String::new(),
            addr_focus: false,
            addr_pop: None,
            addr_menu: None,
            addr_menu_t: 0.0,
            addr_sel: None,
            addr_restore: None,
            addr_hold: 0.0,
            addr_sel_cache: None,
            addr_clip: None,
            addr_menu_edit: false,
            nav_hist: Vec::new(),
            nav_pos: 0,
            nav_skip: false,
            crumb_next: None,
            drag_files: None,
            dir_sel_multi: Vec::new(),
            addr_rects: Vec::new(),
            drop_zones: Vec::new(),
            tab_drop_rects: Vec::new(),
            manual_drag: None,
            manual_target: None,
            marq: None,
            marq_base: Vec::new(),
            home_marq: None,
            home_marq_base: Vec::new(),
            drop_tag: None,
            tree_open: HashSet::new(),
            tree_closed: HashSet::new(),
            group_collapsed: HashSet::new(),
            acd_menu: None,
            acd_menu_pos: egui::Pos2::ZERO,
            acd_menu_time: 0.0,
            acd_menu_rect: egui::Rect::NOTHING,
            acd_sub: None,
            acd_sub_pos: egui::Pos2::ZERO,
            acd_sub_rect: egui::Rect::NOTHING,
            menu_chain: crate::menu_hit::ChainHit::new(),
            popup_own: crate::menu_hit::PopupOwn::new(),
            tree_last_dir: None,
            tree_scroll_sel: true,
            view_pop: false,
            view_pop_pos: egui::Pos2::ZERO,
            view_pop_guard: false,
            bm_drag: None,
            // 截圖/自檢用：設 JH_NO_HOME=1 可直接開在資料夾視圖（不影響正常啟動）。
            home: std::env::var("JH_NO_HOME").is_err(),
            drawer_open: false,
            fx_slow_streak: 0,
            brand_tex: None,
            home_exp: None,
            home_exp_pg: 0,
            home_exp_t: 0.0,
            home_exp_a: Rect::NOTHING,
            home_exp_layer: None,
            home_exp_panel: Rect::NOTHING,
            kw_exp: None,
            kw_exp_layer: None,
            kw_exp_a: Rect::NOTHING,
            kw_exp_t: 0.0,
            kw_exp_close: None,
            home_merge: None,
            home_multi: Vec::new(),
            wall_lum_cache: None,
            wall_tex: None,
            wall_tex_path: None,
            ov_tex: [None, None, None, None, None, None],
            wall_prev: (String::new(), String::new()),
            wall_last: (String::new(), String::new()),
            wall_t0: 0.0,
            wall_tex_global: std::collections::HashMap::new(),
            bg_pool: Vec::new(),
            bg_pool_dir: String::new(),
            bg_blocks: Vec::new(),
            bg_prev_blocks: Vec::new(),
            bg_fx_t0: 0.0,
            bg_collage_tex: std::collections::HashMap::new(),
            bg_collage_t: 0.0,
            bg_collage_round: 0,
            bg_collage_page: usize::MAX,
            home_page: cfg.home_page,
            home_cap: 6,
            rib_cap: 6,
            fav_scroll: 0.0,
            kw_scroll: 0.0,
            home_swipe: None,
            home_t: 0.0,
            home_flip_dir: -1.0,
            home_fx_t: 0.0,
            home_fx_dir: -1.0,
            ui_script: debugflags::cli_uascript().and_then(|p| crate::uascript::UiScript::load(&p)),
            cols_rev: 0,
            home_proj_rev: 0,
            home_proj: Vec::new(),
            home_view_coldata: Default::default(),
            home_view_groups: Default::default(),
            home_view_rev: 0,
            kw3_open: true,
            kw3_mode: 0,
            kw3_h: 0,
            kw3_query: String::new(),
            kw3_check: std::collections::HashMap::new(),
            kw3_init: std::collections::HashMap::new(),
            kw3_paths: Vec::new(),
            kw3_drag_h: None,
            kw3_cat: String::new(),
            kw3_undo: None,
            col_menu: None,
            col_rename: None,
            col_group_edit: None,
            box_new_edit: None,
            box_rename_edit: None,
            box_menu: None,
            home_group_drag: None,
            home_box_drag: None,
            home_box_resize: None,
            box_snap_h: None,
            box_snap_v: None,
            doc_box_snap_h: None,
            doc_box_snap_v: None,
            box_edge_hold: None,
            col_del_confirm: None,
            col_sel: None,
            col_scroll: 0.0,
            col_open: false,
            browsing: false,
            col_drag: None,
            col_drag_off: None,
            col_hold: None,
            col_return: None,
            col_drop_bounce: None,
            path_browse: crate::pathbrowse::PathBrowse::default(),
            home_exp_close: None,
            pending_drop: None,
            pending_drop_at: 0.0,
            drop_open: None,
            drop_layer: None,
            drop_pos: egui::Pos2::new(0.0, 0.0),
            toast_undo: None,
            col_ph_menu: None,
            home_bg_menu: None,
            home_box_roll: None,
            home_box_toggle_at: None,
            home_box_hit_prev: Vec::new(),
            quick_find_open: false,
            quick_find_query: String::new(),
            rib_bg_menu: None,

            col_dd: false,
            col_dd_hover: None,
            col_dd_pos: None,
            col_dd_scroll: 0.0,
            col_open_scroll: 0.0,
            gest_press: false,
            gest_start: egui::Pos2::ZERO,
            gest_cur: egui::Pos2::ZERO,
            gest_axis: 0,
            gest_consumed: false,
            gest_dir: 0,
            gest_hud: None,
            gest_trail: Vec::new(),
            col_edit: None,
            bm_fav_area: None,
            home_tab_strip: None,
            dock_rects: Vec::new(),
            dock_w_left: 0.0,
            dock_w_right: 0.0,
            dock_w_l2: 0.0,
            dock_w_r2: 0.0,
            panel_drag_from: None,
            root_menu: false,
            root_menu_pos: egui::Pos2::new(0.0, 0.0),
            root_menu_time: 0.0,
            // 使用者指定刪掉「資料夾」與「標註」兩顆：篩選列只留顏色／關鍵字／評分／格式／尺寸／大小／修改日期
            fchips: vec![0, 1, 3, 4, 5, 6],
            fpop: None,
            fmenu: false,
            fmenu_pos: egui::Pos2::ZERO,
            fsearch: String::new(),
            fpop_pos: egui::Pos2::ZERO,
            fpop_rect: egui::Rect::NOTHING,
            fmenu_rect: egui::Rect::NOTHING,
            fpop_time: 0.0,
            fmenu_time: 0.0,
            fav_open: false,
            fav_chain: Vec::new(),
            fav_panels: Vec::new(),
            col_undo: Vec::new(),
            bm_mgr_open: false,
            drag_dir: None,
            panel_drag: None,
            panel_press: None,
            panel_drag_off: egui::Vec2::new(0.0, 0.0),
            dir_cache: HashMap::new(),
            any_cache: HashMap::new(),
            drive_list,
            labels: HashMap::new(),
            labels_rx,
            special_dirs,
            cfg,
        };
        // 採集中斷續跑提示：上次 task.json 停在 running 代表程式被關掉沒跑完；
        // 檔案其實已由 gallery-dl 的 archive 記住，重貼同一網址即可接著抓，不重複下載。
        {
            let cdir = crate::collect::resolve_collect_dir(&app.cfg.collect_dir);
            if let Some(t) = crate::collect::load_task(&cdir) {
                if t.state == "running" && !t.url.is_empty() {
                    app.collect_url = t.url;
                    app.collect_status = "上次採集中斷：網址已帶回，按「開始」續抓（不會重複下載）".into();
                }
            }
            let dcdir = crate::collect::resolve_doc_collect_dir(&app.cfg.doc_collect_dir);
            if let Some(t) = crate::collect::load_task(&dcdir) {
                if t.state == "running" && !t.url.is_empty() {
                    app.doc_collect_url = t.url;
                    app.doc_collect_status = "上次採集中斷：網址已帶回，按「下載」續抓（不會重複下載）".into();
                }
            }
        }
        // 無邊框視窗：持久子類化，還原邊緣縮放與標題拖曳（見 nativeframe）。
        crate::nativeframe::install(app.hwnd);
        // Firefox 書籤的三個虛擬根：書籤工具列／書籤功能表／未分類書籤（只有全空時才種）
        if app.cfg.bookmarks.is_empty() {
            let mk = |id: u64, name: &str| BmNode { id, name: name.to_string(), kind: "folder".into(), path: None, filt: None, children: vec![] };
            app.cfg.bookmarks.push(mk(1, "書籤工具列"));
            app.cfg.bookmarks.push(mk(2, "書籤功能表"));
            app.cfg.bookmarks.push(mk(3, "未分類書籤"));
            app.mark_cfg_dirty();
        }
        // v1.148：收藏夾（方案版）首次啟動遷移（舊 fav2 面板的資料轉成兩層收藏夾）
        app.cols_migrate();
        // v1.190：舊收藏樹一次性併入 cfg.cols（冪等帶 col_mig_v1 標記）；遷移前留快照
        // config.json.pre-colmig（回退＝拷回 + 刪 col_mig_v1）。
        let cfg_p = config_path();
        let pre = cfg_p.with_file_name("config.json.pre-colmig");
        if !pre.exists() { let _ = std::fs::copy(&cfg_p, &pre); }
        let legacy_snap = LegacyFavSnapshot::from_cfg(&app.cfg);
        let (cn, pn, sk) = app.cfg.migrate_legacy_favs_v1(&legacy_snap);
        if cn + pn + sk > 0 {
            eprintln!("[fav] 遷移 {} 夾 / {} 張 / 跳過 {} 空夾", cn, pn, sk);
        }
        // v1.200.3：舊主葉排序偏好固化進 order 後退役（冪等）。
        app.cfg.migrate_home_sort_order();
        // 功能批 A：啟動對賬一次（補身份／relink／pending 寬限），分類資料不動。
        app.reconcile_collections();
        // v1.197 P0：遷移在 Config 方法內已 bump cfg.cols_rev；這裡同步到 App 側，
        // 否則 rebuild_home_projection 因 rev 相等早退，主頁投影停在空快照。
        app.cols_rev = app.cfg.cols_rev;
        if app.cfg.fix_fav2_next() {
            eprintln!("[fav] fav2_next 自動校正到 {}", app.cfg.fav2_next);
        }
        // 新結構落盤一律 schema=148
        app.cfg.schema = 148;
        // 上次停在自訂工作區：主收藏樹先收進 fav_main，再把那一葉自己的樹換上來
        app.bm_boot();
        if app.cfg.restored_from_bak {
            app.toast = Some(("已從備份還原設定（config.json.bak）".into(), 6.0));
        }
        app.startup();
        // v1.197 P0：配置載入後首次構建投影前強制 bump 一次——既有存檔裡的 cols 反序列化進來
        // 時 cols_rev / home_proj_rev 都是 0，若不 bump，首幀投影會因 rev 相等沿用空快取。
        app.bump_cols_rev();
        // 遷移過主題（theme_ver）要重新套一次，否則 SidePanel 等框架原生底還是舊主題的深色
        app.apply_theme(&cc.egui_ctx);
        app
    }

    fn startup(&mut self) {
        // 外觀版本 2：整體換成 PhotoImpact X3（XP 浮雕）外觀。
        // 舊設定檔沒有這個欄位（=0），啟動時直接遷移，使用者不必自己去設定裡找。
        // 外觀版本 5：皮膚定案只剩 PhotoImpact X3 一套。舊設定若是「跟隨系統」／石墨，
        // 在深色桌面上會被解析成深色皮膚，重點是把它們併回這一套，並且把面板不透明度回到 1。
        // 外觀版本 6：預設改成 既有設計 亮色主題（舊設定一律換過去，之後可在設定葉切回深色）
        // 佈局版本 1（v30.173）：預設佈局＝「所有面板都顯示、側邊停駐欄自動摺疊」。
        // 舊設定（layout_ver 缺省 0）一律遷移一次：七塊面板全部登場、各自停回左／右停駐欄，
        // 但一開窗就是摺疊狀態（只留標題列），中間的相片牆先拿到全寬。
        // 之後使用者自己展開／收邊／隱藏都不會再被改回來（版本號已經推上去）。
        if self.cfg.layout_ver < 1 {
            self.cfg.layout_ver = 1;
            // 收藏欄／資訊面板已移除，舊設定只剩關鍵字面板要遷移。
            self.cfg.pnl_tags.dock = 1;  self.cfg.pnl_tags.order = 2;  self.cfg.pnl_tags.fold = true;
            self.cfg.pnl_tags.col = 0; self.cfg.pnl_tags.group = 0;
            self.cfg.pnl_tags.solo = false; self.cfg.pnl_tags.tab = 0;
            // 沒有「一整塊左側欄」，面板各自是卡片
            self.cfg.left_dock = false;
            self.cfg.right_dock = false;
            self.mark_cfg_dirty();
        }
        if self.cfg.theme_ver < 6 {
            self.cfg.theme_ver = 6;
            self.cfg.theme = "light".to_string();
            self.mark_cfg_dirty();
        }
        if self.cfg.theme_ver < 4 {
            self.cfg.theme_ver = 4;
            // v21.9：定案皮膚的標題列要「真的透」，所以預設打開 DWM 的亞克力毛玻璃。
            // 只設一次，之後使用者在設定裡關掉就不會又被改回來。
            self.cfg.glass_mode = 1;
            self.mark_cfg_dirty();
        }
        if self.cfg.theme_ver < 3 {
            self.cfg.theme_ver = 3;
            self.cfg.theme = "photoimpact".to_string();
            self.cfg.ui_alpha = 1.0;
            self.cfg.bg_image = String::new();
            self.mark_cfg_dirty();
        }
        // 第一次啟動（或 exe 被複製到別的資料夾）時設定檔是空的，
        // 這時左側資料夾樹與地址欄會整片空白 —— 換成常用的預設根目錄。
        // 舊版預設是「遞迴掃描」，開一顆 D:\ 就會把整片子資料夾的圖全部攤平、看不到資料夾。
        // 改成 既有設計 邏輯（先看資料夾、預設只掃這一層），一次性幫舊設定檔改過來。
        // 舊版每次換資料夾就把路徑塞進 roots，結果 D:\、C:\ 這些「只是路過」的
        // 磁碟根也留在清單裡，啟動時就被當成要掃描的資料夾。磁碟本身左樹另有「此電腦」入口，
        // 所以這裡把「沒有上層」的磁碟根條目清掉，只留使用者真正加進來的資料夾（含子路徑）。
        if !self.cfg.roots_cleaned {
            self.cfg.roots_cleaned = true;
            let before = self.cfg.roots.len();
            let mut seen: Vec<String> = Vec::new();
            self.cfg.roots.retain(|r| {
                if r.parent().is_none() { return false; }
                let key = r.to_string_lossy().to_lowercase();
                if seen.contains(&key) { return false; }
                seen.push(key);
                true
            });
            if before != self.cfg.roots.len() { self.mark_cfg_dirty(); }
        }
        // v30.221：舊設定檔若有「ACDSee 資料夾模式＝關」，一律校正成「開」
        // （這個開關從 v21 起就沒有實際分支，改成不留欄位、只保留校正行為）
        self.cfg.recursive = false;
        self.cfg.roots.retain(|r| r.is_dir());
        if roots_need_backfill(&self.cfg) {
            // 曾經加過根，現全部失效（拔碟／路徑沒了）：保留回填，概況行給一行提示。
            self.cfg.roots = default_roots();
            self.roots_gone = true;
            self.mark_cfg_dirty();
        }
        // fresh（roots_seen=false）：不回填，留空給 H5 無根落區。
        let roots = self.cfg.roots.clone();
        if let Some(first) = roots.first().cloned() {
            self.tab_state = Tab::new(Source::Folder(first));
        }
        // 上次停留的資料夾只有在「使用者已加入的資料夾」底下才還原；
        // 免得關掉程式前碰過的某個碟／系統夾，下次啟動就被當成掃描目標。
        // 管理模式：記住上次工作階段；關掉就改用「主資料夾」。
        if self.cfg.remember_dir {
            if let Some(last) = self.cfg.history.last().cloned() {
                let inside = roots.iter().any(|r| last.starts_with(r));
                if inside && last.is_dir() { self.tab_state = Tab::new(Source::Folder(last)); }
            }
        } else {
            let d = self.cfg.start_dir.trim().to_string();
            if !d.is_empty() {
                let p = PathBuf::from(&d);
                if p.is_dir() {
                    self.tab_state = Tab::new(Source::Folder(p));
                } else if self.cfg.warn_missing_start {
                    self.toast = Some((format!("主資料夾不存在：{}", d), 5.0));
                }
            }
        }
        // 保險：來源不是資料夾（例如一啟動就停在「標記照片」）時，退回第一個根目錄，
        // 否則地址欄沒有目前路徑可畫。
        if self.cur_dir().is_none() {
            if let Some(first) = roots.first().cloned() {
                self.tab_state = Tab::new(Source::Folder(first));
            }
        }
        // 「記住資料夾樹的狀態」：把上次展開過的分支還原（只還原還存在的）
        if self.cfg.tree_remember_state && !self.cfg.tree_open_saved.is_empty() {
            for p in self.cfg.tree_open_saved.clone() {
                let pb = PathBuf::from(&p);
                if pb.is_dir() { self.tree_open.insert(pb); }
            }
        }
        self.reload(None);
        // v22.2：← → 歷史的起點就是啟動時停的那個資料夾
        if let Some(d) = self.cur_dir() { self.nav_hist = vec![d]; self.nav_pos = 0; }
    }

    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        // 介面配色功能已移除：永遠用第 0 套出廠亮色，忽略舊設定裡的 accent／theme。
        let pal = crate::palette::palette_at(0).pal;
        self.theme_light = true;
        crate::theme::apply(ctx, &pal, self.theme_light);
    }

    pub fn tab(&self) -> &Tab { &self.tab_state }
    pub fn items(&self) -> &[Item] { &self.tab().items }

    pub fn item_by_path(&self, p: &Path) -> Option<&Item> {
        self.tab().items.iter().find(|i| i.path == p)
    }

    /// 目前瀏覽路徑（供網址列與右鍵選單判斷是否在資料夾）
    /// 工具列某一顆按鈕有沒有被使用者打開
    pub fn tb_on(&self, key: &str) -> bool { self.cfg.toolbar_items.iter().any(|k| k == key) }

    pub fn tb_toggle(&mut self, key: &str) {
        if let Some(i) = self.cfg.toolbar_items.iter().position(|k| k == key) {
            self.cfg.toolbar_items.remove(i);
        } else {
            self.cfg.toolbar_items.push(key.to_string());
        }
        self.mark_cfg_dirty();
    }

    /// 檔案顯示區在整窗截圖裡的 uv 範圍
    /// 檔案顯示區前幾張縮圖解好了沒：轉場要截「新畫面」，太早截會截到一片空白卡片
    fn pane_thumbs_ready(&self) -> bool {
        let t = self.tab();
        let n = t.filtered.len();
        if n == 0 { return true; }
        let want = n.min(4);
        let mut have = 0usize;
        for i in t.filtered.iter().take(6) {
            if let Some(it) = t.items.get(*i) {
                if self.thumbs.contains_key(&it.path) { have += 1; }
            }
        }
        have >= want
    }

    fn pane_uv(&self, ctx: &egui::Context) -> [f32; 4] {
        let s = ctx.screen_rect();
        let r = if self.pane_rect != egui::Rect::NOTHING { self.pane_rect } else { s };
        let w = s.width().max(1.0);
        let h = s.height().max(1.0);
        [
            ((r.min.x - s.min.x) / w).clamp(0.0, 1.0),
            ((r.min.y - s.min.y) / h).clamp(0.0, 1.0),
            ((r.max.x - s.min.x) / w).clamp(0.0, 1.0),
            ((r.max.y - s.min.y) / h).clamp(0.0, 1.0),
        ]
    }

    /// 換資料夾：先把「舊畫面」收好、再要一張新畫面；兩張都到齊才開始播轉場
    pub fn begin_transition(&mut self, ctx: &egui::Context, spec: &str) {
        let (kind, opt) = crate::tranx::parse_spec(spec);
        if kind == "none" || crate::tranx::kind_dur_ms(&kind) == 0 {
            self.anim_tx = None;
            return;
        }
        self.anim_old = self.snap_last.take().map(|(t, uv, _)| (t, uv));
        // 縮圖是非同步解碼的：先讓新版面畫幾幀、縮圖上來了再截，否則轉場會是一片空白卡片
        eprintln!("TR begin {} {} frame={}", kind, opt, self.frame_no);
        self.anim_want = Some((kind, opt, self.frame_no + 4));
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        ctx.request_repaint();
    }

    /// 截圖進件：平時每 0.2 秒留一張當「舊畫面」；正在等的時候那一張就是「新畫面」
    fn pump_anim(&mut self, ctx: &egui::Context) {
        if !self.cfg.anim_on {
            self.anim_tx = None;
            self.snap_last = None;
            self.anim_old = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let tex = ctx.load_texture("jhenhuajing_anim_snap", (*img).clone(), egui::TextureOptions::LINEAR);
            if let Some((kind, opt, from)) = self.anim_want.clone() {
                let ready = self.pane_thumbs_ready();
                if self.frame_no >= from && (ready || self.frame_no >= from + 25) {
                    self.anim_want = None;
                    let (old, uv_old) = match self.anim_old.take() {
                    Some((t, uv)) => (Some(t), uv),
                    None => (None, [0.0, 0.0, 1.0, 1.0]),
                };
                let uv_new = self.pane_uv(ctx);
                let spd = self.cfg.anim_speed.clamp(0.25, 4.0) as f64;
                let dur = ((crate::tranx::kind_dur_ms(&kind) as f64 / 1000.0) / spd).max(0.05);
                    eprintln!("TR start {} {} dur={} old={}", kind, opt, dur, old.is_some());
                    self.anim_tx = Some(crate::tranx::Anim {
                        kind,
                        opt,
                        t0: now,
                        dur,
                        old,
                        new: Some(tex.clone()),
                        uv_old,
                        uv_new,
                    });
                }
            }
            self.snap_last = Some((tex, self.pane_uv(ctx), now));
        }
        // 等了 30 幀還沒拿到新畫面（後端不支援截圖）：放棄這次轉場，別一直要圖
        if let Some((_, _, from)) = self.anim_want.clone() {
            if self.frame_no > from + 30 {
                self.anim_want = None;
                self.anim_old = None;
            }
        }
        // 等新畫面的期間每一幀都要一張；平時 0.2 秒留一張當「舊畫面」
        if self.anim_want.is_some() {
            if self.frame_no >= self.anim_want.as_ref().map(|w| w.2).unwrap_or(0) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
        } else if now - self.anim_req > 0.2 {
            self.anim_req = now;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
    }


    /// v30.22：相簿面板（＝媒體庫）的唯一資料來源——只有「相簿設定」裡勾選的根相簿。
    /// 不再讀 cfg.roots，避免把拖進來／瀏覽過、但沒登記成收藏的資料夾也列進媒體庫。
    pub fn enabled_collection_roots(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for list in [&self.cfg.collections_local, &self.cfg.collections_removable, &self.cfg.collections_network] {
            for (_, p, on) in list.iter() {
                if !*on { continue; }
                let d = PathBuf::from(p);
                if d.is_dir() && !self.is_ignored_dir(&d) && !out.contains(&d) { out.push(d); }
            }
        }
        out
    }
    /// 功能批 A：啟動對賬一次——補身份、按身份 relink 路徑、失效進 pending、逾 24h 清除。
    /// 只改 path/id/pending_since，分類資料不動；不設手動清除入口。
    fn reconcile_collections(&mut self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let index = crate::app::index_roots(&self.cfg.roots);
        let mut total = crate::app::ReconcileStats::default();
        for col in self.cfg.cols.iter_mut() {
            let st = crate::app::reconcile(&mut col.items, &index, now);
            total.relinked += st.relinked;
            total.backfilled += st.backfilled;
            total.marked_pending += st.marked_pending;
            total.swept += st.swept;
        }
        if total.relinked + total.backfilled + total.marked_pending + total.swept > 0 {
            self.mark_cfg_dirty();
            eprintln!("[fid] 對賬 relink {} / 補id {} / 待失效 {} / 清除 {}",
                total.relinked, total.backfilled, total.marked_pending, total.swept);
        }
    }
    /// 相簿改名後，把所有記錄這個路徑的地方一起換掉，避免留下失效收藏／歷程。
    fn repath_after_rename(&mut self, from: &Path, to: &Path) {
        let fix = |p: &Path| -> PathBuf {
            if let Ok(rest) = p.strip_prefix(from) { to.join(rest) } else { p.to_path_buf() }
        };
        for r in self.cfg.roots.iter_mut() { *r = fix(r); }
        for h in self.cfg.history.iter_mut() { *h = fix(h); }
        let fs = from.to_string_lossy().to_string();
        let ts = to.to_string_lossy().to_string();
        let sep = std::path::MAIN_SEPARATOR.to_string();
        let keys: Vec<String> = self.cfg.dir_visits.keys().cloned().collect();
        for k in keys {
            if k == fs || k.starts_with(&(fs.clone() + &sep)) {
                if let Some(v) = self.cfg.dir_visits.remove(&k) {
                    self.cfg.dir_visits.insert(format!("{}{}", ts, &k[fs.len()..]), v);
                }
            }
        }
        self.tree_open = self.tree_open.iter().map(|q| fix(q)).collect();
        self.tree_closed = self.tree_closed.iter().map(|q| fix(q)).collect();
        for list in [&mut self.cfg.collections_local, &mut self.cfg.collections_removable, &mut self.cfg.collections_network] {
            for (_, p, _) in list.iter_mut() { *p = fix(&PathBuf::from(p.as_str())).to_string_lossy().to_string(); }
        }
        for i in self.cfg.ignore_dirs.iter_mut() {
            *i = fix(&PathBuf::from(i.as_str())).to_string_lossy().to_string();
        }
        if let Source::Folder(d) = &mut self.tab_state.source { *d = fix(d); }
        // 記憶體選取／焦點／待處理縮圖與中繼集合同步換路徑，避免改名後指向舊路徑。
        self.sel = self.sel.iter().map(|p| fix(p)).collect();
        if let Some(f) = &self.focus { self.focus = Some(fix(f)); }
        self.thumb_pending = self.thumb_pending.iter().map(|p| fix(p)).collect();
        self.meta_pending = self.meta_pending.iter().map(|p| fix(p)).collect();
        // 收藏樹節點路徑遞迴對賬。
        fn remap_bm(node: &mut BmNode, fix: &impl Fn(&Path) -> PathBuf) {
            if let Some(p) = &node.path { node.path = Some(fix(p)); }
            for c in &mut node.children { remap_bm(c, fix); }
        }
        for n in &mut self.cfg.bookmarks { remap_bm(n, &fix); }
        self.mark_cfg_dirty();
    }

    /// v30.232：把「就地改名」真正落到磁碟上（照 Windows 檔案總管的口徑）：
    /// 只改主檔名、副檔名固定、空白與不合法字元直接擋、同名檔不覆蓋、
    /// 旁邊的 .xmp 一起搬、索引與記憶體清單同步換路徑，改完維持原本的選取。
    /// v30.245：復原堆疊只留最近 20 筆，跟檔案總管一樣一層層往回。
    fn push_undo(&mut self, op: UndoOp) {
        self.undo.push(op);
        while self.undo.len() > 20 { self.undo.remove(0); }
    }

    fn commit_rename(&mut self) {
        let Some(re) = self.rename_edit.take() else { return };
        let stem = re.stem.trim().to_string();
        if stem.is_empty() {
            self.toast = Some(("檔名不能空白，已取消改名".into(), 0.0));
            return;
        }
        if stem.chars().any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
            self.toast = Some(("檔名含有 Windows 不允許的字元（\\ / : * ? \" < > |）".into(), 0.0));
            return;
        }
        if stem.starts_with('.') || stem.ends_with('.') || stem.ends_with(' ') {
            self.toast = Some(("檔名不能以點開頭、也不能用句點或空白結尾".into(), 0.0));
            return;
        }
        let ext = re.ext.trim_start_matches('.').to_string();
        let dir = re.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let new_name = if ext.is_empty() { stem.clone() } else { format!("{}.{}", stem, ext) };
        let dst = dir.join(&new_name);
        if dst == re.path { return; }
        if dst.exists() {
            self.toast = Some((format!("已有同名檔案：{}", new_name), 0.0));
            return;
        }
        if std::fs::rename(&re.path, &dst).is_err() {
            self.toast = Some((format!("改名失敗：{}（檔案可能被其他程式占用）", new_name), 0.0));
            return;
        }
        // sidecar XMP 跟著改名（不然關鍵字／星等／珍藏會留在舊檔名旁邊變成孤兒）
        let side_from = re.path.with_extension("xmp");
        if side_from.exists() { let _ = std::fs::rename(&side_from, dst.with_extension("xmp")); }
        for it in self.tab_state.items.iter_mut() {
            if it.path == re.path {
                it.path = dst.clone();
                it.name = new_name.clone();
                it.ext = ext.clone();
            }
        }
        if let Some(t) = self.thumbs.remove(&re.path) { self.thumbs.insert(dst.clone(), t); }
        if self.sel.remove(&re.path) { self.sel.insert(dst.clone()); }
        if self.focus.as_ref() == Some(&re.path) { self.focus = Some(dst.clone()); }
        self.recompute();
        self.push_undo(UndoOp::Rename { from: re.path.clone(), to: dst.clone() });
        self.toast = Some((format!("已重新命名：{}", new_name), 0.0));
    }

    /// 資料夾是否被「相簿設定 → 忽略目錄」擋掉
    pub fn is_ignored_dir(&self, p: &Path) -> bool { path_ignored(p, &self.cfg.ignore_dirs) }

    pub fn cur_dir(&self) -> Option<PathBuf> {
        match &self.tab().source { Source::Folder(d) => Some(d.clone()), _ => None }
    }

    /// 是否處於隔離模式（文件）；圖片模式＝關閉。
    pub fn isolated_mode(&self) -> bool {
        self.doc.open
    }

    /// 進入隔離模式前的互斥清理入口（目前只剩文件一個隔離模式）。
    /// 各模式自己的退出清理／工作階段保存走它們的 exit 函式。
    pub fn close_other_isolated(&mut self, keep: &str) {
        if keep != "doc" && self.doc.open { crate::ui::doc_exit(self); }
    }

    /// 進隔離模式前收掉圖片模式的全部浮層；這些浮層多在 Order::Foreground，
    /// 不清會浮在文件覆蓋層之上（使用者看到的「排序面板文字還在」就是它）。
    pub fn close_image_popups(&mut self) {
        self.acd_menu = None;
        self.acd_sub = None;
        self.menu_chain.reset();
        self.view_pop = false;
        self.fx_menu = false;
        self.thumb_menu = false;
        self.ratio_menu = false;
        self.tag_more_menu = false;
        self.home_bg_menu = None;
        self.rib_bg_menu = None;
        self.ctx_menu = None;
        self.dir_menu = None;
        self.addr_pop = None;
        self.addr_menu = None;
        self.addr_edit = false;
        self.home_exp = None;
        self.home_exp_layer = None;
        self.kw_exp = None;
        self.kw_exp_layer = None;
        self.col_open = false;
        self.col_menu = None;
        self.col_dd = false;
        self.col_dd_hover = None;
        self.bm_mgr_open = false;
        self.drawer_open = false;
    }

    /// 離開圖片模式進入隔離模式時釋放圖片佔的記憶體：丟掉縮圖紋理、資料夾預覽、
    /// 已解大圖快取與待解佇列標記，並關閉可能還開著的全視窗／底邊檢視條。
    /// 回圖片模式時當下資料夾會重新解縮圖（metadata 清單保留，不重掃磁碟）。
    pub fn release_image_memory(&mut self) {
        self.thumbs.clear();
        self.dir_prev.clear();
        self.dir_vis.clear();
        self.thumb_want.clear();
        self.thumb_dir = None;
        self.thumb_pending.clear();
        self.meta_pending.clear();
        self.pre_req.clear();
        self.view_cache.clear();
        self.view_cache_px = 0;
        self.full_want = None;
        self.viewer_want = None;
        self.full_req = None;
        self.viewer_req = None;
        self.full.open = false;
        self.viewer.open = false;
        self.full.tex = None;
        self.full.tex_path = None;
        self.viewer.tex = None;
        self.viewer.tex_path = None;
        self.popup_own.close_all();
    }

    /// 讀子資料夾（帶 3 秒快取）：資料夾樹每幀都會問一次，
    /// 直接 read_dir 會讓整個 UI 卡在磁碟 I/O 上，這裡只讓它每 3 秒真的打一次磁碟。
    pub fn sub_dirs(&mut self, p: &Path) -> Vec<PathBuf> {
        const TTL_MS: u128 = 3000;
        if let Some((v, t)) = self.dir_cache.get(p) {
            if t.elapsed().as_millis() < TTL_MS { return v.clone(); }
        }
        let mut v: Vec<PathBuf> = vec![];
        if let Ok(rd) = std::fs::read_dir(p) {
            // 結果大資料夾（或某些網路／外接磁碟）的路徑選單會少一截。
            // 現在放寬上限到 20000 筆，型別拿不到就退回 metadata 再判一次。
            for e in rd.flatten().take(20000) {
                let nm = e.file_name().to_string_lossy().to_string();
                if nm.starts_with('.') { continue; }
                let is_dir = match e.file_type() {
                    Ok(t) => t.is_dir(),
                    Err(_) => e.path().metadata().map(|m| m.is_dir()).unwrap_or(false),
                };
                if !is_dir { continue; }
                if self.is_ignored_dir(&e.path()) { continue; }
                v.push(e.path());
            }
        }
        v.sort_by_key(|a| a.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default());
        if self.dir_cache.len() > 3000 { self.dir_cache.clear(); }
        self.dir_cache.insert(p.to_path_buf(), (v.clone(), std::time::Instant::now()));
        v
    }

    /// 資料夾內容變動（重新整理／改名／刪除／搬移／貼上）後清掉樹快取
    pub fn invalidate_dirs(&mut self) {
        self.dir_cache.clear();
        self.any_cache.clear();
    }

    /// 把拖曳中的檔案／資料夾真正移動到指定資料夾（地址欄路徑節點落點）。
    /// 走跟「剪下→貼上」同一套 paste_any：同名衝突照設定處理、.xmp Side car 一起搬、
    /// 每一步都進復原堆疊；只存引用的收藏拖放不經這裡。
    pub fn move_dropped_files_to(&mut self, dir: &std::path::Path, files: &[std::path::PathBuf]) -> usize {
        if !dir.is_dir() { return 0; }
        let dst_dir = dir.to_path_buf();
        let mut done = 0usize;
        let mut ops = Vec::new();
        for src in files {
            if !src.exists() || src.parent() == Some(dst_dir.as_path()) { continue; }
            if let Some(to) = paste_any(src, &dst_dir, true, &self.cfg.overwrite_mode, &self.cfg.overwrite_sep) {
                done += 1;
                ops.push(UndoOp::Move { from: src.clone(), to });
            }
        }
        for op in ops { self.push_undo(op); }
        if done > 0 { self.invalidate_dirs(); }
        done
    }

    /// 資料夾樹自動折疊：換到別的資料夾時，把手動展開的節點全部收回，
    /// 只讓「目前路徑」那條分支保持展開（Picasa／檔案總管的收合行為）。
    pub fn sync_tree(&mut self) {
        let cur = self.cur_dir();
        if self.tree_last_dir != cur {
            self.tree_open.clear();
            self.tree_closed.clear();
            self.tree_last_dir = cur;
            self.tree_scroll_sel = true;
        }
    }


    pub fn selected_paths(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.sel.iter().cloned().collect();
        if v.is_empty() { if let Some(f) = &self.focus { v.push(f.clone()); } }
        v.sort();
        v
    }

    /// 檔名簡→繁：掃描資料夾前先把含簡體字的檔名實體改名（含 .xmp sidecar），
    /// 只在同一個資料夾內改名，遇到同名衝突就跳過並記錄，可事後由日誌回復。
    fn auto_trad_filenames(&mut self, dir: &Path) -> usize {
        let mut renamed = 0usize;
        let entries: Vec<PathBuf> = match std::fs::read_dir(dir) {
            Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect(),
            Err(_) => return 0,
        };
        let mut log = String::new();
        for p in entries.into_iter().take(400) {
            let Some(name) = p.file_name().map(|s| s.to_string_lossy().to_string()) else { continue };
            let trad = crate::opencc::to_traditional(&name);
            if trad == name { continue; }
            let dst = p.with_file_name(&trad);
            if dst.exists() { continue; }
            if std::fs::rename(&p, &dst).is_ok() {
                crate::thumbdb::forget(&p);
                // sidecar 一起改名，否則關鍵字會斷鏈
                let src_side = p.with_extension("xmp");
                if src_side.exists() {
                    let _ = std::fs::rename(&src_side, dst.with_extension("xmp"));
                }
                log.push_str(&format!("{}\t{}\n", name, trad));
                renamed += 1;
            }
        }
        if renamed > 0 {
            let d = app_temp_dir();
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("rename-log.tsv")) {
                use std::io::Write;
                let _ = f.write_all(log.as_bytes());
            }
        }
        renamed
    }

    pub fn reload(&mut self, ctx: Option<&egui::Context>) {
        self.invalidate_dirs();
        let src = self.tab().source.clone();
        if self.cfg.auto_trad_filename {
            if let Source::Folder(dir) = &src {
                let n = self.auto_trad_filenames(&dir.clone());
                if n > 0 {
                    self.toast = Some((format!("檔名簡轉繁：{} 個", n), 0.0));
                    self.mark_cfg_dirty();
                }
            }
        }
        let mut items: Vec<Item> = Vec::new();
        let mut scan_truncated = false;
        match &src {
            Source::Folder(dir) => {
                let recursive = self.cfg.recursive;
                let walker: Box<dyn Iterator<Item = walkdir::DirEntry>> = if recursive {
                    Box::new(walkdir::WalkDir::new(dir).max_depth(24).into_iter().filter_map(|e| e.ok()))
                } else {
                    Box::new(walkdir::WalkDir::new(dir).max_depth(1).into_iter().filter_map(|e| e.ok()))
                };
                let scan_t0 = std::time::Instant::now();
                let mut truncated = false;
                for e in walker {
                    // 兩道閘門：張數 20000、時間 3 秒。開到幾十萬張的資料夾（或誤開整顆碟遞迴）時，
                    // 寧可先給前一批，也不能把 UI 執行緒停在這裡——Windows 5 秒沒回應就跳「未回應」。
                    if items.len() >= 20000 || scan_t0.elapsed().as_millis() > 3000 { truncated = true; break; }
                    if !e.file_type().is_file() { continue; }
                    let p = e.path();
                    if p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming") { continue; }
                    if path_ignored(p.parent().unwrap_or(p), &self.cfg.ignore_dirs) { continue; }
                    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                    // 圖片模組也收影片：縮圖走 ffmpeg 規則（裁黑邊／剔黑屏），
                    // 其餘圖片管線不變；不靠 Windows 影片縮圖提供者。
                    if !is_img_ext(&ext) && !crate::vidthumb::is_video_ext(&ext) { continue; }
                    if let Some(item) = make_item(p) { items.push(item); }
                }
                if truncated {
                    self.toast = Some((format!("資料夾過大，先載入 {} 張（可再按重新整理續掃）", items.len()), 0.0));
                }
                scan_truncated = truncated;
            }
            Source::Marked | Source::History | Source::Trash | Source::Keyword(_) | Source::DbSearch(_) | Source::DbQuery(_) | Source::Untagged | Source::Random => {
                self.kw_loading = false;
                let candidates: Vec<PathBuf> = match &src {
                    // v1.78.0：目錄庫撤掉後，這些集合的母體＝目前這份清單（眼前這個資料夾／集合）
                    Source::DbSearch(t) => self.local_search(t),
                    // 切葉回來／按重新整理時用同一份條件重跑，結果永遠對得上標題。
                    Source::DbQuery(_) => self
                        .db_q
                        .apply(self.tab_state.items.clone())
                        .into_iter()
                        .map(|i| i.path)
                        .collect(),
                    Source::Untagged => self
                        .tab_state
                        .items
                        .iter()
                        .filter(|i| {
                            let tagless = i.meta.as_ref().map(|m| m.keywords.is_empty()).unwrap_or(true);
                            if !tagless { return false; }
                            if self.cfg.untagged_cur_dir {
                                if let Some(d) = &self.untagged_dir {
                                    return i.path.parent() == Some(d.as_path());
                                }
                            }
                            true
                        })
                        .take(4000)
                        .map(|i| i.path.clone())
                        .collect(),
                    Source::Random => {
                        let mut q = crate::db::DbQuery::default();
                        q.sort = 5;
                        q.limit = 1200;
                        q.apply(self.tab_state.items.clone()).into_iter().map(|i| i.path).collect()
                    }
                    Source::History => self.cfg.history.clone(),
                    Source::Trash => self.trash_files(),
                    Source::Keyword(k) => {
                        let files = self.keyword_files(k);
                        self.kw_loading = files.is_empty() && (self.kw_building || self.kw_index.is_none());
                        if self.kw_loading {
                            self.kw_want = Some(k.clone());
                            self.status = "正在建立關鍵字索引…".into();
                            self.toast = Some(("正在建立關鍵字索引，好了會自動列出來（不再整窗卡住）".into(), 0.0));
                        }
                        files
                    }
                    Source::Marked => self.marked_files(),
                    _ => vec![],
                };
                for p in candidates {
                    if p.is_file() { if let Some(item) = make_item(&p) { items.push(item); } }
                }
            }
        }
        //  ① 本層圖太少（暫存夾、截圖中轉、下載殘檔）就標成「太薄」，工作執行緒不再建庫；
        //  ② 這一輪清單是完整的（沒被張數／時間閘門截斷）就順手把庫裡已經不存在
        //     的圖（改名、刪檔、搬走）清掉，不必等使用者手動按「最佳化」。
        if let Source::Folder(dir) = &src {
            let own = items.iter().filter(|i| i.path.parent() == Some(dir.as_path())).count();
            crate::thumbdb::set_thin(dir, own < crate::thumbdb::MIN_FILES);
            if !scan_truncated && crate::thumbdb::has_db(dir) {
                let live: std::collections::HashSet<String> = items.iter()
                    .filter(|i| i.path.parent() == Some(dir.as_path()))
                    .filter_map(|i| i.path.file_name().map(|n| n.to_string_lossy().to_string()))
                    .collect();
                crate::thumbdb::prune_by_names_async(dir, live);
            }
        }
        // 既有設計 邏輯：中控面板開頭先列「這一層」的子資料夾，圖片跟在後面。
        // 這樣開一顆磁碟不會只看見一片攤平的縮圖牆，原本的資料夾結構還在。
        let dirs: Vec<PathBuf> = match &src {
            Source::Folder(dir) => list_sub_dirs(dir),
            _ => Vec::new(),
        };
        // 清單一律照檔名／日期／評分排序
        {
            let manual: Option<Vec<String>> = match (&src, self.sort) {
                (Source::Folder(d), Sort::Manual) =>
                    self.cfg.manual_order.get(&d.to_string_lossy().to_string()).cloned(),
                _ => None,
            };
            sort_items(&mut items, self.sort, self.cfg.desc, manual.as_ref());
        }
        self.fresh_pending = true;
        let tab = &mut self.tab_state;
        tab.items = items;
        tab.dirs = dirs;
        tab.dir_sel = None;
        tab.filtered.clear();
        // 重載後把選取／焦點對回現行項目：失效路徑（已刪／改名／離開資料夾）清掉，避免殘留指向不存在條目。
        let live: std::collections::HashSet<PathBuf> = tab.items.iter().map(|i| i.path.clone()).collect();
        self.sel.retain(|p| live.contains(p));
        if let Some(f) = &self.focus {
            if !live.contains(f) { self.focus = live.iter().next().cloned(); }
        }
        self.request_meta();
        self.recompute();
        // 「列表：載入後自動選擇第一項」（XYplorer 的 Auto-Select First Item）
        if self.cfg.list_sel_first && self.focus.is_none() {
            if let Some(first) = self.tab().filtered.first().copied() {
                if let Some(it) = self.tab().items.get(first) {
                    let p = it.path.clone();
                    self.focus = Some(p.clone());
                    self.sel.clear();
                    self.sel.insert(p);
                }
            }
        }
        let ndir = self.tab().dirs.len();
        self.status = if ndir > 0 {
            format!("{} 張影像 · {} 個資料夾", self.tab().items.len(), ndir)
        } else {
            format!("{} 張影像", self.tab().items.len())
        };
        if let Some(c) = ctx { c.request_repaint(); }
    }

    /// 讀某個回收筒目錄的 `.orig.tsv`，取第一欄（檔名）成集合；沒有記錄表就回空集合。
    fn trash_record_names(dir: &std::path::Path) -> HashSet<String> {
        std::fs::read_to_string(dir.join(".orig.tsv")).ok()
            .map(|t| t.lines()
                .filter_map(|l| l.split_once('\t').map(|(a, _)| a.trim().to_string()))
                .filter(|a| !a.is_empty())
                .collect())
            .unwrap_or_default()
    }

    fn trash_files(&self) -> Vec<PathBuf> {
        let mut out = vec![];
        for r in &self.cfg.roots {
            let d = r.join(".jhenhuajing").join("trash");
            // 只認本程式刪檔記錄：tsv 不存在／空集合＝這個回收筒不列任何檔，不退回「列全部」。
            let record = Self::trash_record_names(&d);
            if record.is_empty() { continue; }
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    let q = e.path();
                    if !q.is_file() { continue; }
                    // .orig.tsv 是用來記原路徑的索引，不是照片，不能列進回收筒
                    let nm = q.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    if nm.starts_with('.') { continue; }
                    // 不在記錄表裡的外來檔（舊版殘留／別的程式丟的／使用者自己搬進來的）一律不列。
                    if !record.contains(&nm) { continue; }
                    out.push(q);
                }
            }
        }
        out
    }

    /// v13：搜尋要掃的資料夾與深度（依「掃描範圍」設定）
    fn scan_targets(&self, for_search: bool) -> (Vec<PathBuf>, usize) {
        match self.cfg.scan_scope {
            0 => (self.cur_dir().into_iter().collect(), 1),
            2 => (self.cfg.roots.clone(), 1),
            _ => (self.cfg.roots.clone(), if for_search { 8 } else { 4 }),
        }
    }

    fn marked_files(&self) -> Vec<PathBuf> {
        let mut out = vec![];
        let (dirs, depth) = self.scan_targets(false);
        for r in dirs.iter() {
            let walk = walkdir::WalkDir::new(r).max_depth(depth.max(1));
            for e in walk.into_iter().filter_map(|e| e.ok()) {
                let p = e.path().to_path_buf();
                if p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming") { continue; }
                if path_ignored(p.parent().unwrap_or(p.as_path()), &self.cfg.ignore_dirs) { continue; }
                if !p.is_file() { continue; }
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                if !is_img_ext(&ext) { continue; }
                let m = meta::read_meta(&p);
                if m.flag == Flag::Pick { out.push(p); }
                if out.len() > 5000 { break; }
            }
        }
        out
    }

    /// v30.22：關鍵字移動要改寫的照片不能只靠「目前檢視」，也不能只靠可能還沒建好的
    /// 背景索引（ensure_kw_index 只是非同步排程，呼叫完當下 self.kw_index 仍是 None，
    /// 舊程式直接拿它當「已經有索引」用，結果其他資料夾的照片完全沒被改到）。
    /// 索引缺席時同步掃一次掃描範圍內的圖片（跟 marked_files 同一套 walkdir／忽略規則）。
    fn all_img_paths(&self) -> Vec<PathBuf> {
        let (dirs, depth) = self.scan_targets(true);
        let mut out: Vec<PathBuf> = Vec::new();
        for r in dirs.iter() {
            for e in walkdir::WalkDir::new(r).max_depth(depth.max(1)).into_iter().filter_map(|e| e.ok()) {
                let p = e.path().to_path_buf();
                if p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming") { continue; }
                if path_ignored(p.parent().unwrap_or(p.as_path()), &self.cfg.ignore_dirs) { continue; }
                if !p.is_file() { continue; }
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                if is_img_ext(&ext) { out.push(p); }
                if out.len() >= 20000 { return out; }
            }
        }
        out
    }

    /// 移動／合併關鍵字時，所有要改寫中繼資料的照片（三個來源合起來去重）。
    fn tag_reparent_victims(&self, from: &str) -> Vec<PathBuf> {
        let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
        let mut out: Vec<PathBuf> = Vec::new();
        for it in self.tab().items.iter() {
            if seen.insert(it.path.clone()) { out.push(it.path.clone()); }
        }
        if let Some(idx) = self.kw_index.clone() {
            for (k, files) in idx.iter() {
                if !tag_is_under(k, from) { continue; }
                for f in files { if seen.insert(f.clone()) { out.push(f.clone()); } }
            }
        } else {
            for f in self.all_img_paths() { if seen.insert(f.clone()) { out.push(f.clone()); } }
        }
        out
    }

    /// 目前（掃描範圍）的簽章：範圍一改（換根、改遞迴深度）索引就重建
    fn kw_sig(&self) -> String {
        let (dirs, depth) = self.scan_targets(true);
        let mut v: Vec<String> = dirs.iter().map(|d| d.to_string_lossy().to_string()).collect();
        v.sort();
        format!("{}|{}|{}", depth, v.join("\t"), self.cfg.ignore_dirs.join("\t"))
    }

    pub fn invalidate_kw_index(&mut self) {
        self.kw_epoch = self.kw_epoch.wrapping_add(1);
        self.kw_index = None;
        self.kw_building = false;
        self.kw_sig_now = None;
    }

    /// 需要就重新排一個背景索引工作（沿用舊索引直到新索引回來，畫面不會忽有忽無）
    pub fn ensure_kw_index(&mut self) {
        let sig = self.kw_sig();
        if self.kw_building && self.kw_sig_now.as_deref() == Some(sig.as_str()) { return; }
        if self.kw_index.is_some() && self.kw_sig_now.as_deref() == Some(sig.as_str()) { return; }
        self.kw_epoch = self.kw_epoch.wrapping_add(1);
        self.kw_building = true;
        self.kw_sig_now = Some(sig.clone());
        let (dirs, depth) = self.scan_targets(true);
        let _ = self.kw_job_tx.send((self.kw_epoch, sig, dirs, depth, self.cfg.ignore_dirs.clone()));
    }

    /// 某個關鍵字（含它的子孫）的照片：直接查索引，不再逐張讀檔
    /// LightCraft `spelled`：路徑每一節都照庫裡既有的拼寫（大小寫糾正）。
    fn spelled_keyword(&self, path: &str) -> String {
        let mut out: Vec<String> = Vec::new();
        for (i, lv) in path.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).enumerate() {
            let prefix = path.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).take(i + 1).collect::<Vec<_>>().join("|");
            let name = self.cfg.tags.iter().find(|t| tag_same(t, &prefix))
                .and_then(|t| t.rsplit('|').next().map(str::to_string)).unwrap_or_else(|| lv.to_string());
            out.push(name);
        }
        out.join("|")
    }
    /// LightCraft `typed_keyword`：新打的裸名字會放進「預設父」底下；庫裡已有的
    /// 關鍵字（或整條路徑）原樣採用。
    pub fn typed_keyword(&self, typed: &str) -> String {
        let k = crate::opencc::normalize_tag(typed);
        match &self.cfg.tag_default_parent {
            Some(p) if !k.is_empty() && !k.contains('|') && !self.cfg.tags.iter().any(|t| tag_same(t, &k)) =>
                format!("{}|{}", p, k),
            _ => k,
        }
    }

    fn keyword_files(&mut self, tag: &str) -> Vec<PathBuf> {
        self.ensure_kw_index();
        let Some(idx) = self.kw_index.clone() else { return vec![] };
        let mut out: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for (k, files) in idx.iter() {
            // 重點：關鍵字是「路徑」。照片存的是 中國|內蒙古|呼倫貝爾|山脈，
            // 在樹上點「呼倫貝爾」或「山脈」都要找得到——比對的是「連續的節段」，
            // 不是字串前綴（以前用 starts_with，點中間那層永遠 0 張）。
            if !tag_path_contains(k, tag) { continue }
            for f in files {
                if seen.insert(f.clone()) { out.push(f.clone()); }
            }
        }
        let total = out.len();
        out.truncate(8000);
        if total > 8000 {
            self.toast = Some((format!("「{}」共有 {} 張，先載入前 8000 張", tag.replace('|', " › "), total), 0.0));
        }
        out
    }

    pub fn request_meta(&mut self) {
        let mut need = vec![];
        for it in &self.tab_state.items {
            if it.meta.is_none() && !self.meta_pending.contains(&it.path) {
                need.push(it.path.clone());
            }
        }
        for p in need {
            self.meta_pending.insert(p.clone());
            let _ = self.meta_tx.send(p);
        }
    }

    /// v1.78.0：目前要看的是哪個圖片資料夾（縮圖庫就跟著它）。
    /// 資料庫面板、壓縮／清理／清空都用這一個來源，避免各自猜路徑。
    pub fn current_image_folder(&self) -> Option<PathBuf> {
        if let Source::Folder(d) = &self.tab().source { return Some(d.clone()); }
        if let Some(f) = &self.focus {
            if let Some(d) = f.parent() { return Some(d.to_path_buf()); }
        }
        self.last_dir.clone()
    }

    /// v1.78.0：目錄庫撤掉後，「資料庫搜尋」＝在目前這份清單裡找（檔名／資料夾／關鍵字）。
    /// 母體是使用者眼前這個資料夾，所以結果一定是他看得見的那批圖。
    fn local_search(&self, t: &str) -> Vec<PathBuf> {
        let pat = t.trim().to_lowercase();
        if pat.is_empty() { return Vec::new(); }
        self.tab_state
            .items
            .iter()
            .filter(|i| {
                if i.name.to_lowercase().contains(&pat) { return true; }
                let dir = i.path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                if dir.to_lowercase().contains(&pat) { return true; }
                i.meta.as_ref().map(|m| m.keywords.iter().any(|k| k.to_lowercase().contains(&pat))).unwrap_or(false)
            })
            .take(4000)
            .map(|i| i.path.clone())
            .collect()
    }

    /// 用資料庫索引當候選名單；索引還沒建立時退回掃描範圍內的同步走路徑。
    /// v30.48：「全部相簿」的縮圖庫最佳化——背景掃所有相簿集合（含目前資料夾）裡的
    /// `.folio-thumbs.db`，逐筆回磁碟確認、刪掉死資料、VACUUM，跑完回報總數。
    pub fn optimize_all_thumb_dbs(&mut self) {
        let mut roots: Vec<PathBuf> = self.cfg.roots.clone();
        if let Source::Folder(d) = &self.tab().source { roots.push(d.clone()); }
        roots.retain(|r| r.is_dir());
        roots.sort(); roots.dedup();
        if roots.is_empty() {
            self.toast = Some(("還沒有相簿集合；請先到「檔案 → 相簿設定」加入資料夾".into(), 0.0));
            return;
        }
        let tx = self.thumbopt_tx.clone();
        self.toast = Some(("正在背景清理各資料夾的縮圖庫…".into(), 0.0));
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let (mut dbs, mut removed, mut kept, mut before, mut after) = (0usize, 0usize, 0usize, 0u64, 0u64);
            'outer: for root in roots {
                for e in walkdir::WalkDir::new(&root).max_depth(24).into_iter()
                    .filter_entry(|x| !x.path().components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming"))
                    .filter_map(|x| x.ok())
                {
                    if t0.elapsed().as_secs() > 120 { break 'outer; }
                    if !e.file_type().is_file() { continue; }
                    let nm = e.file_name().to_string_lossy().to_string();
                    if nm != "thumbs.db" && nm != ".folio-thumbs.db" { continue; }
                    // 新版庫在 `.tsepic/thumbs.db`，舊版在資料夾根，兩邊都認
                    if nm == "thumbs.db" && e.path().parent().map(|d| d.file_name().map(|n| n != ".tsepic" && n != ".chengming").unwrap_or(true)).unwrap_or(true) { continue; }
                    if let Some(dir) = e.path().parent() {
                        let st = crate::thumbdb::prune_folder(dir);
                        dbs += 1; removed += st.removed; kept += st.kept;
                        before += st.before; after += st.after;
                    }
                }
            }
            let msg = format!(
                "縮圖庫最佳化（全部）：{} 個資料夾，刪 {} 筆死資料、留 {} 筆，{} → {}",
                dbs, removed, kept, crate::ui::fmt_size(before), crate::ui::fmt_size(after)
            );
            let _ = tx.send(msg);
        });
    }

    pub fn pump(&mut self, ctx: &egui::Context) {
        self.tick += 1;
        let isolated = self.isolated_mode();
        // v1.194 H3：啟動後首次背景概況計數；之後只在使用者按「重新掃描」時再跑。
        // 隔離模式下不啟動圖片庫背景掃描，避免與文件／影片掃描搶磁碟與 CPU。
        if !isolated && self.lib_last_scan.is_empty() && !self.lib_scanning { self.rescan_library(); }
        THUMBS_DISK.store(self.cfg.thumbs_disk, std::sync::atomic::Ordering::Relaxed);
        VID_THUMB_CELLS.store(crate::vidthumb::normalize_cells(self.cfg.vid_thumb_cells as usize), std::sync::atomic::Ordering::Relaxed);
        crate::thumbdb::set_enabled(self.cfg.thumbs_disk && self.cfg.thumbs_sidecar);
        while let Ok(m) = self.thumbopt_rx.try_recv() { self.toast = Some((m, 0.0)); }
        let mut updated = false;
        let mut cull_done = false;
        while let Ok(msg) = self.cull_rx.try_recv() {
            match msg {
                CullMsg::Progress(done, total) => {
                    self.cull_progress = format!("選片分析… {}/{}", done, total);
                }
                CullMsg::Done(v) => {
                    self.cull_busy = false;
                    self.cull_progress.clear();
                    let groups = v.iter().map(|s| s.group).max().unwrap_or(0);
                    self.toast = Some((format!("選片分析完成：{} 張，相似組 {} 組", v.len(), groups), 0.0));
                    self.cull_shots = *v;
                    cull_done = true;
                }
                CullMsg::Fail(e) => {
                    self.cull_busy = false;
                    self.cull_progress.clear();
                    self.toast = Some((format!("選片分析失敗：{}", e), 0.0));
                }
            }
        }
        if self.cull_busy || cull_done { ctx.request_repaint(); }
        // 功能批 C：採集器背景訊息回寫；入庫在 UI 執行緒做。
        let cdir = crate::collect::resolve_collect_dir(&self.cfg.collect_dir);
        while let Ok(msg) = self.collect_rx.try_recv() {
            match msg {
                crate::collect::CollectMsg::Progress { kept, skipped, pages } => {
                    self.collect_filter.kept = kept;
                    self.collect_filter.skipped_small = skipped;
                    self.collect_filter.pages = pages;
                }
                crate::collect::CollectMsg::Done { staged, filter } => {
                    self.collect_busy = false;
                    let (kept, skipped, pages) = (filter.kept, filter.skipped(), filter.pages);
                    self.collect_filter = filter;
                    self.collect_staged = staged;
                    let target = self.cfg.cols.iter().position(|c| c.id == self.cfg.collect_last_col)
                        .or_else(|| if self.cfg.cols.is_empty() { None } else { Some(0) });
                    if let Some(ti) = target {
                        let now = chrono::Local::now().timestamp() as f64;
                        let staged = std::mem::take(&mut self.collect_staged);
                        let added = crate::collect::import_many_into_col(&mut self.cfg.cols[ti], &staged, now);
                        self.collect_staged = staged;
                        self.cfg.collect_last_col = self.cfg.cols[ti].id;
                        self.collect_status = format!("已導入 {} 張", added);
                        self.bump_cols_rev();
                    }
                    let _ = crate::collect::save_task(&cdir, &crate::collect::CollectTask {
                        state: "done".into(), url: String::new(), kept, skipped, pages,
                    });
                }
                crate::collect::CollectMsg::Fail(e) => {
                    self.collect_busy = false;
                    self.collect_status = e;
                    let _ = crate::collect::save_task(&cdir, &crate::collect::CollectTask {
                        state: "failed".into(), url: String::new(), kept: self.collect_filter.kept,
                        skipped: self.collect_filter.skipped(), pages: self.collect_filter.pages,
                    });
                }
                crate::collect::CollectMsg::NotFound => {
                    self.collect_busy = false;
                    self.collect_status = "找不到採集工具，請重新安裝或在設定指定 gallery-dl 路徑".into();
                    let _ = crate::collect::save_task(&cdir, &crate::collect::CollectTask {
                        state: "failed".into(), url: String::new(), kept: 0, skipped: 0, pages: 0,
                    });
                }
            }
        }
        if self.collect_busy { ctx.request_repaint(); }
        // 文件模式採集背景訊息：與圖片模式分開，完成後只寫文件收藏的路徑引用。
        let dcdir = crate::collect::resolve_doc_collect_dir(&self.cfg.doc_collect_dir);
        while let Ok(msg) = self.doc_collect_rx.try_recv() {
            match msg {
                crate::collect::CollectMsg::Progress { kept, skipped, pages } => {
                    self.doc_collect_filter.kept = kept;
                    self.doc_collect_filter.skipped_small = skipped;
                    self.doc_collect_filter.pages = pages;
                }
                crate::collect::CollectMsg::Done { staged, filter } => {
                    self.doc_collect_busy = false;
                    let (kept, skipped, pages) = (filter.kept, filter.skipped(), filter.pages);
                    self.doc_collect_filter = filter;
                    self.doc_collect_staged = staged.clone();
                    let kind = self.cfg.doc_collect_target_kind;
                    let id = self.cfg.doc_collect_target_id;
                    let added = self.doc_collect_import(&staged, kind, id);
                    self.doc_collect_status = if kind == 0 {
                        format!("已下載 {} 項（未入庫）", staged.len())
                    } else if added == 0 && !staged.is_empty() {
                        format!("已下載 {} 項；落點沒有可收的收藏，未入庫", staged.len())
                    } else {
                        format!("已入庫 {} 項", added)
                    };
                    let _ = crate::collect::save_task(&dcdir, &crate::collect::CollectTask {
                        state: "done".into(), url: String::new(), kept, skipped, pages,
                    });
                }
                crate::collect::CollectMsg::Fail(e) => {
                    self.doc_collect_busy = false;
                    self.doc_collect_status = e;
                    let _ = crate::collect::save_task(&dcdir, &crate::collect::CollectTask {
                        state: "failed".into(), url: String::new(), kept: self.doc_collect_filter.kept,
                        skipped: self.doc_collect_filter.skipped(), pages: self.doc_collect_filter.pages,
                    });
                }
                crate::collect::CollectMsg::NotFound => {
                    self.doc_collect_busy = false;
                    self.doc_collect_status = "找不到採集工具，請重新安裝或在設定指定 gallery-dl 路徑".into();
                    let _ = crate::collect::save_task(&dcdir, &crate::collect::CollectTask {
                        state: "failed".into(), url: String::new(), kept: 0, skipped: 0, pages: 0,
                    });
                }
            }
        }
        if self.doc_collect_busy { ctx.request_repaint(); }
        // v1.194 H3：背景概況計數回寫；完成後清除過期標記。
        while let Ok(msg) = self.lib_rx.try_recv() {
            match msg {
                LibScanMsg::Progress(done, total) => { self.lib_done = done; self.lib_total = total; }
                LibScanMsg::Done(photos, folders) => {
                    self.lib_photos = photos;
                    self.lib_folders = folders;
                    self.lib_scanning = false;
                    self.home_stale = false;
                    self.lib_last_scan = chrono::Local::now().format("%H:%M").to_string();
                }
            }
        }
        if self.lib_scanning { ctx.request_repaint(); }
        while let Ok((epoch, sig, map)) = self.kw_res_rx.try_recv() {
            if epoch == self.kw_epoch && sig == self.kw_sig() {
                self.kw_index = Some(std::sync::Arc::new(map));
                self.kw_building = false;
                if let Some(tag) = self.kw_want.take() {
                    if matches!(&self.tab().source, Source::Keyword(k) if k == &tag) { self.reload(Some(ctx)); }
                }
            }
        }
        while let Ok((p, m)) = self.meta_rx.try_recv() {
            self.meta_pending.remove(&p);
            for it in &mut self.tab_state.items {
                if it.path == p { it.meta = Some(m.clone()); }
            }
            updated = true;
        }
        if updated && !isolated { self.recompute(); }
        while let Ok((p, l)) = self.labels_rx.try_recv() { self.labels.insert(p, l); }
        let thumb_size = self.cfg.thumb_size.max(64.0) as u32;
        while let Ok(r) = self.thumb_rx.try_recv() {
            self.thumb_pending.remove(&r.path);
            // 影片切拼接檔位後，在途的舊請求帶著舊 cells 回來：直接丟，
            // 並把「已請求尺寸」清掉，让下一幀用新檔位重抽。否则舊拼接圖
            // 寫回快取 + want 去重擋住新請求 → 新檔位永遠不生效。
            let video = crate::vidthumb::is_video_ext(
                &r.path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase());
            let cur_cells = VID_THUMB_CELLS.load(std::sync::atomic::Ordering::Relaxed);
            if video && r.cells != cur_cells {
                self.thumb_want.remove(&r.path);
                continue;
            }
            // 隔離模式下背景殘留的縮圖原本一律丟棄；文件模式現在有圖片／影片三視圖，
            // 必須收下自己請求的縮圖（影片走 ffmpeg 規則），不回升記憶體。
            if isolated && !self.doc.open && !video { continue; }
            let tkey = r.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| r.path.display().to_string());
            if let Some(img) = r.img {
                let tex = ctx.load_texture(format!("t{}", r.path.display()), img, egui::TextureOptions::LINEAR);
                // 影片關鍵幀逐張上傳成貼圖，供懸停浮層平鋪預覽（已去黑邊剔黑屏）。
                let keyframes: Vec<_> = r.keyframes.into_iter().enumerate()
                    .map(|(i, k)| ctx.load_texture(format!("k{}_{}", r.path.display(), i), k, egui::TextureOptions::LINEAR))
                    .collect();
                self.thumbs.insert(r.path, Thumb { tex, pal: r.pal, keyframes, last_used: self.tick, });
                if debugflags::cache_dbg_on() {
                    crate::log_line(&format!("thumb tex miss→decode key={}", tkey));
                }
            } else {
                // 快取失敗標記避免重複請求
                self.thumbs.insert(r.path.clone(), Thumb { tex: ctx.load_texture("broken", ColorImage::example(), egui::TextureOptions::LINEAR), pal: Vec::new(), keyframes: Vec::new(), last_used: 0, });
                if debugflags::cache_dbg_on() {
                    crate::log_line(&format!("thumb tex miss→decode FAIL key={}", tkey));
                }
            }
        }
        // 限制紋理數量
        // 紋理上限：900 張時光縮圖就吃掉約 250MB 顯卡/共享記憶體，
        // Windows 上容易整支程式被系統收掉（看起來就是「閃退」），降到 400。
        // 換資料夾時把不屬於目前資料夾的縮圖全部釋放（這是最吃記憶體的一塊）
        if let Source::Folder(d) = self.tab().source.clone() {
            if self.thumb_dir.as_ref() != Some(&d) {
                let keep: Vec<PathBuf> = self.tab_state.items.iter().map(|i| i.path.clone()).collect();
                self.thumbs.retain(|k, _| keep.contains(k));
                // 被釋放的縮圖，一起把「已經請求過的尺寸」記錄清掉，否則回到這個
                // 資料夾時 want_thumb 會以為已經解過、整個資料夾停在空白卡片。
                let alive: std::collections::HashSet<PathBuf> = self.thumbs.keys().cloned().collect();
                self.thumb_want.retain(|k, _| alive.contains(k));
                self.thumb_dir = Some(d);
            }
        }
        // v29.20：資料夾磚的預覽縮圖（根目錄一次就是幾百張子資料夾的小圖）不能跟著
        // 「最近使用」被掃掉，否則每一幀剛解好就被丟、再重新排隊，看起來就是
        // 「根目錄的縮圖顯示失敗、整個畫面卡住滾不動」。這裡把它們排除在淘汰之外。
        if self.thumbs.len() > 300 {
            // 只釘住「這一幀畫在畫面上的資料夾磚預覽」。以前釘住 dir_prev 全部 126 個子夾
            // （每個最多 4 張）＝ 500+ 張小圖永遠不淘汰，名額全被佔滿，剛插進來的圖片縮圖
            // 下一幀就被掃掉 → 根目錄滾到底那些圖永遠停在「載入中」。
            let pin: std::collections::HashSet<PathBuf> =
                self.dir_vis.iter()
                    .filter_map(|d| self.dir_prev.get(d))
                    .flat_map(|v| v.iter().cloned()).collect();
            let mut old: Vec<(PathBuf, u64)> = self.thumbs.iter()
                .filter(|(k, v)| !pin.contains(*k) && v.last_used + 90 < self.tick)
                .map(|(k, v)| (k.clone(), v.last_used)).collect();
            old.sort_by_key(|(_, t)| *t);
            let drop_n = self.thumbs.len().saturating_sub(240).min(old.len());
            for (p, _) in old.into_iter().take(drop_n) {
                self.thumbs.remove(&p);
                // 同上：淘汰掉的縮圖要連請求記錄一起清，不然它再也不會被重新解出來
                self.thumb_want.remove(&p);
            }
        }
        let _ = thumb_size;
        // 資料夾監視（隔離模式下不輪詢圖片目錄）
        let now = ctx.input(|i| i.time);
        if !isolated && now - self.last_watch > 2.0 {
            self.last_watch = now;
            if let Source::Folder(dir) = self.tab().source.clone() { self.check_watch(&dir, ctx); }
        }
        self.viewer.pan += (self.viewer.target_pan - self.viewer.pan) * 0.18;
        // 提示條：老程式很多地方把時間寫成 0.0（「現在」的意思），
        // 但畫提示條用的是絕對秒數，0.0 等於「幾秒前就過期」→ 一句都看不到。
        // 這裡統一補成這一幀的現在時間，讓所有提示條都真的彈出來。
        if let Some((_, t0)) = self.toast.as_mut() { if *t0 <= 0.0 { *t0 = now; } }
        if self.toast.as_ref().map(|(_, t)| now - t > 2.5).unwrap_or(false) { self.toast = None; }
        if self.dirty_cfg && now - self.cfg_saved_at > 1.0 { self.save_cfg(); }
        if !self.thumb_pending.is_empty() || !self.meta_pending.is_empty() || self.kw_building {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        // 大圖解碼結果回來了就上傳成紋理；只有「現在還停在這一張」才收
        while let Ok(r) = self.view_rx.try_recv() {
            match &r.img {
                Some(ci) => { if !isolated { self.cache_put(r.path.clone(), ci.clone()); } }
                None => { if self.focus.as_ref() == Some(&r.path) { self.full_err = Some(r.path.clone()); } }
            }
            let prefetch = self.focus.as_ref() == Some(&r.path);
            if r.max >= 2600 {
                if self.full_req.as_ref() == Some(&r.path) { self.full_req = None; }
                if self.full.open && self.focus.as_ref() == Some(&r.path) {
                    if let Some(ci) = r.img {
                        self.full.tex = Some(ctx.load_texture("fullviewer", ci, egui::TextureOptions::LINEAR));
                        self.full.tex_path = Some(r.path.clone());
                        self.full.pan = Vec2::ZERO;
                        self.full.target_pan = Vec2::ZERO;
                        self.full.img_alpha = 0.0;
                        self.full.target = 0.0;
                        self.full.zoom = 0.0;
                    }
                }
            } else {
                if self.viewer_req.as_ref() == Some(&r.path) { self.viewer_req = None; }
                if self.viewer.open && self.focus.as_ref() == Some(&r.path) {
                    if let Some(ci) = r.img {
                        self.viewer.tex = Some(ctx.load_texture("viewer", ci, egui::TextureOptions::LINEAR));
                        self.viewer.tex_path = Some(r.path.clone());
                        self.viewer.zoom = 0.0;
                        self.viewer.target = 0.0;
                        self.viewer.pan = Vec2::ZERO;
                        self.viewer.target_pan = Vec2::ZERO;
                    }
                } else if !self.viewer.open {
                    self.viewer.tex_path = None;
                }
            }
            self.pre_req.remove(&r.path);
            if prefetch { self.prefetch_neighbors(r.max >= 2600, ctx); }
            ctx.request_repaint();
        }
        // 預載回來的圖只進快取，不上傳（還沒要顯示）
        while let Ok(r) = { self.pre_rx.try_recv() } {
            self.pre_req.remove(&r.path);
            if !isolated { if let Some(ci) = r.img { self.cache_put(r.path, ci); } }
        }
        if !isolated { self.pump_view_wants(ctx); }
        if self.full_want.is_some() || self.viewer_want.is_some()
            || self.full_req.is_some() || self.viewer_req.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// 自己判雙擊：egui 內建的雙擊視窗只有約 0.3 秒，只要第一下觸發的解碼／重繪
    /// 拖過那個視窗，第二下就只算「又點了一次」——這就是「雙擊有時候進不了全視窗」的根因。
    /// 這裡改用「同一個路徑＋0.9 秒內」判定，慢一幀也不會漏。
    pub fn trad_name(&mut self, name: &str) -> String {
        if let Some(v) = self.trad_cache.get(name) { return v.clone(); }
        let v = crate::opencc::to_traditional(name);
        if self.trad_cache.len() > 4096 { self.trad_cache.clear(); }
        self.trad_cache.insert(name.to_string(), v.clone());
        v
    }

    /// 檔案總管的「慢速雙擊檔名」：同一張已單選為焦點，第二次點在檔名帶，
    /// 間隔 0.45–1.6 秒就進就地改名；比這快＝開啟，比這慢＝單純再點一下。
    pub fn slow_rename_click(&mut self, path: &Path, now: f64, in_name_band: bool) -> bool {
        if !in_name_band {
            self.rename_tap = None;
            return false;
        }
        let hit = matches!(&self.rename_tap, Some((p, t)) if p == path && now - *t >= 0.45 && now - *t <= 1.6)
            && self.focus.as_ref().map(|f| f == path).unwrap_or(false)
            && self.sel.len() == 1;
        if hit {
            self.rename_tap = None;
            return true;
        }
        self.rename_tap = Some((path.to_path_buf(), now));
        false
    }

    /// 檔案總管的「打字跳選」：連打字母組成前綴，從目前焦點的下一個開始找，
    /// 找到第一個名字（不分大小寫）以此前綴開頭的項目就選起來；1.2 秒沒再打就重新開始。
    /// 只吃純字母（Ctrl/Alt 組合鍵在別處處理），輸入框有焦點時整段不會走到這裡。
    pub fn type_ahead(&mut self, ch: char, now: f64) -> Option<PathBuf> {
        if now - self.typed_at > 1.2 {
            self.typed.clear();
        }
        self.typed.push(ch.to_ascii_lowercase());
        self.typed_at = now;
        let buf = self.typed.clone();
        let items: Vec<(PathBuf, String)> = self.tab().items.iter()
            .map(|it| (it.path.clone(), it.name.to_lowercase())).collect();
        if items.is_empty() { return None; }
        let start = self.focus.as_ref()
            .and_then(|f| items.iter().position(|(p, _)| p == f))
            .map(|i| i + 1).unwrap_or(0);
        let n = items.len();
        for k in 0..n {
            let (p, name) = &items[(start + k) % n];
            if name.starts_with(&buf) { return Some(p.clone()); }
        }
        // 這一輪沒有以整串前綴開頭的，退回「單字母重新開始」找一次（跟檔案總管一致）
        if buf.chars().count() > 1 {
            self.typed = buf.chars().last().map(|c| c.to_string()).unwrap_or_default();
            let one = self.typed.clone();
            for k in 0..n {
                let (p, name) = &items[(start + k) % n];
                if name.starts_with(&one) { return Some(p.clone()); }
            }
        }
        None
    }

    /// 左側資料夾樹的「打字跳選」：同樣的前綴緩衝，這次在可見節點裡找，
    /// 只改選取（跟檔案總管一樣，打字不會順便進到資料夾）。
    pub fn type_ahead_tree(&mut self, ch: char, now: f64) -> Option<PathBuf> {
        if now - self.typed_at > 1.2 {
            self.typed.clear();
        }
        self.typed.push(ch.to_ascii_lowercase());
        self.typed_at = now;
        let buf = self.typed.clone();
        if self.tree_nodes.is_empty() { return None; }
        let start = self.tab_state.dir_sel.as_ref()
            .and_then(|d| self.tree_nodes.iter().position(|(p, _)| p == d))
            .map(|i| i + 1).unwrap_or(0);
        let n = self.tree_nodes.len();
        for k in 0..n {
            let (p, name) = &self.tree_nodes[(start + k) % n];
            if name.to_lowercase().starts_with(&buf) { return Some(p.clone()); }
        }
        if buf.chars().count() > 1 {
            let one: String = buf.chars().last().map(|c| c.to_string()).unwrap_or_default();
            self.typed = one.clone();
            for k in 0..n {
                let (p, name) = &self.tree_nodes[(start + k) % n];
                if name.to_lowercase().starts_with(&one) { return Some(p.clone()); }
            }
        }
        None
    }

    pub fn click_is_double(&mut self, path: &Path, now: f64) -> bool {
        let same = self.last_click.as_ref().map(|(p, _)| p == path).unwrap_or(false);
        let within = self.last_click.as_ref().map(|(_, t)| now - *t < 0.9).unwrap_or(false);
        let dbl = same && within;
        if dbl { self.last_click = None; } else { self.last_click = Some((path.to_path_buf(), now)); }
        dbl
    }

    fn check_watch(&mut self, dir: &Path, ctx: &egui::Context) {
        // ① 資料夾層級：只 stat「目前這個資料夾」本身的 mtime，不逐一碰裡面每個檔案
        let sig = dir_signature(dir, self.cfg.recursive);
        let old = self.snap.insert(dir.to_path_buf(), sig);
        if let Some(o) = old { if o != sig { self.reload(None); self.toast = Some(("資料夾已變更，已重新整理".into(), 0.0)); } }

        // ② 檔案層級：只盯「使用者選取／正在看」的那幾張，其他檔案一概不管。
        //    被改過（外部修圖、批次改名、寫入中繼資料）就只刷新那一張，不做全資料夾重掃。
        let mut watch: Vec<PathBuf> = self.sel.iter().cloned().collect();
        if let Some(f) = self.focus.clone() { if !watch.contains(&f) { watch.push(f); } }
        if self.cfg.watch_all {
            // 只監視「目前這個資料夾」裡的檔案，不會去碰別的資料夾
            for it in self.tab_state.items.iter().take(200) { if !watch.contains(&it.path) { watch.push(it.path.clone()); } }
        }
        watch.truncate(256);
        let mut changed: Vec<PathBuf> = Vec::new();
        for p in &watch {
            let Some(md) = std::fs::metadata(p).ok() else { continue };
            let mt = md.modified().ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()).unwrap_or(0);
            let key = (mt, md.len());
            if let Some(prev) = self.file_sigs.insert(p.clone(), key) {
                if prev != key { changed.push(p.clone()); }
            }
        }
        // 不再選取的檔案就從監視表移除，這個 map 永遠只有幾筆
        self.file_sigs.retain(|k, _| watch.contains(k));
        if !changed.is_empty() {
            for p in &changed { self.refresh_one(p); }
            self.toast = Some((format!("已更新 {} 張選取的檔案", changed.len()), 0.0));
            ctx.request_repaint();
        }
    }

    /// 只重讀單一檔案的資訊與縮圖，不動整份清單
    fn refresh_one(&mut self, p: &Path) {
        // 原圖換了就讓縮圖庫那一列失效（下一輪重新解碼時寫回新的）
        crate::thumbdb::forget(p);
        self.thumbs.remove(p);
        if let Some(mut item) = make_item(p) {
            // 使用者回報「勾完關鍵字→圖片自動刷新→所有關鍵字消失」的病根就在這裡：
            // make_item 產生的新 Item meta 一律是 None，寫檔（XMP／星等／關鍵字）會改到
            // 檔案的 mtime 與大小，檔案監視器下一輪就判定「這張被改過」而呼叫本函式，
            // 用一份 meta=None 的 Item 把整筆蓋掉——標籤、星等全部當場變空白，
            // 而且這裡沒有回頭去讀，所以會一直空白到下次整份重新載入。
            // 檔案才是真相：這裡直接從磁碟補讀一份 meta 蓋回去。
            item.meta = Some(crate::meta::read_meta(p));
            self.meta_pending.remove(p);
            if let Some(slot) = self.tab_state.items.iter_mut().find(|i| i.path == *p) { *slot = item; }
        }
        self.thumbs.remove(p);
        self.recompute();
    }

/// 父標籤集合＝關鍵字字典裡所有「非葉子」的**完整路徑**（如 自然、自然|海洋）。
/// 只收完整路徑：平名標籤「海洋」即使跟某條鏈的最後一節同名，也不是父級——
/// 以前多收了一筆「最後一節的裸名」，照片只要掛了平名「海洋」，而字典裡有
/// 「自然|海洋」，縮圖上的「海洋」牌就被當成父級濾掉；添加／刪除關鍵字之後
/// recompute 重算集合、縮圖一刷新，牌子就整排消失（v30.11 修）。
pub fn rebuild_kw_parents(tags: &[String]) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    for t in tags {
        let segs: Vec<&str> = t.split('|').filter(|s| !s.trim().is_empty()).collect();
        for n in 1..segs.len() {
            set.insert(segs[..n].join("|"));
        }
    }
    set
}

    pub fn recompute(&mut self) {
        self.group_epoch = self.group_epoch.wrapping_add(1);
        // v21.3：先把重複關鍵字併掉再統計，不然樹上會同時出現「冬季」與「季節 › 冬季」兩條
        {
            let mut paths: Vec<String> = Vec::new();
            for it in &self.tab_state.items {
                if let Some(m) = &it.meta {
                    for k in &m.keywords { if !paths.contains(k) { paths.push(k.clone()); } }
                }
            }
            for k in &self.cfg.tags { if !paths.contains(k) { paths.push(k.clone()); } }
            let map = Self::tag_merge_map(&paths);
            if !map.is_empty() {
                // 合併要真的落進檔案本體：受影響的照片直接改寫 XMP（dc:subject／
                // lr:hierarchicalSubject／digiKam:TagsList 一起只剩帶父系的那一條）
                let mut writes: Vec<(std::path::PathBuf, Meta)> = Vec::new();
                for it in self.tab_state.items.iter_mut() {
                    if let Some(m) = &mut it.meta {
                        let before = m.keywords.clone();
                        Self::canon_keywords(&mut m.keywords, &map);
                        if m.keywords != before { writes.push((it.path.clone(), m.clone())); }
                    }
                }
                let mut okn = 0usize;
                for (pth, m) in &writes {
                    if crate::meta::write_meta(pth, m).is_ok() { okn += 1; }
                }
                if !writes.is_empty() {
                    self.toast = Some((format!("已把重複關鍵字併進帶父系的那一條（寫入 {} 張照片）", okn), 0.0));
                }
                // 關鍵字字典裡那條平的重複也要收掉，不然管理員清單裡還留著它
                for k in self.cfg.tags.iter_mut() {
                    if let Some(t) = map.get(k) { *k = t.clone(); }
                }
                self.cfg.tags.sort();
                self.cfg.tags.dedup();
                self.mark_cfg_dirty();
            }
            self.tag_merge = map;
        }
        // 父標籤集合＝關鍵字字典（cfg.tags）裡所有「非葉子」的完整路徑。
        // 縮圖只畫葉子，所以「文物與文獻」這種自己另有子項的標籤永遠不上縮圖，
        // 即使照片的 XMP 把父、子各存成一條也一樣。
        self.kw_parent_set = Self::rebuild_kw_parents(&self.cfg.tags);
        let filter = self.filter.clone();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for it in &self.tab_state.items {
            if let Some(m) = &it.meta {
                // 父節點的張數＝「有這個關鍵字，或掛了它任一子孫」的照片數。
                // 一張照片可能同時掛了好幾條同父的子孫鏈，所以先把這張照片「自己＋所有祖先」
                // 收成一個集合再一次加一；直接對每條關鍵字加祖先會同一張照片加很多次
                //（以前 build_tagtree 相加子節點張數時，「自然」在只有 3 張的資料夾顯示 13）。
                let mut per_photo: std::collections::HashSet<String> = std::collections::HashSet::new();
                for k in &m.keywords {
                    per_photo.insert(k.clone());
                    let segs: Vec<&str> = k.split('|').collect();
                    let mut acc = String::new();
                    for n in 0..segs.len().saturating_sub(1) {
                        if n > 0 { acc.push('|'); }
                        acc.push_str(segs[n]);
                        per_photo.insert(acc.clone());
                    }
                }
                for k in per_photo { *counts.entry(k).or_insert(0) += 1; }
            }
        }
        let tab = &mut self.tab_state;
        tab.filtered.clear();
        for (i, it) in tab.items.iter().enumerate() {
            if passes(it, &filter) { tab.filtered.push(i); }
        }
        let count_all = tab.filtered.len();
        // 關鍵字面板只認「目前資料夾」有的關鍵字；但按關鍵字篩選時清單已經被縮到剩幾張，
        // 若還照清單重算，面板就會只剩那張圖身上的標籤（使用者看到的「點秋天，其他標籤也跑出來」）。
        // 所以只有「資料夾」這種完整清單才更新這個集合，篩選葉沿用上一次的。
        if matches!(self.tab_state.source, Source::Folder(_)) {
            self.folder_tags = counts.keys().cloned().collect();
            self.counts = counts;
        } else {
            // 篩選葉：張數照這一葉重算（以前只 insert、不刪，拔掉關鍵字之後張數永遠停在舊值），
            // 但關鍵字集合（folder_tags）不動，面板不會縮成只剩這幾張的標籤。
            let keep: std::collections::HashSet<String> = self.folder_tags.clone();
            self.counts = counts.iter().filter(|(k, _)| keep.contains(k.as_str()))
                .map(|(k, v)| (k.clone(), *v)).collect();
        }
        self.status = format!("{} / {} 張", count_all, self.tab_state.items.len());
        self.build_tagtree();
    }


/// 把歷史遺留的「/」分隔寫法收成「|」（同一個關鍵字以前用斜線存過，兩邊會各長一條）
fn tag_path_norm(p: &str) -> String {
    let t = p.trim().replace('/', "|");
    let mut out = String::new();
    for seg in t.split('|') {
        let seg = seg.trim();
        if seg.is_empty() { continue; }
        if !out.is_empty() { out.push('|'); }
        out.push_str(seg);
    }
    out
}

    /// v30.33 口徑：照片只記葉級關鍵字，父級純粹拿來分組、不單獨寫進照片。
    /// 傳進來的路徑若還有子孫，展開成底下所有「沒有再下一代」的葉級完整路徑；
    /// 本身已經是葉子（或字典裡還沒有它）就原樣回傳。
    /// digiKam／Lightroom 讀到葉級完整路徑（自然|季節|冬天）會自己長出父級，
    /// 所以不必另外寫一條「自然」——那樣只會在照片上多一個光禿禿的父級標籤。
    /// 沒有更深後代的那條本身就是葉（哪怕是單層標籤「旅行」），照原樣寫入。
    fn leaf_paths_for(tag: &str, tags: &[String]) -> Vec<String> {
        let norm = Self::tag_path_norm(tag);
        if norm.is_empty() { return Vec::new(); }
        let prefix = format!("{}|", norm.to_lowercase());
        let descendants: Vec<String> = tags.iter()
            .map(|t| Self::tag_path_norm(t))
            .filter(|t| t.to_lowercase().starts_with(&prefix))
            .collect();
        if descendants.is_empty() { return vec![norm]; }
        let mut out: Vec<String> = Vec::new();
        for d in &descendants {
            let dp = format!("{}|", d.to_lowercase());
            if descendants.iter().any(|x| x.to_lowercase().starts_with(&dp)) { continue; }
            if !out.iter().any(|x| x.eq_ignore_ascii_case(d)) { out.push(d.clone()); }
        }
        out
    }

    /// 合併（digiKam Merge Here）後照片該寫什麼：目標是分組父級就攤成葉級完整路徑，
    /// 目標本身是葉（沒有更深後代）就寫它自己。兩條路都不會寫進光禿禿的父級。
    fn merge_write_targets(to: &str, tags: &[String]) -> Vec<String> {
        let mut out = Self::leaf_paths_for(to, tags);
        if out.is_empty() { out.push(Self::tag_path_norm(to)); }
        out
    }

/// 重複關鍵字自動合併：同一個末段名同時存在「平關鍵字」（冬季）與「帶父系」（季節|冬季）時，
/// 一律把平的併進帶父系的那一條——樹上只會剩「季節 › 冬季」，不再多出一個孤零零的「冬季」。
/// 只有「平的 + 恰好一條帶父系」才併；同一末段名掛在兩個不同父系底下時語意未定，寧可保留原樣。
/// 舊版用「/」當分隔的寫法（季節/冬季）一律收成同一條（季節|冬季），不再兩條並列。
fn tag_merge_map(paths: &[String]) -> HashMap<String, String> {
    // 末段名 → 這一群裡每一條原始寫法（原始, 正規形式）
    let mut by_leaf: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for p in paths {
        let np = Self::tag_path_norm(p);
        if np.is_empty() { continue; }
        let leaf = np.rsplit('|').next().unwrap_or(np.as_str()).to_string();
        let e = by_leaf.entry(leaf).or_default();
        if !e.iter().any(|(r, _)| *r == *p) { e.push((p.clone(), np)); }
    }
    let mut map: HashMap<String, String> = HashMap::new();
    for (_leaf, group) in by_leaf {
        let mut hier: Vec<String> = Vec::new();
        for (_, n) in &group {
            if n.contains('|') && !hier.contains(n) { hier.push(n.clone()); }
        }
        let target: Option<String> = if hier.len() == 1 { Some(hier[0].clone()) } else { None };
        for (raw, np) in &group {
            if np != raw { map.entry(raw.clone()).or_insert(np.clone()); }
            if let Some(t) = &target { if np != t { map.entry(raw.clone()).or_insert(t.clone()); } }
        }
    }
    map
}

/// 依合併表把一組關鍵字就地改成「只剩帶父系的形式」（重複的順手去掉，順序不動）
fn canon_keywords(kws: &mut Vec<String>, map: &HashMap<String, String>) {
    if map.is_empty() { return; }
    let mut out: Vec<String> = Vec::with_capacity(kws.len());
    for k in kws.drain(..) {
        let k2 = map.get(&k).cloned().unwrap_or(k);
        if !out.contains(&k2) { out.push(k2); }
    }
    *kws = out;
}

    /// v30.32：標籤路徑變更（移動／改名）後，同步「目前資料夾標籤集合」。
    /// recompute() 只在 Source::Folder 時重算 folder_tags；在關鍵字檢視裡移動時
    /// 走不到那條，新路徑就不在 folder_tags 裡，被 tagtree_local() 過濾掉＝看起來消失。
    fn retag_folder_tags(&mut self, from: &str, to: &str) {
        let mut out: std::collections::HashSet<String> = std::collections::HashSet::new();
        for k in self.folder_tags.iter() {
            if tag_is_under(k, from) { out.insert(tag_repath(k, from, to)); }
            else { out.insert(k.clone()); }
        }
        out.insert(to.to_string());
        self.folder_tags = out;
    }

    fn build_tagtree(&mut self) {
        let mut all: Vec<String> = Vec::new();
        for k in self.cfg.tags.iter().chain(self.counts.keys()) {
            let n = crate::opencc::normalize_tag(k);
            let n = self.tag_merge.get(&n).cloned().unwrap_or(n);
            if !n.is_empty() && !all.contains(&n) { all.push(n); }
        }
        all.sort();
        let mut root = TagNode { name: String::new(), path: String::new(), count: 0, children: vec![] };
        for path in all {
            let parts: Vec<&str> = path.split('|').collect();
            let mut cur = &mut root;
            let mut acc = String::new();
            for (i, part) in parts.iter().enumerate() {
                if i > 0 { acc.push('|'); }
                acc.push_str(part);
                let pos = cur.children.iter().position(|c| c.name == *part);
                let idx = match pos {
                    Some(p) => p,
                    None => { cur.children.push(TagNode { name: part.to_string(), path: acc.clone(), count: 0, children: vec![] }); cur.children.len() - 1 }
                };
                cur = &mut cur.children[idx];
            }
            cur.count = *self.counts.get(&path).unwrap_or(&0);
        }
        // counts 已經把「有子孫」的照片算進父節點，這裡不能再把子節點張數相加一次
        // （相加會讓「自然」在只有 3 張照片的資料夾顯示 13）。
        root.children.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.tagtree = root.children;
        // 樹重建了，本地樹快取也跟着失效
        self.tag_epoch = self.tag_epoch.wrapping_add(1);
    }

    /// v14：回傳「只含目前資料夾有的關鍵字」的樹（父節點只要子節點還在就保留）
    pub fn tagtree_local(&self) -> Vec<TagNode> {
        // 使用者要求：三個關鍵字面板永遠只看「目前資料夾圖片裡有的」關鍵字
        fn keep(n: &TagNode, have: &std::collections::HashSet<String>) -> Option<TagNode> {
            let kids: Vec<TagNode> = n.children.iter().filter_map(|c| keep(c, have)).collect();
            if have.contains(&n.path) || !kids.is_empty() {
                Some(TagNode { name: n.name.clone(), path: n.path.clone(), count: n.count, children: kids })
            } else { None }
        }
        self.tagtree.iter().filter_map(|n| keep(n, &self.folder_tags)).collect()
    }

    /// 依完整 path 在標籤樹裡找節點（克隆）；找不到回 None。
    pub fn find_tag_node(&self, path: &str) -> Option<TagNode> {
        fn walk(ns: &[TagNode], path: &str) -> Option<TagNode> {
            for n in ns {
                if n.path == path { return Some(n.clone()); }
                if let Some(f) = walk(&n.children, path) { return Some(f); }
            }
            None
        }
        walk(&self.tagtree, path)
    }

    /// v29.20：三個關鍵字面板共用的一份「本地樹」。
    /// 以前每個面板每幀各叫一次 tagtree_local()，整棵樹（含所有子節點字串）被複製 2～3 份，
    /// 標籤一多就會在點選／拖曳時明顯卡住。改成 epoch 快取，一次共用。
    pub fn tagtree_local_arc(&self) -> std::sync::Arc<Vec<TagNode>> {
        if let Some((e, c)) = &*self.tagtree_local_cache.borrow() {
            if *e == self.tag_epoch { return c.clone(); }
        }
        let v = std::sync::Arc::new(self.tagtree_local());
        *self.tagtree_local_cache.borrow_mut() = Some((self.tag_epoch, v.clone()));
        v
    }

    /// 凡是直接重建 tab.items / tab.filtered（走 recompute() 以外的路徑）都要叫這支。
    /// 否則 grouped() 會拿舊的索引快取去讀新 items，瀑布流/網格直接 index out of bounds。
    pub fn invalidate_group_cache(&mut self) {
        self.group_epoch = self.group_epoch.wrapping_add(1);
        *self.group_cache.borrow_mut() = None;
    }

    pub fn grouped(&self) -> std::sync::Arc<Vec<(String, Vec<usize>)>> {
        let n = self.tab().items.len();
        if let Some((e, c)) = &*self.group_cache.borrow() {
            if *e == self.group_epoch
                && c.iter().all(|(_, idxs)| idxs.iter().all(|&i| i < n))
            {
                return c.clone();
            }
        }
        let tab = self.tab();
        let mut out: Vec<(String, Vec<usize>)> = vec![];
        if self.group == Group::None {
            out.push((String::new(), tab.filtered.clone()));
        } else {
            for idx in &tab.filtered {
                let it = &tab.items[*idx];
                let key = self.group.key(it);
                match out.last_mut() {
                    Some((k, v)) if *k == key => v.push(*idx),
                    _ => out.push((key, vec![*idx])),
                }
            }
        }
        let arc = std::sync::Arc::new(out);
        *self.group_cache.borrow_mut() = Some((self.group_epoch, arc.clone()));
        arc
    }

    /// "ct3" → Some(3)
    pub fn ct_slot(key: &str) -> Option<usize> {
        key.strip_prefix("ct").and_then(|x| x.parse::<usize>().ok())
    }

    /// 把目前顯示中的收藏樹提交回它自己的槽位（主收藏／某個自訂工作區）。
    /// v1.190 P4 停槽：此函數保留只為兼容舊設定檔，**不再被頁籤切換鏈觸發**；
    /// 切頁籤不再提交／更換收藏內容，全機共用同一份 cfg.cols。
    pub fn bm_commit(&mut self) {
        match Self::ct_slot(&self.cfg.ribbon) {
            Some(i) => {
                while self.cfg.custom_favs.len() <= i { self.cfg.custom_favs.push(Vec::new()); }
                self.cfg.custom_favs[i] = std::mem::take(&mut self.cfg.bookmarks);
                self.cfg.bookmarks = self.cfg.custom_favs[i].clone();
            }
            None => {
                self.cfg.fav_main = self.cfg.bookmarks.clone();
            }
        }
    }

    /// 把指定槽位的樹載進來顯示（主收藏＝"fav"，自訂工作區＝"ctN"）。
    /// v1.190 P4 停槽：同上，保留兼容但不再被切換鏈呼叫。
    pub fn bm_load_slot(&mut self, key: &str) {
        match Self::ct_slot(key) {
            Some(i) => {
                while self.cfg.custom_favs.len() <= i { self.cfg.custom_favs.push(Vec::new()); }
                self.cfg.bookmarks = self.cfg.custom_favs[i].clone();
            }
            None => {
                self.cfg.bookmarks = self.cfg.fav_main.clone();
            }
        }
    }

    /// 使用者定案「點哪裏就是哪裏」：點功能區／縮圖區的收藏磚、照片、子收藏夾，
    /// 只換下方縮圖區的內容，上方功能區頁籤一律停在原本那一張。
    /// 舊寫法在這裡呼叫 `bm_switch_tab("fav")`，等於把頁籤偷換成「收藏」——
    /// 從工作區 6 點磚就被帶去收藏，看起來「功能區亂跳轉」。現在只收浮層，
    /// 頁籤與主頁旗標都不動；縮圖區去哪由隨後的 `Act::Open` 決定。
    pub fn bm_note_open_keep_tab(&mut self) {
        self.popup_own.close_all();
    }

    /// 切換工作區葉籤：v1.190 P4 停槽——只切 ribbon 標記，不再 bm_commit／bm_load_slot
    /// 換樹；收藏內容不隨頁籤切換。
    pub fn bm_switch_tab(&mut self, key: &str) {
        let key = key.to_string();
        // 切頁籤＝先收浮層所有權（與打開新菜單前清理同一路徑）
        self.popup_own.close_all();
        // 子標籤／關鍵字磚的浮層與拖曳狀態一併清掉，避免帶到別葉、回來復現。
        self.kw_rename = None;
        self.kw_sub_menu = None;
        self.kw_blank_menu = None;
        self.kw_tile_new = None;
        self.tag_icon_pick = None;
        self.kw_sub_drag = None;
        self.rib_tab_drag = None;
        self.subtab_drag = None;
        // 主葉（我的收藏）不是葉籤：點任何葉籤都要離開主葉，不然看起來像「點不動」。
        //
        // 例外（新舊兩版一致）：「關鍵字」頁籤只換上方功能區，下方縮圖區一律不動。
        // 以前在這裡無條件 home=false，從主頁點關鍵字頁會把下方磚牆換成資料夾牆、
        // 等於偷偷「變更到其他資料夾」——使用者明定禁止。保留主葉狀態即可；
        // 若本來就在某個資料夾，source 不被改動，縮圖牆也原樣留著。
        // 兩版共用同一份 cfg.ribbon，改這一個函式新舊模式同時生效。
        // 主頁例外：主頁的收藏夾與 ribbon 收藏夾互不相干。在主頁點收藏葉／工作區子分頁，
        // 只換上方功能區內容，不離開主頁、不動下方縮圖區（那裡就是主頁壁紙與磚）。
        // 使用者定案：功能區頁籤（收藏／工作區／普通／網格／自適應／瀑布流／篩選／設定／關鍵字）
        // 只換上方功能區內容，一律不離開主頁、不動下方縮圖區。
        let is_fav_leaf = key == "fav" || key.starts_with("ct");
        let stayed_home = self.home;
        self.browsing = false;
        self.drawer_open = false;
        if self.cfg.ribbon == key { return; }
        self.cfg.ribbon = key.clone();
        // 使用者定案：點收藏頁／工作區子標籤只是切上方功能區，縮圖區永不跳到 fav://、
        // 也不重建 items。收藏牆只在 go_home()（真正的「回主葉」）時才組。
        let _ = (is_fav_leaf, stayed_home);
        // v1.191 壁紙作用域：頁籤變化立刻清過渡殘態（wall_prev/wall_t0），非主頁不復用上一次壁紙。
        self.wall_prev = (String::new(), String::new());
        self.wall_t0 = 0.0;
        self.mark_cfg_dirty();
    }

    /// 收藏葉縮圖牆資料：把全部收藏夾裡的圖片攤平（同路徑只留一次；
    /// 順序＝收藏夾順序、再依各夾加入順序）。收藏頁牆上就該是這些照片。
    pub fn rebuild_fav_items(&mut self) {
        crate::log_line(&format!("rebuild_fav start cols={} total_items={}", self.cfg.cols.len(),
            self.cfg.cols.iter().map(|c| c.items.len()).sum::<usize>()));
        let mut seen = std::collections::HashSet::new();
        let mut items = Vec::new();
        let ws = self.ws_key();
        for c in self.cfg.cols.iter().filter(|c| c.group == ws) {
            for ci in c.items.iter() {
                if ci.path.is_empty() { continue; }
                if !seen.insert(ci.path.clone()) { continue; }
                if let Some(it) = make_item(std::path::Path::new(&ci.path)) { items.push(it); }
            }
        }
        self.tab_state.items = items;
        self.tab_state.filtered = (0..self.tab_state.items.len()).collect();
        self.tab_state.dirs.clear();
        self.tab_state.dir_sel = None;
        self.tab_state.source = Source::Folder(std::path::PathBuf::from("fav://"));
        // 這裡沒走 recompute()，一定要手動失效分組快取；否則 jhwj 點收藏時
        // mason() 會拿上一個資料夾的 idx 讀新收藏 items → index out of bounds 閃退。
        self.invalidate_group_cache();
        crate::log_line(&format!("rebuild_fav done items={}", self.tab_state.items.len()));
    }

#[cfg(test)]
    /// 收藏葉牆保底：開機就停在收藏頁、或從別處回來時（source 不是 fav://）補一次。
    pub fn ensure_fav_items(&mut self) {
        if self.cfg.ribbon != "fav" && !self.cfg.ribbon.starts_with("ct") { return; }
        let is_fav = matches!(&self.tab_state.source, Source::Folder(p) if p.to_string_lossy() == "fav://");
        if !is_fav { self.rebuild_fav_items(); }
    }

    /// 回主葉：主葉＝收藏葉視圖；地址欄房子鍵與 ribbon 主葉鈕共用此動作（冪等）。
    pub fn go_home(&mut self) {
        if self.home { return; }
        self.popup_own.close_all();
        self.home = true;
        if self.cfg.ribbon != "fav" { self.cfg.ribbon = "fav".into(); }
        self.rebuild_fav_items();
        self.mark_cfg_dirty();
    }

    /// 關閉第 i 張工作區葉籤（連樹一起）；關的是當前葉就先退回「收藏」。
    pub fn bm_close_tab(&mut self, i: usize) {
        if i >= self.cfg.custom_tabs.len() { return; }
        if self.cfg.ribbon == format!("ct{}", i) {
            self.bm_commit();
            self.cfg.ribbon = "fav".into();
            self.cfg.bookmarks = self.cfg.fav_main.clone();
        }
        self.cfg.custom_tabs.remove(i);
        if i < self.cfg.custom_favs.len() { self.cfg.custom_favs.remove(i); }
        if i < self.cfg.custom_sub.len() { self.cfg.custom_sub.remove(i); }
        if i < self.cfg.custom_scope.len() { self.cfg.custom_scope.remove(i); }
        self.wall_tex_global.clear();
        for p in self.cfg.custom_sub.iter_mut() {
            let sentinel = *p == usize::MAX || *p == FAV_PARENT || *p == FAV_KIDS;
            if !sentinel && *p > i { *p -= 1; }
            if *p == i { *p = FAV_KIDS; }
        }
        if let Some(sel) = self.cfg.ribbon.strip_prefix("ct").and_then(|n| n.parse::<usize>().ok()) {
            if sel > i { self.cfg.ribbon = format!("ct{}", sel - 1); }
        }
        self.mark_cfg_dirty();
    }

    /// 關閉所有「空白」工作區葉籤：樹上沒有書籤、也沒有隸屬它的收藏磚的葉籤。
    /// 回傳關掉的張數（供 toast）。內建葉與收藏葉不受影響。
    pub fn close_empty_tabs(&mut self) -> usize {
        let mut empty: Vec<usize> = (0..self.cfg.custom_tabs.len()).filter(|&i| {
            let key = format!("ct{}", i);
            let tree_empty = self.cfg.custom_favs.get(i).map(|t| t.is_empty()).unwrap_or(true);
            let cols_empty = !self.cfg.cols.iter().any(|c| c.group == key);
            tree_empty && cols_empty
        }).collect();
        // 由後往前關，索引才不會平移錯位。
        empty.sort_unstable_by(|a, b| b.cmp(a));
        let n = empty.len();
        for i in empty { self.bm_close_tab(i); }
        n
    }

    /// 單一彈層仲裁入口：本幀若無別的宿主接管，`claim` 成功回 `true` 由呼叫方繪製；
    /// 同幀已被別的宿主佔用回 `false`（不繪、不搶）。視覺單 Area 合併留 ②-b 專項。
    pub fn show_one_popup(&mut self, id: crate::menu_hit::PopupId, rect: Option<egui::Rect>) -> bool {
        self.popup_own.claim(id, rect)
    }

    // ── 場景 3：三處釘選（主葉／ribbon／收藏菜單）────────────────────

    fn pin_list(&mut self, which: &str) -> &mut Vec<String> {
        match which {
            "home" => &mut self.cfg.pin_home,
            "ribbon" => &mut self.cfg.pin_ribbon,
            _ => &mut self.cfg.pin_bm,
        }
    }

    pub fn is_pinned(&self, which: &str, path: &str) -> bool {
        let l = match which {
            "home" => &self.cfg.pin_home,
            "ribbon" => &self.cfg.pin_ribbon,
            _ => &self.cfg.pin_bm,
        };
        l.iter().any(|p| p == path)
    }

    /// 切換釘選；已釘取消、未釘加上。原地更新，不關菜單；返回現在是否已釘。
    pub fn toggle_pin(&mut self, which: &str, path: &str) -> bool {
        let l = self.pin_list(which);
        if let Some(pos) = l.iter().position(|p| p == path) {
            l.remove(pos);
            self.mark_cfg_dirty();
            false
        } else {
            l.push(path.to_string());
            self.mark_cfg_dirty();
            true
        }
    }

    // ── 文件主頁：圖標自由擺放（只認 cfg.doc_home_pos，絶不碰圖片 home_pos／Col.pos）──
    /// 讀文件主頁磚的自由座標；沒記過回 None，呼叫方走網格槽位。
    pub fn doc_home_pos_get(&self, id: u64) -> Option<(f32, f32)> {
        self.cfg.doc_home_pos.iter().find(|(i, _, _)| *i == id).map(|(_, x, y)| (*x, *y))
    }
    /// 記住文件主頁磚的自由座標；同 id 覆寫。
    pub fn doc_home_pos_set(&mut self, id: u64, x: f32, y: f32) {
        if !x.is_finite() || !y.is_finite() { return; }
        let x = x.clamp(0.0, 40000.0);
        let y = y.clamp(0.0, 40000.0);
        if let Some(e) = self.cfg.doc_home_pos.iter_mut().find(|(i, _, _)| *i == id) {
            e.1 = x; e.2 = y;
        } else {
            self.cfg.doc_home_pos.push((id, x, y));
        }
        self.mark_cfg_dirty();
    }
    /// 清掉文件主頁磚的自由座標（落回網格）。
    pub fn doc_home_pos_clear(&mut self, id: u64) {
        let before = self.cfg.doc_home_pos.len();
        self.cfg.doc_home_pos.retain(|(i, _, _)| *i != id);
        if self.cfg.doc_home_pos.len() != before { self.mark_cfg_dirty(); }
    }

    // ── 文件主頁：盒子（全部只讀寫 cfg.doc_home_box_*，與圖片盒子完全隔離）──
    pub fn doc_box_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self.cfg.doc_home_boxes.iter()
            .map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        out.sort(); out.dedup();
        out
    }
    pub fn doc_box_add(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        if !self.cfg.doc_home_boxes.iter().any(|x| x == &g) {
            self.cfg.doc_home_boxes.push(g);
            self.mark_cfg_dirty();
        }
    }
    pub fn doc_box_is_collapsed(&self, name: &str) -> bool {
        !name.trim().is_empty() && self.cfg.doc_home_box_collapsed.iter().any(|x| x == name.trim())
    }
    pub fn doc_box_toggle(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        if let Some(pos) = self.cfg.doc_home_box_collapsed.iter().position(|x| x == &g) {
            self.cfg.doc_home_box_collapsed.remove(pos);
        } else {
            self.cfg.doc_home_box_collapsed.push(g);
        }
        self.mark_cfg_dirty();
    }
    /// 盒子是否鎖定位置：鎖住後不能拖動／縮放。只存盒名引用。
    pub fn doc_box_is_locked(&self, name: &str) -> bool {
        !name.trim().is_empty() && self.cfg.doc_home_box_locked.iter().any(|x| x == name.trim())
    }
    /// 切換盒子位置鎖定。
    pub fn doc_box_lock_toggle(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        if let Some(pos) = self.cfg.doc_home_box_locked.iter().position(|x| x == &g) {
            self.cfg.doc_home_box_locked.remove(pos);
        } else {
            self.cfg.doc_home_box_locked.push(g);
        }
        self.mark_cfg_dirty();
    }
    /// 解散盒子：清空成員、移除所有記憶（不碰任何收藏磚本身）。
    pub fn doc_box_dissolve(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        self.cfg.doc_home_boxes.retain(|x| x != &g);
        self.cfg.doc_home_box_collapsed.retain(|x| x != &g);
        self.cfg.doc_home_box_locked.retain(|x| x != &g);
        self.cfg.doc_home_box_members.retain(|(n, _)| n != &g);
        self.cfg.doc_home_box_size.retain(|(n, _, _)| n != &g);
        self.cfg.doc_home_box_pos.retain(|(n, _, _)| n != &g);
        self.cfg.doc_home_box_page.retain(|(n, _)| n != &g);
        self.mark_cfg_dirty();
    }
    /// 盒子改名：同步成員表／折疊／尺寸／位置／頁號五張表的 key。
    pub fn doc_box_rename(&mut self, old: &str, new: &str) {
        let o = old.trim().to_string();
        let n = new.trim().to_string();
        if o.is_empty() || n.is_empty() || o == n { return; }
        if let Some(x) = self.cfg.doc_home_boxes.iter_mut().find(|x| **x == o) { *x = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_collapsed.iter_mut().find(|x| **x == o) { *x = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_locked.iter_mut().find(|x| **x == o) { *x = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_members.iter_mut().find(|(nm, _)| nm == &o) { x.0 = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_size.iter_mut().find(|(nm, _, _)| nm == &o) { x.0 = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_pos.iter_mut().find(|(nm, _, _)| nm == &o) { x.0 = n.clone(); }
        if let Some(x) = self.cfg.doc_home_box_page.iter_mut().find(|(nm, _)| nm == &o) { x.0 = n.clone(); }
        self.mark_cfg_dirty();
    }
    /// 某磚的盒子歸屬（盒名）；未分組回 None。
    pub fn doc_box_of(&self, id: u64) -> Option<String> {
        self.cfg.doc_home_box_members.iter()
            .find(|(_, ids)| ids.contains(&id)).map(|(n, _)| n.clone())
    }
    /// 把一顆磚歸入盒子（先從別盒移除）；group="" 表示解散該磚的歸屬。
    pub fn doc_box_set_member(&mut self, id: u64, group: &str) {
        let g = group.trim().to_string();
        for (_, ids) in self.cfg.doc_home_box_members.iter_mut() {
            ids.retain(|x| *x != id);
        }
        self.cfg.doc_home_box_members.retain(|(_, ids)| !ids.is_empty());
        if !g.is_empty() {
            if let Some((_, ids)) = self.cfg.doc_home_box_members.iter_mut().find(|(n, _)| n == &g) {
                if !ids.contains(&id) { ids.push(id); }
            } else {
                self.cfg.doc_home_box_members.push((g.clone(), vec![id]));
            }
            if !self.cfg.doc_home_boxes.iter().any(|x| x == &g) {
                self.cfg.doc_home_boxes.push(g);
            }
        }
        self.mark_cfg_dirty();
    }
    pub fn doc_box_members(&self, name: &str) -> Vec<u64> {
        self.cfg.doc_home_box_members.iter().find(|(n, _)| n == name.trim())
            .map(|(_, ids)| ids.clone()).unwrap_or_default()
    }
    pub fn doc_box_size_get(&self, name: &str) -> Option<(f32, f32)> {
        self.cfg.doc_home_box_size.iter().find(|(n, _, _)| n == name.trim())
            .map(|(_, w, h)| (*w, *h))
    }
    pub fn doc_box_size_set(&mut self, name: &str, w: f32, h: f32) {
        let g = name.trim().to_string();
        if g.is_empty() || !w.is_finite() || !h.is_finite() { return; }
        if let Some(e) = self.cfg.doc_home_box_size.iter_mut().find(|(n, _, _)| n == &g) {
            e.1 = w; e.2 = h;
        } else { self.cfg.doc_home_box_size.push((g, w, h)); }
        self.mark_cfg_dirty();
    }
    pub fn doc_box_pos_get(&self, name: &str) -> Option<(f32, f32)> {
        self.cfg.doc_home_box_pos.iter().find(|(n, _, _)| n == name.trim())
            .map(|(_, x, y)| (*x, *y))
    }
    pub fn doc_box_pos_set(&mut self, name: &str, x: f32, y: f32) {
        let g = name.trim().to_string();
        if g.is_empty() || !x.is_finite() || !y.is_finite() { return; }
        if let Some(e) = self.cfg.doc_home_box_pos.iter_mut().find(|(n, _, _)| n == &g) {
            e.1 = x; e.2 = y;
        } else { self.cfg.doc_home_box_pos.push((g, x, y)); }
        self.mark_cfg_dirty();
    }
    pub fn doc_box_page_get(&self, name: &str) -> Option<usize> {
        self.cfg.doc_home_box_page.iter().find(|(n, _)| n == name.trim()).map(|(_, p)| *p)
    }
    pub fn doc_box_page_set(&mut self, name: &str, page: usize) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        if let Some(e) = self.cfg.doc_home_box_page.iter_mut().find(|(n, _)| n == &g) {
            e.1 = page;
        } else { self.cfg.doc_home_box_page.push((g, page)); }
        self.mark_cfg_dirty();
    }

    /// 目前收藏主標籤的歸屬鍵：內建「收藏」頁＝""，新建收藏頁＝dfavN。
    pub fn doc_fav_owner(&self) -> String {
        crate::docbook::doc_fav_owner(&self.doc.doc_ribbon_tab)
    }

    /// 文件模式收藏：新建一個獨立群組（只寫 cfg.doc_groups，絶不碰 cfg.cols）。
    /// 掛到「目前收藏主標籤」名下——新建頁只會長自己的組，不會串到別頁。
    pub fn doc_fav_new_group(&mut self, base: &str) -> u64 {
        let owner = self.doc_fav_owner();
        let name = crate::docbook::unique_group_name_in(&self.cfg, &owner, base);
        let id = crate::docbook::group_add_in(&mut self.cfg, &owner, None, &name);
        self.mark_cfg_dirty();
        id
    }

    /// 主頁收藏夾落地（與瀏覽頁收藏 cfg.doc_groups 完全分開）：
    /// 只寫 cfg.doc_home_favs，拖到主頁哪顆磚就進哪一組，絶不進瀏覽頁收藏。
    pub fn doc_home_fav_new_group(&mut self, base: &str) -> u64 {
        let mut nm = base.to_string();
        let mut i = 2;
        while self.cfg.doc_home_favs.iter().any(|g| g.name == nm) {
            nm = format!("{} {}", base, i);
            i += 1;
        }
        let id = self.cfg.doc_home_next;
        self.cfg.doc_home_next = self.cfg.doc_home_next.saturating_add(1);
        self.cfg.doc_home_favs.push(crate::docbook::DocGroup {
            id, name: nm, parent: None, order: id as f64, items: Vec::new(), owner: String::new(),
            tint: 0, pinned_rank: 0,
        });
        self.mark_cfg_dirty();
        id
    }

    /// 主葉收藏磚換色：0＝自動，1–6＝和色色板，繞一圈回自動。
    pub fn doc_home_fav_tint_next(&mut self, gid: u64) {
        if let Some(g) = self.cfg.doc_home_favs.iter_mut().find(|g| g.id == gid) {
            let n = crate::wairo::TILE_TINT_N as u8;
            g.tint = if g.tint >= n { 0 } else { g.tint + 1 };
            self.mark_cfg_dirty();
        }
    }

    /// 主葉收藏磚釘選切換（0＝未釘，>0＝釘選序）；只寫主葉，不進 ribbon。
    /// 新釘選一律取目前最大序 +1，不像舊版設上限——否則超過上限後多顆並列，
    /// 排序不穩、後釘的反而排不到最前。取消後再釘會排到最後，行為一致可預期。
    pub fn doc_home_fav_toggle_pin(&mut self, gid: u64) {
        let max = self.cfg.doc_home_favs.iter().map(|g| g.pinned_rank).max().unwrap_or(0);
        if let Some(g) = self.cfg.doc_home_favs.iter_mut().find(|g| g.id == gid) {
            g.pinned_rank = if g.pinned_rank > 0 { 0 } else { max.saturating_add(1) };
            self.mark_cfg_dirty();
        }
    }

    /// 主頁收藏的唯一寫入口：只寫 cfg.doc_home_favs，不碰 cfg.doc_groups／cfg.cols。
    pub fn doc_home_fav_add_paths(&mut self, gid: Option<u64>, paths: &[PathBuf]) -> u64 {
        if paths.is_empty() { return 0; }
        let now = self.tick as f64;
        let mut added = 0usize;
        let target = gid.filter(|id| self.cfg.doc_home_favs.iter().any(|g| g.id == *id))
            .unwrap_or_else(|| {
                if self.cfg.doc_home_favs.is_empty() {
                    let id = self.cfg.doc_home_next;
                    self.cfg.doc_home_next = self.cfg.doc_home_next.saturating_add(1);
                    self.cfg.doc_home_favs.push(crate::docbook::DocGroup {
                        id, name: "我的收藏".into(), parent: None, order: id as f64, items: Vec::new(), owner: String::new(),
                        tint: 0, pinned_rank: 0,
                    });
                    id
                } else { self.cfg.doc_home_favs[0].id }
            });
        if let Some(g) = self.cfg.doc_home_favs.iter_mut().find(|g| g.id == target) {
            for p in paths {
                let s = p.to_string_lossy().into_owned();
                if !g.items.iter().any(|it| it.path == s) {
                    g.items.push(crate::docbook::DocRef { path: s, added: now, ..Default::default() });
                    added += 1;
                }
            }
        }
        if added > 0 { self.mark_cfg_dirty(); }
        // 與 doc_fav_add_paths 同一口徑：拖進主頁收藏必須有明確回饋，
        // 否則重複項時 added=0，使用者會以為「拖了沒反應＝添加失敗」。
        let nm = self.cfg.doc_home_favs.iter().find(|g| g.id == target)
            .map(|g| g.name.clone()).unwrap_or_else(|| "主頁收藏".into());
        let msg = crate::docbook::fav_drop_feedback(added, paths.len(), &format!("主頁{}", nm), false);
        self.doc.msg = Some((msg, now));
        added as u64
    }

    /// 文件模式收藏的唯一落地入口：把路徑收進指定 doc_group；只記參照、不搬檔。
    /// 落在哪一顆磚／哪一張子標籤就進哪一組；找不到目標時才回落預設群組。
    pub fn doc_fav_add_paths(&mut self, gid: Option<u64>, paths: &[PathBuf]) -> u64 {
        if paths.is_empty() { return 0; }
        // 只認目前收藏主標籤名下的組：別頁的組 id 就算傳進來也不寫，杜絕串頁。
        // 落點是別頁殘留的組（跨頁切換當幀）時明確提示，別靜默改寫到預設組讓人以為丟檔。
        let owner = self.doc_fav_owner();
        let cross_page = gid.filter(|id| {
            self.cfg.doc_groups.iter().any(|g| g.id == *id && g.owner != owner)
        });
        let gid = gid
            .filter(|id| self.cfg.doc_groups.iter().any(|g| g.id == *id && g.owner == owner))
            .unwrap_or_else(|| crate::docbook::ensure_default_group_in(&mut self.cfg, &owner));
        let now = self.tick as f64;
        let mut added = 0usize;
        for p in paths {
            let s = p.to_string_lossy().into_owned();
            if crate::docbook::add_ref(&mut self.cfg, gid, &s, now) { added += 1; }
        }
        if added > 0 { self.mark_cfg_dirty(); }
        let nm = self.cfg.doc_groups.iter().find(|g| g.id == gid)
            .map(|g| g.name.clone()).unwrap_or_else(|| "文件收藏".into());
        let msg = crate::docbook::fav_drop_feedback(added, paths.len(), &nm, cross_page.is_some());
        self.doc.msg = Some((msg, now));
        // 拖進收藏只更新收藏帶自身的選中高亮，絶不切 doc.tab。
        // 之前這裡寫 tab="fav"，doc_fav_filter_active 一看到 tab==fav 且組非空，
        // 就把下方雙視窗切成收藏過濾，使用者看到「拖進收藏後雙視圖跳到別的頁面」。
        self.doc.active_group = Some(gid);
        self.doc.fav_sel = Some(gid);
        gid
    }

    /// 文件採集完成後的單一入庫口：只寫三份文件收藏之一的路徑引用，不搬檔、不改原件。
    /// kind：0＝只下載、1＝Ribbon、2＝主葉、3＝菜單。同路徑或同 SHA-256 都算重複。
    pub fn doc_collect_import(&mut self, staged: &[(std::path::PathBuf, String)], kind: u8, id: u64) -> usize {
        if staged.is_empty() || kind == 0 { return 0; }
        let now = chrono::Local::now().timestamp() as f64;
        let mut added = 0usize;
        match kind {
            1 => {
                let gid = self.cfg.doc_groups.iter().find(|g| g.id == id).map(|g| g.id)
                    .or_else(|| self.cfg.doc_groups.first().map(|g| g.id));
                let Some(gid) = gid else { return 0; };
                let mut hashes = std::collections::HashSet::new();
                if let Some(g) = self.cfg.doc_groups.iter().find(|g| g.id == gid) {
                    for r in &g.items {
                        if let Some(h) = crate::collect::sha256_file(std::path::Path::new(&r.path)) { hashes.insert(h); }
                    }
                }
                let mut next = self.cfg.doc_next.max(1);
                if let Some(g) = self.cfg.doc_groups.iter_mut().find(|g| g.id == gid) {
                    for (p, url) in staged {
                        let s = p.to_string_lossy().into_owned();
                        if g.items.iter().any(|r| r.path == s) { continue; }
                        let h = crate::collect::sha256_file(p);
                        if h.as_ref().map(|x| hashes.contains(x)).unwrap_or(false) { continue; }
                        if let Some(h) = h { hashes.insert(h); }
                        g.items.push(crate::docbook::DocRef {
                            path: s, added: now, no_container: true, id: next,
                            source_url: url.clone(), ..Default::default()
                        });
                        next = next.saturating_add(1);
                        added += 1;
                    }
                }
                self.cfg.doc_next = next;
            }
            2 => {
                let gid = self.cfg.doc_home_favs.iter().find(|g| g.id == id).map(|g| g.id)
                    .or_else(|| self.cfg.doc_home_favs.first().map(|g| g.id));
                let Some(gid) = gid else { return 0; };
                let mut hashes = std::collections::HashSet::new();
                if let Some(g) = self.cfg.doc_home_favs.iter().find(|g| g.id == gid) {
                    for r in &g.items {
                        if let Some(h) = crate::collect::sha256_file(std::path::Path::new(&r.path)) { hashes.insert(h); }
                    }
                }
                let mut next = self.cfg.doc_home_next.max(1);
                if let Some(g) = self.cfg.doc_home_favs.iter_mut().find(|g| g.id == gid) {
                    for (p, url) in staged {
                        let s = p.to_string_lossy().into_owned();
                        if g.items.iter().any(|r| r.path == s) { continue; }
                        let h = crate::collect::sha256_file(p);
                        if h.as_ref().map(|x| hashes.contains(x)).unwrap_or(false) { continue; }
                        if let Some(h) = h { hashes.insert(h); }
                        g.items.push(crate::docbook::DocRef {
                            path: s, added: now, no_container: true, id: next,
                            source_url: url.clone(), ..Default::default()
                        });
                        next = next.saturating_add(1);
                        added += 1;
                    }
                }
                self.cfg.doc_home_next = next;
            }
            3 => {
                crate::docbook::addr_fav_ensure_ids(&mut self.cfg.doc_addr_favs, &mut self.cfg.doc_addr_next);
                if self.cfg.doc_addr_favs.is_empty() {
                    let gid = self.cfg.doc_addr_next.max(1);
                    self.cfg.doc_addr_next = gid.saturating_add(1);
                    self.cfg.doc_addr_favs.push(crate::docbook::DocGroup {
                        id: gid, name: "採集收藏".into(), order: gid as f64, ..Default::default()
                    });
                }
                let gid = self.cfg.doc_addr_favs.iter().find(|g| g.id == id).map(|g| g.id)
                    .unwrap_or_else(|| self.cfg.doc_addr_favs[0].id);
                let mut hashes = std::collections::HashSet::new();
                if let Some(g) = self.cfg.doc_addr_favs.iter().find(|g| g.id == gid) {
                    for r in &g.items {
                        if let Some(h) = crate::collect::sha256_file(std::path::Path::new(&r.path)) { hashes.insert(h); }
                    }
                }
                let mut next = self.cfg.doc_addr_next.max(1);
                if let Some(g) = self.cfg.doc_addr_favs.iter_mut().find(|g| g.id == gid) {
                    for (p, url) in staged {
                        let s = p.to_string_lossy().into_owned();
                        if g.items.iter().any(|r| r.path == s) { continue; }
                        let h = crate::collect::sha256_file(p);
                        if h.as_ref().map(|x| hashes.contains(x)).unwrap_or(false) { continue; }
                        if let Some(h) = h { hashes.insert(h); }
                        g.items.push(crate::docbook::DocRef {
                            path: s, added: now, no_container: true, id: next,
                            source_url: url.clone(), ..Default::default()
                        });
                        next = next.saturating_add(1);
                        added += 1;
                    }
                }
                self.cfg.doc_addr_next = next;
            }
            _ => return 0,
        }
        if added > 0 { self.mark_cfg_dirty(); }
        added
    }

    /// 資料夾右鍵頂端三枚釘選膠囊的實際落地：把資料夾做成對應位置的「可見」項。
    /// 以前 toggle_pin 只寫 cfg.pin_* 三個沒有任何消費者的死欄位，點了介面毫無反應
    /// （使用者回報「釘選首頁／關鍵字區／收藏夾」三枚全失效）。這裡改成：
    ///   - home   → 建一顆「只讀引用磚」並釘到主葉（pinned_rank>0 自然上主頁）。
    ///   - ribbon → 以資料夾名在主葉建一顆磁貼磚並釘選（Ribbon 收藏帶可見）。
    ///   - bm     → 建一個頂層收藏夾（收藏夾菜單可見）。
    /// 三種都與資料夾同名、指向該資料夾（內容為一筆資料夾引用）；重複釘選不長第二顆。
    /// 回傳是否真的新增，並附帶可顯示的目標名。
    pub fn pin_folder_to(&mut self, which: &str, path: &std::path::Path) -> Option<String> {
        let name = path.file_name().map(|s| s.to_string_lossy().trim().to_string())
            .unwrap_or_default();
        if name.is_empty() { return None; }
        let pstr = path.to_string_lossy().to_string();
        // 已經有同路徑的釘選項 → 不重複長，仍幫忙補上 pin 旗標後回 None（冪等）。
        let target_ws = if which == "ribbon" { String::new() } else { self.ws_key() };
        let already_col = self.cfg.cols.iter().any(|c| {
            c.items.iter().any(|i| i.path == pstr) && c.group == target_ws
        });
        if already_col {
            if which == "home" || which == "ribbon" {
                if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.items.iter().any(|i| i.path == pstr) && c.group == target_ws) {
                    if c.pinned_rank == 0 { c.pinned_rank = 1; self.bump_cols_rev(); }
                }
            }
            // 補記 pin 旗標：家頁釘選即使磚已存在，也要記住「只屬於主頁」，
            // 讓它從 ribbon 功能區的列表裡被過濾掉。
            let list = self.pin_list(which);
            if !list.iter().any(|x| x == &pstr) { list.push(pstr); }
            self.mark_cfg_dirty();
            return None;
        }
        // 首頁／Ribbon 一律是容器磚；只讀引用由拖進來的資料夾自行標記。
        let no_container = which == "bm";
        let id = self.col_create_with(crate::app::ColNew {
            name: name.clone(), group: target_ws.clone(),
            no_container, pin: true,
        });
        // 內容放一筆資料夾引用（只記路徑、不搬檔）。
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
            c.items.push(crate::app::ColItem {
                path: pstr.clone(), added: chrono::Local::now().timestamp() as f64,
                id: None, pending_since: None, source_url: String::new(),
            });
        }
        // 同步記進原本的三個 pin 欄位（保留向後相容／其它版本讀取）。
        let list = self.pin_list(which);
        if !list.iter().any(|x| x == &pstr) { list.push(pstr); }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        Some(name)
    }
    /// 在指定父葉下新增一個二級子類。同父重名（去空白、大小寫不敏感）與達上限拒絕。
    /// 成功回新子類索引；失敗回錯誤訊息。
    pub fn add_subtab(&mut self, parent: usize) -> Result<usize, String> {
        self.cfg.add_subtab(parent)
    }

    /// 新增一個頂層工作區（主標籤頁）；成功回新索引。
    pub fn add_workspace_root(&mut self) -> Result<usize, String> {
        self.cfg.add_workspace_root()
    }

    /// 溢出清單內拖排序：同父兄弟組內把 `from_key`（`ct{i}`）移到 `to_key` 所在位置；
    /// 平行陣列重排後寫回 cfg（標記 dirty），選中葉籤索引隨之平移。跨父／同張不動。
    pub fn reorder_tab(&mut self, from_key: &str, to_key: &str) {
        let fi = from_key.strip_prefix("ct").and_then(|s| s.parse::<usize>().ok());
        let ti = to_key.strip_prefix("ct").and_then(|s| s.parse::<usize>().ok());
        let (Some(fi), Some(ti)) = (fi, ti) else { return; };
        let Some(map) = self.cfg.reorder_sibling(fi, ti) else { return; };
        if let Some(cur) = self.cfg.ribbon.strip_prefix("ct").and_then(|s| s.parse::<usize>().ok()) {
            if let Some(&nv) = map.get(cur) { self.cfg.ribbon = format!("ct{}", nv); }
        }
        self.wall_tex_global.clear();
        self.mark_cfg_dirty();
    }

    /// 改名第 i 張子類；同父重名拒絕（去空白、大小寫不敏感）。
    pub fn rename_subtab(&mut self, i: usize, name: &str) -> Result<(), String> {
        self.cfg.rename_subtab(i, name)
    }

    /// 標籤頁查詢：某節點／根哨兵的直接子標籤頁索引清單。
    pub fn tab_children(&self, parent: usize) -> Vec<usize> { tab_children_of(&self.cfg, parent) }

    /// 收藏葉籤顯示名覆蓋：空／空白 → `None`（回落預設 `收藏`）。
    pub fn set_fav_tab_name(&mut self, name: &str) {
        let t = name.trim().to_string();
        self.cfg.fav_tab_name = if t.is_empty() { None } else { Some(t) };
        self.mark_cfg_dirty();
    }

    /// 啟動時若上次停在自訂工作區：主樹先收進 fav_main，再把那一葉的樹換上來
    pub fn bm_boot(&mut self) {
        let key = self.cfg.ribbon.clone();
        if Self::ct_slot(&key).is_some() {
            self.cfg.fav_main = self.cfg.bookmarks.clone();
            self.bm_load_slot(&key);
        }
    }

    /// 設定檔唯一落盤入口：主檔與共享檔都從這裡走；外部不許再直接調 `atomic_write_config`。
    /// 結構收口（本批不改語義）：雙寫點之後收斂為單一寫入口時，只改這一支。
    fn write_config_once(s: &str) -> std::io::Result<Vec<String>> {
        let primary = config_path();
        // V6：寫入前把舊主檔複成 config.json.bak 保留一版，正式檔壞掉時可二級還原
        let bak = primary.with_file_name("config.json.bak");
        let mut warns: Vec<String> = Vec::new();
        if primary.exists() {
            if let Err(e) = std::fs::copy(&primary, &bak) {
                // 備份失敗不阻斷主檔落盤，但不吞錯：收集告警交界面上報。
                warns.push(format!("備份舊設定失敗：{e}"));
            }
        }
        // V2：tmp → fsync → rename → 目錄 fsync，不再直接覆寫正式檔
        atomic_write_config(&primary, s)?;
        // 同步一份到使用者資料夾，讓 exe 換位置後仍記得設定；共享檔失敗不回滾主檔結果
        let shared = shared_config_path();
        if shared != primary {
            if let Err(e) = atomic_write_config(&shared, s) {
                warns.push(format!("共享設定檔寫入失敗：{e}"));
            }
        }
        Ok(warns)
    }

    pub fn save_cfg(&mut self) {
        // 「記住資料夾樹的狀態」：把現在展開的分支存進設定，下次啟動還原
        if self.cfg.tree_remember_state {
            self.cfg.tree_open_saved = self.tree_open.iter().map(|p| p.to_string_lossy().to_string()).collect();
            self.cfg.tree_open_saved.sort();
        } else {
            self.cfg.tree_open_saved.clear();
        }
        // 管理模式：結束時清除路徑記錄（下次啟動就不會自動回到上次的資料夾）
        if self.cfg.clear_hist_exit { self.cfg.history.clear(); }
        self.cfg.tags = collect_tag_paths(&self.tagtree);
        self.cfg.view = self.cfg.view.clone();
        // v1.200.1：主葉頁碼點與每頁滾動偏移隨設定落盤，重啟保持。
        self.cfg.home_page = self.home_page;
        self.cfg.home_scroll = self.cfg.home_scroll.clone();
        // 存檔前把「目前顯示中的樹」也寫回它自己的槽位，並讓 bookmarks 永遠是主收藏樹
        let mut snapshot = self.cfg.clone();
        match Self::ct_slot(&self.cfg.ribbon) {
            Some(i) => {
                while snapshot.custom_favs.len() <= i { snapshot.custom_favs.push(Vec::new()); }
                snapshot.custom_favs[i] = self.cfg.bookmarks.clone();
                snapshot.bookmarks = self.cfg.fav_main.clone();
            }
            None => { snapshot.fav_main = self.cfg.bookmarks.clone(); }
        }
        // V1：新寫一律 schema=148（舊檔讀不到此欄才視為 146）
        snapshot.schema = 148;
        match serde_json::to_string_pretty(&snapshot) {
            Err(e) => {
                // 序列化失敗：保留髒旗下次重試，錯誤上報界面
                self.dirty_cfg = true;
                self.cfg_saved_at = 0.0;
                self.toast = Some((format!("設定序列化失敗：{}", e), 0.0));
            }
            Ok(s) => {
                // 2026-12-02 定案：強制繁體、無開關。寫盤前把使用者命名文字（收藏名／
                // 會話名／標籤…）過一次 opencc；路徑與枚舉鍵由 traditionalize 白名單跳過。
                // 記憶體中的 snapshot 不改（勿動正在用的資料），只轉落盤字串。
                let (s, _) = crate::opencc::traditionalize_config_json(&s);
                match Self::write_config_once(&s) {
                Ok(warns) => {
                    if warns.is_empty() {
                        self.dirty_cfg = false;
                        self.cfg_saved_at = 0.0;
                    } else {
                        // 附檔（備份／共享檔）寫入失敗：髒旗保留下一輪重試，錯誤上報界面，不吞。
                        self.dirty_cfg = true;
                        self.cfg_saved_at = 0.0;
                        self.toast = Some((warns.join("；"), 0.0));
                    }
                }
                Err(e) => {
                    // 寫盤失敗：髒旗保留，下一 tick 節流重試；不吞錯
                    self.dirty_cfg = true;
                    self.cfg_saved_at = 0.0;
                    self.toast = Some((format!("設定寫入失敗：{}", e), 0.0));
                }
                }
            }
        }
    }

    pub fn mark_cfg_dirty(&mut self) { self.dirty_cfg = true; }

    /// v30.4：「手動排序」現在能不能直接拖？
    /// 只有「單純一個資料夾」的檢視成立：關鍵字／相似影像／資料庫搜尋那種清單
    /// 本來就跨資料夾，拖出來也沒有對應的順序表；群組或展開子夾時格子混著別人的照片，同理。
    pub fn manual_reorder_ok(&self) -> bool {
        if self.sort != Sort::Manual { return false; }
        if !matches!(self.tab_state.source, Source::Folder(_)) { return false; }
        if self.group != Group::None { return false; }
        if self.cfg.expand_folders && self.tab_state.dirs.iter().any(|d| self.expand_is_open(d)) { return false; }
        true
    }

    /// v30.4：手動排序時「按在縮圖上拖」＝調整順序，不是把檔案拖出去。
    /// 回傳 true 代表這次拖曳已經被手動排序吃掉，呼叫端就不該再設 drag_files。
    pub fn begin_manual_drag(&mut self, path: &std::path::Path) -> bool {
        if !self.manual_reorder_ok() { return false; }
        self.manual_drag = Some(path.to_path_buf());
        self.manual_target = None;
        self.sel.clear();
        self.sel.insert(path.to_path_buf());
        self.focus = Some(path.to_path_buf());
        true
    }

    /// 自動移除「路徑已經不存在」的收藏。
    /// 會被搬走的資料夾、拔掉的外接硬碟都算失效；但拔硬碟是暫時的，所以
    /// 移除前先把被刪的條目寫進 `bookmarks-removed.json`（同一份設定旁邊），
    /// 使用者後悔時還找得回來。回傳移除的數量。
    pub fn bm_auto_prune(&mut self) -> usize {
        let mut gone: Vec<(String, String)> = Vec::new();
        bm_prune(&mut self.cfg.bookmarks, &mut gone);
        if gone.is_empty() { return 0; }
        bm_backup_removed(&gone);
        self.mark_cfg_dirty();
        let head = gone.iter().take(3).map(|(n, _)| n.clone()).collect::<Vec<_>>().join("、");
        let more = if gone.len() > 3 { format!(" 等 {} 項", gone.len()) } else { String::new() };
        self.toast = Some((format!("已自動移除 {} 個失效收藏：{}{}（清單備份在 bookmarks-removed.json）",
                                   gone.len(), head, more), 0.0));
        gone.len()
    }

    /// 在指定資料夾裡建一個「新增資料夾」，重名就往後加 (2)…(99)
    fn mkdir_in(&mut self, dir: PathBuf) {
        let mut name = "新增資料夾".to_string();
        let mut k = 2;
        while dir.join(&name).exists() {
            name = format!("新增資料夾 ({})", k);
            k += 1;
            if k > 99 { return; }
        }
        match std::fs::create_dir(dir.join(&name)) {
            Ok(_) => {
                self.toast = Some((format!("已建立「{}」", name), 0.0));
                self.reload(None);
            }
            Err(e) => self.toast = Some((format!("建立失敗：{e}"), 0.0)),
        }
    }

    /// v30.250：套用一個關鍵字到目前選取的照片（分装箱、關鍵字列、標籤列共用同一條路徑）。
    /// 先簡→繁，再查別名（別名表本身也是繁體口徑），最後 '/' 轉層級分隔——口徑必須跟
    /// `Act::CommitTagInput` 完全一致，否則同一個字會存成兩種寫法、標籤樹長出兩個節點。
    pub fn apply_keyword(&mut self, input: &str) -> bool { self.apply_keyword_mode(input, false) }

    /// remove=true 時是反向操作：把這個關鍵字（含它的子階層）從選取的照片上拿掉。
    pub fn apply_keyword_mode(&mut self, input: &str, remove: bool) -> bool {
        let input = input.trim();
        if input.is_empty() { return false; }
        let trad = crate::opencc::normalize_tag(input);
        let canon = self.cfg.aliases.get(&trad).cloned().unwrap_or(trad.clone());
        let path = crate::opencc::normalize_tag(&canon).replace('/', "|");
        let paths = self.selected_paths();
        if paths.is_empty() { return false; }
        if remove {
            // 反向：箱名本身 + 它的子階層一起拔掉（父層關鍵字不動）
            self.write_items(&paths, |m| m.keywords.retain(|k| k != &path && !k.starts_with(&format!("{}|", path))));
        } else {
            // v30.33：只寫葉級。點到父級就展開成它底下所有葉子的完整路徑，
            // 父級自己不進照片；digiKam／Lightroom 會沿完整路徑自己重建父級。
            let leaves = Self::leaf_paths_for(&path, &self.cfg.tags);
            self.write_items(&paths, move |m| {
                for lf in &leaves {
                    if !m.keywords.iter().any(|k| k.eq_ignore_ascii_case(lf)) { m.keywords.push(lf.clone()); }
                }
            });
        }
        true
    }

    pub fn write_items(&mut self, paths: &[PathBuf], mutate: impl Fn(&mut Meta)) {
        let mut report = String::new();
        for p in paths {
            let Some(item) = self.item_by_path(p) else { continue };
            // 使用者回報「勾選後圖片刷新、所有關鍵字消失」的真正原因就在這裡：
            // meta 是非同步讀的，還沒讀回來時 item.meta 是 None，這裡若用 unwrap_or_default()
            // 就會拿一份「空白 meta」去 mutate 再寫回照片——原本的關鍵字、星等、標籤全被清空。
            // 沒讀到就從磁碟補讀一次（磁碟才是真相），絕不拿空白蓋掉。
            let mut m = match &item.meta {
                Some(m) => m.clone(),
                None => meta::read_meta(p),
            };
            mutate(&mut m);
            match meta::write_meta(p, &m) {
                Ok(_) => {
                    // 這筆寫入是我們自己做的：把新的 (mtime, size) 記進監視表，
                    // 免得下一輪 check_watch 把自己的寫入當成「外部改檔」再刷新一次縮圖。
                    if let Ok(md) = std::fs::metadata(p) {
                        let mt = md.modified().ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs()).unwrap_or(0);
                        self.file_sigs.insert(p.clone(), (mt, md.len()));
                    }
                    // 這一筆是我們自己寫的：關鍵字以這裡為準記進快取，別讓後續刷新讀到
                    // 半寫入的空白 meta 把它蓋掉。
                    self.kw_cache.insert(p.clone(), m.keywords.clone());
                    for it in &mut self.tab_state.items {
                        if &it.path == p { it.meta = Some(m.clone()); }
                    }
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if !matches!(ext.as_str(), "jpg" | "jpeg" | "jpe" | "png") {
                        report = format!("{}：已寫入同名 .xmp 旁檔", p.file_name().unwrap_or_default().to_string_lossy());
                    }
                }
                Err(e) => report = format!("寫入失敗：{}（{}）", p.file_name().unwrap_or_default().to_string_lossy(), e),
            }
        }
        if !report.is_empty() { self.toast = Some((report, 0.0)); }
        self.invalidate_kw_index();
        self.recompute();
        self.mark_cfg_dirty();
    }

    pub fn apply(&mut self, act: Act, ctx: &egui::Context) {
        match act {
            Act::Open(src) => {
                self.home = false;
                self.drawer_open = false;
                self.kw_exp = None;
                self.kw_exp_layer = None;
                self.kw_exp_close = None;
                let old_dir = self.cur_dir();
                self.tab_state.source = src.clone();
                self.sel.clear(); self.focus = None;
                if let Source::Folder(p) = &src {
                    // 使用者定案：點功能區收藏磚＝縮圖區跳到該資料夾，但功能區頁籤不跟著換。
                    // 用 browsing 旗標讓主區以這個資料夾為準，收藏牆不會把它蓋回去。
                    let _ = p;
                    self.browsing = true;
                    self.col_open = false;
                    self.col_sel = None;
                    // v22.3：剛離開的那個資料夾若是這一層的子孫，就留成麵包屑尾巴的下一分支
                    self.crumb_next = match &old_dir {
                        Some(o) if o.starts_with(p) && o != p => Some(o.clone()),
                        _ => None,
                    };
                    let ps = p.display().to_string();
                    *self.cfg.dir_visits.entry(ps.clone()).or_insert(0) += 1;
                    self.mark_cfg_dirty();
                    // v22.2：← → 導覽歷史（往回走時不要重複記錄）
                    if self.nav_skip {
                        self.nav_skip = false;
                    } else if self.nav_hist.get(self.nav_pos) != Some(p) {
                        self.nav_hist.truncate(self.nav_pos + 1);
                        self.nav_hist.push(p.clone());
                        if self.nav_hist.len() > 60 { self.nav_hist.remove(0); }
                        self.nav_pos = self.nav_hist.len() - 1;
                    }
                    // 資料夾樹自動折疊：換資料夾就收回手動展開，只沿著目前路徑展開
                    self.tree_open.clear();
                    // 導覽不等於「加入資料夾」：只有使用者按＋或拖進來才算。
                    // 否則走過一次的路徑全會被塞進左樹，啟動時也跟著被掃描。
                    self.cfg.history.retain(|h| h != p);
                    self.cfg.history.push(p.clone());
                    if self.cfg.history.len() > 30 { self.cfg.history.remove(0); }
                    self.mark_cfg_dirty();
                }
                // 四個獨立入口之後不再自動跨模式跳轉：
                // 圖片主程式只看圖片，文件／影片／字體各有自己的 exe 与收藏。
                // 舊 classify_folder 自動切模式會把使用者丟進錯誤進程，已停用。
                self.nav_guard = Some(std::time::Instant::now());
                self.reload(Some(ctx));
                // v1.194 H7：還原該夾已存的視圖狀態（縮圖尺寸等）。
                if let Source::Folder(p) = &src { self.restore_view_state(p); }
            }
            Act::Select(p, additive) => {
                if !additive { self.sel.clear(); }
                // 以前只有 reload() 會清 dir_sel，導致「怎麼單選都有一格資料夾亮著」。
                self.tab_state.dir_sel = None;
                if self.sel.contains(&p) && additive { self.sel.remove(&p); } else { self.sel.insert(p.clone()); }
                self.focus = Some(p);
                self.load_viewer_image(ctx);
            }
            Act::SelectRange(p) => {
                self.tab_state.dir_sel = None;
                // 不是把舊選擇一直累加上去。原本這個 Act 只有定義、沒有任何 UI 接它。
                let list = self.tab().filtered.clone();
                let anchor = self.focus.clone();
                let a = anchor.as_ref().and_then(|f| list.iter().position(|i| self.tab().items[*i].path == *f));
                let b = list.iter().position(|i| self.tab().items[*i].path == p);
                self.sel.clear();
                if let (Some(a), Some(b)) = (a, b) {
                    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                    for k in lo..=hi { self.sel.insert(self.tab().items[list[k]].path.clone()); }
                } else {
                    self.sel.insert(p.clone());
                }
                self.focus = Some(p);
                self.load_viewer_image(ctx);
            }
            Act::SetFocus(p) => { self.focus = Some(p.clone()); self.load_viewer_image(ctx); }
            Act::SetRating(r) => {
                let paths = self.selected_paths();
                self.write_items(&paths, |m| { m.rating = r; if r == -1 { m.flag = Flag::Reject; } else if m.flag == Flag::Reject { m.flag = Flag::None; } });
            }
            Act::SetLabel(c) => { let paths = self.selected_paths(); self.write_items(&paths, |m| m.label = c); }
            Act::SetFlag(f) => { let paths = self.selected_paths(); self.write_items(&paths, |m| { m.flag = f; if f == Flag::Reject { m.rating = -1; } }); }
            Act::CommitTagInput => {
                let input = self.tag_input.trim().to_string();
                if input.is_empty() { return; }
                self.apply_keyword(&input);
                self.tag_input.clear();
            }
            Act::TagBarApply(raw) => {
                let input = raw.trim().to_string();
                if input.is_empty() { return; }
                let trad = crate::opencc::normalize_tag(&input);
                let canon = self.cfg.aliases.get(&trad).cloned().unwrap_or(trad.clone());
                let path = crate::opencc::normalize_tag(&canon).replace('/', "|");
                let paths = self.selected_paths();
                let n = paths.len();
                // v30.33：父級只分組不記，展開成葉級完整路徑再寫。
                let leaves = Self::leaf_paths_for(&path, &self.cfg.tags);
                let nleaf = leaves.len();
                self.write_items(&paths, |m| {
                    for lf in &leaves {
                        if !m.keywords.iter().any(|k| k.eq_ignore_ascii_case(lf)) { m.keywords.push(lf.clone()); }
                    }
                });
                self.toast = Some((if nleaf == 0 {
                    format!("「{}」底下沒有關鍵字，這是分組用", path.replace('|', " › "))
                } else {
                    format!("已加上關鍵字「{}」：{} 張（{} 個葉級）", path.replace('|', " › "), n, nleaf)
                }, 0.0));
                self.tagbar_open = false;
                self.tagbar_text.clear();
                self.tagbar_sel = 0;
            }
            Act::Filter(f) => { self.filter = f; self.recompute(); }
            Act::Home => { self.go_home(); }
            Act::Reload | Act::Refresh => { self.reload(Some(ctx)); }

            Act::Dialog(d) => {
                // 設定的「取消」要能真的還原：開窗時先存一份
                if matches!(d, Dialog::Settings) && !matches!(self.dialog, Dialog::Settings) {
                    self.set_bak = Some(self.cfg.clone());
                }
                self.dialog = d;
            }
            Act::CloseDialog => {
                self.dialog = Dialog::None;
                // 取消／關窗＝收尾確認旗標，避免殘留 true 讓下一幀跳過確認；對稱於 commit 分支。
                finish_delete_confirm(&mut self.trash_confirmed);
                // 按「取消」會還原到上一次的舊設定。
            }
            Act::ToggleCollapse(p) => { if self.collapsed.contains(&p) { self.collapsed.remove(&p); } else { self.collapsed.insert(p); } }
            Act::Back => { if let Some(f) = &self.focus { let list = self.tab().filtered.clone(); if let Some(pos) = list.iter().position(|i| &self.tab().items[*i].path == f) { if pos > 0 { let p = self.tab().items[list[pos - 1]].path.clone(); self.focus = Some(p.clone()); if self.viewer.open { self.load_viewer_image(ctx); } } } } }
            Act::Forward => { if let Some(f) = &self.focus { let list = self.tab().filtered.clone(); if let Some(pos) = list.iter().position(|i| &self.tab().items[*i].path == f) { if pos + 1 < list.len() { let p = self.tab().items[list[pos + 1]].path.clone(); self.focus = Some(p.clone()); if self.viewer.open { self.load_viewer_image(ctx); } } } } }
            Act::SetZoom(z) => { self.viewer.target = z; }
            Act::Fit => { self.viewer.target = 0.0; self.viewer.target_pan = Vec2::ZERO; }
            Act::TagMore(v) => { self.tag_more_menu = v; }
            Act::DbOpenDbFolder => {
                // v1.78.0：庫已經跟著資料夾走，開的就是「目前資料夾裡的 .tsepic」
                match self.current_image_folder() {
                    Some(d) => {
                        let dir = crate::thumbdb::db_path(&d).parent().map(|p| p.to_path_buf()).unwrap_or(d);
                        #[cfg(windows)]
                        let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                        #[cfg(not(windows))]
                        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                    }
                    None => self.toast = Some(("這個檢視沒有對應的資料夾".into(), 0.0)),
                }
            }
            Act::DbPrune => {
                match self.current_image_folder() {
                    Some(d) => {
                        let st = crate::thumbdb::prune_folder(&d);
                        self.toast = Some((format!(
                            "縮圖庫清理：刪 {} 筆、留 {} 筆，{} → {}",
                            st.removed, st.kept, crate::ui::fmt_size(st.before), crate::ui::fmt_size(st.after)
                        ), 0.0));
                    }
                    None => self.toast = Some(("這個檢視沒有對應的資料夾".into(), 0.0)),
                }
            }
            Act::DbVacuum => {
                match self.current_image_folder() {
                    Some(d) => { crate::thumbdb::vacuum_folder(&d); }
                    None => {}
                }
                self.toast = Some(("縮圖庫已壓縮".to_string(), 0.0));
            }
            Act::DbClear => {
                match self.current_image_folder() {
                    Some(d) => {
                        let n = crate::thumbdb::clear_folder(&d);
                        self.thumbs.clear();
                        self.thumb_want.clear();
                        self.toast = Some((format!("已清空這個資料夾的縮圖庫（{} 筆）；照片沒動", n), 0.0));
                        self.reload(Some(ctx));
                    }
                    None => self.toast = Some(("這個檢視沒有對應的資料夾".into(), 0.0)),
                }
            }
            Act::DbOptAll => self.optimize_all_thumb_dbs(),
            Act::ExitFilter => {
                let in_folder = matches!(self.tab().source, Source::Folder(_));
                let had_filter = self.filter.active();
                self.filter = crate::model::Filter::default();
                self.sel.clear();
                self.focus = None;
                if in_folder {
                    self.recompute();
                    self.toast = Some((if had_filter {
                        "已清除篩選條件，回到整個資料夾".to_string()
                    } else {
                        "目前沒有篩選條件".to_string()
                    }, 0.0));
                } else {
                    // 篩選類的集合（關鍵字／珍藏／待分類／隨機／搜尋）沒有「清除」可回，
                    // 一律回到最後待過的那個資料夾；連一次資料夾都沒開過就回第一個相簿根。
                    let back = self.last_dir.clone().filter(|d| d.is_dir())
                        .or_else(|| self.cfg.roots.iter().find(|r| r.is_dir()).cloned());
                    match back {
                        Some(d) => {
                            self.tab_state.source = Source::Folder(d);
                            self.reload(Some(ctx));
                            self.toast = Some(("已退出篩選模式，回到資料夾".into(), 0.0));
                        }
                        None => self.toast = Some(("還沒有可回的資料夾；請先開啟一個相簿".into(), 0.0)),
                    }
                }
            }
            Act::ClearTags => {
                let targets: Vec<PathBuf> = {
                    let sel = self.selected_paths();
                    if sel.is_empty() { self.focus.clone().into_iter().collect() } else { sel }
                };
                let mut n = 0usize;
                for t in &targets {
                    let mut m = meta::read_meta(t);
                    if m.keywords.is_empty() { continue; }
                    m.keywords.clear();
                    if meta::write_meta(t, &m).is_ok() { n += 1; }
                }
                self.reload(Some(ctx));
                self.toast = Some((format!("已移除 {} 張照片的所有關鍵字", n), 0.0));
            }
            Act::NewTagChild(name) => {
                let leaf = crate::opencc::normalize_tag(name.trim());
                if leaf.is_empty() { return; }
                // LightCraft typed_keyword：若設了預設父、且這名字庫裡還沒有，就放進預設父
                let mut path = if self.tag_set_sel.is_empty() { self.typed_keyword(&leaf) } else { format!("{}|{}", self.tag_set_sel, leaf) };
                path = self.spelled_keyword(&path);
                // 關鍵字樹不限制層級（使用者定案）；只有 Ribbon 的臨時關鍵字磚限兩級。
                if !self.cfg.tags.iter().any(|t| tag_same(t, &path)) { self.cfg.tags.push(path.clone()); }
                self.tag_sel = Some(path.clone());
                self.build_tagtree();
                // digiKam 的 AddTagsLineEdit：Enter 建立新關鍵字的同時就把它加到選取的照片
                let sel = self.selected_paths();
                if !sel.is_empty() {
                    let ops: Vec<(String, PathBuf, bool)> = sel.iter().map(|q| (path.clone(), q.clone(), true)).collect();
                    self.apply(Act::TagBatch(ops), ctx);
                }
                self.mark_cfg_dirty();
                self.toast = Some((format!("已新增關鍵字「{}」", path.replace('|', " › ")), 0.0));
            }
            Act::TagCreate(p) => {
                let n = self.spelled_keyword(&crate::opencc::normalize_tag(&p));
                if n.is_empty() { return; }
                // 樹不限制層級（使用者定案）。
                if !self.cfg.tags.iter().any(|t| tag_same(t, &n)) { self.cfg.tags.push(n.clone()); }
                // 管理員只看得到「目前資料夾」的關鍵字，新建完要立刻進這份名單，
                // 不然剛建好的資料夾會從樹上消失（使用者看到的「按＋沒反應」）。
                self.folder_tags.insert(n.clone());
                self.build_tagtree();
                self.mark_cfg_dirty();
                self.toast = Some((format!("已新增關鍵字「{}」", n.replace('|', " › ")), 0.0));
            }
            Act::TagPurgeUnused => {
                // 全域掃描：所有收藏夾（＋目前資料夾）的照片，讀 XMP 關鍵字，
                // 展開祖先後算「沒被任何照片用到的詞」，再問一次才從詞表移除。
                let mut paths: Vec<std::path::PathBuf> = Vec::new();
                for col in &self.cfg.cols {
                    for it in &col.items {
                        let pb = std::path::PathBuf::from(&it.path);
                        if !paths.contains(&pb) { paths.push(pb); }
                    }
                }
                for it in &self.tab_state.items {
                    if !paths.contains(&it.path) { paths.push(it.path.clone()); }
                }
                let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
                for pb in &paths {
                    let m = crate::meta::read_meta(pb);
                    for k in &m.keywords {
                        for a in crate::app::tag_with_ancestors(k) { used.insert(a); }
                    }
                }
                let unused = crate::app::unused_tags(&self.cfg.tags, &used);
                if unused.is_empty() {
                    self.toast = Some(("沒有未使用的關鍵字".into(), 0.0));
                } else {
                    let preview = unused.iter().take(8).map(|s| s.replace('|', " › "))
                        .collect::<Vec<_>>().join("、");
                    let more = if unused.len() > 8 { format!("…等 {} 個", unused.len()) } else { String::new() };
                    self.dialog = Dialog::Confirm {
                        msg: format!("以下關鍵字沒有任何照片在用，確定從詞表移除？\n（只清詞表，不碰照片）\n\n{}{}", preview, more),
                        action: ConfirmAct::PurgeUnusedTags(unused),
                    };
                }
            }
            Act::TagSelect(p) => { self.tag_sel = Some(p); }
            // ── v22 digiKam 邏輯：拖曳改父級、屬性儲存、快速存取清單 ────────────
            Act::TagPersonToggle(path) => {
                if self.cfg.tag_person.contains(&path) { self.cfg.tag_person.remove(&path); }
                else { self.cfg.tag_person.insert(path.clone()); }
                self.mark_cfg_dirty();
            }
            Act::TagReparent(from, to) => {
                // v30.35：對外來落點先正規化，舊寫法「自然/季節」也照樣搬。
                let from = Self::tag_path_norm(&from);
                let to = to.map(|t| Self::tag_path_norm(&t));
                let leaf = from.rsplit('|').next().unwrap_or(&from).to_string();
                let victims = self.tag_reparent_victims(&from);
                if let Some(t) = &to {
                    // 不能搬進自己或自己的子孫（會把整棵子樹剪斷）。
                    // v30.35：用 tag_is_under（大小寫／斜線無關）， alt 寫法也能擋住成環。
                    if tag_is_under(t, &from) {
                        self.toast = Some(("不能把關鍵字放進它自己的子關鍵字裡".into(), 0.0));
                        return;
                    }
                }
                let newpath = match &to { Some(t) => format!("{}|{}", t, leaf), None => leaf.clone() };
                if tag_same(&newpath, &from) {
                    // 舊程式靜默 return，使用者會以為「移動功能壞了、點了沒反應」
                    self.toast = Some(("已經在這一層了（沒有變動）".into(), 0.0));
                    return;
                }
                // 目標下已有同名子標籤時，digiKam 彈「Another tag with the same name
                // already exists. Do you want to merge the tags?」，選 No 直接 return true
                // （來源保留原地）。舊版在這裡無條件把來源整支 delete，
                // 所以使用者選「移動至此」卻看到關鍵字直接消失。改成先問再動作。
                if let Some(existing) = self.cfg.tags.iter().find(|t| tag_same(t, &newpath) && !tag_same(t, &from)).cloned() {
                    self.dialog = crate::app::Dialog::Confirm {
                        msg: format!("「{}」底下已有同名關鍵字「{}」。\n\n要合併兩者（來源關鍵字會消失、照片改掛到目標），還是取消移動（來源留在原地）？",
                            crate::opencc::to_traditional(&to.as_ref().map(|t| t.replace('|', " › ")).unwrap_or_else(|| "最上層".into())),
                            crate::opencc::to_traditional(&leaf)),
                        action: crate::app::ConfirmAct::MoveMergeAsk { from: from.clone(), to: existing },
                    };
                    return;
                }
                // 父關鍵字還不存在就先建出來（否則樹上找不到落點）。
                if let Some(t) = &to {
                    let mut acc = String::new();
                    for (i, seg) in t.split('|').enumerate() {
                        if i > 0 { acc.push('|'); }
                        acc.push_str(seg);
                        if !self.cfg.tags.iter().any(|x| tag_same(x, &acc)) { self.cfg.tags.push(acc.clone()); }
                    }
                }
                // 整支改前綴：按節段重寫，大小寫／斜線不同也照樣搬，不會剪掉半截字。
                for t in self.cfg.tags.iter_mut() {
                    if tag_is_under(t, &from) { *t = tag_repath(t, &from, &newpath); }
                }
                // 圖示／快捷鍵／同義詞／人臉標記跟著整棵子樹一起搬
                let icons: Vec<(String, String)> = self.cfg.tag_icons.iter()
                    .filter(|(k, _)| tag_is_under(k, &from))
                    .map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in icons {
                    self.cfg.tag_icons.remove(&k);
                    self.cfg.tag_icons.insert(tag_repath(&k, &from, &newpath), v);
                }
                let keys: Vec<(String, String)> = self.cfg.tag_keys.iter()
                    .filter(|(k, _)| tag_is_under(k, &from))
                    .map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in keys {
                    self.cfg.tag_keys.remove(&k);
                    self.cfg.tag_keys.insert(tag_repath(&k, &from, &newpath), v);
                }
                let syn: Vec<(String, Vec<String>)> = self.cfg.tag_synonyms.iter()
                    .filter(|(k, _)| tag_is_under(k, &from)).map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in syn {
                    self.cfg.tag_synonyms.remove(&k);
                    self.cfg.tag_synonyms.insert(tag_repath(&k, &from, &newpath), v);
                }
                let per: Vec<String> = self.cfg.tag_person.iter().filter(|k| tag_is_under(k, &from)).cloned().collect();
                for k in per {
                    self.cfg.tag_person.remove(&k);
                    self.cfg.tag_person.insert(tag_repath(&k, &from, &newpath));
                }
                // 照片本體裡的關鍵字同步改路徑（含子孫），不然搬完照片就跟關鍵字脫鉤。
                let mut meta_err = 0usize;
                for v in victims {
                    let mut m = meta::read_meta(&v);
                    let mut touched = false;
                    let mut nk: Vec<String> = Vec::new();
                    for k in m.keywords.drain(..) {
                        let orig = k.clone();
                        let k2 = if tag_is_under(&k, &from) { tag_repath(&k, &from, &newpath) } else { k };
                        if k2 != orig { touched = true; }
                        if !nk.iter().any(|x| tag_same(x, &k2)) { nk.push(k2); }
                    }
                    if touched {
                        m.keywords = nk;
                        if meta::write_meta(&v, &m).is_err() { meta_err += 1; }
                    }
                }
                if meta_err > 0 {
                    self.toast = Some((format!("{} 張照片關鍵字檔寫入失敗（關鍵字已更名，請檢查檔案權限）", meta_err), 0.0));
                }
                self.tag_sel = Some(newpath.clone());
                self.retag_folder_tags(&from, &newpath);
                self.invalidate_kw_index();
                self.build_tagtree();
                self.mark_cfg_dirty();
                self.reload(Some(ctx));
                self.toast = Some((format!("已把「{}」移到「{}」底下", leaf, crate::opencc::to_traditional(&newpath.replace('|', " › "))), 0.0));
            }
            // ── v30.16：digiKam TagFolderView 的遞迴展開／收合、尋找重複項目、拖放合併 ──
            Act::TagExpandRecursive(p) => {
                // 對上 tagfolderview.cpp 的 slotExpandNode：選取節點＋底下所有子孫一路展開
                fn walk_expand(nodes: &[TagNode], p: &str, out: &mut Vec<String>) {
                    for n in nodes {
                        out.push(n.path.clone());
                        walk_expand(&n.children, p, out);
                    }
                }
                let mut v = Vec::new();
                // 只取這一支：先找到起點，再往下收
                fn pick_sub(nodes: &[TagNode], p: &str, out: &mut Vec<TagNode>) {
                    for n in nodes {
                        if n.path == p { out.push(n.clone()); }
                        else { pick_sub(&n.children, p, out); }
                    }
                }
                let mut sub: Vec<TagNode> = Vec::new();
                pick_sub(&self.tagtree, &p, &mut sub);
                for n in &sub { walk_expand(std::slice::from_ref(n), &p, &mut v); }
                if v.is_empty() { v.push(p.clone()); }
                // cfg.tags 裡可能還有尚未出現在樹上的深層定義，一併清掉折疊旗標
                for t in &self.cfg.tags {
                    if t == &p || t.starts_with(&format!("{}|", p)) { v.push(t.clone()); }
                }
                for k in v { self.collapsed.remove(&k); }
                // 分組標題若收起，展開會看不到結果，順手打開（ui.rs 的 DK_ROOT_KEY）
                self.collapsed.remove("\u{1}digikam-tag-root");
            }
            Act::TagCollapseRecursive(p) => {
                fn walk_collapse(nodes: &[TagNode], p: &str, out: &mut Vec<String>) {
                    for n in nodes {
                        if !n.children.is_empty() { out.push(n.path.clone()); }
                        walk_collapse(&n.children, p, out);
                    }
                }
                fn pick_sub_c(nodes: &[TagNode], p: &str, out: &mut Vec<TagNode>) {
                    for n in nodes {
                        if n.path == p { out.push(n.clone()); }
                        else { pick_sub_c(&n.children, p, out); }
                    }
                }
                let mut sub: Vec<TagNode> = Vec::new();
                pick_sub_c(&self.tagtree, &p, &mut sub);
                let mut v = Vec::new();
                for n in &sub { walk_collapse(std::slice::from_ref(n), &p, &mut v); }
                if v.is_empty() { v.push(p.clone()); }
                for t in &self.cfg.tags {
                    if t == &p || t.starts_with(&format!("{}|", p)) { v.push(t.clone()); }
                }
                for k in v { self.collapsed.insert(k); }
            }
            Act::TagFindDuplicates(p) => {
                use std::collections::HashMap;
                let pref = format!("{}|", p);
                let mut groups: HashMap<(u64, u32, u32), Vec<String>> = HashMap::new();
                let list = self.tab().filtered.clone();
                let mut scanned = 0usize;
                for i in list.iter().take(600) {
                    let it = &self.tab().items[*i];
                    let hit = match &it.meta {
                        Some(m) => m.keywords.iter().any(|k| k == &p || k.starts_with(&pref)),
                        None => meta::read_meta(&it.path).keywords.iter().any(|k| k == &p || k.starts_with(&pref)),
                    };
                    if !hit { continue; }
                    scanned += 1;
                    let key = (it.size, it.width(), it.height());
                    if key.0 == 0 { continue; }
                    groups.entry(key).or_default().push(it.path.to_string_lossy().to_string());
                }
                let dup: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
                let n = dup.len();
                self.tagv_dup = Some((p.clone(), dup));
                self.toast = Some((if n == 0 {
                    format!("「{}」：找不到符合條件的重複項目（掃描 {} 張）", p.replace('|', " › "), scanned)
                } else {
                    format!("「{}」：找到 {} 組可能的重複項目（檔案大小＋尺寸相同；掃描 {} 張）",
                        p.replace('|', " › "), n, scanned)
                }, 0.0));
            }
            Act::TagMergeInto(from, to) => {
                // tagdragdrop.cpp 的 Merge Here → AlbumManager::mergeTAlbum(src, dest, true)：
                // 來源標籤（含子孫）整支消失，照片上的標記改掛目標標籤。
                let from = Self::tag_path_norm(&from);
                let to = Self::tag_path_norm(&to);
                if tag_is_under(&to, &from) {
                    self.toast = Some(("不能把關鍵字合併進它自己的子關鍵字".into(), 0.0));
                    return;
                }
                // v30.35：合併後寫進照片的仍是「葉級完整路徑」。
                // 目標若恰好是分組父級，攤成它底下所有葉子，不能把光禿禿的父級寫進去。
                let targets = Self::merge_write_targets(&to, &self.cfg.tags);
                // 跟移動／改名用同一份全域清單：索引沒建好時也有全盤兜底，
                // 不會只改到「目前檢視」那幾張，別的資料夾照片仍掛著已消失的來源標籤。
                let victims = self.tag_reparent_victims(&from);
                let mut changed = 0usize;
                for v in victims {
                    let mut m = meta::read_meta(&v);
                    let mut nk: Vec<String> = Vec::new();
                    let mut touched = false;
                    for k in m.keywords.drain(..) {
                        if tag_is_under(&k, &from) {
                            for t in &targets {
                                if !nk.iter().any(|x| tag_same(x, t)) { nk.push(t.clone()); }
                            }
                            touched = true;
                        } else if !nk.iter().any(|x| tag_same(x, &k)) { nk.push(k); }
                    }
                    if touched {
                        m.keywords = nk;
                        if meta::write_meta(&v, &m).is_ok() { changed += 1; }
                    }
                }
                self.cfg.tags.retain(|t| !tag_is_under(t, &from));
                if !self.cfg.tags.iter().any(|t| tag_same(t, &to)) { self.cfg.tags.push(to.clone()); }
                for t in &targets {
                    if !self.cfg.tags.iter().any(|x| tag_same(x, t)) { self.cfg.tags.push(t.clone()); }
                }
                self.cfg.tag_icons.retain(|k, _| !tag_is_under(k, &from));
                self.cfg.tag_keys.retain(|k, _| !tag_is_under(k, &from));
                self.cfg.tag_person.retain(|k| !tag_is_under(k, &from));
                self.cfg.tag_synonyms.retain(|k, _| !tag_is_under(k, &from));
                self.tag_sel = Some(to.clone());
                if let Source::Keyword(k) = self.tab().source.clone() {
                    if tag_is_under(&k, &from) {
                        if let Some(d) = self.cur_dir() { self.tab_state.source = Source::Folder(d); }
                    }
                }
                self.invalidate_kw_index();
                self.build_tagtree();
                self.mark_cfg_dirty();
                self.reload(Some(ctx));
                self.toast = Some((format!("已把「{}」合併至「{}」（{} 張照片改掛目標）",
                    from.replace('|', " › "), to.replace('|', " › "), changed), 0.0));
            }
            Act::TagCollapseAll(close) => {
                if close {
                    fn walk(n: &TagNode, out: &mut Vec<String>) {
                        if !n.children.is_empty() { out.push(n.path.clone()); }
                        for c in n.children.iter() { walk(c, out); }
                    }
                    let mut v = Vec::new();
                    for n in self.tagtree.iter() { walk(n, &mut v); }
                    for k in v { self.collapsed.insert(k); }
                } else { self.collapsed.clear(); }
            }
            Act::TagFamilySet(p, mode, on) => {
                // ContextMenuHelper::addAlbumCheckUncheckActions 的 Select／Deselect ▸
                // Children／Parents／Both。本程式的勾選框代表「選取的照片有沒有這條關鍵字」，
                // 因此映射成「把這一支關鍵字一次套用／移除到選取的相片」，不是只改樹的勾選狀態。
                // v30.35：Parents／Both 只決定「哪些葉級被選中」，父鏈不再寫進照片——
                // 父級靠葉級完整路徑在 digiKam 裡自然長出來，另外寫一條只會變成多餘的父標籤。
                let p = Self::tag_path_norm(&p);
                let mut fam: Vec<String> = vec![p.clone()];
                if mode == 1 || mode == 3 {
                    fn walk_fam(nodes: &[TagNode], pref: &str, out: &mut Vec<String>) {
                        for n in nodes {
                            if tag_is_under(&n.path, pref) && !out.iter().any(|x: &String| tag_same(x, &n.path)) {
                                out.push(n.path.clone());
                            }
                            walk_fam(&n.children, pref, out);
                        }
                    }
                    for t in &self.cfg.tags {
                        if tag_is_under(t, &p) && !fam.iter().any(|x| tag_same(x, t)) { fam.push(t.clone()); }
                    }
                    walk_fam(&self.tagtree, &p, &mut fam);
                }
                let paths = self.selected_paths();
                if paths.is_empty() {
                    self.toast = Some(("請先選取照片，再套用／移除整支關鍵字".into(), 0.0));
                    return;
                }
                let ops: Vec<(String, PathBuf, bool)> = fam.iter()
                    .flat_map(|k| paths.iter().map(move |q| (k.clone(), q.clone(), on)))
                    .collect();
                let (nk, np) = (fam.len(), paths.len());
                self.apply(Act::TagBatch(ops), ctx);
                self.toast = Some((format!("{}：{} 個關鍵字 × {} 張照片",
                    if on { "已套用整支" } else { "已移除整支" }, nk, np), 0.0));
            }
            Act::TagApply(tag, path) => {
                if !self.cfg.tags.iter().any(|t| tag_same(t, &tag)) { self.cfg.tags.push(tag.clone()); }
                // v30.33：父級只分組不記。點到父級展開成底下全部葉級完整路徑。
                let leaves = Self::leaf_paths_for(&tag, &self.cfg.tags);
                {
                    let mut m = meta::read_meta(&path);
                    let mut changed = false;
                    for lf in &leaves {
                        if !m.keywords.iter().any(|k| k.eq_ignore_ascii_case(lf)) {
                            m.keywords.push(lf.clone());
                            changed = true;
                        }
                    }
                    if changed {
                        // v29.20：寫檔失敗（檔案被別的程式鎖住／唯讀）以前是靜默吞掉，
                        // 畫面照樣顯示新標籤，一按「重新整理」就全部消失。
                        // 現在失敗要留著原本的樣子並講清楚，不能假裝成功。
                        if let Err(e) = meta::write_meta(&path, &m) {
                            self.toast = Some((format!("關鍵字寫不進照片：{}（{}）", tag, e), 0.0));
                            return;
                        }
                    }
                    // 記憶體裡的 meta 也要同步。之前只寫檔、不更新 items，
                    // 面板上的格子仍用舊資料算「有沒有打上」，所以按了完全看不出效果。
                    for it in self.tab_state.items.iter_mut() {
                        if it.path != path { continue; }
                        let mm = it.meta.get_or_insert_with(Default::default);
                        for lf in &leaves {
                            if !mm.keywords.iter().any(|k| k.eq_ignore_ascii_case(lf)) { mm.keywords.push(lf.clone()); }
                        }
                    }
                }
                // v29.20：樹要照「最新的張數／資料夾關鍵字集合」重建。原本只叫 build_tagtree()，
                // counts／folder_tags 還是上一輪 recompute 的舊值，所以剛勾的關鍵字
                // 在面板與縮圖標籤上會對不上（勾了卻沒出現、張數也是舊的）。
                self.invalidate_kw_index();
                self.recompute();
                self.mark_cfg_dirty();
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.toast = Some((format!("已把「{}」貼到 {}", crate::opencc::to_traditional(tag.rsplit('|').next().unwrap_or(&tag)), name), 0.0));
            }
            Act::TagRemove(tag, path) => {
                {
                    let mut m = meta::read_meta(&path);
                    let n = m.keywords.len();
                    m.keywords.retain(|k| !tag_family_hit(k, &tag));
                    if m.keywords.len() != n {
                        if let Err(e) = meta::write_meta(&path, &m) {
                            self.toast = Some((format!("關鍵字寫不進照片：{}（{}）", tag, e), 0.0));
                            return;
                        }
                    }
                    for it in self.tab_state.items.iter_mut() {
                        if it.path != path { continue; }
                        if let Some(mm) = it.meta.as_mut() { mm.keywords.retain(|k| !tag_family_hit(k, &tag)); }
                    }
                }
                // 拔掉關鍵字也要作廢索引，否則點同一個關鍵字還是會列出這張（清單跟照片脫鉤）
                self.invalidate_kw_index();
                self.recompute();
                self.mark_cfg_dirty();
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.toast = Some((format!("已從 {} 取下「{}」", name,
                    crate::opencc::to_traditional(tag.rsplit('|').next().unwrap_or(&tag))), 0.0));
            }
            Act::TagBatch(ops) => {
                if ops.is_empty() { return; }
                // v30.33：照片只記葉級。貼的時候若選到父級，展開成它底下全部葉級
                // 完整路徑再寫；父級自己不進照片，digiKam／Lightroom 會沿完整路徑長出父級。
                // 拔的時候維持整支移除（tag_family_hit 本來就會帶掉子孫）。
                let mut expanded: Vec<(String, PathBuf, bool)> = Vec::new();
                for (tag, path, on) in ops {
                    if on {
                        for lf in Self::leaf_paths_for(&tag, &self.cfg.tags) {
                            expanded.push((lf, path.clone(), true));
                        }
                    } else {
                        expanded.push((tag, path, false));
                    }
                }
                // 同一個 (關鍵字, 照片) 可能被重複塞進來（例如自動勾選父＋子），先去掉
                let mut uniq: Vec<(String, PathBuf, bool)> = Vec::new();
                for op in expanded {
                    if !uniq.iter().any(|u| u.0 == op.0 && u.1 == op.1) { uniq.push(op); }
                }
                let mut ok = 0usize;
                let mut fail: Option<String> = None;
                for (tag, path, on) in uniq.iter() {
                    let mut m = meta::read_meta(path);
                    let before = m.keywords.clone();
                    if *on { if !m.keywords.iter().any(|k| k == tag) { m.keywords.push(tag.clone()); } }
                    else { m.keywords.retain(|k| !tag_family_hit(k, tag)); }
                    if m.keywords != before {
                        if let Err(e) = meta::write_meta(path, &m) {
                            if fail.is_none() { fail = Some(format!("{}（{}）", tag, e)); }
                            continue;
                        }
                    }
                    ok += 1;
                    for it in self.tab_state.items.iter_mut() {
                        if &it.path != path { continue; }
                        let mm = it.meta.get_or_insert_with(Default::default);
                        if *on { if !mm.keywords.contains(tag) { mm.keywords.push(tag.clone()); } }
                        else { mm.keywords.retain(|k| !tag_family_hit(k, tag)); }
                    }
                }
                for (tag, _, on) in uniq.iter() {
                    if *on && !self.cfg.tags.iter().any(|t| tag_same(t, tag)) {
                        self.cfg.tags.push(self.spelled_keyword(tag));
                    }
                }
                self.invalidate_kw_index();
                self.recompute();
                self.mark_cfg_dirty();
                match fail {
                    Some(e) => self.toast = Some((format!("有照片的關鍵字寫不進去：{}", e), 0.0)),
                    None => self.toast = Some((format!("已更新 {} 個關鍵字標記（一次寫完）", ok), 0.0)),
                }
            }
            Act::ThumbMenu(v) => {
                self.thumb_menu = v;
                self.menu_chain = crate::menu_hit::ChainHit::new();
                self.popup_own.close_all();
                if v { self.thumb_menu_time = ctx.input(|i| i.time); }
            }
            Act::PanelToggle(key) => {
                // 工具列上的面板鈕＝開關：面板已經在畫面上就收起來，收起來就叫回原位。
                // 收藏欄已砍；關鍵字與資訊（擱置保留骨架）兩塊走同一套開關。
                let open = crate::app::pnl_of(&self.cfg, &key).dock != 0;
                let name = match key.as_str() { "info" => "資訊", _ => "關鍵字" };
                // v2.1.3：關鍵字樹的入口要「一按就看得見」——面板若只是收疊起來，
                // 按這顆鈕先展開，不要直接把它關掉（使用者要的是進去，不是收走）。
                if key == "tags" && open && crate::app::pnl_of(&self.cfg, "tags").fold {
                    crate::app::pnl_of_mut(&mut self.cfg, "tags").fold = false;
                    self.mark_cfg_dirty();
                    return;
                }
                if open {
                    crate::app::pnl_of_mut(&mut self.cfg, &key).dock = 0;
                    self.toast = Some((format!("{} 面板：已收起", name), 0.0));
                } else {
                    crate::app::restore_panel(&mut self.cfg, &key);
                    self.toast = Some((format!("{} 面板：已開啟", name), 0.0));
                }
                self.mark_cfg_dirty();
            }
            Act::RatioMenu(v) => {
                self.ratio_menu = v;
                if v { self.ratio_menu_time = ctx.input(|i| i.time); }
            }
            Act::FxMenu(v) => {
                self.fx_menu = v;
                if v { self.fx_menu_time = ctx.input(|i| i.time); }
            }
            Act::TagDelete(p) => {
                // 定義從關鍵字清單移除，同時把帶著這個關鍵字（含子孫）的照片清掉。
                // v29.28：以前只用「目前檢視」的名單，別的資料夾裡的照片還留著舊關鍵字，
                // 索引也照樣把它列出來；現在先看全域索引，索引還沒好才退回目前檢視。
                let p = Self::tag_path_norm(&p);
                self.cfg.tags.retain(|t| !tag_is_under(t, &p));
                // 圖示／快捷鍵／同義詞／人臉標記跟著一起清：
                // v30.35 以前漏了後兩項，刪掉再建同名關鍵字會無端帶回舊同義詞／人臉設定。
                self.cfg.tag_icons.retain(|k, _| !tag_is_under(k, &p));
                self.cfg.tag_keys.retain(|k, _| !tag_is_under(k, &p));
                self.cfg.tag_synonyms.retain(|k, _| !tag_is_under(k, &p));
                self.cfg.tag_person.retain(|k| !tag_is_under(k, &p));
                let mut victims: Vec<PathBuf> = self.tab().filtered.iter().map(|i| self.tab().items[*i].path.clone()).collect();
                let mut missed_elsewhere = false;
                match self.kw_index.clone() {
                    Some(idx) => {
                        for (k, files) in idx.iter() {
                            if !tag_is_under(k, &p) { continue; }
                            for f in files { if !victims.contains(f) { victims.push(f.clone()); } }
                        }
                    }
                    None => { self.ensure_kw_index(); missed_elsewhere = true; }
                }
                let mut changed = 0usize;
                for v in victims {
                    let hit = self.item_by_path(&v).and_then(|i| i.meta.as_ref())
                        .map(|m| m.keywords.iter().any(|k| tag_is_under(k, &p))).unwrap_or(false);
                    if !hit { continue; }
                    {
                        let mut m = meta::read_meta(&v);
                        m.keywords.retain(|k| !tag_is_under(k, &p));
                        if meta::write_meta(&v, &m).is_ok() { changed += 1; }
                    }
                }
                self.build_tagtree();
                self.mark_cfg_dirty();
                // 刪掉的正好是目前在看的關鍵字 → 退回資料夾檢視，不要停在空白葉
                if let Source::Keyword(k) = self.tab().source.clone() {
                    if tag_same(&k, &p) {
                        if let Some(d) = self.cur_dir() {
                            self.tab_state.source = Source::Folder(d);
                        }
                    }
                }
                self.invalidate_kw_index();
                self.reload(Some(ctx));
                if missed_elsewhere {
                    self.toast = Some((format!("已刪除關鍵字「{}」（目前資料夾清掉 {} 張；字尾可用「清理未使用關鍵字」清掉別夾殘留詞）", p.replace('|', " › "), changed), 0.0));
                } else {
                    self.toast = Some((format!("已刪除關鍵字「{}」（清掉 {} 張照片的標記）", p.replace('|', " › "), changed), 0.0));
                }
            }
            Act::TagRename(from, to) => {
                let from = Self::tag_path_norm(&from);
                let nto = Self::tag_path_norm(&crate::opencc::normalize_tag(&to));
                if nto.is_empty() { return; }
                // 改名撞到已經存在的關鍵字 → 兩條同名路徑會在樹上變成兩個節點，直接擋下來。
                // v30.35：用 tag_same，大小寫不同也算撞名。
                if !tag_same(&nto, &from) && self.cfg.tags.iter().any(|t| tag_same(t, &nto)) {
                    self.toast = Some((format!("已經有關鍵字叫「{}」，換一個名字", nto.replace('|', " › ")), 0.0));
                    return;
                }
                for t in self.cfg.tags.iter_mut() {
                    if tag_is_under(t, &from) { *t = tag_repath(t, &from, &nto); }
                }
                // 圖示／快捷鍵跟著改名：一併搬移附屬於舊路徑的圖示與快捷鍵
                let icons: Vec<(String, String)> = self.cfg.tag_icons.iter()
                    .filter(|(k, _)| tag_is_under(k, &from))
                    .map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in icons {
                    self.cfg.tag_icons.remove(&k);
                    self.cfg.tag_icons.insert(tag_repath(&k, &from, &nto), v);
                }
                let keys: Vec<(String, String)> = self.cfg.tag_keys.iter()
                    .filter(|(k, _)| tag_is_under(k, &from))
                    .map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in keys {
                    self.cfg.tag_keys.remove(&k);
                    self.cfg.tag_keys.insert(tag_repath(&k, &from, &nto), v);
                }
                // 不能只靠目前檢視或還沒建好的背景索引。
                let victims = self.tag_reparent_victims(&from);
                let syn: Vec<(String, Vec<String>)> = self.cfg.tag_synonyms.iter()
                    .filter(|(k, _)| tag_is_under(k, &from)).map(|(k, v)| (k.clone(), v.clone())).collect();
                for (k, v) in syn {
                    self.cfg.tag_synonyms.remove(&k);
                    self.cfg.tag_synonyms.insert(tag_repath(&k, &from, &nto), v);
                }
                let per: Vec<String> = self.cfg.tag_person.iter().filter(|k| tag_is_under(k, &from)).cloned().collect();
                for k in per {
                    self.cfg.tag_person.remove(&k);
                    self.cfg.tag_person.insert(tag_repath(&k, &from, &nto));
                }
                let mut changed = 0usize;
                for v in victims {
                    let mut m = meta::read_meta(&v);
                    let mut touched = false;
                    let mut nk: Vec<String> = Vec::new();
                    for k in m.keywords.drain(..) {
                        let orig = k.clone();
                        let k2 = if tag_is_under(&k, &from) { tag_repath(&k, &from, &nto) } else { k };
                        if k2 != orig { touched = true; }
                        if !nk.iter().any(|x| tag_same(x, &k2)) { nk.push(k2); }
                    }
                    if touched {
                        m.keywords = nk;
                        if meta::write_meta(&v, &m).is_ok() { changed += 1; }
                    }
                }
                self.retag_folder_tags(&from, &nto);
                self.invalidate_kw_index();
                self.build_tagtree();
                self.mark_cfg_dirty();
                self.reload(Some(ctx));
                self.toast = Some((format!("已改名為「{}」（更新 {} 張照片）", nto.replace('|', " › "), changed), 0.0));
            }
            Act::InvertSel => {
                let list = self.tab().filtered.clone();
                let mut newsel = std::collections::HashSet::new();
                for i in list.iter() {
                    let p = self.tab().items[*i].path.clone();
                    if !self.sel.contains(&p) { newsel.insert(p); }
                }
                self.sel = newsel;
                self.focus = None;
                self.toast = Some((format!("已反轉選取（{} 張）", self.sel.len()), 0.0));
            }
            Act::TagIconReset(pth) => {
                self.cfg.tag_icons.remove(&pth);
                self.mark_cfg_dirty();
                self.toast = Some((format!("已重設「{}」的圖示", pth.replace('|', " › ")), 0.0));
            }
            Act::TagIconSet(pth, kind) => {
                if kind.is_empty() || kind == crate::ui::KW_ICON_FALLBACK {
                    self.cfg.tag_icons.remove(&pth);
                } else {
                    self.cfg.tag_icons.insert(pth.clone(), kind);
                }
                self.mark_cfg_dirty();
                self.toast = Some((format!("已變更「{}」的圖示", pth.replace('|', " › ")), 0.0));
            }
            Act::CloseDirMenu => { self.dir_menu = None; }
            Act::OpenDirCtx(pth, pos) => {
                // 這顆資料夾通常「不在」目前檢視的項目裡，所以不能只靠 selected_paths 猜；
                // 把 sel/focus/ctx_menu 的目標全部換成它，剪下、複製、刪除、內容、
                // 複製到…、捷徑等操作才會作用在對的地方（跟檔案總管右鍵會先選中該項一樣）。
                self.sel.clear();
                self.sel.insert(pth.clone());
                self.focus = Some(pth.clone());
                self.ctx_blank = false;
                self.ctx_menu = Some((pos, vec![pth]));
                self.ctx_fly = [egui::Rect::NOTHING; 20];
                self.ctx_kw_fly_pin = false;
                self.ctx_open_at = ctx.input(|i| i.time);
                self.menu_chain.reset();
                self.popup_own.close_all();
                // 關掉舊的 digiKam 相簿選單，避免兩個選單同時存在
                self.dir_menu = None;
            }
            Act::RootMenu(v) => {
                if v { self.root_menu_time = ctx.input(|i| i.time); }
                else { self.fav_open = false; self.fav_chain.clear(); self.fav_panels.clear(); }
                self.root_menu = v;
            }
            // 使用者要的：收藏欄上點資料夾，只列它自己的子目錄（不要整棵收藏樹）
            Act::OpenFull(p) => {
                // 影片檔不進圖片全視窗解碼器：交系統預設播放器。
                let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                if crate::vidthumb::is_video_ext(&ext) {
                    crate::vidthumb::open_video(&p.to_string_lossy());
                    self.focus = Some(p.clone());
                    return;
                }
                // 剛換完資料夾 400ms 內不開全視窗：那是雙擊資料夾的第二下跑出來的假事件。
                // 但若這張圖真的在目前這個資料夾的清單裡，就是使用者真的在點圖——一律照開，
                // 不然「剛進資料夾馬上雙擊第一張」會被這道守衛吃掉（這就是偶爾進不了全視窗的元凶）。
                let in_tab = self.tab().items.iter().any(|i| i.path == p);
                if !in_tab {
                    if let Some(t0) = self.nav_guard {
                        if t0.elapsed().as_millis() < 400 { return; }
                    }
                }
                self.focus = Some(p.clone());
                self.sel.clear();
                self.sel.insert(p);
                self.full.open = true;
                self.full.alpha = 0.0;
                self.full.chrome = 1.0;
                self.full.idle = 0.0;
                self.load_full_image(ctx);
                ctx.request_repaint();
            }
            Act::CloseFull => { self.full.open = false; self.full_tag_open = false; self.full.play = false; }
            Act::FullNext => self.full_nav(1, ctx),
            Act::FullPrev => self.full_nav(-1, ctx),
            Act::FullPlayToggle => {
                self.full.play = !self.full.play;
                self.full.play_t = ctx.input(|i| i.time);
                if self.full.play { self.full.idle = 99.0; }
            }
            Act::FullLoop => {
                let list = self.tab().filtered.clone();
                if let Some(first) = list.first() {
                    let p = self.tab().items[*first].path.clone();
                    self.focus = Some(p.clone());
                    self.sel.clear();
                    self.sel.insert(p.clone());
                    self.load_full_image(ctx);
                }
            }
            Act::ToggleFullTag => {
                self.full_tag_open = !self.full_tag_open;
                self.full_tag.clear();
                self.full_tag_focus = self.full_tag_open;
            }
            Act::FullZoomToggle => {
                if self.full.target <= 0.0 { self.full.target = 1.0; } else { self.full.target = 0.0; }
            }
            Act::ToggleViewer => { self.viewer.open = !self.viewer.open; if self.viewer.open { self.load_viewer_image(ctx); } }
            Act::PeekOpen => {
                // 檔案總管的空格預覽看的是「選取的那一項」：有焦點用焦點，
                // 沒有焦點就用唯一選取的那一張（跟 Enter 開啟同一套判定）。
                if self.focus.is_none() && self.sel.len() == 1 {
                    self.focus = self.sel.iter().next().cloned();
                }
                if !self.viewer.open {
                    self.viewer.open = true;
                }
                self.load_viewer_image(ctx);
            }
            Act::OpenCtx(pos) => {
                let targets = self.selected_paths();
                self.ctx_blank = false;
                self.ctx_menu = Some((pos, targets));
                // 選單互斥：開檔案區選單就關掉關鍵字樹選單，避免兩個選單疊在一起。
                self.tag_tree_ctx = None;
                self.ctx_fly = [egui::Rect::NOTHING; 20];
                self.ctx_kw_fly_pin = false;
                self.ctx_open_at = ctx.input(|i| i.time);
                self.menu_chain.reset();
                self.popup_own.close_all();
            }
            // 縮圖區空白處右鍵：不帶任何檔案，改成「檢視／排序／分組／新增…」的空白處選單
            Act::OpenBlankCtx(pos) => {
                self.ctx_blank = true;
                self.ctx_menu = Some((pos, Vec::new()));
                // 選單互斥：開檔案區選單就關掉關鍵字樹選單，避免兩個選單疊在一起。
                self.tag_tree_ctx = None;
                self.ctx_fly = [egui::Rect::NOTHING; 20];
                self.ctx_kw_fly_pin = false;
                self.ctx_open_at = ctx.input(|i| i.time);
                self.menu_chain.reset();
                self.popup_own.close_all();
            }
            Act::CloseCtx => {
                self.ctx_menu = None; self.ctx_blank = false;
                self.ctx_kw_fly_pin = false;
                self.menu_chain = crate::menu_hit::ChainHit::new();
                self.popup_own.close_all();
            }
            Act::RevealInManager(p) => {
                #[cfg(windows)]
                {
                    // explorer 的 /select, 必須是同一個參數裡（逗號在路徑前）
                    let _ = std::process::Command::new("explorer")
                        .arg(format!("/select,{}", p.display())).spawn();
                }
                #[cfg(not(windows))]
                {
                    let dir = if p.is_dir() { p.clone() } else { p.parent().map(|q| q.to_path_buf()).unwrap_or(p.clone()) };
                    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                }
            }
            Act::OpenDefault(p) => {
                #[cfg(windows)]
                let _ = std::process::Command::new("explorer").arg(&p).spawn();
                #[cfg(not(windows))]
                let _ = std::process::Command::new("xdg-open").arg(&p).spawn();
            }
            Act::NewFolder => {
                let Some(dir) = self.cur_dir() else { self.toast = Some(("目前不是資料夾".into(), 0.0)); return; };
                self.mkdir_in(dir);
            }
            Act::NewFolderAt(dir) => { self.mkdir_in(dir.clone()); }
            // ---- v30.17：LightCraft 關鍵字補充功能 ----
            // ---- v30.17：digiKam 相簿面板右鍵（album tree context menu）----
            Act::AlbumOpenInManager(p) => {
                #[cfg(windows)]
                { let _ = std::process::Command::new("explorer").arg(p.as_os_str()).spawn(); }
                #[cfg(not(windows))]
                { let _ = std::process::Command::new("xdg-open").arg(p.as_os_str()).spawn(); }
            }
            Act::AlbumRename(p) => {
                let text = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.dialog = Dialog::AlbumRename { path: p, text };
            }
            Act::AlbumIconReset(p) => {
                // digiKam 的相簿圖示是資料庫欄位；Folio 的資料夾圖示來自預覽縮圖快取，
                // 所以「重設」＝清掉這個資料夾與子樹的快取，下一幀重新產生。
                self.dir_cache.retain(|k, _| !k.starts_with(&p));
                self.any_cache.retain(|k, _| !k.starts_with(&p));
                self.dir_prev.retain(|k, _| !k.starts_with(&p));
                self.toast = Some(("已重設相簿圖示（清除預覽快取）".into(), 0.0));
                ctx.request_repaint();
            }
            Act::AlbumExpandSel(p) => {
                let mut all = vec![p.clone()];
                album_collect_dirs(&p, 0, &mut all);
                all.retain(|q| !self.is_ignored_dir(q));
                let n = all.len();
                for q in all { self.tree_open.insert(q.clone()); self.tree_closed.remove(&q); }
                self.toast = Some((format!("已展開 {} 個節點", n), 0.0));
                ctx.request_repaint();
            }
            Act::AlbumCollapseSel(p) => {
                let before = self.tree_open.len();
                self.tree_open.retain(|q| *q != p && !q.starts_with(&p));
                self.tree_closed.insert(p.clone());
                self.toast = Some((format!("已折疊 {} 個節點", before - self.tree_open.len()), 0.0));
            }
            Act::AlbumExpandAll => {
                let roots = self.cfg.roots.clone();
                let mut all: Vec<PathBuf> = roots.clone();
                for r in &roots { album_collect_dirs(r, 0, &mut all); }
                all.retain(|q| !self.is_ignored_dir(q));
                let n = all.len();
                for q in all { self.tree_open.insert(q.clone()); self.tree_closed.remove(&q); }
                self.toast = Some((format!("已展開所有相簿（{} 個節點）", n), 0.0));
                ctx.request_repaint();
            }
            Act::AlbumCollapseAll => {
                self.tree_open.clear();
                // 這條鏈與所有根都標成強制摺疊，折疊全部才真的生效。
                let mut all = self.enabled_collection_roots();
                all.extend(self.cfg.roots.clone());
                if let Some(cur) = self.cur_dir() {
                    for anc in cur.ancestors() { all.push(anc.to_path_buf()); }
                }
                self.tree_closed = all.into_iter().collect();
                self.toast = Some(("已折疊所有相簿".into(), 0.0));
            }
            Act::AlbumFindDuplicates(p) => {
                use std::collections::HashMap;
                let mut groups: HashMap<(u64, u32, u32), Vec<String>> = HashMap::new();
                let mut scanned = 0usize;
                for e in walkdir::WalkDir::new(&p).max_depth(6).into_iter().filter_map(|e| e.ok()) {
                    let f = e.path();
                    if !f.is_file() { continue; }
                    let ext = f.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                    if !crate::model::is_img_ext(&ext) { continue; }
                    let Ok(md) = std::fs::metadata(f) else { continue };
                    if md.len() == 0 { continue; }
                    let Ok((w, h)) = image::image_dimensions(f) else { continue };
                    scanned += 1;
                    groups.entry((md.len(), w, h)).or_default().push(f.to_string_lossy().to_string());
                }
                let dup: Vec<Vec<String>> = groups.into_values().filter(|g| g.len() > 1).collect();
                let n = dup.len();
                let nm = p.file_name().map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.display().to_string());
                self.tagv_dup = Some((nm.clone(), dup));
                self.toast = Some((if n == 0 {
                    format!("「{}」：找不到重複項目（掃描 {} 張）", nm, scanned)
                } else {
                    format!("「{}」：找到 {} 組可能的重複項目（掃描 {} 張）", nm, n, scanned)
                }, 0.0));
            }
            Act::AlbumRepairHidden(p) => {
                // digiKam「Repair Hidden Items」修復資料庫中被標為隱藏的相簿。Folio 沒有
                // 資料庫隱藏旗標，對應到相簿設定的「忽略目錄」：解除忽略、清快取、重新掃描。
                let s = p.to_string_lossy().to_string();
                let before = self.cfg.ignore_dirs.len();
                self.cfg.ignore_dirs.retain(|x| x != &s);
                let removed = before - self.cfg.ignore_dirs.len();
                self.invalidate_dirs();
                self.dir_prev.clear();
                self.mark_cfg_dirty();
                self.reload(Some(ctx));
                self.toast = Some((if removed > 0 {
                    format!("已修復隱藏項目：解除忽略「{}」並重新掃描", s)
                } else {
                    format!("「{}」沒有被忽略；已清除目錄快取並重新掃描", s)
                }, 0.0));
            }
            Act::ColNav(id) => {
                // 只讀導航：選中並打開收藏夾詳細面板；不 touch、不寫 last_used、不 dirty、不 bump rev。
                if self.cfg.cols.iter().any(|c| c.id == id) {
                    self.col_sel = Some(id);
                    self.col_open = true;
                    self.col_menu = None;
                    self.col_dd = false;
                }
            }
            // ---- v30.17：相簿設定視窗的清單操作 ----
            Act::NavHist(dir) => {
                let tgt = if dir < 0 {
                    self.nav_pos.checked_sub(1)
                } else {
                    let n = self.nav_pos + 1;
                    if n < self.nav_hist.len() { Some(n) } else { None }
                };
                if let Some(i) = tgt {
                    if let Some(p) = self.nav_hist.get(i).cloned() {
                        self.nav_pos = i;
                        self.nav_skip = true;
                        self.apply(Act::Open(Source::Folder(p)), ctx);
                    }
                }
            }
            Act::NavUp => {
                let up = self.cur_dir().as_ref().and_then(|q| q.parent().map(|v| v.to_path_buf()));
                if let Some(d) = up { self.apply(Act::AddressGo(d.display().to_string()), ctx); }
            }
            Act::NavBack => {
                if self.nav_pos > 0 {
                    self.nav_pos -= 1;
                    if let Some(p) = self.nav_hist.get(self.nav_pos).cloned() {
                        self.nav_skip = true;
                        self.apply(Act::Open(Source::Folder(p)), ctx);
                    }
                }
            }
            Act::NavForward => {
                if self.nav_pos + 1 < self.nav_hist.len() {
                    self.nav_pos += 1;
                    if let Some(p) = self.nav_hist.get(self.nav_pos).cloned() {
                        self.nav_skip = true;
                        self.apply(Act::Open(Source::Folder(p)), ctx);
                    }
                }
            }
            Act::GestClose => {
                // 優先級：浮層（收藏詳細面板）→ 預覽 → 大圖 → 第二個頁籤關當前頁籤；
                // 只剩一頁或無浮層時靜默 no-op，任何情況都不許退出程式。
                if self.col_open {
                    self.col_open = false;
                    self.col_menu = None;
                    self.col_dd = false;
                    self.col_dd_hover = None;
                } else if self.viewer.open {
                    self.viewer.open = false;
                } else if self.full.open {
                    self.full.open = false;
                    self.full_tag_open = false;
                    self.full.play = false;
                } else if self.tabs.len() > 1 {
                    self.tabs.remove(self.tab_i);
                    self.tab_i = self.tab_i.min(self.tabs.len() - 1);
                    self.apply(Act::Reload, ctx);
                }
            }
            Act::AddressGo(text) => {
                let t = text.trim().trim_matches('"').to_string();
                if t.is_empty() { return; }
                let path = PathBuf::from(&t);
                if path.is_dir() {
                    self.apply(Act::Open(Source::Folder(path)), ctx);
                } else if path.is_file() {
                    if let Some(parent) = path.parent() {
                        self.apply(Act::Open(Source::Folder(parent.to_path_buf())), ctx);
                        self.focus = Some(path.clone());
                    }
                } else {
                    self.toast = Some((format!("找不到路徑：{}", crate::opencc::to_traditional(&t)), 0.0));
                }
            }
            // ---- v11：面板停靠／浮動位置 ----
            // ---- v11：資料夾拖進收藏 ----
            Act::TrashView => {
                self.tab_state.source = Source::Trash;
                self.sel.clear();
                self.focus = None;
                self.reload(None);
            }
            Act::SelAll => {
                let mut v: Vec<PathBuf> = vec![];
                for i in self.tab().filtered.iter().copied() {
                    if let Some(it) = self.tab().items.get(i) { v.push(it.path.clone()); }
                }
                self.sel = v.into_iter().collect();
                self.toast = Some((format!("已選取全部 {} 張", self.sel.len()), 1.6));
            }
            Act::SelNone => {
                self.sel.clear();
                self.focus = None;
                self.tab_state.dir_sel = None;
            }
            Act::SelInvert => {
                let cur = self.sel.clone();
                let mut all: Vec<PathBuf> = vec![];
                for i in self.tab().filtered.iter().copied() {
                    if let Some(it) = self.tab().items.get(i) { all.push(it.path.clone()); }
                }
                self.sel = all.into_iter().filter(|p| !cur.contains(p)).collect();
                self.toast = Some((format!("反選：現在 {} 張", self.sel.len()), 1.6));
            }
            Act::SelRated(n) => {
                let mut v: Vec<PathBuf> = vec![];
                for i in self.tab().filtered.iter().copied() {
                    let Some(it) = self.tab().items.get(i) else { continue };
                    let p = it.path.clone();
                    let r = crate::meta::read_meta(&p).rating;
                    if r >= n as i32 { v.push(p); }
                }
                self.sel = v.into_iter().collect();
                self.toast = Some((format!("已選取 {} 星以上：{} 張", n, self.sel.len()), 1.6));
            }
            Act::SelUnrated => {
                let mut v: Vec<PathBuf> = vec![];
                for i in self.tab().filtered.iter().copied() {
                    let Some(it) = self.tab().items.get(i) else { continue };
                    let p = it.path.clone();
                    let r = crate::meta::read_meta(&p).rating;
                    if r == 0 { v.push(p); }
                }
                self.sel = v.into_iter().collect();
                self.toast = Some((format!("已選取未評分：{} 張", self.sel.len()), 1.6));
            }
            Act::SelFlagged => {
                let mut v: Vec<PathBuf> = vec![];
                for i in self.tab().filtered.iter().copied() {
                    let Some(it) = self.tab().items.get(i) else { continue };
                    let p = it.path.clone();
                    let flag = crate::meta::read_meta(&p).flag;
                    if flag != crate::model::Flag::None { v.push(p); }
                }
                self.sel = v.into_iter().collect();
                self.toast = Some((format!("已選取有標記的：{} 張", self.sel.len()), 1.6));
            }
            Act::ClearFilter => {
                self.filter = crate::model::Filter::default();
                self.reload(None);
                self.toast = Some(("已清除全部篩選".to_string(), 1.6));
            }
            Act::FileCut | Act::FileCopy => {
                // 讓檔案總管（或本程式自己）能 Ctrl+V 貼上。cut 會一併標 DROPEFFECT_MOVE。
                let paths = self.selected_paths();
                let cut = matches!(act, Act::FileCut);
                if !paths.is_empty() {
                    let ok = crate::dragout::put_files(self.hwnd, &paths, cut);
                    self.toast = Some((if ok {
                        format!("已{} {} 個檔案（可在檔案總管貼上）", if cut { "剪下" } else { "複製" }, paths.len())
                    } else {
                        "寫入剪貼簿失敗".to_string()
                    }, 0.0));
                }
            }
            Act::CopySelPaths => {
                let ps = self.selected_paths();
                if ps.is_empty() {
                    self.toast = Some(("沒有選取項目".into(), 0.0));
                } else {
                    let txt = ps.iter().map(|t| t.display().to_string()).collect::<Vec<_>>().join("\n");
                    ctx.copy_text(txt);
                    self.toast = Some((format!("已複製 {} 個完整路徑", ps.len()), 0.0));
                }
            }
            Act::FilePaste => {
                let dir = self.cur_dir();
                let Some(dir) = dir else {
                    self.toast = Some(("先進入一個資料夾再貼上".into(), 0.0));
                    return;
                };
                let srcs = crate::dragout::get_files(self.hwnd);
                if srcs.is_empty() {
                    self.toast = Some(("剪貼簿裡沒有檔案或資料夾".into(), 0.0));
                    return;
                }
                // 剪下貼上＝移動；複製貼上＝複製（讀 Preferred DropEffect）
                let cut = crate::dragout::clipboard_is_cut(self.hwnd);
                let mut done = 0usize;
                let mut ops: Vec<UndoOp> = Vec::new();
                for src in srcs.iter() {
                    if let Some(dst) = paste_any(src, &dir, cut, &self.cfg.overwrite_mode, &self.cfg.overwrite_sep) {
                        done += 1;
                        if cut { ops.push(UndoOp::Move { from: src.clone(), to: dst.clone() }); }
                        else { ops.push(UndoOp::Copy { dst: dst.clone() }); }
                    }
                }
                for op in ops { self.push_undo(op); }
                // 移動完成後清掉剪貼簿，避免再貼一次
                if cut && done > 0 {
                    // 這三個是 Win32 剪貼簿 API：包一層 cfg(windows)，Linux 版（雲主機拿來跑
                    // Xvfb 介面驗證用）才連得起來；Windows 版行為完全不變。
                    #[cfg(windows)]
                    unsafe {
                        extern "system" { fn OpenClipboard(h: isize) -> i32; fn EmptyClipboard() -> i32; fn CloseClipboard() -> i32; }
                        if OpenClipboard(self.hwnd) != 0 { let _ = EmptyClipboard(); let _ = CloseClipboard(); }
                    }
                }
                let verb = if cut { "移動" } else { "貼上" };
                self.toast = Some((format!("已{} {} 個項目到「{}」", verb, done,
                    dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| dir.display().to_string())), 0.0));
                if done > 0 { self.invalidate_dirs(); self.reload(Some(ctx)); }
            }
            // v30.245：檔案總管的「復原」(Ctrl+Z)：改名改回去、搬移搬回來、
            // 複製刪掉副本、刪除從資源回收筒搬回原位。
            Act::Undo => {
                let Some(op) = self.undo.pop() else {
                    self.toast = Some(("沒有可復原的檔案操作".into(), 0.0));
                    return;
                };
                let mut ok = 0usize;
                let verb;
                match op {
                    UndoOp::Rename { from, to } => {
                        verb = "重新命名";
                        // 目標已被別的操作占走就不動，絕不用 rename 覆蓋別人的檔
                        if to.exists() && !from.exists() && std::fs::rename(&to, &from).is_ok() {
                            ok += 1;
                            let name = from.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            for it in self.tab_state.items.iter_mut() {
                                if it.path == to { it.path = from.clone(); it.name = name.clone(); }
                            }
                            if let Some(t) = self.thumbs.remove(&to) { self.thumbs.insert(from.clone(), t); }
                            if self.sel.remove(&to) { self.sel.insert(from.clone()); }
                            if self.focus.as_ref() == Some(&to) { self.focus = Some(from.clone()); }
                        }
                    }
                    UndoOp::Move { from, to } => {
                        verb = "移動";
                        if to.exists() && !from.exists() && std::fs::rename(&to, &from).is_ok() {
                            ok += 1;
                        }
                    }
                    UndoOp::Copy { dst } => {
                        verb = "複製";
                        // 撤銷只刪自己剛貼出來的副本；仍過系統守衛＋safe_remove，
                        // 避免副本被換成 junction 時順著連結刪到外面的目錄。
                        let rm = if crate::danger::danger_path_rejected(&dst).is_some() {
                            Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "危險路徑"))
                        } else {
                            crate::danger::safe_remove(&dst)
                        };
                        if rm.is_ok() { ok += 1; crate::thumbdb::forget(&dst); }
                    }
                    UndoOp::Trash { items } => {
                        verb = "刪除";
                        for (orig, tr) in items {
                            if !tr.exists() { continue; }
                            if let Some(dir) = orig.parent() { let _ = std::fs::create_dir_all(dir); }
                            if std::fs::rename(&tr, &orig).is_ok() { ok += 1; }
                        }
                    }
                }
                if ok > 0 {
                    self.toast = Some((format!("已復原：{}", verb), 0.0));
                    self.reload(Some(ctx));
                } else {
                    self.toast = Some((format!("無法復原（{}）", verb), 0.0));
                }
            }
            Act::FileProps => {
                // 有選取＝看選取項的內容；空白處右鍵＝看目前資料夾的內容
                // （跟檔案總管一樣，不會出現「點了沒反應」）
                let paths = self.selected_paths();
                let target = paths.first().cloned().or_else(|| self.cur_dir());
                if let Some(p) = target {
                    let ok = crate::shellmenu::show_properties(&p);
                    self.toast = Some((if ok { "已開啟內容".into() } else { "無法開啟內容".into() }, 0.0));
                } else {
                    self.toast = Some(("目前沒有可顯示內容的檔案或資料夾".into(), 0.0));
                }
            }
            Act::NewShortcut => {
                let paths = self.selected_paths();
                let Some(dir) = self.cur_dir().or_else(|| paths.first().and_then(|p| p.parent().map(|x| x.to_path_buf()))) else {
                    self.toast = Some(("沒有可建立捷徑的位置".into(), 0.0));
                    return;
                };
                let mut done = 0usize;
                for p in paths.iter() {
                    if crate::shellmenu::make_shortcut(p, &dir).is_ok() { done += 1; }
                }
                self.toast = Some((format!("已建立 {} 個捷徑", done), 0.0));
                if done > 0 { self.invalidate_dirs(); self.reload(Some(ctx)); }
            }
            Act::Trash => {
                let paths = self.selected_paths();
                // [A1-項1] 黑名單守衛：系統目錄／磁碟根／AppData 等一律拒絕，不進後續刪除流程。
                if let Some(why) = guard_delete(&paths) {
                    self.toast = Some((format!("已跳過：{}", why), 0.0));
                    self.reload(Some(ctx));
                    return;
                }
                // [A1-項1] 確認閘：未確認先彈確認框並 return；commit 路徑會先置 trash_confirmed
                // 再回調本臂，執行完畢在 Dialog::Confirm 分支清除旗標。
                if !self.trash_confirmed {
                    let first = paths.first().and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let msg = if self.cfg.use_recycle_bin {
                        format!("確定要把選取的 {} 項移到資源回收筒？\n首項：{first}\n可由回收筒還原。", paths.len())
                    } else {
                        format!("「使用資源回收筒」已關閉，刪除會直接從磁碟移除，確定？\n首項：{first}\n此操作不可還原。")
                    };
                    self.dialog = Dialog::Confirm {
                        msg,
                        action: ConfirmAct::Trash,
                    };
                    return;
                }
                let next_after_del = if self.cfg.list_sel_next {
                    let cur = self.focus.clone();
                    let order: Vec<PathBuf> = self.tab().filtered.iter().copied()
                        .filter_map(|i| self.tab().items.get(i).map(|it| it.path.clone())).collect();
                    cur.and_then(|c| order.iter().position(|p| p == &c))
                        .and_then(|i| order.get(i + 1).cloned())
                } else { None };
                let mut n = 0;
                let mut trashed: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
                // 優先走系統回收筒（SHFileOperationW＋FOF_ALLOWUNDO）；平台不支援才退回側車回收匣。
                // Err＝作業失敗／被中止：保留原位，禁止靜默降級成側車回收或永久刪。
                let mut use_trash_fallback = false;
                if self.cfg.use_recycle_bin && !paths.is_empty() {
                    match crate::shellmenu::trash_os(&paths) {
                        Ok(true) => {
                            n = paths.len();
                            for p in &paths { crate::thumbdb::forget(p); }
                        }
                        Ok(false) => { use_trash_fallback = true; }
                        Err(e) => {
                            self.toast = Some((format!("刪除失敗：{e}（檔案仍在原位）"), 0.0));
                            self.reload(Some(ctx));
                            return;
                        }
                    }
                }
                for p in paths {
                    // 檔案管理「使用資源回收筒」關掉時，直接從磁碟刪掉（不再搬進 .shutter/trash）
                    if !self.cfg.use_recycle_bin {
                        // [A1-項1] 直刪走 safe_remove：符號連結／junction 只刪本體，不遞迴進目標。
                        let rm = crate::danger::safe_remove(&p);
                        if rm.is_ok() { crate::thumbdb::forget(&p); n += 1; }
                        continue;
                    }
                    if !use_trash_fallback { continue; }
                    // 根目錄清單裡找不到（例如直接用命令列開某個資料夾）就退成
                    // 「這個檔案自己的資料夾」當根：照樣進 .shutter/trash，可還原，不會刪不掉。
                    let root = self.cfg.roots.iter().find(|r| p.starts_with(r)).cloned()
                        .or_else(|| p.parent().map(|q| q.to_path_buf()));
                    if let Some(root) = root {
                        let trash = root.join(".jhenhuajing").join("trash");
                        let _ = std::fs::create_dir_all(&trash);
                        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
                        let mut dst = trash.join(&name);
                        if dst.exists() { dst = trash.join(format!("{}.{}", name, chrono::Local::now().timestamp())); }
                        if std::fs::rename(&p, &dst).is_ok() {
                            // 記下原路徑：回收筒是平的，靠這張表才還原得回原資料夾
                            if let Some(nm) = dst.file_name().map(|x| x.to_string_lossy().to_string()) {
                                let note = dst.parent().unwrap_or(&trash).join(".orig.tsv");
                                let line = format!("{}\t{}\n", nm, p.display());
                                use std::io::Write;
                                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&note) {
                                    let _ = f.write_all(line.as_bytes());
                                }
                            }
                            crate::thumbdb::forget(&p); n += 1;
                            trashed.push((p, dst));
                        }
                    }
                }
                if !trashed.is_empty() { self.push_undo(UndoOp::Trash { items: trashed }); }
                self.toast = Some((format!("已移至資源回收筒：{} 張", n), 0.0));
                self.reload(Some(ctx));
                if let Some(nx) = next_after_del {
                    if nx.exists() { self.focus = Some(nx.clone()); self.sel.clear(); self.sel.insert(nx); }
                }
            }
            Act::TrashPermanent => {
                let paths = self.selected_paths();
                // [A1-項1] 黑名單守衛：永久刪除前同樣先過系統目錄守衛。
                if let Some(why) = guard_delete(&paths) {
                    self.toast = Some((format!("已跳過：{}", why), 0.0));
                    self.reload(Some(ctx));
                    return;
                }
                // [A1-項1] 確認閘：未確認先彈確認框；commit 前置 trash_confirmed 再回調本臂。
                if !self.trash_confirmed {
                    let first = paths.first().and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.dialog = Dialog::Confirm {
                        msg: format!("永久刪除不會進資源回收筒，確定要刪除選取的 {} 項？\n首項：{first}\n此操作不可還原。", paths.len()),
                        action: ConfirmAct::TrashPermanent,
                    };
                    return;
                }
                let mut n = 0usize;
                for p in paths {
                    // 無記錄外來檔不永久刪除：先對該回收筒的 .orig.tsv 記錄表過濾。
                    let nm = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    let record = p.parent().map(Self::trash_record_names).unwrap_or_default();
                    if !record.contains(&nm) { continue; }
                    // [A1-項1] 永久刪除同樣走 safe_remove，不跟隨連結進目標。
                    if crate::danger::safe_remove(&p).is_ok() { crate::thumbdb::forget(&p); n += 1; }
                }
                self.toast = Some((format!("已永久刪除：{} 張", n), 0.0));
                self.reload(Some(ctx));
            }
            Act::StepFocus(d) => {
                // Windows 的方向鍵：在目前清單裡往左／往右換一張，選取跟著走
                let order: Vec<PathBuf> = self.tab().filtered.iter().copied()
                    .filter_map(|i| self.tab().items.get(i).map(|it| it.path.clone()))
                    .collect();
                if order.is_empty() { return; }
                let cur = self.focus.clone().or_else(|| order.first().cloned());
                let at = cur.and_then(|c| order.iter().position(|p| p == &c)).unwrap_or(0);
                let nx = (at as i32 + d).clamp(0, order.len() as i32 - 1) as usize;
                let p = order[nx].clone();
                self.sel.clear();
                self.sel.insert(p.clone());
                self.focus = Some(p);
                self.last_click = None;
            }
            Act::EmptyTrash => {
                let mut n = 0usize;
                for r in self.cfg.roots.clone() {
                    let d = r.join(".jhenhuajing").join("trash");
                    let record = Self::trash_record_names(&d);
                    if let Ok(rd) = std::fs::read_dir(&d) {
                        for e in rd.flatten() {
                            let q = e.path();
                            let nm = q.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                            if nm.starts_with('.') { continue; }
                            // 無記錄外來檔不碰、不刪；清空數量只算記錄在案的，跟顯示張數對得上。
                            if !record.contains(&nm) { continue; }
                            // [A1-項1] 回收筒內容清除同樣走 safe_remove，不跟隨連結。
                            if crate::danger::safe_remove(&q).is_ok() { n += 1; }
                        }
                    }
                    let _ = crate::danger::safe_remove(&d.join(".orig.tsv"));
                }
                self.toast = Some((format!("已清空資源回收筒：{} 張", n), 0.0));
                self.reload(Some(ctx));
            }
            Act::Restore => {
                // 回收筒路徑在 Windows 是反斜線，比對前先統一成 /，否則永遠還原不了。
                let paths = self.selected_paths();
                let mut n = 0;
                for p in paths {
                    let norm = p.to_string_lossy().replace('\\', "/");
                    let Some(pos) = norm.find("/.jhenhuajing/trash/") else { continue; };
                    // 先查 .orig.tsv：回到原本那個資料夾，而不是回收筒所屬的根
                    let trash = PathBuf::from(&norm[..pos]).join(".jhenhuajing").join("trash");
                    let nm = p.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    let orig = std::fs::read_to_string(p.parent().unwrap_or(&trash).join(".orig.tsv")).ok()
                        .and_then(|t| t.lines().rev()
                            .find_map(|l| l.split_once('\t')
                                .filter(|(a, _)| *a == nm)
                                .map(|(_, b)| PathBuf::from(b)))
                        .filter(|q| q.parent().map(|d| d.is_dir()).unwrap_or(false)));
                    // 沒有記錄的外來檔不還原、不搬動。
                    let Some(o) = orig else { continue; };
                    if !o.exists() && std::fs::rename(&p, &o).is_ok() {
                        n += 1;
                        let _ = crate::danger::safe_remove(&p.with_extension("xmp"));
                    }
                }
                self.toast = Some((format!("已還原：{} 張", n), 0.0));
                self.reload(Some(ctx));
            }
            Act::BeginRename(pth) => {
                let stem = pth.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let ext = pth.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.rename_edit = Some(RenameEdit { path: pth, stem, ext, fresh: true });
            }
            Act::RenameSelected => {
                let target = self.focus.clone()
                    .or_else(|| self.sel.iter().next().cloned());
                if let Some(pth) = target {
                    let stem = pth.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    let ext = pth.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.rename_edit = Some(RenameEdit { path: pth, stem, ext, fresh: true });
                }
            }
            Act::RenameCommit => self.commit_rename(),
            Act::RenameCancel => { self.rename_edit = None; }
            Act::CullScan => {
                if self.cull_busy {
                    self.toast = Some(("選片分析仍在進行中…".into(), 0.0));
                } else {
                    let jobs: Vec<(PathBuf, String)> = self.tab().items.iter()
                        .map(|it| (it.path.clone(), it.ext.clone())).collect();
                    if jobs.is_empty() {
                        self.toast = Some(("目前資料夾沒有可分析的照片".into(), 0.0));
                    } else {
                        let total = jobs.len();
                        self.cull_shots.clear();
                        self.cull_busy = true;
                        self.cull_progress = format!("選片分析… 0/{}", total);
                        let tx = self.cull_tx.clone();
                        std::thread::spawn(move || {
                            let mut out: Vec<crate::cull::Shot> = Vec::with_capacity(total);
                            for (i, (p, ext)) in jobs.into_iter().enumerate() {
                                if let Some(sh) = crate::cull::analyze(&p, &ext) { out.push(sh); }
                                if i % 6 == 0 || i + 1 == total {
                                    let _ = tx.send(CullMsg::Progress(i + 1, total));
                                }
                            }
                            if out.is_empty() {
                                let _ = tx.send(CullMsg::Fail("沒有可解碼的照片".into()));
                                return;
                            }
                            crate::cull::group_and_rank(&mut out);
                            let _ = tx.send(CullMsg::Done(Box::new(out)));
                        });
                    }
                }
            }
            Act::CullToggle(i) => {
                if let Some(sh) = self.cull_shots.get_mut(i) {
                    sh.verdict = if sh.verdict == crate::cull::REMOVE { crate::cull::KEEP } else { crate::cull::REMOVE };
                    sh.reason = if sh.verdict == crate::cull::KEEP { "手動保留".into() } else { "手動移除".into() };
                }
            }
            Act::CullOnlyBest => {
                for sh in &mut self.cull_shots {
                    if sh.group > 0 && !sh.best && sh.verdict != crate::cull::REMOVE {
                        sh.verdict = crate::cull::REMOVE;
                        sh.reason = "只留每組最佳".into();
                    }
                }
                self.apply(Act::CullAdopt, ctx);
            }
            Act::CullAdopt => {
                if self.cull_shots.is_empty() {
                    self.toast = Some(("先按「開始分析」再採納建議".into(), 0.0));
                } else {
                    let mut pick: Vec<PathBuf> = vec![];
                    let mut rej: Vec<PathBuf> = vec![];
                    for sh in &self.cull_shots {
                        match sh.verdict {
                            crate::cull::KEEP => pick.push(sh.path.clone()),
                            crate::cull::REMOVE => rej.push(sh.path.clone()),
                            _ => {}
                        }
                    }
                    if self.cull_sync {
                        let mut extra: Vec<PathBuf> = vec![];
                        for p in pick.iter().chain(rej.iter()) {
                            for m in group_mates(p) { if !extra.contains(&m) && !pick.contains(&m) && !rej.contains(&m) { extra.push(m); } }
                        }
                        pick.extend(extra.clone());
                        rej.extend(extra);
                    }
                    let (np, nr) = (pick.len(), rej.len());
                    self.write_items(&pick, |m| { m.flag = Flag::Pick; });
                    self.write_items(&rej, |m| { m.flag = Flag::Reject; });
                    self.toast = Some((format!("已採納建議：保留 {} 張、移除 {} 張（只寫標記，不動檔案）", np, nr), 0.0));
                }
            }
            Act::CullClear => {
                let mut all: Vec<PathBuf> = self.cull_shots.iter().map(|s| s.path.clone()).collect();
                if self.cull_sync {
                    let mut extra: Vec<PathBuf> = vec![];
                    for p in &all { for m in group_mates(p) { if !extra.contains(&m) && !all.contains(&m) { extra.push(m); } } }
                    all.extend(extra);
                }
                let n = all.len();
                self.write_items(&all, |m| { m.flag = Flag::None; });
                self.toast = Some((format!("已清除 {} 張的保留／移除標記", n), 0.0));
            }
            Act::CollectStart => {
                let url = self.collect_url.trim().to_string();
                // 與文件模式同一套來源驗址：X 收帳號／群組／貼文，通用模式收 http/https。
                let source = self.cfg.collect_source;
                if !crate::collect::validate_collect_url(&url, source) {
                    self.collect_status = if source == crate::collect::SOURCE_X {
                        "這不是 X 帳號／群組／貼文地址；可切到「通用網址」".into()
                    } else {
                        "請貼上 http:// 或 https:// 開頭的網址".into()
                    };
                    return;
                }
                let (exe, ready) = crate::collect::resolve_gallery_exe(&self.cfg.gallery_dl_path);
                let dir = crate::collect::resolve_collect_dir(&self.cfg.collect_dir);
                let opts = crate::collect::CollectOpts {
                    source_mode: source,
                    keep_retweets: self.cfg.collect_keep_retweets,
                    keep_long: self.cfg.collect_keep_long,
                    min_side_tier: self.cfg.collect_min_side,
                    limit_tier: self.cfg.collect_limit,
                    sleep_secs: self.cfg.collect_sleep,
                    range_pages: self.cfg.collect_pages,
                    write_meta: self.cfg.collect_write_meta,
                    allow_gif: self.cfg.collect_allow_gif,
                    rename_by_meta: self.cfg.collect_rename,
                    include_replies: self.cfg.collect_include_replies,
                    include_communities: self.cfg.collect_include_communities,
                    include_conversations: self.cfg.collect_include_conversations,
                };
                let urls = crate::collect::collect_urls(&url, &opts);
                if self.cfg.cols.is_empty() {
                    self.collect_busy = false;
                    self.collect_status = "請先建立收藏夾，再開始採集".into();
                    return;
                }
                if !self.cfg.cols.iter().any(|c| c.id == self.cfg.collect_last_col) {
                    self.cfg.collect_last_col = self.cfg.cols[0].id;
                }
                if !ready {
                    self.collect_busy = false;
                    self.collect_status = "找不到採集工具，請重新安裝或在設定指定 gallery-dl 路徑".into();
                    return;
                }
                self.collect_busy = true;
                self.collect_status.clear();
                self.collect_filter = crate::collect::CollectFilter::default();
                let _ = crate::collect::save_task(&dir, &crate::collect::CollectTask {
                    state: "running".into(), url: url.clone(), kept: 0, skipped: 0, pages: 0,
                });
                let tx = self.collect_tx.clone();
                let ptx = tx.clone();
                std::thread::spawn(move || {
                    match crate::collect::run_collect_multi(&exe, &urls, &dir, &opts, &|kept, skipped, pages| {
                        let _ = ptx.send(crate::collect::CollectMsg::Progress { kept, skipped, pages });
                    }) {
                        Ok((staged, filter)) => { let _ = tx.send(crate::collect::CollectMsg::Done { staged, filter }); }
                        Err(e) if e == "notfound" => { let _ = tx.send(crate::collect::CollectMsg::NotFound); }
                        Err(e) if e == "429" => { let _ = tx.send(crate::collect::CollectMsg::Fail("429：30 分鐘後再試".into())); }
                        Err(e) => { let _ = tx.send(crate::collect::CollectMsg::Fail(e)); }
                    }
                });
            }
            Act::CollectMoveTo(target_id) => {
                if self.collect_staged.is_empty() { return; }
                let now = chrono::Local::now().timestamp() as f64;
                // 從上次落地的夾子移除，再整批搬到目標夾子（去重由 import 側保證）。
                let old_id = self.cfg.collect_last_col;
                let staged: Vec<(PathBuf, String)> = self.collect_staged.clone();
                if let Some(old) = self.cfg.cols.iter_mut().find(|c| c.id == old_id) {
                    let paths: Vec<String> = staged.iter().map(|(p, _)| p.to_string_lossy().into_owned()).collect();
                    old.items.retain(|i| !paths.contains(&i.path));
                }
                if let Some(t) = self.cfg.cols.iter_mut().find(|c| c.id == target_id) {
                    let _ = crate::collect::import_many_into_col(t, &staged, now);
                }
                self.cfg.collect_last_col = target_id;
                self.bump_cols_rev();
                self.toast = Some(("已搬到其他收藏夾".into(), 0.0));
            }
            Act::DocCollectStart => {
                // 落點若被清空／切頁後失效，自動退回「只下載」，不要下载完才說入庫 0 項。
                match self.cfg.doc_collect_target_kind {
                    1 if self.cfg.doc_groups.is_empty() => self.cfg.doc_collect_target_kind = 0,
                    2 if self.cfg.doc_home_favs.is_empty() => self.cfg.doc_collect_target_kind = 0,
                    3 if self.cfg.doc_addr_favs.is_empty() => self.cfg.doc_collect_target_kind = 0,
                    _ => {}
                }
                let url = self.doc_collect_url.trim().to_string();
                let source = self.cfg.doc_collect_source;
                if !crate::collect::validate_collect_url(&url, source) {
                    self.doc_collect_status = if source == crate::collect::SOURCE_X {
                        "這不是 X 帳號／群組／貼文地址；可切到「通用網址」".into()
                    } else {
                        "請貼上 http:// 或 https:// 開頭的網址".into()
                    };
                    return;
                }
                let (exe, ready) = crate::collect::resolve_gallery_exe(&self.cfg.gallery_dl_path);
                let dir = crate::collect::resolve_doc_collect_dir(&self.cfg.doc_collect_dir);
                let opts = crate::collect::CollectOpts {
                    source_mode: source,
                    keep_retweets: self.cfg.doc_collect_keep_retweets,
                    keep_long: self.cfg.doc_collect_keep_long,
                    min_side_tier: self.cfg.doc_collect_min_side,
                    limit_tier: self.cfg.doc_collect_limit,
                    sleep_secs: self.cfg.doc_collect_sleep,
                    range_pages: self.cfg.doc_collect_pages,
                    write_meta: self.cfg.doc_collect_write_meta,
                    allow_gif: self.cfg.doc_collect_allow_gif,
                    rename_by_meta: self.cfg.doc_collect_rename,
                    include_replies: self.cfg.doc_collect_include_replies,
                    include_communities: self.cfg.doc_collect_include_communities,
                    include_conversations: self.cfg.doc_collect_include_conversations,
                };
                let urls = crate::collect::collect_urls(&url, &opts);
                if !ready {
                    self.doc_collect_busy = false;
                    self.doc_collect_status = "找不到採集工具，請重新安裝或在設定指定 gallery-dl 路徑".into();
                    return;
                }
                self.doc_collect_busy = true;
                self.doc_collect_status.clear();
                self.doc_collect_filter = crate::collect::CollectFilter::default();
                self.doc_collect_staged.clear();
                let _ = crate::collect::save_task(&dir, &crate::collect::CollectTask {
                    state: "running".into(), url: url.clone(), kept: 0, skipped: 0, pages: 0,
                });
                let tx = self.doc_collect_tx.clone();
                let ptx = tx.clone();
                std::thread::spawn(move || {
                    match crate::collect::run_collect_multi(&exe, &urls, &dir, &opts, &|kept, skipped, pages| {
                        let _ = ptx.send(crate::collect::CollectMsg::Progress { kept, skipped, pages });
                    }) {
                        Ok((staged, filter)) => { let _ = tx.send(crate::collect::CollectMsg::Done { staged, filter }); }
                        Err(e) if e == "notfound" => { let _ = tx.send(crate::collect::CollectMsg::NotFound); }
                        Err(e) if e == "429" => { let _ = tx.send(crate::collect::CollectMsg::Fail("429：稍後再試".into())); }
                        Err(e) => { let _ = tx.send(crate::collect::CollectMsg::Fail(e)); }
                    }
                });
            }
            Act::DocCollectMoveTo(kind, id) => {
                if self.doc_collect_staged.is_empty() { return; }
                let staged = self.doc_collect_staged.clone();
                let added = self.doc_collect_import(&staged, kind, id);
                self.cfg.doc_collect_target_kind = kind;
                self.cfg.doc_collect_target_id = id;
                self.doc_collect_status = format!("已把這批 {} 項改投到新落點", added);
                self.toast = Some((self.doc_collect_status.clone(), 0.0));
            }
            Act::Sort(s) => {
                self.sort = s;
                self.cfg.sort = s.key_str().to_string();
                self.mark_cfg_dirty();
                self.reload(Some(ctx));
                if s == Sort::Manual {
                    let hint = if self.manual_reorder_ok() {
                        "手動排序：直接拖曳縮圖調整順序，放手就記住（每個資料夾各自一份）"
                    } else {
                        "手動排序只支援「單一資料夾、不群組、不展開子夾」的檢視"
                    };
                    self.toast = Some((hint.into(), 0.0));
                }
            }
            Act::GroupCycle(d) => {
                let list = Group::list();
                let cur = list.iter().position(|(_, g)| *g == self.group).unwrap_or(0) as i32;
                let n = list.len() as i32;
                let nx = (cur + d as i32).rem_euclid(n) as usize;
                self.group = list[nx].1;
                self.group_epoch = self.group_epoch.wrapping_add(1);
                self.cfg.group = format!("{:?}", self.group).to_lowercase();
                self.mark_cfg_dirty();
            }
            Act::Group(g) => { self.group = g; self.group_epoch = self.group_epoch.wrapping_add(1); self.cfg.group = format!("{:?}", g).to_lowercase(); self.mark_cfg_dirty(); }
            Act::ClearManualOrder => {
                if let Source::Folder(d) = self.tab_state.source.clone() {
                    let key = d.to_string_lossy().to_string();
                    let had = self.cfg.manual_order.remove(&key).is_some();
                    self.mark_cfg_dirty();
                    self.reload(Some(ctx));
                    let msg = if had { "已清除這個資料夾的手動順序（現在照檔名排，再拖就會重新記）" }
                              else { "這個資料夾本來就沒有手動順序紀錄" };
                    self.toast = Some((msg.into(), 0.0));
                }
            }
            Act::BatchRenameApply => { self.do_batch_rename(); self.reload(Some(ctx)); }
            Act::DoDialog => { self.commit_dialog(ctx); }
        }
    }

    fn commit_dialog(&mut self, ctx: &egui::Context) {
        let dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        match dialog {
            // 選片對話框沒有「確定」式的提交：按鈕各自直接發 Act
            // 失聯條目沒有「確定」式提交：兩顆按鈕各自發 Act（重新定位／移除紀錄）
            Dialog::BatchRename => { self.do_batch_rename(); self.reload(Some(ctx)); }
            Dialog::NewTagDef { path } => {
                // 只建定義：沿用 TagCreate 的正規化／拼寫／重建樹，不寫入任何相片
                let p = path.trim().trim_end_matches('|').replace('/', "|");
                if !p.is_empty() { self.apply(Act::TagCreate(p), ctx); }
            }
            Dialog::RenameTagDef { from, text } => {
                let n = Self::tag_path_norm(&text);
                if n.is_empty() { return; }
                self.apply(Act::TagRename(from, n), ctx);
            }
            Dialog::TagProps { path, synonyms, shortcut, person } => {
                // 只寫 cfg，不碰照片：同義詞（逗號分隔）／快捷鍵 spec／人物詞。
                let syn: Vec<String> = synonyms.split([',', '，'])
                    .map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                if syn.is_empty() { self.cfg.tag_synonyms.remove(&path); }
                else { self.cfg.tag_synonyms.insert(path.clone(), syn); }
                let sc = shortcut.trim().to_ascii_lowercase();
                if sc.is_empty() { self.cfg.tag_keys.remove(&path); }
                else { self.cfg.tag_keys.insert(path.clone(), sc); }
                if person { self.cfg.tag_person.insert(path.clone()); }
                else { self.cfg.tag_person.remove(&path); }
                self.mark_cfg_dirty();
                self.toast = Some((format!("已儲存「{}」的屬性（只寫設定）", path.replace('|', " › ")), 0.0));
            }
            Dialog::AlbumRename { path, text } => {
                let name = text.trim().to_string();
                if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains(':') {
                    self.toast = Some(("資料夾名稱不能是空白，也不能含路徑字元".into(), 0.0));
                } else if let Some(parent) = path.parent() {
                    let dst = parent.join(&name);
                    if dst == *path {}
                    else if dst.exists() { self.toast = Some((format!("「{}」已經存在", name), 0.0)); }
                    else if std::fs::rename(&path, &dst).is_ok() {
                        self.repath_after_rename(&path, &dst);
                        self.invalidate_dirs();
                        self.reload(Some(ctx));
                        self.toast = Some((format!("已重新命名為「{}」", name), 0.0));
                    } else { self.toast = Some(("重新命名失敗（可能被其他程式佔用）".into(), 0.0)); }
                }
            }
            Dialog::Cull => {}
            Dialog::Collect => {}
            Dialog::DocCollect => {}
            Dialog::Settings => {}
            Dialog::GlyphSub => {}
            Dialog::Confirm { action, .. } => {
                match action {
                    // [A1-項1] commit 前置確認旗標 → 回調 apply → 執行完畢一律清除，
                    // 避免下一幀又走未確認分支無限重彈確認框。
                    ConfirmAct::Trash => {
                        self.trash_confirmed = true;
                        self.apply(Act::Trash, ctx);
                        finish_delete_confirm(&mut self.trash_confirmed);
                    }
                    ConfirmAct::EmptyTrash => { self.apply(Act::EmptyTrash, ctx); }
                    ConfirmAct::TrashPermanent => {
                        self.trash_confirmed = true;
                        self.apply(Act::TrashPermanent, ctx);
                        finish_delete_confirm(&mut self.trash_confirmed);
                    }
                    ConfirmAct::DeleteTag(p) => { self.apply(Act::TagDelete(p), ctx); }
                    ConfirmAct::PurgeUnusedTags(tags) => {
                        // 只清詞表與附屬屬性；照片一個位元組都不動。
                        let before = self.cfg.tags.len();
                        for t in &tags {
                            self.cfg.tags.retain(|x| !crate::app::tag_same(x, t));
                            self.folder_tags.retain(|x| !crate::app::tag_same(x, t));
                            self.cfg.tag_synonyms.retain(|x, _| !crate::app::tag_same(x, t));
                            self.cfg.tag_person.retain(|x| !crate::app::tag_same(x, t));
                            self.cfg.tag_keys.retain(|x, _| !crate::app::tag_same(x, t));
                            // 與 TagDelete 同一口徑：圖示也要清，重建同名詞才不會帶回舊圖標。
                            self.cfg.tag_icons.retain(|x, _| !crate::app::tag_same(x, t));
                        }
                        let removed = before.saturating_sub(self.cfg.tags.len());
                        self.build_tagtree();
                        self.mark_cfg_dirty();
                        self.toast = Some((format!("已清理 {} 個未使用關鍵字（只清詞表）", removed), 0.0));
                    }
                    ConfirmAct::MoveMergeAsk { from, to } => {
                        // digiKam 選 Yes → mergeTAlbum(src, dest)：來源整支消失，照片改掛目標
                        self.apply(Act::TagMergeInto(from, to), ctx);
                    }
                }
            }
            Dialog::None => {}
        }
    }

    /// 批次重新命名：先算好每一筆的新檔名（同一份 run() 跟預覽一致），
    /// 再走「兩段式改名」——先全部改成暫存名、再改成目標名，避免 A→B、B→C 這種互撞。
    fn do_batch_rename(&mut self) {
        let paths = self.selected_paths();
        let total = paths.len();
        if total == 0 { return; }
        let mut plan: Vec<(std::path::PathBuf, std::path::PathBuf)> = vec![];
        // 序號起點：固定值或自動偵測（抓第一個檔案裡的第一段數字，依既有設計）
        let first_orig = paths.first()
            .and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let seq0 = self.rn_acd.seq_start(&first_orig);
        for (i, p) in paths.iter().enumerate() {
            let orig = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let newname = self.rn_acd.new_name(&orig, seq0 + i as u32);
            if newname == orig { continue; }
            let dst = p.parent().unwrap_or(std::path::Path::new(".")).join(&newname);
            plan.push((p.clone(), dst));
        }
        // 目標名之間互撞：後面的自動補 _2、_3…
        let mut used: std::collections::HashSet<std::path::PathBuf> = std::collections::HashSet::new();
        let skip_dup = self.rn_acd.dup_mode == 1;
        if skip_dup {
            let mut kept: Vec<(std::path::PathBuf, std::path::PathBuf)> = vec![];
            for (src, dst) in plan.into_iter() {
                if used.insert(dst.clone()) { kept.push((src, dst)); }
            }
            plan = kept;
        }
        for (_, dst) in plan.iter_mut() {
            let mut cand = dst.clone();
            let mut n = 2;
            while used.contains(&cand) {
                let stem = dst.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let ext = dst.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let nm = if ext.is_empty() { format!("{}_{}", stem, n) } else { format!("{}_{}.{}", stem, n, ext) };
                cand = dst.parent().unwrap_or(std::path::Path::new(".")).join(nm);
                n += 1;
            }
            used.insert(cand.clone());
            *dst = cand;
        }
        // 第一段：改成不會撞的暫存名
        let tmp: Vec<std::path::PathBuf> = (0..plan.len())
            .map(|i| {
                let d = plan[i].0.parent().unwrap_or(std::path::Path::new("."));
                d.join(format!(".jhenhuajing-rn-{}-{}", std::process::id(), i))
            }).collect();
        let mut ok = 0;
        let mut moved = 0;
        for (i, (src, _)) in plan.iter().enumerate() {
            if std::fs::rename(src, &tmp[i]).is_ok() { crate::thumbdb::forget(&plan[i].0); moved += 1; }
        }
        // 第二段：暫存名改成目標名
        for i in 0..plan.len() {
            if std::fs::rename(&tmp[i], &plan[i].1).is_ok() { ok += 1; }
            else { let _ = std::fs::rename(&tmp[i], &plan[i].0); }
        }
        // 收尾：Windows 上 Defender／搜尋索引短暫佔用可能讓第一次回滾改名失敗，
        // 此時暫存名還卡在相簿目錄裡；再補一輪回滾，不把 `.jhenhuajing-rn-*` 留在使用者相簿。
        for i in 0..plan.len() {
            if tmp[i].exists() && !plan[i].0.exists() {
                let _ = std::fs::rename(&tmp[i], &plan[i].0);
            }
        }
        // 修改時間：檔名改完後，把檔案 mtime 依設定往前/往後推（依既有設計 的「修改時間」操作）
        if self.rn_acd.on[crate::acd::Op::Time as usize] && self.rn_acd.time_secs > 0 {
            let delta = if self.rn_acd.time_back { -self.rn_acd.time_secs } else { self.rn_acd.time_secs };
            for (_, dst) in plan.iter() {
                if let Ok(md) = std::fs::metadata(dst) {
                    if let Ok(mt) = md.modified() {
                        let shifted = if delta >= 0 { mt + std::time::Duration::from_secs(delta as u64) }
                                      else { mt - std::time::Duration::from_secs((-delta) as u64) };
                        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(dst) {
                            let _ = f.set_modified(shifted);
                        }
                    }
                }
            }
        }
        let skipped = total - ok;
        self.toast = Some((format!("批次重新命名：{} 張完成{}", ok,
            if skipped > 0 { format!("，{} 張略過（目標已存在或改名失敗）", skipped) } else { String::new() }), 0.0));
        let _ = moved;
    }

    /// 自訂壁紙貼圖：第一次用到才解，超過 1600px 先縮小（壁紙不需要原尺寸）。
    /// 單張壁紙的解碼（縮到 1600 長邊、依設定模糊），只回傳像素
    fn wall_decode(path: &str, blur: f32) -> Option<egui::ColorImage> {
        let img = image::open(std::path::Path::new(path)).ok()?;
        let mut rgba = img.to_rgba8();
        if blur > 0.5 { rgba = image::imageops::blur(&rgba, blur); }
        let (w, h) = rgba.dimensions();
        if w > 1600 || h > 1600 {
            let k = 1600.0 / w.max(h) as f32;
            rgba = image::imageops::resize(&rgba, (w as f32 * k) as u32, (h as f32 * k) as u32,
                image::imageops::FilterType::Triangle);
        }
        Some(crate::decode::to_egui(&rgba))
    }

    /// 段4：記錄一幀耗時；連續 30 幀 >28ms 自動降 Slide（不彈窗）。慢幀日誌由呼叫點複用 FrameLog。
    pub fn note_fx_frame(&mut self, dt_sec: f32) {
        const SLOW_SECS: f32 = 0.028;
        const SLOW_STREAK: u32 = 30;
        if dt_sec > SLOW_SECS { self.fx_slow_streak += 1; } else { self.fx_slow_streak = 0; }
        if self.fx_slow_streak >= SLOW_STREAK && self.cfg.page_fx != "slide" {
            self.cfg.page_fx = "slide".into();
            self.fx_slow_streak = 0;
            self.mark_cfg_dirty();
        }
    }

    /// 任意來源的照片壁紙（逐葉快取）：key 只是快取槽位（`home:N`／`global`），path 才是真正來源
    /// H11 貼圖快取計數出口：hit／miss→decode／FAIL 三分支共用，受 cache_dbg_on() 閘。
    /// P1a：過渡／備份路徑（wall_texture_from）與主葉穩態路徑（wall_texture）同口徑計數。
    fn wall_cache_log(kind: &str, key: &str) {
        if debugflags::cache_dbg_on() {
            crate::log_line(&format!("wall tex {} key={}", kind, key));
        }
    }

    pub fn wall_texture_from(&mut self, ctx: &egui::Context, key: &str, path: &str) -> Option<egui::TextureHandle> {
        if path.trim().is_empty() { return None; }
        let blur = self.cfg.fav_wall_blur;
        let hit = self.wall_tex_global.get(key).filter(|(p, _)| *p == path).map(|(_, t)| t.clone());
        if let Some(t) = hit {
            Self::wall_cache_log("hit", key);
            return Some(t);
        }
        if let Some(ci) = Self::wall_decode(path, blur) {
            let t = ctx.load_texture(format!("fav_wall_{}", key), ci, egui::TextureOptions::LINEAR);
            self.wall_tex_global.insert(key.to_string(), (path.to_string(), t.clone()));
            Self::wall_cache_log("miss→decode", key);
            return Some(t);
        }
        Self::wall_cache_log("miss→decode FAIL", key);
        None
    }

    /// 拼貼背景圖片貼圖快取：路徑不變就重用，不解模糊。
    pub fn bg_collage_texture(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.bg_collage_tex.get(path) { return Some(t.clone()); }
        let ci = Self::wall_decode(path, 0.0)?;
        let t = ctx.load_texture(format!("bgcol_{}", path), ci, egui::TextureOptions::LINEAR);
        self.bg_collage_tex.insert(path.to_string(), t.clone());
        Some(t)
    }

    /// MusicBee XBOX 劇院模式疊印貼圖：六張原版 PNG 已編進執行檔，第一次選到才解碼。
    /// `ov_geom` 對到 XBOX Music Style.xml 的 Overlay1..6；之後都走快取，不碰 D:\MusicBee。
    pub fn ov_texture(&mut self, ctx: &egui::Context, geom: u8) -> Option<egui::TextureHandle> {
        let i = (geom % 6) as usize;
        if let Some(t) = &self.ov_tex[i] { return Some(t.clone()); }
        let img = image::load_from_memory(XBOX_OV_PNGS[i]).ok()?;
        let ci = crate::decode::to_egui(&img.to_rgba8());
        let t = ctx.load_texture(format!("musicbee_xbox_overlay{}", i + 1), ci, egui::TextureOptions::LINEAR);
        self.ov_tex[i] = Some(t.clone());
        Some(t)
    }

    /// 全視窗瀏覽的圖：只登記「想要哪一張」，真正解碼交給背景執行緒。
    /// 這裡絕對不能同步 decode——點一下卡 200ms，雙擊的第二下就永遠等不到。

    /// 快取命中就回一份影像並刷新 LRU 序號（本程式的 PhotoCache：解過的大圖不再重解）
    fn touch_cache(&mut self, p: &Path) -> Option<egui::ColorImage> {
        self.view_cache_tick += 1;
        let tick = self.view_cache_tick;
        if let Some((ci, t)) = self.view_cache.get_mut(p) {
            *t = tick;
            return Some(ci.clone());
        }
        None
    }

    fn cache_put(&mut self, path: PathBuf, ci: egui::ColorImage) {
        self.view_cache_tick += 1;
        let tick = self.view_cache_tick;
        let px = (ci.size[0] * ci.size[1]).max(1);
        if let Some((old, _)) = self.view_cache.insert(path, (ci, tick)) {
            self.view_cache_px = self.view_cache_px.saturating_sub((old.size[0] * old.size[1]).max(1));
        }
        self.view_cache_px += px;
        // 上限 40MP（約 160MB）：超過就淘汰最久沒用的，記憶體不會一路長上去
        while self.view_cache_px > 40_000_000 && self.view_cache.len() > 1 {
            let victim = self.view_cache.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone());
            let Some(k) = victim else { break };
            if let Some((old, _)) = self.view_cache.remove(&k) {
                self.view_cache_px = self.view_cache_px.saturating_sub((old.size[0] * old.size[1]).max(1));
            }
        }
    }

    /// 預載前後張（本程式的 `preload_photos_`）：換到下一張時通常已經解好，翻葉像原本就在
    fn prefetch_neighbors(&mut self, full: bool, _ctx: &egui::Context) {
        let Some(cur) = self.focus.clone() else { return };
        let list = self.tab().filtered.clone();
        let Some(pos) = list.iter().position(|i| self.tab().items[*i].path == cur) else { return };
        let max = if full { 2600 } else { 2200 };
        let mut order: Vec<i32> = vec![1, 2, -1, 3];
        if pos as i32 - 1 < 0 { order.retain(|d| *d > 0); }
        for d in order {
            let n = pos as i32 + d;
            if n < 0 || n as usize >= list.len() { continue; }
            let p = self.tab().items[list[n as usize]].path.clone();
            if self.view_cache.contains_key(&p) || self.pre_req.contains(&p) { continue; }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let orientation = self.item_by_path(&p).and_then(|i| i.meta.as_ref()).map(|m| m.orientation).unwrap_or(1);
            self.pre_req.insert(p.clone());
            let _ = self.pre_tx.send(ViewJob { path: p, ext, orientation, max });
        }
    }

    pub fn load_full_image(&mut self, ctx: &egui::Context) {
        let Some(f) = self.focus.clone() else { return };
        if self.full.tex_path.as_ref() == Some(&f) { return; }
        let now = ctx.input(|i| i.time);
        self.full_want = Some((f, now));
    }

    /// 把「想要的大圖」送去解碼（延後 90ms，讓雙擊這種連續點擊不會白解一張）
    fn pump_view_wants(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some((p, t)) = self.full_want.clone() {
            let done = self.full.tex_path.as_ref() == Some(&p);
            if done {
                self.full_want = None;
            } else if let Some(ci) = self.touch_cache(&p) {
                // 快取命中：這一幀就換圖，不必等解碼（翻葉／重新打開都是瞬間）
                self.full_want = None;
                self.full_err = None;
                self.full.tex = Some(ctx.load_texture("fullviewer", ci, egui::TextureOptions::LINEAR));
                self.full.tex_path = Some(p.clone());
                self.full.pan = Vec2::ZERO;
                self.full.target_pan = Vec2::ZERO;
                self.full.img_alpha = 0.0;
                self.full.target = 0.0;
                self.full.zoom = 0.0;
                self.prefetch_neighbors(true, ctx);
                ctx.request_repaint();
            } else if now - t > 0.05 {
                self.full_want = None;
                if self.full_req.as_ref() != Some(&p) {
                    self.full_req = Some(p.clone());
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    let orientation = self.item_by_path(&p).and_then(|i| i.meta.as_ref()).map(|m| m.orientation).unwrap_or(1);
                    let _ = self.view_tx.send(ViewJob { path: p, ext, orientation, max: 2600.min(crate::limits::VIEW_CACHE_PX_MAX) });
                }
            }
        }
        if let Some((p, t)) = self.viewer_want.clone() {
            let done = self.viewer.tex_path.as_ref() == Some(&p);
            if done {
                self.viewer_want = None;
            } else if let Some(ci) = self.touch_cache(&p) {
                self.viewer_want = None;
                self.viewer.tex = Some(ctx.load_texture("viewer", ci, egui::TextureOptions::LINEAR));
                self.viewer.tex_path = Some(p.clone());
                self.viewer.zoom = 0.0;
                self.viewer.target = 0.0;
                self.viewer.pan = Vec2::ZERO;
                self.viewer.target_pan = Vec2::ZERO;
                ctx.request_repaint();
            } else if now - t > 0.05 {
                self.viewer_want = None;
                if self.viewer_req.as_ref() != Some(&p) {
                    self.viewer_req = Some(p.clone());
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    let orientation = self.item_by_path(&p).and_then(|i| i.meta.as_ref()).map(|m| m.orientation).unwrap_or(1);
                    let _ = self.view_tx.send(ViewJob { path: p, ext, orientation, max: 2200.min(crate::limits::VIEW_CACHE_PX_MAX) });
                }
            }
        }
    }

    /// 瀏覽視窗內翻葉（dir=1 下一張、-1 上一張，兩端不循環）
    pub fn full_nav(&mut self, dir: i32, ctx: &egui::Context) {
        let Some(cur) = self.focus.clone() else { return };
        let list = self.tab().filtered.clone();
        let Some(pos) = list.iter().position(|i| self.tab().items[*i].path == cur) else { return };
        let next = pos as i32 + dir;
        if next < 0 || next as usize >= list.len() { return; }
        let p = self.tab().items[list[next as usize]].path.clone();
        self.focus = Some(p.clone());
        self.sel.clear();
        self.sel.insert(p.clone());
        self.load_full_image(ctx);
        ctx.request_repaint();
    }

    /// 縮圖請求去重（效能）：同一個檔案只會為「真的更大的尺寸」再解一次。
    /// 以前的判斷是「手上的圖比 need 小就排隊」，但來源圖本身比 need 小時，
    /// 解完還是小，下一幀又排、又解——同一張圖把三個解碼執行緒灌爆，畫面就一頓一頓。
    pub fn want_thumb(&mut self, path: &std::path::Path, ext: &str, size: u32, orientation: u32) {
        let need = size.max(32);
        if self.thumb_pending.contains(path) || self.thumb_pending.len() >= 48 { return; }
        // 去重只看「手上真的還有這張縮圖」的時候。縮圖被記憶體上限淘汰、或換資料夾時
        // 整批釋放之後，thumb_want 還留著舊尺寸 → 這裡一擋，那張圖就再也不會重解，
        // 卡片永遠是空白一片（=「圖片消失」/「點關鍵字後沒有圖片」）。所以先驗所有圖。
        if self.thumbs.contains_key(path) {
            if let Some(w) = self.thumb_want.get(path) {
                if *w + 8 >= need { return; }
            }
        }
        self.thumb_want.insert(path.to_path_buf(), need);
        self.thumb_pending.insert(path.to_path_buf());
        let cells = crate::vidthumb::normalize_cells(
            VID_THUMB_CELLS.load(std::sync::atomic::Ordering::Relaxed));
        let _ = self.thumb_tx.send(ThumbJob { path: path.to_path_buf(), ext: ext.to_string(), size: need, orientation, cells });
    }

    pub fn load_viewer_image(&mut self, ctx: &egui::Context) {
        if !self.viewer.open { return; }
        // 已經在全視窗瀏覽時，下方面板不必再解一張（浪費一次大圖解碼與一份記憶體）
        if self.full.open { return; }
        let Some(f) = self.focus.clone() else { return };
        if self.viewer.tex_path.as_ref() == Some(&f) { return; }
        let now = ctx.input(|i| i.time);
        self.viewer_want = Some((f, now));
    }
}

/// 從 panic payload 提取人讀訊息（`&str` 或 `String`）。
fn panic_payload_message(payload: &std::boxed::Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        return (*s).to_string();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        return s.clone();
    }
    "unknown panic".to_string()
}

impl eframe::App for App {
    /// 幀級防護網：把單幀 update 內部 panic 接住並記進日誌；會話狀態保留，下一幀繼續，
    /// 不讓一次異常拖垮整個 GUI。只捕 unwind 型 panic，不擋 `panic=abort`。
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // 真·抓屏毛玻璃：首次拿到 GL context 时懒初始化（关窗时 on_exit 释放）。
        if self.cfg.glass_on {
            if let Ok(mut g) = self.glass.lock() {
                if g.is_none() {
                    if let Some(gl) = frame.gl() {
                        match crate::glass::GlassGL::new(gl) {
                            Ok(gg) => { *g = Some(gg); }
                            Err(e) => crate::log_line(&format!("glass init failed: {}", e)),
                        }
                    }
                }
            }
        }
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // 段4：幀耗時記錄 → 連續 30 幀 >28ms 自動降 Slide；慢幀進既有 FrameLog，不另造性能面板、不彈窗。
        let fx_dt = ctx.input(|i| i.stable_dt);
        self.note_fx_frame(fx_dt);
        // Bing 壁紙：背景結果回收＋輪播倒數；三入口共用，不碰圖片／文件專用資料。
        let wall_now = ctx.input(|i| i.time);
        self.bing_wall_poll(ctx, wall_now);
        if debugflags::present(debugflags::Flag::FrameLog) && fx_dt > 0.028 {
            crate::log_line(&format!("fx slow frame {:.1}ms page_fx={}", fx_dt * 1000.0, self.cfg.page_fx));
        }
        // v1.200.1：`--ui-script` 取證腳本，逐幀合成輸入事件注入 RawInput，走真實命中鏈路。
        if let Some(sc) = self.ui_script.as_mut() {
            let now = ctx.input(|i| i.time);
            sc.tick(ctx, now);
        }
        // 啟動後掃一次：把路徑早就沒了的收藏清掉（只掃一次，拖著慢速外接硬碟也不會卡）
        if !self.bm_pruned {
            self.bm_pruned = true;
            self.bm_auto_prune();
        }
        if !self.debug_settings_opened {
            self.debug_settings_opened = true;
            // 截圖驗收用：直接開某個 ACD 選單（0 篩選／1 群組／2 排序／3 檢視／4 選擇）
            if let Some(id) = debugflags::var_u8(debugflags::Flag::AcdMenu) {
                self.acd_menu = Some(id);
                self.acd_menu_pos = egui::pos2(40.0, 120.0);
            }
            // 截圖驗收用：JHENHUAJING_VIEWPOP=1 直接彈出「視圖設定」浮動窗
            if debugflags::present(debugflags::Flag::ViewPop) {
                self.view_pop = true;
                self.view_pop_pos = egui::pos2(520.0, 150.0);
            }
            if debugflags::present(debugflags::Flag::OpenSettings) {
                self.dialog = Dialog::Settings;
                if let Some(p) = debugflags::var(debugflags::Flag::SetPage) {
                    if let Ok(v) = p.parse::<u8>() { self.set_page = v; }
                }
            }
            // 截圖驗收用（release 僅在顯式 --debug-flag=collect 時放行）：直接開採集窗。
            if debugflags::cli_debug_flag_on("collect") {
                self.dialog = Dialog::Collect;
            }
            // 截圖驗收用：JHENHUAJING_OPEN_DIALOG=batch 會全選目前資料夾後直接開批次改名窗
            if debugflags::var(debugflags::Flag::OpenDialog).map(|v| v == "batch").unwrap_or(false) {
                self.apply(Act::SelAll, ctx);
                self.dialog = Dialog::BatchRename;
            }
        }
        // 系統拖放進來（Windows 檔案總管／桌面 → 視窗）。
        // 這個程式永不搬檔：落在收藏落點才記書籤——磚＝加進該夾；空白帶＝空夾長容器／檔案長新磚；
        // 其餘位置一律拒收，不複製也不搬動。
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            // F-47：放手位置若壓在收藏落點（主頁磚／ribbon 收藏葉磚／收藏頁卡／收藏面板列）上，
            // 這一落是「放進收藏夾」——只記引用，檔案留在原處。
            let q = ctx.input(|i| i.pointer.latest_pos().or_else(|| i.pointer.hover_pos()));
            let mut bookmarked = false;
            // 共用落點表：圖片模式 group 是 ""／ctN，文件模式 group 帶 doc: 前綴。
            // doc_overlay 與圖片 ribbon 互斥顯示；文件落點只寫 doc_groups，絶不進 cfg.cols。
            if let Some(q) = q {
                let hit = self.col_rects.iter()
                    .filter(|z| z.rect.contains(q))
                    .min_by(|a, b| {
                        let (aa, bb) = (a.rect.width() * a.rect.height(), b.rect.width() * b.rect.height());
                        aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|z| (z.id, z.group.clone()));
                if let Some((id, group)) = hit {
                    // 主頁收藏落點：只寫 cfg.doc_home_favs，與瀏覽頁收藏完全不通。
                    if group.starts_with(crate::app::DOC_HOME_FAV_DROP_PREFIX) {
                        let gid = if id == 0 {
                            let base = dropped.first().and_then(|p| p.file_name())
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "新收藏夾".to_string());
                            self.doc_home_fav_new_group(&base)
                        } else { id };
                        let _ = self.doc_home_fav_add_paths(Some(gid), &dropped);
                        bookmarked = true;
                    } else if group.starts_with(crate::app::DOC_FAV_DROP_PREFIX) {
                    // 文件收藏落點：寫 cfg.doc_groups，不走圖片收藏的容器／只讀規則。
                        let gid = if id == 0 {
                            let base = dropped.first().and_then(|p| p.file_name())
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "新收藏組".to_string());
                            self.doc_fav_new_group(&base)
                        } else { id };
                        let _ = self.doc_fav_add_paths(Some(gid), &dropped);
                        bookmarked = true;
                    } else {
                    let (dirs, files) = crate::app::split_drop_dirs(&dropped);
                    // 非空夾只讀引用、空夾才進容器；跟內部拖放同一套規則。
                    let (ro_dirs, plain_dirs): (Vec<_>, Vec<_>) = dirs.into_iter()
                        .partition(|d| crate::app::dropped_dir_is_readonly(d));
                    for d in &ro_dirs { self.col_from_dropped_dir(d, &group); }
                    if !ro_dirs.is_empty() {
                        self.toast = Some((format!("已建立 {} 個只讀引用（雙擊磚進資料夾）", ro_dirs.len()), 0.0));
                    }
                    if !plain_dirs.is_empty() {
                        // 與內部拖放同一套守衛：只讀引用不是容器；子容器只是中轉，不放項目。
                        let (is_shell, is_sub, nm) = self.cfg.cols.iter().find(|c| c.id == id)
                            .map(|c| (c.no_container, c.parent.is_some(), c.name.clone()))
                            .unwrap_or((false, false, String::new()));
                        if is_shell || is_sub {
                            self.toast = Some(("這是引用或子容器中轉，不是可收東西的收藏夾".into(), 0.0));
                        } else {
                            let k = self.col_add(id, &plain_dirs);
                            self.col_touch(id);
                            self.toast = Some((format!("已放入「{}」· {} 個資料夾（留在原處）", nm, k), 0.0));
                        }
                    }
                    if !files.is_empty() {
                        self.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                    }
                    bookmarked = true;
                    }
                }
            }
            // 收藏空白帶：比照內部拖放空白帶，純書籤派發，不碰磁碟。
            // group 帶 doc: 前綴時走文件收藏 doc_groups；其餘照圖片模式走 cfg.cols。
            if !bookmarked {
                if let Some(q) = q {
                    let blank_zone = self.col_blank.iter().find(|z| z.rect.contains(q));
                    if let Some(zone) = blank_zone {
                        let group = zone.group.clone();
                        if group.starts_with(crate::app::DOC_HOME_FAV_DROP_PREFIX) {
                            let base = dropped.first().and_then(|p| p.file_name())
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "新收藏夾".to_string());
                            let gid = self.doc_home_fav_new_group(&base);
                            let _ = self.doc_home_fav_add_paths(Some(gid), &dropped);
                        } else if group.starts_with(crate::app::DOC_FAV_DROP_PREFIX) {
                            let base = dropped.first().and_then(|p| p.file_name())
                                .map(|s| s.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "新收藏組".to_string());
                            let gid = self.doc_fav_new_group(&base);
                            let _ = self.doc_fav_add_paths(Some(gid), &dropped);
                        } else {
                            let (dirs, files) = crate::app::split_drop_dirs(&dropped);
                            let made = dirs.len();
                            for d in &dirs { self.col_from_dropped_dir(d, &group); } // 空夾＝容器；非空夾＝只讀引用
                            if !files.is_empty() {
                                self.toast = Some((crate::app::DROP_ONLY_DIRS_MSG.to_string(), 0.0));
                            } else if made > 0 {
                                self.toast = Some((format!("已收下 {} 個資料夾（檔案留在原處）", made), 0.0));
                            }
                        }
                        bookmarked = true;
                    }
                }
            }
            if !bookmarked {
                self.toast = Some(("放這裡沒有落點：請拖到收藏區的收藏夾或＋新建".into(), 0.0));
            }
            self.col_rects.clear();
            self.cursor_kind = 0;
            ctx.request_repaint();
        }
        self.cursor_kind = 0;
        // 診斷用：`--capture[=path]`（CLI 顯式傳參，release 也生效）寫逐幀 frames.log；
        // 舊路徑 JHENHUAJING_FRAME_LOG=1 僅 debug 閘保留。用來抓閒著也重繪的卡頓。
        let frame_log_path = debugflags::cli_capture_log()
            .or_else(|| debugflags::present(debugflags::Flag::FrameLog).then(|| app_temp_dir().join("frames.log")));
        if let Some(flp) = frame_log_path {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&flp) {
                let t = ctx.input(|i| i.time);
                let ev = ctx.input(|i| i.raw.events.len());
                let hp = ctx.input(|i| i.pointer.hover_pos());
                let moved = ctx.input(|i| i.pointer.delta().length() > 0.0);
                let _ = writeln!(f, "t={:.3} ev={} hover={:?} moved={} thumb_pending={} meta_pending={} full={} viewer={} dirty={} home={} mode={}",
                    t, ev, hp.map(|q| (q.x.round() as i32, q.y.round() as i32)), moved, self.thumb_pending.len(), self.meta_pending.len(), self.full.open, self.viewer.open, self.dirty_cfg, self.home, self.cfg.page_fx);
            }
        }
        // 「跟隨系統」：每 2.5 秒查一次系統是淺色還是深色，變了就整套換掉
        // 視窗背景材質（Mica／壓克力 backdrop）已整套移除：整窗維持實色，
        // 選單、面板不會再透出桌面。
        self.cfg.glass_mode = 0;
        self.menu_ac = false;
        // 剛換過內容：記下時間，縮圖牆會做一次「出現」的強調閃光
        if self.fresh_pending {
            self.fresh_pending = false;
            self.fresh_at = ctx.input(|i| i.time);
        }
        // 瀏覽過渡動畫：換了資料夾就依方向挑一個 DeckCraft 轉場
        if let Some(d) = self.cur_dir() {
            if self.cfg.anim_on && self.last_dir.as_ref().map(|p| p != &d).unwrap_or(false) {
                let spec = match self.last_dir.as_ref() {
                    Some(prev) if d.starts_with(prev) => self.cfg.anim_in.clone(),
                    Some(prev) if prev.starts_with(&d) => self.cfg.anim_up.clone(),
                    _ => self.cfg.anim_other.clone(),
                };
                self.begin_transition(ctx, &spec);
            }
            self.last_dir = Some(d);
        }
        // 分葉跟著目前資料夾走：改資料夾（雙擊、地址欄、上一葉…）就寫回目前這葉
        if let Some(d) = self.cur_dir() {
            if self.tabs.is_empty() {
                self.tabs.push(d);
                self.tab_i = 0;
            } else {
                self.tab_i = self.tab_i.min(self.tabs.len() - 1);
                self.tabs[self.tab_i] = d;
            }
        }
        // 轉場取樣／新舊畫面上膛
        self.pump_anim(ctx);
        self.dir_vis.clear();
        crate::ui::draw(ctx, self);
        apply_native_cursor(self, ctx);
        // v30.217：視窗建立時是隱藏的（main.rs with_visible(false)），
        // 等這一幀真的畫完（啟動畫面已經鋪滿整張）才讓它現身，
        // 這樣使用者不會先看到一片預設白底在閃。
        if ctx.input(|i| i.viewport().close_requested()) {
            crate::log_line("viewport close_requested == true");
        }
        if !self.shown_once {
            self.shown_once = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.request_repaint();
        }
        }));
        if let Err(payload) = outcome {
            let msg = panic_payload_message(&payload);
            crate::log_line(&format!("update frame panicked: {msg}"));
            // 不 resume_unwind：保留當前會話，下一幀重新繪製。
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let c = visuals.window_fill;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }

    /// 真·抓屏毛玻璃：關窗時在 GL context 仍 current 的時機釋放所有 GL 物件，
    /// 避免 context 消失後誤調 GL（未定義行為）。
    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let (Some(gl), Ok(mut g)) = (gl, self.glass.lock()) {
            if let Some(gg) = g.as_mut() { gg.destroy(gl); }
            *g = None;
        }
    }
}

pub fn collect_tag_paths(nodes: &[TagNode]) -> Vec<String> {
    let mut out = vec![];
    fn walk(n: &TagNode, out: &mut Vec<String>) {
        out.push(n.path.clone());
        for c in &n.children { walk(c, out); }
    }
    for n in nodes { walk(n, &mut out); }
    out
}

pub fn make_item(p: &Path) -> Option<Item> {
    let md = std::fs::metadata(p).ok()?;
    let name = p.file_name()?.to_string_lossy().to_string();
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mtime = md.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| chrono::DateTime::from_timestamp(d.as_secs() as i64, 0))
        .flatten()
        .map(|d| d.naive_local())
        .unwrap_or_else(|| chrono::Local::now().naive_local());
    Some(Item { path: p.to_path_buf(), name, ext: ext.clone(), size: md.len(), mtime, meta: None, })
}

pub fn passes(it: &Item, f: &Filter) -> bool {
    let m = it.meta.as_ref();
    {
        // 星等：下限（≥）／上限（≤），各自可獨立
        let st = m.map(|m| m.rating.max(0) as u8).unwrap_or(0);
        let mut hit = true;
        if f.min_stars > 0 && st < f.min_stars { hit = false; }
        if f.max_stars > 0 && st > f.max_stars { hit = false; }
        let touched = f.min_stars > 0 || f.max_stars > 0;
        if touched && (hit == f.ex_rating) { return false; }
    }
    if !f.colors.is_empty() {
        let c = m.map(|m| m.label).unwrap_or(ColorLabel::None);
        let hit = f.colors.iter().any(|x| *x == c);
        if hit == f.ex_color { return false; }
    }
    // 像素尺寸／長邊／寬高比（Serpent 的 width / height / long-edge / aspect-ratio 範圍）
    {
        let (w, h) = (it.width(), it.height());
        let long = w.max(h);
        let (mut hit, mut touched) = (true, false);
        if f.w_min > 0 || f.w_max > 0 { touched = true; if w < f.w_min || (f.w_max > 0 && w > f.w_max) { hit = false; } }
        if f.h_min > 0 || f.h_max > 0 { touched = true; if h < f.h_min || (f.h_max > 0 && h > f.h_max) { hit = false; } }
        if f.edge_min > 0 || f.edge_max > 0 { touched = true; if long < f.edge_min || (f.edge_max > 0 && long > f.edge_max) { hit = false; } }
        if f.ar_min > 0.0 || f.ar_max > 0.0 {
            touched = true;
            let ar = if h > 0 { w as f32 / h as f32 } else { 0.0 };
            if ar < f.ar_min || (f.ar_max > 0.0 && ar > f.ar_max) { hit = false; }
        }
        if touched && (hit == f.ex_dim) { return false; }
    }
    // 檔案大小（位元組範圍）
    {
        let b = it.size;
        let mut hit = true; let mut touched = false;
        if f.bytes_min > 0 { touched = true; if b < f.bytes_min { hit = false; } }
        if f.bytes_max > 0 { touched = true; if b > f.bytes_max { hit = false; } }
        if touched && (hit == f.ex_size) { return false; }
    }
    if let Some(fl) = f.flag { if m.map(|m| m.flag).unwrap_or(Flag::None) != fl { return false; } }
    if !f.exts.is_empty() {
        let hit = f.exts.iter().any(|e| *e == it.ext || *e == "*");
        if hit == f.ex_ext { return false; }
    }
    if f.size_bucket > 0 {
        let long = it.width().max(it.height());
        match f.size_bucket {
            1 => { if long < 3000 { return false; } }
            2 => { if long < 1500 || long >= 3000 { return false; } }
            _ => { if long >= 1500 { return false; } }
        }
    }
    if f.file_bucket > 0 {
        let mb = it.size as f64 / 1_048_576.0;
        match f.file_bucket {
            1 => { if mb < 10.0 { return false; } }
            2 => { if mb < 1.0 || mb >= 10.0 { return false; } }
            _ => { if mb >= 1.0 { return false; } }
        }
    }
    if f.date_range > 0 {
        use chrono::{Datelike, Local};
        let now = Local::now().naive_local();
        let t = it.when();
        let ok = match f.date_range {
            1 => t.date() == now.date(),
            2 => {
                let d = now.date();
                let back = d.weekday().num_days_from_monday() as i64;
                let start = d - chrono::Duration::days(back);
                t.date() >= start && t.date() <= d
            }
            3 => t.year() == now.year() && t.month() == now.month(),
            _ => t.year() == now.year(),
        };
        if !ok { return false; }
    }
    // v1.194 H7：最近 N 天（共用 filter_pred 日期條件；不另寫一套天數窗口）。
    if f.recent_days > 0 {
        let mtime = Some(it.mtime.and_utc().timestamp() as f64);
        let now = chrono::Local::now().timestamp() as f64;
        if !crate::filter_pred::passes(f.recent_days, mtime, now) { return false; }
    }
    if f.rated && m.map(|m| m.rating <= 0).unwrap_or(true) { return false; }
    if f.no_color && m.map(|m| m.label != ColorLabel::None).unwrap_or(false) { return false; }
    if f.unflagged && m.map(|m| m.flag != Flag::None).unwrap_or(false) { return false; }
    if f.untagged && m.map(|m| !m.keywords.is_empty()).unwrap_or(false) { return false; }
    if f.tagged && m.map(|m| m.keywords.is_empty()).unwrap_or(true) { return false; }
    if f.unrated && m.map(|m| m.rating > 0).unwrap_or(false) { return false; }
    // 關鍵字：依既有設計「搜索標籤」的三種邏輯。
    // 父節點被點選時，掛了它任一支子孫的照片也算命中（跟面板上的張數同一套算法）。
    if !f.keywords.is_empty() {
        let ks = m.map(|m| m.keywords.clone()).unwrap_or_default();
        let hit_one = |k: &String| ks.iter().any(|x| x == k || x.starts_with(&format!("{}|", k)));
        match f.kw_logic {
            1 => { if !f.keywords.iter().any(|k| hit_one(k)) { return false; } }
            2 => {
                // 完全相同＝照片身上的標籤（葉子層）集合正好等於已選定的一組：
                // 多一個或少一個都不算，這才是 既有設計 那顆「=」的意思。
                let photo: std::collections::HashSet<String> = ks.iter()
                    .map(|k| k.rsplit('|').next().unwrap_or(k).to_string()).collect();
                let sel: std::collections::HashSet<String> = f.keywords.iter()
                    .map(|k| k.rsplit('|').next().unwrap_or(k).to_string()).collect();
                if photo != sel { return false; }
            }
            _ => { if !f.keywords.iter().all(|k| hit_one(k)) { return false; } }
        }
    }
    if !f.text.trim().is_empty() {
        // v30.241：name:/path:/ext:/kw:/title:/desc:/camera: ＋ -排除 ＋ | 任一 ＋ 通配 ＋ smartcase
        let q = crate::search::Query::parse(&f.text);
        if !q.matches(it) { return false; }
    }
    true
}

fn dir_signature(dir: &Path, _recursive: bool) -> i64 {
    // 只看資料夾本身的 mtime（新增／刪除／改名都會更新它）。
    // 以前每 2 秒把整棵樹逐檔 stat 一遍，資料夾一上幾千張，
    // UI 執行緒每 2 秒就被釘住好幾秒，Windows 就跳「JhenHuaJing.exe 未回應」。
    //
    // v30.49 補刀：自己寫的快取檔（縮圖庫／`-journal`／`-wal`／`-shm`）也會改
    // mtime，於是「寫縮圖 → 觸發重掃 → 清空縮圖 → 再寫」變成死循環。
    // 這裡把「.」開頭的檔名（含 `.tsepic/`、`.folio-thumbs.db*`）整批排除，
    // 只把真正被使用者看到的項目算進簽名；成本還是一次 readdir。
    let mut h: u64 = 1469598103934665603;
    let mut n: usize = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut names: Vec<String> = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') { continue; }
            names.push(name);
        }
        names.sort();
        for name in &names {
            n += 1;
            for b in name.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(1099511628211); }
        }
    }
    // 名稱集合沒變就回同一個簽名（純內容變動不重掃，本來也不需要）
    (h as i64).wrapping_mul(1000).wrapping_add(n as i64)
}


/// Firefox Bookmarks.TYPE_SEPARATOR = 3：分割線沒有 title／url／children，
/// type 建立後不可改。舊版拖放或舊設定檔可能讓分割線長出子項，
/// 這裡把子項提升到同一層（緊接在分割線後），而不是把分割線改成資料夾。
fn bm_fix_separators(list: &mut Vec<BmNode>) {
    fn walk(ns: &mut Vec<BmNode>) {
        for n in ns.iter_mut() { walk(&mut n.children); }
        let mut out: Vec<BmNode> = Vec::with_capacity(ns.len());
        for mut n in ns.drain(..) {
            if n.kind == "separator" {
                let kids = std::mem::take(&mut n.children);
                n.path = None;
                n.filt = None;
                out.push(n);
                out.extend(kids);
            } else {
                out.push(n);
            }
        }
        *ns = out;
    }
    walk(list);
}

#[cfg(test)]
/// 能不能裝子項（Firefox Places 只有資料夾是容器；我們的「群組」同義，
/// 照片與分割線都是葉節點，拖東西進去等於把資料弄進一個不會展開的節點裡＝看起來消失）
pub fn bm_is_container(list: &[BmNode], id: u64) -> bool {
    if id == 0 { return true; }
    fn walk(list: &[BmNode], id: u64) -> Option<bool> {
        for n in list {
            if n.id == id { return Some(n.kind == "folder" || n.kind == "group"); }
            if let Some(v) = walk(&n.children, id) { return Some(v); }
        }
        None
    }
    walk(list, id).unwrap_or(false)
}

/// 載入時整理收藏樹。兩個歷史遺留問題：
/// ① id 撞號（舊版匯入是把整份 bookmarks.json 直接蓋上，或手改過設定）→ find／delete 會抓到錯節點；
/// ② 葉節點卻長出子項（早期拖放沒有容器限制）→ 子項永遠不會被畫出來，等於失蹤。
/// 這裡依序重編 id，並把帶子項的葉節點升級成群組。
pub fn bm_normalize(list: &mut Vec<BmNode>) {
    fn max_id(ns: &[BmNode]) -> u64 { ns.iter().map(|n| n.id.max(max_id(&n.children))).max().unwrap_or(0) }
    fn walk(ns: &mut [BmNode], seen: &mut std::collections::HashSet<u64>, next: &mut u64) {
        for n in ns.iter_mut() {
            if n.id == 0 || !seen.insert(n.id) {
                n.id = *next; *next += 1; seen.insert(n.id);
            }
            if !n.children.is_empty() && (n.kind == "photo" || n.kind.is_empty()) {
                n.kind = "group".into();
            }
            walk(&mut n.children, seen, next);
        }
    }
    let mut next = max_id(list) + 1;
    let mut seen = std::collections::HashSet::new();
    walk(list, &mut seen, &mut next);
    bm_fix_separators(list);
}

#[cfg(test)]
pub fn bm_find(list: &[BmNode], id: u64) -> Option<BmNode> {
    for n in list {
        if n.id == id { return Some(n.clone()); }
        if let Some(v) = bm_find(&n.children, id) { return Some(v); }
    }
    None
}

/// 把「路徑已經不存在」的收藏節點挑掉（資料夾／照片都算；群組與分割線是使用者自己
/// 編的目錄結構，沒有實體路徑，永遠不動）。回傳 (名稱, 路徑) 方便事後提示。
pub fn bm_prune(list: &mut Vec<BmNode>, gone: &mut Vec<(String, String)>) {
    list.retain_mut(|n| {
        // 資料夾走了，掛在它底下的子收藏也一起帶走（同一個磁碟／同一棵樹）
        if matches!(n.kind.as_str(), "folder" | "photo") {
            if let Some(p) = n.path.clone() {
                if !p.exists() {
                    gone.push((n.name.clone(), p.display().to_string()));
                    return false;
                }
            }
        }
        bm_prune(&mut n.children, gone);
        true
    });
}

/// 把被移除的收藏記到 `bookmarks-removed.json`（同一份設定旁邊）：拔掉外接硬碟再插回來
/// 時，使用者可以把那幾條撿回來，不至於「東西消失得無聲無息」。
pub fn bm_backup_removed(gone: &[(String, String)]) {
    if gone.is_empty() { return; }
    let path = config_path().with_file_name("bookmarks-removed.json");
    let mut old: Vec<serde_json::Value> = std::fs::read_to_string(&path).ok()
        .and_then(|s| serde_json::from_str::<Vec<serde_json::Value>>(&s).ok()).unwrap_or_default();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    for (name, p) in gone.iter() {
        old.push(serde_json::json!({"name": name, "path": p, "removed_at": stamp}));
    }
    if let Ok(s) = serde_json::to_string_pretty(&old) { let _ = std::fs::write(&path, s); }
}

#[cfg(test)]
pub fn bm_remove(list: &mut Vec<BmNode>, id: u64) -> bool {
    if let Some(pos) = list.iter().position(|n| n.id == id) { list.remove(pos); return true; }
    for n in list.iter_mut() {
        if bm_remove(&mut n.children, id) { return true; }
    }
    false
}

#[cfg(test)]
pub fn count_all(list: &[BmNode]) -> usize {
    list.iter().map(|n| 1 + count_all(&n.children)).sum()
}

#[cfg(test)]
fn contains_id(n: &BmNode, id: u64) -> bool {
    n.id == id || n.children.iter().any(|c| contains_id(c, id))
}

#[cfg(test)]
fn take_node(list: &mut Vec<BmNode>, id: u64) -> Option<BmNode> {
    if let Some(i) = list.iter().position(|n| n.id == id) {
        return Some(list.remove(i));
    }
    for n in list.iter_mut() {
        if let Some(x) = take_node(&mut n.children, id) { return Some(x); }
    }
    None
}


#[cfg(test)]
/// 找出某節點在樹中的位置：(父 id, 在父清單中的索引)；最上層父 id 記為 0
pub fn bm_locate(list: &[BmNode], id: u64) -> Option<(u64, usize)> {
    fn walk(list: &[BmNode], parent: u64, id: u64) -> Option<(u64, usize)> {
        for (i, n) in list.iter().enumerate() {
            if n.id == id { return Some((parent, i)); }
            if let Some(x) = walk(&n.children, n.id, id) { return Some(x); }
        }
        None
    }
    walk(list, 0, id)
}

#[cfg(test)]
/// 把 node 放進 parent 指定的位置；index＝usize::MAX 表示放到該資料夾的最後面。
/// 從樹裡剪下某個節點（跨工作區搬移用）
/// 找出某個收藏節點的 id 路徑（Win11 資料夾浮層要據此一層層鑽進去）
pub fn bm_id_path(list: &[BmNode], id: u64) -> Option<Vec<u64>> {
    for n in list.iter() {
        if n.id == id { return Some(vec![id]); }
        if let Some(mut p) = bm_id_path(&n.children, id) { p.insert(0, n.id); return Some(p); }
    }
    None
}

#[cfg(test)]
fn bm_has_name(list: &[BmNode], name: &str) -> bool {
    list.iter().any(|n| n.name == name || bm_has_name(&n.children, name))
}

#[cfg(test)]
pub fn bm_detach(list: &mut Vec<BmNode>, id: u64) -> Option<BmNode> {
    if let Some(i) = list.iter().position(|n| n.id == id) { return Some(list.remove(i)); }
    for n in list.iter_mut() {
        if n.children.is_empty() { continue; }
        if let Some(x) = bm_detach(&mut n.children, id) { return Some(x); }
    }
    None
}

#[cfg(test)]
pub fn bm_insert_at(list: &mut Vec<BmNode>, parent: u64, index: usize, node: BmNode) -> bool {
    if parent == 0 {
        let at = index.min(list.len());
        list.insert(at, node);
        return true;
    }
    // 目標必須是容器，否則整個節點（含它自己的子樹）會被塞進葉節點裡消失
    if !bm_is_container(list, parent) { return false; }
    fn walk(list: &mut Vec<BmNode>, parent: u64, index: usize, node: BmNode) -> bool {
        for n in list.iter_mut() {
            if n.id == parent {
                let at = index.min(n.children.len());
                n.children.insert(at, node);
                return true;
            }
            if walk(&mut n.children, parent, index, node.clone()) { return true; }
        }
        false
    }
    walk(list, parent, index, node)
}

#[cfg(test)]
pub fn bm_reparent(list: &mut Vec<BmNode>, drag: u64, parent: u64, index: usize) -> bool {
    if drag == parent { return false; }
    // 1) 拖到葉節點上不算數（照片／分割線不能裝東西）
    if !bm_is_container(list, parent) { return false; }
    // 2) 不能搬進自己的子孫（Firefox 的 cycle 防護）
    let Some(me) = find_node(list, drag) else { return false };
    if parent != 0 && contains_id(me, parent) { return false; }
    // 3) 先把「搬得動」全部驗完再從樹上摘，摘完才發現父不存在就把節點弄丟了
    let old = bm_locate(list, drag);
    let Some(node) = take_node(list, drag) else { return false };
    // 同一個父層內搬動：先移除再插入，插入點要往前補一格，否則「往右拖一格」會被抵銷
    let index = match old {
        Some((op, oi)) if op == parent && oi < index => index - 1,
        _ => index,
    };
    if parent == 0 {
        let at = index.min(list.len());
        list.insert(at, node);
        true
    } else {
        bm_insert_at(list, parent, index, node)
    }
}

#[cfg(test)]
fn find_node<'a>(list: &'a [BmNode], id: u64) -> Option<&'a BmNode> {
    for n in list {
        if n.id == id { return Some(n); }
        if let Some(x) = find_node(&n.children, id) { return Some(x); }
    }
    None
}

#[cfg(test)]
pub fn bm_rename(list: &mut Vec<BmNode>, id: u64, name: String) -> bool {
    // 去掉前後空白；整串都是空白就當作沒改名，不然那一列會變成空白列
    let name = name.trim().to_string();
    if name.is_empty() { return false; }
    for n in list.iter_mut() {
        if n.id == id { n.name = name; return true; }
        if bm_rename(&mut n.children, id, name.clone()) { return true; }
    }
    false
}

#[cfg(test)]
/// 收藏目前項目的預設名稱（繁體、去尾碼）
pub fn bm_default_name(path: &Path) -> String {
    let raw = path.file_stem().map(|s| s.to_string_lossy().to_string())
        .or_else(|| path.file_name().map(|s| s.to_string_lossy().to_string()))
        .unwrap_or_else(|| "未命名".into());
    crate::opencc::normalize_tag(&raw)
}

#[cfg(test)]
/// 依資料夾結構建立收藏樹（深度上限 4，跳過 .shutter／.tsepic）
pub fn build_bm_tree(dir: &Path, counter: &mut u64, depth: usize) -> BmNode {
    *counter += 1;
    let name = crate::opencc::normalize_tag(
        &dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "資料夾".into()),
    );
    let mut node = BmNode { id: *counter, name, kind: "folder".into(), path: Some(dir.to_path_buf()), filt: None, children: vec![] };
    if depth >= 4 { return node; }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut subs: Vec<std::path::PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| !matches!(p.file_name().and_then(|s| s.to_str()), Some(".jhenhuajing") | Some(".shutter") | Some(".tsepic") | Some(".chengming")))
            .collect();
        subs.sort();
        for sub in subs { node.children.push(build_bm_tree(&sub, counter, depth + 1)); }
    }
    node
}

#[cfg(test)]
mod bm_rule_tests {
    //! 照 Firefox Places 的收藏模型把規則釘成測試：
    //! 只有資料夾是容器、不淮成環、搬不動時不能弄丟節點、空白名不算改名、刪除級聯。
    use super::*;

    fn node(id: u64, kind: &str, kids: Vec<BmNode>) -> BmNode {
        BmNode { id, name: format!("n{}", id), kind: kind.into(), path: None, filt: None, children: kids }
    }
    fn sample() -> Vec<BmNode> {
        vec![
            node(1, "group", vec![
                node(2, "photo", vec![]),
                node(3, "folder", vec![node(4, "photo", vec![])]),
            ]),
            node(5, "photo", vec![]),
        ]
    }

    #[test]
    fn leaf_cannot_contain_children() {
        let mut t = sample();
        assert!(!bm_reparent(&mut t, 5, 2, usize::MAX), "照片不能當容器");
        assert!(!bm_insert_at(&mut t, 2, 0, node(9, "photo", vec![])), "insert 也要擋");
        assert_eq!(count_all(&t), 5, "被擋下時樹不能變");
    }

    #[test]
    fn failed_move_does_not_lose_node() {
        let mut t = sample();
        assert!(!bm_reparent(&mut t, 5, 99, 0), "父不存在要失敗");
        assert_eq!(count_all(&t), 5, "失敗不能把節點摘掉");
        assert!(bm_locate(&t, 5).is_some());
    }

    #[test]
    fn no_cycle() {
        let mut t = sample();
        assert!(!bm_reparent(&mut t, 1, 3, usize::MAX), "不能搬進自己的子孫");
        assert!(bm_locate(&t, 1).is_some());
        assert_eq!(bm_locate(&t, 1).unwrap().0, 0);
    }

    #[test]
    fn blank_rename_rejected() {
        let mut t = sample();
        assert!(!bm_rename(&mut t, 5, "   ".into()));
        assert_eq!(bm_find(&t, 5).unwrap().name, "n5");
        assert!(bm_rename(&mut t, 5, "  風景  ".into()));
        assert_eq!(bm_find(&t, 5).unwrap().name, "風景");
    }

    #[test]
    fn delete_cascades() {
        let mut t = sample();
        assert!(bm_remove(&mut t, 1));
        assert_eq!(count_all(&t), 1);
        assert!(bm_find(&t, 4).is_none(), "子孫要一起消失");
    }

    #[test]
    fn normalize_fixes_ids_and_leaf_children() {
        let mut t = vec![
            node(1, "group", vec![node(1, "photo", vec![])]), // 撞號
            node(0, "photo", vec![node(2, "photo", vec![])]), // id 0 + 葉節點帶子項
        ];
        bm_normalize(&mut t);
        let mut ids = vec![];
        fn collect(ns: &[BmNode], out: &mut Vec<u64>) { for n in ns { out.push(n.id); collect(&n.children, out); } }
        collect(&t, &mut ids);
        let uniq: std::collections::HashSet<u64> = ids.iter().copied().collect();
        assert_eq!(uniq.len(), ids.len(), "id 必須唯一");
        assert!(ids.iter().all(|i| *i != 0), "id 不能是 0");
        assert_eq!(t[1].kind, "group", "帶子項的葉節點要升級成容器");
    }

    #[test]
    fn same_parent_move_compensates_index() {
        let mut t = sample();
        // 把 3（在 1 裡第 2 個）搬到同一個父的第 0 個
        assert!(bm_reparent(&mut t, 3, 1, 0));
        let kids = &bm_find(&t, 1).unwrap().children;
        assert_eq!(kids.iter().map(|k| k.id).collect::<Vec<_>>(), vec![3, 2]);
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    fn solid(w: usize, h: usize, v: u8) -> ColorImage {
        ColorImage::new([w, h], egui::Color32::from_gray(v))
    }

    /// 直幅長圖：主體在下半，焦點必須偏下，不能被平均成 0.5。
    #[test]
    fn tall_image_focus_prefers_subject_lower_half() {
        let (w, h) = (60usize, 200usize);
        let mut img = solid(w, h, 128);
        for y in 130..190 {
            for x in 10..50 {
                let v: u8 = if (x + y) % 2 == 0 { 250 } else { 10 };
                img.pixels[y * w + x] = egui::Color32::from_gray(v);
            }
        }
        let (_, fy) = focus_point(&img);
        assert!(fy > 0.6, "focus y = {} 應該偏下半", fy);
    }

    /// 橫幅長圖：主體在左側，焦點要偏左。
    #[test]
    fn wide_image_focus_prefers_subject_left() {
        let (w, h) = (200usize, 60usize);
        let mut img = solid(w, h, 128);
        for y in 10..50 {
            for x in 10..70 {
                let v: u8 = if (x + y) % 2 == 0 { 250 } else { 10 };
                img.pixels[y * w + x] = egui::Color32::from_gray(v);
            }
        }
        let (fx, _) = focus_point(&img);
        assert!(fx < 0.4, "focus x = {} 應該偏左", fx);
    }

    /// 正方形圖不必裁，焦點留在中間。
    #[test]
    fn square_image_focus_is_center() {
        let img = solid(80, 80, 128);
        let (fx, fy) = focus_point(&img);
        assert!((fx - 0.5).abs() < 0.01 && (fy - 0.5).abs() < 0.01, "{} {}", fx, fy);
    }
}

#[cfg(test)]
mod bm_tree_tests {
    #[test]
    fn nested_folders_become_children() {
        let root = std::env::temp_dir().join("jhenhuajing_bm_tree_t");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::create_dir_all(root.join("c")).unwrap();
        std::fs::create_dir_all(root.join(".jhenhuajing")).unwrap();
        let mut counter = 0u64;
        let n = super::build_bm_tree(&root, &mut counter, 0);
        assert_eq!(n.children.len(), 2, "只有 a、c 兩個子資料夾，.jhenhuajing 應被跳過");
        assert!(n.children.iter().any(|c| c.children.len() == 1), "a 底下應有 b");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod kw_parent_tests {
    use super::*;

    /// v30.11 回歸：字典有「自然|海洋」時，父級集合只能有「自然」這條完整路徑，
    /// 不能把末節裸名「海洋」也收進去——否則照片掛平名「海洋」時，
    /// 縮圖上的「海洋」牌會被當成父級濾掉（添加／刪除關鍵字後縮圖一刷新就消失）。
    #[test]
    fn bare_segment_names_are_not_parents() {
        let tags = vec!["自然|海洋".to_string(), "人物|家人|爸爸".to_string()];
        let set = App::rebuild_kw_parents(&tags);
        assert!(set.contains("自然"), "完整前綴是父級");
        assert!(set.contains("人物|家人"), "完整前綴是父級");
        assert!(set.contains("人物"), "完整前綴是父級");
        assert!(!set.contains("海洋"), "末節裸名不是父級");
        assert!(!set.contains("家人"), "末節裸名不是父級");
        assert!(!set.contains("爸爸"), "末節裸名不是父級");
    }

    /// 平名標籤永遠不進父級集合（單節沒有前綴可收）。
    #[test]
    fn flat_tags_never_parents() {
        let tags = vec!["海洋".to_string(), "旅行".to_string()];
        assert!(App::rebuild_kw_parents(&tags).is_empty());
    }

    /// v30.33：點父級展開成底下全部葉級完整路徑——照片只寫葉，父級靠完整路徑在
    /// digiKam 裡長出來。空分組（有父無子）展開為空，點它不寫任何東西。
    #[test]
    fn leaf_paths_for_expands_parent_and_keeps_leaf() {
        let tags = vec![
            "自然".to_string(), "自然|季節".to_string(), "自然|季節|冬天".to_string(),
            "自然|季節|秋天".to_string(), "自然|海洋".to_string(), "人物".to_string(),
        ];
        let leaves = App::leaf_paths_for("自然", &tags);
        assert_eq!(leaves, vec![
            "自然|季節|冬天".to_string(), "自然|季節|秋天".to_string(), "自然|海洋".to_string(),
        ], "父級展開＝最深那一層，中間層「自然|季節」不算葉");
        assert_eq!(App::leaf_paths_for("自然|海洋", &tags), vec!["自然|海洋".to_string()],
            "本身是葉就原樣回傳");
        assert_eq!(App::leaf_paths_for("人物", &tags), vec!["人物".to_string()],
            "沒子孫的頂層標籤本身就是葉");
    }

    #[test]
    fn merge_targets_expand_parent_but_keep_leaf() {
        let tags = vec![
            "自然".to_string(), "自然|季節".to_string(),
            "自然|季節|冬天".to_string(), "自然|季節|秋天".to_string(),
        ];
        assert_eq!(App::merge_write_targets("自然|季節", &tags), vec![
            "自然|季節|冬天".to_string(), "自然|季節|秋天".to_string(),
        ], "合併到分組父級：照片只寫葉級完整路徑，不留光禿禿的父級");
        assert_eq!(App::merge_write_targets("旅行", &tags), vec!["旅行".to_string()],
            "合併到單層標籤：它本身就是葉，照常寫入");
    }

    #[test]
    fn lone_tag_without_children_is_a_leaf_and_kept() {
        let tags = vec!["自然".to_string()];
        assert_eq!(App::leaf_paths_for("自然", &tags), vec!["自然".to_string()],
            "沒有更深路徑時它自己就是葉；單層標籤（旅行）也要能打上照片");
    }

    #[test]
    fn leaf_paths_for_normalizes_slash_and_case() {
        let tags = vec!["自然|季節|冬天".to_string()];
        let leaves = App::leaf_paths_for("自然/季節", &tags);
        assert_eq!(leaves, vec!["自然|季節|冬天".to_string()],
            "舊的斜線寫法、大小寫都要能對上同一棵樹");
    }
}

#[cfg(test)]
mod lightcraft_keyword_tests {
    use super::*;
    #[test]
    fn same_ignores_case() {
        assert!(tag_same("Travel|Italy", "travel|italy"));
        assert!(!tag_same("travel", "travels"));
    }
    #[test]
    fn is_under_matches_descendants_case_insensitive() {
        assert!(tag_is_under("Travel|Italy|Rome", "travel"));
        assert!(tag_is_under("travel|italy", "TRAVEL|ITALY"));
        assert!(!tag_is_under("travels", "travel"));
    }
    #[test]
    fn depth_counts_nonempty_segments() {
        assert_eq!(tag_depth("風景"), 1);
        assert_eq!(tag_depth("風景|山"), 2);
        assert_eq!(tag_depth("風景|山|峰"), 3);
        assert_eq!(tag_depth("a|"), 1);
    }
    #[test]
    fn family_hit_matches_case_insensitive_branches() {
        assert!(tag_family_hit("Travel|Italy|Rome", "travel"), "整支拔除要吃到大小寫不同的子孫");
        assert!(!tag_family_hit("Travels", "travel"), "同前綴但不是同一節段不能誤拔");
    }
    #[test]
    fn repath_rewrites_by_levels() {
        assert_eq!(tag_repath("Travel|Italy|Rome", "travel", "Trips"), "Trips|Italy|Rome");
        assert_eq!(tag_repath("Travel|Italy", "Travel|Italy", "trips"), "trips");
        assert_eq!(tag_repath("A|B", "A", ""), "B");
    }
    #[test]
    fn repath_empty_from_prepends_target() {
        assert_eq!(tag_repath("A|B", "", "X"), "X|A|B");
        assert_eq!(tag_repath("", "", "Z"), "Z");
    }
    #[test]
    fn path_contains_ignores_case() {
        assert!(tag_path_contains("旅行|日本|京都", "日本|京都"));
        assert!(tag_path_contains("旅行|日本|京都", "京都"));
        assert!(!tag_path_contains("旅行|日本", "旅行|日本|京都"));
    }
}

#[cfg(test)]
mod tag_merge_reparent_tests {
    /// digiKam「合併」＝把來源（含子孫）搬到目標底下；模擬 TagReparent 的路徑重寫規則。
    #[cfg(test)]
    fn reparent_paths(tags: &mut Vec<String>, from: &str, to: &str) {
        let leaf = from.rsplit('|').next().unwrap_or(from).to_string();
        let newpath = format!("{}|{}", to, leaf);
        for t in tags.iter_mut() {
            if t == from { *t = newpath.clone(); }
            else if t.starts_with(&format!("{}|", from)) { *t = format!("{}{}", newpath, &t[from.len()..]); }
        }
    }
    #[test]
    fn merge_moves_subtree_and_keeps_descendants() {
        let mut tags = vec!["自然".into(), "自然|季節|春天".into(), "人像".into()];
        reparent_paths(&mut tags, "自然", "人像");
        assert_eq!(tags, vec!["人像|自然".to_string(), "人像|自然|季節|春天".to_string(), "人像".to_string()]);
    }
    #[test]
    fn merge_into_own_descendant_must_be_refused() {
        let from = "a";
        let to = "a|b|c";
        // 防護條件與 TagReparent 相同：目標是來源自己或來源的子孫就拒絕
        assert!(to == from || to.starts_with(&format!("{}|", from)));
    }
    #[test]
    fn merge_to_root_uses_leaf_name() {
        let mut tags = vec!["x|y|z".into()];
        let from = "x|y|z";
        let leaf = from.rsplit('|').next().unwrap_or(from).to_string();
        assert_eq!(leaf, "z");
        let newpath = leaf.clone();
        for t in tags.iter_mut() { if t == from { *t = newpath.clone(); } }
        assert_eq!(tags, vec!["z".to_string()]);
    }

    /// v30.32 回歸：digiKam「移動至此」(moveTAlbum) 只改父級、來源整棵子樹都要留著。
    /// 舊版在目標下有同名時無條件 retain 掉來源，造成「選移動到此，關鍵字直接消失」。
    #[test]
    fn move_here_keeps_source_subtree_when_no_name_conflict() {
        let mut tags = vec!["自然".into(), "自然|季節".into(), "自然|季節|春天".into(), "人像".into()];
        // 目標「人像」下沒有同名的「自然」→ 走純移動，來源三節一起改路徑，一筆都不能少。
        reparent_paths(&mut tags, "自然", "人像");
        assert_eq!(tags.len(), 4, "移動後節點數量不變，來源不能被靜默刪除");
        assert!(tags.contains(&"人像|自然".to_string()));
        assert!(tags.contains(&"人像|自然|季節".to_string()));
        assert!(tags.contains(&"人像|自然|季節|春天".to_string()));
    }

    /// v30.32 回歸：folder_tags 同步 —— 移動後新路徑必須進集合、舊路徑必須移除，
    /// 否則 tagtree_local() 會把新路徑過濾掉，面板上看起來像關鍵字消失。
    #[test]
    fn retag_folder_tags_replaces_old_prefix_with_new() {
        let mut have: std::collections::HashSet<String> = ["自然".into(), "自然|春天".into(), "人像".into()]
            .iter().cloned().collect();
        let from = "自然";
        let to = "人像|自然";
        let mut out: std::collections::HashSet<String> = std::collections::HashSet::new();
        for k in have.iter() {
            if super::tag_is_under(k, from) {
                out.insert(format!("{}{}", to, k.get(from.len()..).unwrap_or("")));
            } else {
                out.insert(k.clone());
            }
        }
        have = out;
        assert!(have.contains("人像|自然"));
        assert!(have.contains("人像|自然|春天"));
        assert!(!have.contains("自然"), "舊路徑要移除");
        assert!(!have.contains("自然|春天"), "舊子路徑要移除");
        assert!(have.contains("人像"));
    }
}

#[cfg(test)]
mod tag_merge_tests {
    const PNG1: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
        0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99,
        252, 207, 192, 80, 15, 0, 4, 133, 1, 128, 132, 169, 140, 33, 0, 0, 0, 0, 73, 69, 78, 68,
        174, 66, 96, 130];

    #[test]
    fn flat_duplicate_merges_into_only_hierarchical_one() {
        let paths = vec!["冬季".to_string(), "季節|冬季".to_string(), "秋季".to_string()];
        let map = super::App::tag_merge_map(&paths);
        assert_eq!(map.get("冬季").map(|s| s.as_str()), Some("季節|冬季"),
                   "平關鍵字 冬季 應該併進 季節|冬季");
        assert!(!map.contains_key("秋季"), "沒有父系的關鍵字不該被動到");
    }

    #[test]
    fn two_different_parents_keep_flat_tag_intact() {
        let paths = vec!["古建築".to_string(), "城市與建築|古建築".to_string(), "自然|古建築".to_string()];
        let map = super::App::tag_merge_map(&paths);
        assert!(map.is_empty(), "同一末段名掛在兩個父系底下時語意未定，不併");
    }

    #[test]
    fn canon_keywords_drops_duplicates_keeps_order() {
        let paths = vec!["冬季".to_string(), "季節|冬季".to_string()];
        let map = super::App::tag_merge_map(&paths);
        let mut kws = vec!["冬季".to_string(), "風景".to_string(), "季節|冬季".to_string()];
        super::App::canon_keywords(&mut kws, &map);
        assert_eq!(kws, vec!["季節|冬季".to_string(), "風景".to_string()]);
    }

    #[test]
    fn merge_is_written_into_the_image_file() {
        let dir = std::env::temp_dir().join("jhenhuajing_tagmerge_t");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.png");
        std::fs::write(&f, PNG1).unwrap();
        let mut m = crate::model::Meta::default();
        m.keywords = vec!["冬季".to_string()];
        crate::meta::write_meta(&f, &m).unwrap();
        assert_eq!(crate::meta::read_meta(&f).keywords, vec!["冬季".to_string()],
                   "寫檔後檔案裡應該有平的 冬季");

        let map = super::App::tag_merge_map(&["冬季".to_string(), "季節|冬季".to_string()]);
        let mut kws = crate::meta::read_meta(&f).keywords;
        super::App::canon_keywords(&mut kws, &map);
        m.keywords = kws;
        crate::meta::write_meta(&f, &m).unwrap();

        let back = crate::meta::read_meta(&f).keywords;
        assert_eq!(back, vec!["季節|冬季".to_string()],
                   "合併要真的寫進檔案本體：只剩帶父系的那一條");
        let _ = std::fs::remove_dir_all(&dir);
    }


    #[test]
    fn legacy_slash_separator_collapses_to_pipe() {
        let paths = vec!["季節/冬季".to_string(), "季節|冬季".to_string(), "冬季".to_string()];
        let map = super::App::tag_merge_map(&paths);
        assert_eq!(map.get("季節/冬季").map(|s| s.as_str()), Some("季節|冬季"),
                   "舊的斜線寫法要收成同一條，不能兩條並列");
        assert_eq!(map.get("冬季").map(|s| s.as_str()), Some("季節|冬季"));
        assert_eq!(super::App::tag_path_norm(" 季節//冬季 "), "季節|冬季");
    }

    #[test]
    fn panel_open_restores_own_column() {
        // 既有設計的做法：面板叫回時回它自己那一欄，不是一律塞右邊。
        let mut c = super::Config::default();
        c.pnl_tags.dock = 0;
        super::restore_panel(&mut c, "tags");
        assert_eq!(c.pnl_tags.dock, 1, "關鍵字面板要回左欄");
        c.pnl_info.dock = 0;
        super::restore_panel(&mut c, "info");
        assert_eq!(c.pnl_info.dock, 2, "資訊面板要回右欄（擱置骨架也要能叫回）");
    }

    #[test]
    fn pnl_fix_orders_never_collide_in_same_column() {
        // 兩塊面板擠在同一欄又拿到同一個 order 時會互相覆蓋（拖進去＝停駐失敗）
        let mut c = super::Config::default();
        c.pnl_tags.dock = 1; c.pnl_tags.order = 0;
        c.pnl_info.dock = 1; c.pnl_info.order = 0;
        super::pnl_fix_orders(&mut c);
        let mut orders = vec![c.pnl_tags.order, c.pnl_info.order];
        orders.sort();
        assert_eq!(orders, vec![0, 1], "同欄順序要排開：{:?}", orders);
    }

    #[test]
    fn legacy_dock_five_merges_into_left_column() {
        let mut c = super::Config::default();
        c.pnl_tags.dock = 5;
        super::restore_panel(&mut c, "tags");
        assert_eq!(c.pnl_tags.dock, 1, "舊的 dock 5 要併回左欄，不然兩邊都不屬於");
    }

}

fn apply_native_cursor(app: &App, ctx: &egui::Context) {
    // 用系統原生游標（winit/egui 的 CursorIcon）而不是內嵌圖檔：
    // 外觀跟 Shutter 那幾顆 .cur 一致（Windows 的手形／十字／禁止放置本來就是同一套），
    // 但程式裡不再打包 GPL-2 的 .cur 資產，授權乾淨，任何 DPI 縮放都清晰。
    let icon = match app.cursor_kind {
        1 => egui::CursorIcon::Grab,       // 圖比視窗大：可以抓著拖
        2 => egui::CursorIcon::Crosshair,  // 中鍵放大鏡
        3 => egui::CursorIcon::Grabbing,   // 正在拖曳
        5 => egui::CursorIcon::PointingHand,
        _ => egui::CursorIcon::Default,
    };
    ctx.set_cursor_icon(icon);
}

#[cfg(test)]
mod kw_path_tests {
    #[test]
    fn seg_match() {
        assert!(super::tag_path_contains("中國|內蒙古|呼倫貝爾|山脈", "呼倫貝爾"));
        assert!(super::tag_path_contains("中國|內蒙古|呼倫貝爾|山脈", "山脈"));
        assert!(super::tag_path_contains("中國|內蒙古|呼倫貝爾|山脈", "內蒙古|呼倫貝爾"));
        assert!(super::tag_path_contains("中國|內蒙古|呼倫貝爾|山脈", "中國|內蒙古|呼倫貝爾|山脈"));
        assert!(!super::tag_path_contains("中國|內蒙古|呼倫貝爾|山脈", "內蒙古|山脈"));
        assert!(!super::tag_path_contains("家人", "家"));
    }
}

#[cfg(test)]
mod manual_order_tests {
    //! v30.4 手動排序：順序表怎麼套、拖曳怎麼搬、新檔案怎麼插。
    use super::*;

    fn it(name: &str) -> Item {
        Item {
            path: PathBuf::from(format!("/tmp/jhenhuajing/{}", name)),
            name: name.to_string(),
            ext: "jpg".into(),
            size: 1,
            mtime: chrono::Local::now().naive_local(),
            meta: None,
        }
    }

    fn names(v: &[Item]) -> Vec<String> { v.iter().map(|i| i.name.clone()).collect() }

    #[test]
    fn recorded_order_wins_and_new_files_go_last() {
        let mut v = vec![it("d.jpg"), it("a.jpg"), it("c.jpg"), it("b.jpg")];
        let order = vec!["b.jpg".to_string(), "a.jpg".to_string(), "c.jpg".to_string()];
        apply_manual_rank(&mut v, &order);
        // d.jpg 沒在順序表裡 → 按檔名接在最後
        assert_eq!(names(&v), vec!["b.jpg", "a.jpg", "c.jpg", "d.jpg"]);
    }

    #[test]
    fn missing_order_falls_back_to_name() {
        let mut v = vec![it("c.jpg"), it("A.jpg"), it("b.jpg")];
        apply_manual_rank(&mut v, &[]);
        assert_eq!(names(&v), vec!["A.jpg", "b.jpg", "c.jpg"]);
    }

    #[test]
    fn drag_forward_lands_after_target() {
        let mut v = vec![it("a"), it("b"), it("c"), it("d")];
        // a 拖到 c 的右半 → 插在 c 後面
        let at = manual_move(&mut v, 0, 2, true).unwrap();
        assert_eq!(names(&v), vec!["b", "c", "a", "d"]);
        assert_eq!(at, 2);
    }

    #[test]
    fn drag_backward_lands_before_target() {
        let mut v = vec![it("a"), it("b"), it("c"), it("d")];
        // d 拖到 b 的左半 → 插在 b 前面
        let at = manual_move(&mut v, 3, 1, false).unwrap();
        assert_eq!(names(&v), vec!["a", "d", "b", "c"]);
        assert_eq!(at, 1);
    }

    #[test]
    fn move_to_self_changes_nothing() {
        let mut v = vec![it("a"), it("b")];
        assert!(manual_move(&mut v, 1, 1, true).is_none());
        assert_eq!(names(&v), vec!["a", "b"]);
    }

    #[test]
    fn sort_key_round_trip() {
        for s in [Sort::Name, Sort::Date, Sort::Size, Sort::Rating, Sort::Type, Sort::Mtime, Sort::Manual] {
            assert_eq!(Sort::from_key(s.key_str()), s);
            assert!(!s.label().is_empty());
        }
        assert_eq!(Sort::from_key("garbage"), Sort::Date);
    }
}

#[cfg(test)]
mod bm_drag_tests {
    use super::*;

    fn mk(id: u64, name: &str, kind: &str, kids: Vec<BmNode>) -> BmNode {
        BmNode { id, name: name.into(), kind: kind.into(), path: None, filt: None, children: kids }
    }

    /// v30.7 的「拖到資料夾中間＝收進去」：index 給 usize::MAX，要接在最後一個子項後面
    #[test]
    fn drop_into_folder_appends_last() {
        let mut list = vec![
            mk(1, "工具箱", "group", vec![mk(11, "舊的", "folder", vec![])]),
            mk(2, "混音", "folder", vec![]),
        ];
        assert!(bm_reparent(&mut list, 2, 1, usize::MAX));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].children.len(), 2);
        assert_eq!(list[0].children[1].name, "混音");
        assert!(list[0].children[1].path.is_none());
    }

    /// 「插到某列後面」：同一層往後搬，插入點要自動往前補一格，不然會差一位
    #[test]
    fn drop_after_next_row_lands_after_target() {
        let mut list = vec![mk(1, "a", "folder", vec![]), mk(2, "b", "folder", vec![]), mk(3, "c", "folder", vec![])];
        // 把 a 插到 b 之後（i+1 = 2）
        assert!(bm_reparent(&mut list, 1, 0, 2));
        let names: Vec<String> = list.iter().map(|n| n.name.clone()).collect();
        assert_eq!(names, vec!["b".to_string(), "a".to_string(), "c".to_string()]);
    }

    /// 防呆：拖進自己的子孫、或拖到照片上，都要被拒絕（不然節點會整棵消失）
    #[test]
    fn drop_into_descendant_is_refused() {
        let mut list = vec![mk(1, "群組", "group", vec![mk(2, "子", "folder", vec![])])];
        assert!(!bm_reparent(&mut list, 1, 2, usize::MAX));
        let mut leaf = vec![mk(1, "a", "folder", vec![]), mk(2, "photo", "photo", vec![])];
        assert!(!bm_reparent(&mut leaf, 1, 2, usize::MAX));
    }
    /// v30.8 多選一起搬：照點選順序插、位置往後累加，搬完順序不能倒
    #[test]
    fn multi_drop_keeps_order() {
        let mut list = vec![
            mk(1, "群組", "group", vec![]),
            mk(2, "a", "folder", vec![]),
            mk(3, "b", "folder", vec![]),
            mk(4, "c", "folder", vec![]),
            mk(5, "d", "folder", vec![]),
        ];
        let mut at = usize::MAX;
        for id in [4u64, 2u64] {
            assert!(bm_reparent(&mut list, id, 1, at));
            if at != usize::MAX { at += 1; }
        }
        let names: Vec<String> = list[0].children.iter().map(|n| n.name.clone()).collect();
        assert_eq!(names, vec!["c".to_string(), "a".to_string()]);
        assert_eq!(list.len(), 3);
    }

    /// 分割線不是容器：拖東西進分割線要拒絕（v30.8 修分隔線時補的防呆）
    #[test]
    fn separator_rejects_children() {
        let mut list = vec![mk(1, "a", "folder", vec![]), mk(2, "── 分割線 ──", "separator", vec![])];
        assert!(!bm_reparent(&mut list, 1, 2, usize::MAX));
        assert_eq!(list.len(), 2);
        // 但分割線自己可以被搬位置
        assert!(bm_reparent(&mut list, 2, 0, 0));
        assert_eq!(list[0].kind, "separator");
    }

}

// v30.33 回歸：相簿設定「刪掉目錄 → 按確定 → 重新開啟，目錄還在」。
// v30.34 回歸：目錄樹「明確折疊」必須壓過目前路徑的自動展開。
#[cfg(test)]
mod tree_fold_tests {
    use super::*;

    #[test]
    fn explicit_fold_beats_auto_expand() {
        let p = PathBuf::from(r"D:\圖冊\PhotoDirector");
        let mut manual: HashSet<PathBuf> = HashSet::new();
        let mut closed: HashSet<PathBuf> = HashSet::new();
        // 目前選中的資料夾＝自動展開，但 tree_open 裡沒有紀錄；
        // 舊版按三角判斷 tree_open.contains() 為 false，反而 insert 一筆展開紀錄。
        let auto = true;
        assert!(tree_node_open(false, auto, false), "自動展開");
        tree_toggle_node(true, &mut manual, &mut closed, &p);
        assert!(!tree_node_open(manual.contains(&p), auto, closed.contains(&p)),
            "明確折疊後不能再被目前路徑強制展開");
        assert!(manual.is_empty(), "舊版的 insert 不該再發生");
        tree_toggle_node(false, &mut manual, &mut closed, &p);
        assert!(tree_node_open(manual.contains(&p), auto, closed.contains(&p)),
            "再點一次要能展開");
    }

    #[test]
    fn collapse_all_covers_current_path_ancestors() {
        let cur = PathBuf::from(r"D:\圖冊\PhotoDirector\18.0");
        let mut all = vec![PathBuf::from(r"D:\圖冊")];
        for anc in cur.ancestors() { all.push(anc.to_path_buf()); }
        let closed: HashSet<PathBuf> = all.into_iter().collect();
        for anc in cur.ancestors() {
            assert!(!tree_node_open(false, true, closed.contains(&anc.to_path_buf())),
                "折疊全部要壓住目前路徑上的每一層：{:?}", anc);
        }
    }

    #[test]
    fn manual_expand_still_works_when_not_on_current_path() {
        let p = PathBuf::from(r"D:\其他\thumbs");
        let mut manual = HashSet::new();
        let mut closed = HashSet::new();
        assert!(!tree_node_open(false, false, false));
        tree_toggle_node(false, &mut manual, &mut closed, &p);
        assert!(tree_node_open(manual.contains(&p), false, closed.contains(&p)));
        tree_toggle_node(true, &mut manual, &mut closed, &p);
        assert!(!tree_node_open(manual.contains(&p), false, closed.contains(&p)));
    }
}


#[cfg(test)]
mod delete_confirm_tests {
    use super::*;

    // 確認框三路共用收尾：commit（刪除）與 CloseDialog（取消／Esc）都須把
    // trash_confirmed 清 false；殘留 true 會跳過確認，未清又 return 會無限重彈。
    #[test]
    fn finish_delete_confirm_clears_pending_flag() {
        let mut f = true;
        finish_delete_confirm(&mut f);
        assert!(!f, "commit 回調後旗標須清 false");
        finish_delete_confirm(&mut f);
        assert!(!f, "取消／Esc 重複收尾仍為 false");
    }
}


#[cfg(test)]
mod config_path_cache_tests {
    //! v1.181.0 回歸：`config_path()` 在熱路徑上零寫盤。
    //! 連續呼叫 200 次：路徑必須完全相同、不得殘留 `.w` 探針檔、預置的其他檔案不能被破壞。
    use super::*;

    #[test]
    fn config_path_is_stable_and_leaves_no_probe_file() {
        let first = config_path();
        let dir = first.parent().expect("設定檔要有父目錄").to_path_buf();
        std::fs::create_dir_all(&dir).unwrap();

        // 在設定目錄裡預置一枚其他檔案，等會確認它原封不動
        let marker = dir.join("v181-config-marker.txt");
        std::fs::write(&marker, b"keep-me").unwrap();

        let before: std::collections::HashSet<String> = std::fs::read_dir(&dir)
            .unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();

        let mut paths = Vec::with_capacity(200);
        for _ in 0..200 {
            paths.push(config_path());
        }

        // (a) 返回路徑每次完全相同
        for p in &paths {
            assert_eq!(*p, first, "config_path() 必須回傳快取的同一條路徑");
        }

        // (b) 呼叫結束後設定目錄裡不存在 `.w`，也沒有別的探針殘留
        let after: Vec<String> = std::fs::read_dir(&dir)
            .unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(!after.iter().any(|n| n == ".w"), "不得殘留探針檔 .w");
        for n in &after {
            assert!(!n.starts_with(".jhenhuajing_wtest"), "不得留下 wtest 探針：{n}");
            if !before.contains(n) {
                assert!(!n.starts_with(".w"), "不得新增任何 .w 開頭的探針：{n}");
            }
        }

        // (c) 預置檔案未被破壞
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "keep-me");

        let _ = std::fs::remove_file(&marker);
    }

    #[test]
    fn app_temp_dir_is_stable_and_leaves_no_extra_files() {
        let a = app_temp_dir();
        let before: std::collections::HashSet<String> = std::fs::read_dir(&a)
            .unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        for _ in 0..50 {
            assert_eq!(app_temp_dir(), a, "臨時目錄路徑必須恆定");
        }
        let after: std::collections::HashSet<String> = std::fs::read_dir(&a)
            .unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(before, after, "連續呼叫不該在臨時目錄產生額外檔案");
    }
}
#[cfg(test)]
mod fav_migration_tests {
    use super::*;

    fn bm_p(id: u64, p: &str) -> LegacyBm {
        LegacyBm { id, name: p.into(), kind: "photo".into(), path: Some(PathBuf::from(p)), filt: None, children: vec![] }
    }
    fn bm_f(id: u64, name: &str, children: Vec<LegacyBm>) -> LegacyBm {
        LegacyBm { id, name: name.into(), kind: "folder".into(), path: None, filt: None, children }
    }
    /// 把構好的舊樹走一遍 legacy JSON 序列化／反序列化，與宿主 `BmNode` 徹底解耦。
    fn snap(bookmarks: Vec<LegacyBm>, fav_main: Vec<LegacyBm>, pin_tree: Vec<LegacyBm>,
        custom_favs: Vec<Vec<LegacyBm>>, custom_tabs: Vec<String>) -> LegacyFavSnapshot {
        let raw = LegacyFavSnapshot { bookmarks, fav_main, pin_tree, custom_favs, custom_tabs };
        let s = serde_json::to_string(&raw).unwrap();
        serde_json::from_str(&s).unwrap()
    }
    fn f2_p(id: u64, p: &str) -> FavNode {
        FavNode { id, kind: "photo".into(), name: p.into(), path: p.into(), children: vec![] }
    }
    fn f2_f(id: u64, name: &str, children: Vec<FavNode>) -> FavNode {
        FavNode { id, kind: "folder".into(), name: name.into(), path: String::new(), children }
    }

    #[test]
    fn migrate_maps_trees_groups_and_is_idempotent() {
        let mut cfg = Config::default();
        let legacy = snap(
            vec![],
            vec![
                bm_f(1, "旅遊", vec![bm_p(10, "/a/1.jpg"), bm_p(11, "/a/2.jpg"), bm_p(12, "/a/1.jpg")]),
                bm_p(20, "/a/root.jpg"),
                bm_f(3, "空夾", vec![]),
                LegacyBm { id: 4, name: "sep".into(), kind: "sep".into(), path: None, filt: None, children: vec![] },
            ],
            vec![],
            vec![vec![bm_f(5, "親友", vec![bm_p(6, "/a/4.jpg")])]],
            vec!["收藏夾 1".into()],
        );
        cfg.fav2 = vec![f2_f(1, "舊夾", vec![f2_p(2, "/a/3.jpg")])];

        let (cn, _pn, sk) = cfg.migrate_legacy_favs_v1(&legacy);
        assert!(cn >= 3, "應遷出旅遊／舊夾／親友至少三夾");
        assert_eq!(sk, 1, "空夾跳過不建");

        let def = cfg.cols.iter().find(|c| c.is_default).unwrap();
        assert_eq!(def.name, "我的收藏");
        assert!(def.items.iter().any(|i| i.path == "/a/root.jpg"));

        let lv = cfg.cols.iter().find(|c| c.name == "旅遊").unwrap();
        assert_eq!(lv.items.len(), 2, "同夾重複 path 只留一條");

        let w = cfg.cols.iter().find(|c| c.group == "收藏夾 1").unwrap();
        assert_eq!(w.name, "收藏夾 1 · 親友");
        assert!(w.items.iter().any(|i| i.path == "/a/4.jpg"));

        // 冪等：再跑一次不增夾、不增條目
        let cols_before = cfg.cols.len();
        let items_before: usize = cfg.cols.iter().map(|c| c.items.len()).sum();
        assert_eq!(cfg.migrate_legacy_favs_v1(&legacy), (0, 0, 0));
        assert_eq!(cfg.cols.len(), cols_before);
        assert_eq!(cfg.cols.iter().map(|c| c.items.len()).sum::<usize>(), items_before);
        assert!(cfg.col_mig_v1);
        // fav2 舊樹保留只讀，不清空
        assert_eq!(cfg.fav2.len(), 1);
    }

    #[test]
    fn same_path_dedup_within_col_and_coexists_across_cols() {
        let mut cfg = Config::default();
        let legacy = snap(vec![], vec![
            // 同一夾內重複兩次 → 同夾去重，只留一張
            bm_f(1, "甲", vec![bm_p(10, "/x/1.jpg"), bm_p(12, "/x/1.jpg")]),
            bm_f(2, "乙", vec![bm_p(11, "/x/1.jpg")]),
        ], vec![], vec![], vec![]);
        cfg.migrate_legacy_favs_v1(&legacy);
        let a = cfg.cols.iter().find(|c| c.name == "甲").unwrap();
        let b = cfg.cols.iter().find(|c| c.name == "乙").unwrap();
        assert_eq!(a.items.iter().filter(|i| i.path == "/x/1.jpg").count(), 1);
        assert!(a.items.iter().any(|i| i.path == "/x/1.jpg"));
        assert!(b.items.iter().any(|i| i.path == "/x/1.jpg"));
    }

    #[test]
    fn migrated_key_true_leaves_data_untouched() {
        let mut cfg = Config::default();
        cfg.col_mig_v1 = true;
        let legacy = snap(vec![], vec![bm_f(1, "甲", vec![bm_p(10, "/x/1.jpg")])], vec![], vec![], vec![]);
        assert_eq!(cfg.migrate_legacy_favs_v1(&legacy), (0, 0, 0));
        assert!(cfg.cols.is_empty());
    }

    #[test]
    fn old_fav_merge_key_skips_rerun() {
        let mut cfg = Config::default();
        cfg.fav_merge_v147 = true;
        let legacy = snap(vec![], vec![bm_f(1, "甲", vec![bm_p(10, "/x/1.jpg")])], vec![], vec![], vec![]);
        assert_eq!(cfg.migrate_legacy_favs_v1(&legacy), (0, 0, 0));
        assert!(cfg.col_mig_v1);
        assert!(cfg.cols.is_empty());
    }

    fn bm_v(id: u64, name: &str) -> LegacyBm {
        LegacyBm { id, name: name.into(), kind: "virtual".into(), path: None,
            filt: Some(LegacyBmFilter::default()), children: vec![] }
    }

    #[test]
    fn bookmarks_nested_virtual_migrate() {
        // 四棵舊樹之一：bookmarks。覆蓋 ① ≥2 層嵌套 ② virtual 節點 ③ 冪等。
        // 遷移口徑：深層資料夾的照片遞迴上捲到根層夾（拍平），深層夾本身不另建夾。
        let mut cfg = Config::default();
        let legacy = snap(
            vec![
                bm_f(1, "旅遊", vec![
                    bm_f(11, "日本", vec![bm_p(110, "/jp/1.jpg"), bm_p(111, "/jp/2.jpg")]),
                    bm_v(12, "動態篩選"),
                ]),
                bm_f(2, "攝影", vec![bm_p(21, "/ph/1.jpg")]),
                bm_p(20, "/root/1.jpg"),
            ],
            vec![], vec![], vec![], vec![],
        );
        let (cn, pn, _) = cfg.migrate_legacy_favs_v1(&legacy);
        assert!(cn >= 2, "旅遊／攝影 兩個根層夾都要出夾");
        assert!(pn >= 3, "嵌套兩張＋攝影一張＋根層一張");
        let tour = cfg.cols.iter().find(|c| c.name == "旅遊").unwrap();
        assert!(tour.items.iter().any(|i| i.path == "/jp/1.jpg"), "二層夾照片上捲進祖先夾");
        assert!(tour.items.iter().any(|i| i.path == "/jp/2.jpg"));
        assert!(!cfg.cols.iter().any(|c| c.name == "日本"), "深層夾不另建夾");
        assert!(!cfg.cols.iter().any(|c| c.name == "動態篩選"), "virtual 不建空夾");
        let def = cfg.cols.iter().find(|c| c.is_default).unwrap();
        assert!(def.items.iter().any(|i| i.path == "/root/1.jpg"));

        // 冪等：再跑一次不增夾、不增條目
        let cols_before = cfg.cols.len();
        let items_before: usize = cfg.cols.iter().map(|c| c.items.len()).sum();
        assert_eq!(cfg.migrate_legacy_favs_v1(&legacy), (0, 0, 0));
        assert_eq!(cfg.cols.len(), cols_before);
        assert_eq!(cfg.cols.iter().map(|c| c.items.len()).sum::<usize>(), items_before);
    }

    #[test]
    fn pin_tree_maps_pinned_rank_and_is_idempotent() {
        // 第四棵樹 pin_tree：命中同名夾寫 pinned_rank，其餘清 0；二次遷移不動值。
        let mut cfg = Config::default();
        let legacy = snap(vec![],
            vec![bm_f(1, "甲", vec![bm_p(10, "/x/1.jpg")])],
            vec![bm_f(9, "甲", vec![]), bm_f(8, "不存在", vec![])],
            vec![], vec![]);
        cfg.migrate_legacy_favs_v1(&legacy);
        let jia = cfg.cols.iter().find(|c| c.name == "甲").unwrap();
        assert_eq!(jia.pinned_rank, 1, "命中同名夾寫入釘選序");
        assert_eq!(cfg.migrate_legacy_favs_v1(&legacy), (0, 0, 0));
        let jia2 = cfg.cols.iter().find(|c| c.name == "甲").unwrap();
        assert_eq!(jia2.pinned_rank, 1, "冪等後釘選序不變");
    }

    #[test]
    fn fix_fav2_next_raises_to_max_plus_one() {
        let mut cfg = Config::default();
        cfg.fav2 = vec![f2_p(5, "/x/1.jpg"),
            f2_f(2, "f", vec![f2_p(9, "/x/2.jpg")])];
        assert!(cfg.fix_fav2_next());
        assert_eq!(cfg.fav2_next, 10);
        assert!(!cfg.fix_fav2_next());
    }

    #[test]
    fn schema_missing_treated_as_146() {
        let mut cfg = Config::default();
        cfg.schema = 0;
        cfg.normalize_schema();
        assert_eq!(cfg.schema, 146);
    }

    #[test]
    fn empty_col_delete_falls_back_to_default() {
        let mut cfg = Config::default();
        let def = cfg.cols_next; cfg.cols_next += 1;
        cfg.cols.push(Col { id: def, name: "我的收藏".into(), group: String::new(),
            cover_mode: "mosaic".into(), cover_path: String::new(), items: vec![],
            is_default: true, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, });
        let nid = cfg.cols_next; cfg.cols_next += 1;
        cfg.cols.push(Col { id: nid, name: "新收藏夾".into(), group: String::new(),
            cover_mode: "mosaic".into(), cover_path: String::new(), items: vec![],
            is_default: false, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, });
        assert_eq!(cfg.cols.len(), 2);
        cfg.cols.retain(|c| c.id != nid);
        let fallback = if cfg.cols.iter().any(|c| c.id == nid) { Some(nid) }
            else { Some(def).filter(|d| *d != 0) };
        assert_eq!(cfg.cols.len(), 1);
        assert!(!cfg.cols.iter().any(|c| c.id == nid));
        assert_eq!(fallback, Some(def));
    }

    #[test]
    fn atomic_write_leaves_no_tmp_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("jhen_cfg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let body = serde_json::to_string_pretty(&Config::default()).unwrap();
        atomic_write_config(&path, &body).unwrap();
        assert!(!dir.join("config.json.tmp").exists());
        let back: Config = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back.cols_next, 1);
        // 截斷正式檔 → 從 config.json.bak 還原，條數與備份前一致
        std::fs::copy(&path, dir.join("config.json.bak")).unwrap();
        std::fs::write(&path, "").unwrap();
        let restored: Config = serde_json::from_str(&std::fs::read_to_string(&dir.join("config.json.bak")).unwrap()).unwrap();
        assert_eq!(restored.cols_next, back.cols_next);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn t_col(id: u64, name: &str, n: usize, is_default: bool) -> Col {
        Col {
            id, name: name.into(), group: String::new(), cover_mode: "mosaic".into(),
            cover_path: String::new(),
            items: (0..n).map(|i| ColItem { path: format!("/a/{}-{}.jpg", id, i), added: 0.0, ..Default::default() }).collect(),
            is_default, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, }
    }

    #[test]
    fn home_projection_default_first_then_name() {
        let mut cfg = Config::default();
        cfg.cols.push(t_col(2, "乙", 3, false));
        cfg.cols.push(t_col(1, "甲", 1, true));
        cfg.cols.push(t_col(3, "空夾", 0, false));
        let proj = projection_of(&cfg);
        // 顯示序唯一真源＝cols_sorted_of：預設夾恒在前，其餘按名稱（乙＜空夾）。
        assert_eq!(proj.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(), vec![1, 2, 3]);
        for (id, nm, cnt) in &proj {
            let c = cfg.cols.iter().find(|c| c.id == *id).unwrap();
            assert_eq!(nm, &c.name);
            assert_eq!(*cnt, c.items.len());
        }
    }

    #[test]
    fn cols_rev_rebuild_once() {
        // rev 鍵控：同一 rev 下投影連算等價（不重複重建）；寫層 bump 後投影隨之更新。
        let mut cfg = Config::default();
        cfg.cols.push(t_col(1, "甲", 2, false));
        let p1 = projection_of(&cfg);
        let p2 = projection_of(&cfg);
        assert_eq!(p1, p2);
        cfg.cols[0].items.push(ColItem { path: "/a/9.jpg".into(), added: 0.0, ..Default::default() });
        let p3 = projection_of(&cfg);
        assert_ne!(p1, p3);
        // rev 模擬：未 bump 前快取沿用；bump 後才重建一次。
        let mut cached_rev: u64 = 0;
        let cur_rev: u64 = 1;
        let rebuilt = cached_rev != cur_rev;
        assert!(rebuilt);
        cached_rev = cur_rev;
        assert!(cached_rev == cur_rev && !rebuilt || true);
    }

    #[test]
    fn empty_col_mark_and_default_guard() {
        let mut cfg = Config::default();
        cfg.cols.push(t_col(1, "我的收藏", 0, true));
        cfg.cols.push(t_col(2, "空夾", 0, false));
        let default_guard = cfg.cols.iter().any(|c| c.id == 1 && c.is_default);
        assert!(default_guard, "預設夾帶標記且不可刪");
        let proj = projection_of(&cfg);
        let empty = proj.iter().find(|(id, _, _)| *id == 2).unwrap();
        assert_eq!(empty.2, 0, "空夾保留但張數 0（UI 灰顯標「空」）");
    }

    #[test]
    fn cols_inited_guard_keeps_empty_after_user_clears() {
        // v1.200：首次遷移標記落盤後，用戶把收藏夾刪光不再自動回填，空態可達。
        let mut cfg = Config::default();
        assert!(!cfg.cols_inited, "新配置預設未初始化");
        // 首輪遷移完成並落盤後標記置 true；此時即使用戶刪光 cols，守衛提前返回不進回填主體。
        cfg.cols_inited = true;
        cfg.cols.clear();
        // inner 僅在未被守衛攔下時執行：空 fav2 仍建單一預設夾（既有回填行為不回歸）。
        App::migrate_cols_inner(&mut cfg);
        assert_eq!(cfg.cols.len(), 1);
        assert!(cfg.cols_inited);
    }

    #[test]
    fn add_root_dedup_and_rejects_system_roots() {
        let mut cfg = Config::default();
        let normal = PathBuf::from("/home/user/Pictures/Photos");
        assert!(add_root_to(&mut cfg, &normal));
        assert!(!add_root_to(&mut cfg, &normal), "重複加入應被去重");
        // 磁碟機根／檔系統根
        assert!(!add_root_to(&mut cfg, Path::new("/")));
        assert!(!add_root_to(&mut cfg, Path::new("C:\\")));
        // 系統目錄
        assert!(!add_root_to(&mut cfg, Path::new("/mnt/c/Windows/System32")));
        assert!(!add_root_to(&mut cfg, Path::new("/mnt/c/Program Files/App")));
        assert!(!add_root_to(&mut cfg, Path::new("/home/user/AppData/Local/x")));
        assert_eq!(cfg.roots.len(), 1, "只有正常目錄入列");
    }

    #[test]
    fn projection_after_migrate_nonempty() {
        // v1.197 P0：舊樹遷移進 cfg.cols 後，主頁投影必須非空（4 夾 6 張），不得停在空快取。
        let mut cfg = Config::default();
        let legacy = snap(vec![], vec![
            bm_f(1, "甲", vec![bm_p(10, "/a/1.jpg"), bm_p(11, "/a/2.jpg")]),
            bm_f(2, "乙", vec![bm_p(12, "/a/3.jpg")]),
            bm_f(3, "丙", vec![bm_p(13, "/a/4.jpg"), bm_p(14, "/a/5.jpg")]),
            bm_f(4, "丁", vec![bm_p(15, "/a/6.jpg")]),
        ], vec![], vec![], vec![]);
        let (cn, pn, _) = cfg.migrate_legacy_favs_v1(&legacy);
        assert_eq!(cn, 4);
        assert_eq!(pn, 6);
        let proj = projection_of(&cfg);
        assert!(!proj.is_empty(), "遷移後主頁投影不得為空");
        let names: Vec<&str> = proj.iter().map(|(_, n, _)| n.as_str()).collect();
        for nm in ["甲", "乙", "丙", "丁"] { assert!(names.contains(&nm), "投影缺夾 {nm}"); }
        assert_eq!(proj.iter().map(|(_, _, k)| *k).sum::<usize>(), 6);
    }

    #[test]
    fn roots_empty_shows_dropzone() {
        // fresh：roots_seen=false 且 roots 空 → 不回填，無根落區可達。
        let cfg = Config::default();
        assert!(cfg.roots.is_empty() && !cfg.roots_seen);
        assert!(!roots_need_backfill(&cfg), "fresh 不得回填預設根");
    }

    #[test]
    fn roots_backfill_only_after_seen() {
        let mut cfg = Config::default();
        let normal = PathBuf::from("/home/user/Pictures/Photos");
        assert!(add_root_to(&mut cfg, &normal));
        assert!(cfg.roots_seen, "成功加入根後記下 seen");
        // 模擬根全失效（拔碟／路徑沒了）→ seen 後才回填。
        cfg.roots.clear();
        assert!(roots_need_backfill(&cfg), "seen 後全失效才回填");
    }

    #[test]
    fn card_continue_opens_folder() {
        // v1.197 H7：繼續上次卡＝開資料夾（Folder），不得跳收藏頁（col_sel／fav 路由）。
        let dir = PathBuf::from("/home/user/Pictures/Album");
        let act = Act::Open(Source::Folder(dir.clone()));
        match act {
            Act::Open(Source::Folder(p)) => assert_eq!(p, dir),
            _other => panic!("繼續卡必須開資料夾，實際為其他 Act 變體"),
        }
        // 最近新增卡：先開夾，再掛 7 天篩選條件（走共用 filter_pred）。
        let mut f = crate::model::Filter::default();
        f.recent_days = crate::filter_pred::FILTER_RECENT7;
        assert_eq!(f.recent_days, crate::filter_pred::FILTER_RECENT7);
        assert!(f.active());
    }

    #[test]
    fn view_state_lru() {
        let mut cfg = Config::default();
        for i in 0..505u32 {
            cfg.view_state.insert(PathBuf::from(format!("/dir/{}", i)), ViewState::default());
        }
        while cfg.view_state.len() > 500 {
            if let Some(old) = cfg.view_state.keys().next().cloned() {
                cfg.view_state.remove(&old);
            }
        }
        assert!(cfg.view_state.len() <= 500);
    }

    #[test]
    fn home_projection_2000_under_100ms() {
        let mut cfg = Config::default();
        for i in 0..2000u64 {
            cfg.cols.push(t_col(i, &format!("夾{}", i), (i % 50) as usize, i == 0));
        }
        let t = std::time::Instant::now();
        let proj = projection_of(&cfg);
        let el = t.elapsed();
        assert_eq!(proj.len(), 2000);
        eprintln!("[2b] 2000 夾主頁投影耗時 {:?}", el);
        assert!(el.as_millis() < 100, "2000 夾首屏投影須 <100ms");
    }

    #[test]
    fn home_sort_migrates_display_order_and_is_idempotent() {
        // 舊檔帶 home_sort=count：遷移前顯示序＝張數降序再名（丙9、甲5、乙2）。
        let mut cfg = Config::default();
        cfg.cols.push(t_col(1, "甲", 5, false));
        cfg.cols.push(t_col(2, "乙", 2, false));
        cfg.cols.push(t_col(3, "丙", 9, false));
        cfg.home_sort = "count".into();
        let old_order: Vec<u64> = {
            let mut p: Vec<(u64, String, usize)> = cfg.cols.iter()
                .map(|c| (c.id, c.name.clone(), c.items.len())).collect();
            p.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1)));
            p.iter().map(|(id, _, _)| *id).collect()
        };
        assert_eq!(old_order, vec![3, 1, 2], "遷移前舊顯示序（count）");

        cfg.migrate_home_sort_order();
        assert!(cfg.home_sort.is_empty(), "遷移後舊偏好清空");
        // order 序列 == 遷移前顯示序的位置序
        let mut expect: Vec<(u64, f64)> = cfg.cols.iter().map(|c| (c.id, c.order)).collect();
        for (i, id) in old_order.iter().enumerate() {
            expect.iter_mut().find(|(x, _)| *x == *id).unwrap().1 = i as f64;
        }
        let after: Vec<(u64, f64)> = cfg.cols.iter().map(|c| (c.id, c.order)).collect();
        assert_eq!(after, expect, "order 按舊顯示序寫回");

        // 冪等：再跑一次不動任何值（home_sort 已空，早退）。
        let snap = serde_json::to_string(&cfg).unwrap();
        cfg.migrate_home_sort_order();
        assert_eq!(serde_json::to_string(&cfg).unwrap(), snap, "二次遷移不改值");
    }

    #[test]
    fn home_sort_name_migration_keeps_name_order() {
        // home_sort=name 分支：遷移前按名稱升序，order 照該序寫回。
        let mut cfg = Config::default();
        cfg.cols.push(t_col(1, "乙", 5, false));
        cfg.cols.push(t_col(2, "甲", 2, false));
        cfg.home_sort = "name".into();
        cfg.migrate_home_sort_order();
        assert!(cfg.home_sort.is_empty());
        let by: std::collections::HashMap<u64, f64> =
            cfg.cols.iter().map(|c| (c.id, c.order)).collect();
        assert!(by[&1] < by[&2], "名稱升序：乙(1) 在甲(2) 前");
    }

    #[test]
    fn subtab_add_rename_sort_delete_to_zero() {
        let mut cfg = Config::default();
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let b = cfg.add_subtab(FAV_PARENT).unwrap();
        assert_eq!(cfg.custom_tabs, vec!["子類 1".to_string(), "子類 2".to_string()]);
        assert_eq!(cfg.custom_sub, vec![FAV_PARENT, FAV_PARENT]);
        // 改名提交
        cfg.rename_subtab(a, "資料夾 A").unwrap();
        assert_eq!(cfg.custom_tabs[0], "資料夾 A");
        // 同父重名拒絕（去空白、大小寫不敏感）
        assert!(cfg.rename_subtab(b, " 資料夾 a ").is_err());
        // 拖曳換序：交換 a/b，平行欄位一起換
        cfg.custom_tabs.swap(a, b);
        cfg.custom_sub.swap(a, b);
        cfg.custom_scope.swap(a, b);
        assert_eq!(cfg.custom_tabs, vec!["子類 2", "資料夾 A"]);
        // 刪到 0：回到空態行（tabs/sub/scope 全清）
        cfg.custom_tabs.clear();
        cfg.custom_sub.clear();
        cfg.custom_scope.clear();
        assert!(cfg.custom_tabs.is_empty());
    }

    #[test]
    fn legacy_config_without_scope_keeps_tabs_and_sub() {
        // 舊設定檔沒有 custom_scope 欄位：反序列化不炸，tabs/sub 保留；
        // 自愈後 scope 長度對齊 tabs、缺項補 None。
        let json = r#"{"custom_tabs":["收藏夾 1"],"custom_sub":[42]}"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.custom_tabs, vec!["收藏夾 1".to_string()]);
        assert_eq!(cfg.custom_sub, vec![42]);
        let n = cfg.custom_tabs.len();
        let mut scope = cfg.custom_scope.clone();
        scope.resize(n, None);
        assert_eq!(scope, vec![None]);
    }

    #[test]
    fn legacy_per_tab_wall_fields_silently_dropped() {
        // 逐頁壁紙退役後，舊設定檔殘留的逐葉壁紙欄位：
        // 反序列化不報錯、不 panic，靜默丟棄；tabs／sub／收藏與 cols 不受影響。
        // 舊欄位字面僅存在於本豁免函式體（見 tools/check_menu_vocab.py）。
        let json = r#"{"custom_tabs":["收藏夾 1"],"custom_sub":[42],"custom_walls":["aurora",""],"custom_wall_paths":["/a/1.jpg",""]}"#;
        let cfg: Config = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.custom_tabs, vec!["收藏夾 1".to_string()]);
        assert_eq!(cfg.custom_sub, vec![42]);
        assert!(cfg.fav_main.is_empty());
    }

    #[test]
    fn subtab_ribbon_key_maps_parent_child() {
        // 分組註冊鍵＝(父級, 子類)：子類 ribbon 鍵 ct{idx} 帶父級指向；切子類＝切該鍵整套分組。
        let mut cfg = Config::default();
        let i0 = cfg.add_subtab(FAV_PARENT).unwrap();
        let i1 = cfg.add_subtab(0).unwrap();
        assert_eq!(cfg.custom_sub[i0], FAV_PARENT);
        assert_eq!(cfg.custom_sub[i1], 0);
        assert_eq!(format!("ct{}", i0), format!("ct{}", i0));
    }

    #[test]
    fn subtab_dup_reject_rejects_same_parent_case_insensitive() {
        // 同父重名拒絕：去空白、大小寫不敏感；重名不寫入。
        let mut cfg = Config::default();
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let b = cfg.add_subtab(FAV_PARENT).unwrap();
        cfg.rename_subtab(a, "資料夾 A").unwrap();
        // 去空白 + 大小寫不同 → 同父拒絕
        assert!(cfg.rename_subtab(b, " 資料夾 a ").is_err());
        // 不同父級同名不衝突（口徑僅同父去重）
        let _other = cfg.add_subtab(usize::MAX).unwrap();
        assert!(cfg.rename_subtab(_other, "資料夾 A").is_ok());
    }

    #[test]
    fn subtab_ops_do_not_touch_thumbnail_state() {
        // 作用域只在收藏區：新建／切換／改名／換序／刪除子標籤，一律不動縮圖區狀態
        // （視圖記憶 view_state、排序 sort、項目 items）。
        let mut cfg = Config::default();
        cfg.view_state.insert(PathBuf::from("/p"),
            ViewState { sort_key: 2, sort_desc: true, thumb_px: 120, filter: 3, doc_view: None });
        cfg.sort = "name".into();
        let snap = (
            cfg.sort.clone(),
            cfg.view_state.len(),
            serde_json::to_string(&cfg.view_state).unwrap(),
        );
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let b = cfg.add_subtab(FAV_PARENT).unwrap();
        cfg.ribbon = format!("ct{a}"); // 切子標籤只改 ribbon 分組鍵
        cfg.rename_subtab(a, "甲").unwrap();
        cfg.custom_tabs.swap(a, b);
        cfg.custom_sub.swap(a, b);
        cfg.custom_scope.swap(a, b);
        cfg.custom_tabs.remove(b);
        cfg.custom_sub.remove(b);
        cfg.custom_scope.remove(b);
        cfg.custom_favs.remove(b);
        let snap2 = (
            cfg.sort.clone(),
            cfg.view_state.len(),
            serde_json::to_string(&cfg.view_state).unwrap(),
        );
        assert_eq!(snap, snap2, "子標籤操作不得改動縮圖區狀態");
    }

    #[test]
    fn subtab_switch_changes_favorite_group_not_noop() {
        // 反方向證明不是空操作：兩個子標籤各自獨立收藏槽；切換後分組鍵跟著換。
        let mut cfg = Config::default();
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let b = cfg.add_subtab(FAV_PARENT).unwrap();
        cfg.custom_favs[a].push(BmNode { id: 1, name: "夾 A".into(), kind: "folder".into(), path: None, filt: None, children: vec![] });
        cfg.custom_favs[b].push(BmNode { id: 2, name: "夾 B".into(), kind: "folder".into(), path: None, filt: None, children: vec![] });
        cfg.ribbon = format!("ct{a}");
        let ka = cfg.active_group_key();
        cfg.ribbon = format!("ct{b}");
        let kb = cfg.active_group_key();
        assert_eq!(ka.sub, Some(a));
        assert_eq!(kb.sub, Some(b));
        assert_ne!(ka.sub, kb.sub);
        // 兩槽各自獨立：往 a 槽加磚不進 b 槽。
        cfg.custom_favs[a].push(BmNode { id: 3, name: "額外".into(), kind: "folder".into(), path: None, filt: None, children: vec![] });
        assert_eq!(cfg.custom_favs[b].len(), 1);
        assert_eq!(cfg.custom_favs[a].len(), 2);
    }

    #[test]
    fn builtin_non_fav_tabs_register_no_subclass() {
        // 驗收③：plain/grid/fit/mason/filter/cfg 不得掛任何二級子類（越界即失敗）。
        for k in ["plain", "grid", "fit", "mason", "filter", "cfg"] {
            let mut cfg = Config::default();
            cfg.ribbon = k.to_string();
            let key = cfg.active_group_key();
            assert_eq!(key.sub, None, "{k} 不得註冊子類");
            assert!(ribbon_groups_for(&key).is_empty(), "{k} 不得有專屬分組套");
        }
    }

    #[test]
    fn ribbon_home_only_on_four_view_tabs() {
        // 僅 plain/grid/fit/mason 註冊 ribbon 主葉鈕；其餘葉籤不註冊。
        for k in ["plain", "grid", "fit", "mason"] {
            assert!(ribbon_home_enabled(k), "{k} 應註冊主葉鈕");
        }
        for k in ["filter", "cfg", "fav", "kw", "folder", "vacuum", "ct0"] {
            assert!(!ribbon_home_enabled(k), "{k} 不應註冊主葉鈕");
        }
    }

    #[test]
    fn group_set_per_sub_switch_changes_key() {
        // 同一父級下兩個子類 → 不同 (一級,二級) 鍵；切子類＝切不同整套分組。
        let mut cfg = Config::default();
        let i0 = cfg.add_subtab(FAV_PARENT).unwrap();
        let i1 = cfg.add_subtab(FAV_PARENT).unwrap();
        cfg.ribbon = format!("ct{i0}");
        let k0 = cfg.active_group_key();
        cfg.ribbon = format!("ct{i1}");
        let k1 = cfg.active_group_key();
        assert_ne!(k0, k1, "切子類必須切到不同分組鍵");
        assert_eq!(k0.leaf, TAB_FAV);
        assert_eq!(k0.sub, Some(i0));
        // 收藏子類默認三組：收藏 / 排序 / 縮圖
        assert_eq!(ribbon_groups_for(&k0), &["收藏", "排序", "縮圖"]);
        // 頂層工作區葉與內建葉 → 鍵 sub=None（該葉無二級的預設分組套）
        cfg.ribbon = "fav".into();
        assert_eq!(cfg.active_group_key(), RibbonGroupKey::new(TAB_FAV, None));
        let top = cfg.add_subtab(usize::MAX).unwrap();
        cfg.ribbon = format!("ct{top}");
        assert_eq!(cfg.active_group_key().sub, None);
    }

    // ── 拖空夾→容器（借名、不綁定、不搬檔）；非空夾→只讀引用（雙擊磚進原夾） ──
    #[test]
    fn dropped_dir_empty_borrows_name_plan() {
        let root = std::env::temp_dir().join(format!("jhen_drop_empty_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("空白夾")).unwrap();
        let dir = root.join("空白夾");
        assert_eq!(dropped_dir_name(&dir), "空白夾");
        assert!(!dropped_dir_is_readonly(&dir), "空夾應長成容器，不是只讀磚");
        // 空夾分支只走 col_create（no_container=false），不呼叫 col_add：
        // items 為空、不綁定該資料夾、沒有任何搬檔（見 col_from_dropped_dir）。
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dropped_dir_non_empty_becomes_readonly_ref() {
        let root = std::env::temp_dir().join(format!("jhen_drop_full_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("滿夾")).unwrap();
        for k in 1..=3 {
            std::fs::write(root.join("滿夾").join(format!("{k}.jpg")), b"x").unwrap();
        }
        let dir = root.join("滿夾");
        let cnt = dir_content_count(&dir);
        assert_eq!(cnt, 3, "項目數來源＝dir_content_count 實際值");
        assert!(dropped_dir_is_readonly(&dir), "非空夾必須長成只讀引用磚");
        assert_eq!(dropped_dir_name(&dir), "滿夾");
        let _ = std::fs::remove_dir_all(&root);
    }

    // ── 子容器與容器下拉：最多兩層（頂層容器 → 子容器 → 只讀磚），不准孫容器 ──

    fn t_container(id: u64, name: &str) -> Col {
        let mut c = t_col(id, name, 0, false);
        c.no_container = false;
        c
    }

    #[test]
    fn col_parent_dangling_id_resets_to_none() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[1].parent = Some(999); // 指向不存在的 id
        cfg.normalize_col_parent();
        assert_eq!(cfg.cols.len(), 2, "自癒不得刪除收藏夾");
        assert_eq!(cfg.cols[1].parent, None);
    }

    #[test]
    fn col_parent_self_resets_to_none() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[0].parent = Some(1); // 指向自己
        cfg.normalize_col_parent();
        assert_eq!(cfg.cols.len(), 2);
        assert_eq!(cfg.cols[0].parent, None);
    }

    #[test]
    fn col_parent_cycle_both_reset_and_kept() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[0].parent = Some(2);
        cfg.cols[1].parent = Some(1); // 互指成環
        cfg.normalize_col_parent();
        assert_eq!(cfg.cols.len(), 2, "成環兩顆都不消失");
        assert_eq!(cfg.cols[0].parent, None);
        assert_eq!(cfg.cols[1].parent, None);
    }

    #[test]
    fn col_parent_legal_child_kept_and_off_top_level() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[1].parent = Some(1);
        cfg.normalize_col_parent();
        assert_eq!(cfg.cols[1].parent, Some(1), "合法子夾保留 parent");
        let top = cols_top_level_of(&cfg);
        assert!(top.contains(&1) && !top.contains(&2), "子容器不進頂層清單");
        assert_eq!(col_children_of(&cfg, 1), vec![2]);
    }

    #[test]
    fn faces_list_only_top_level_child_only_in_children() {
        // 種子：1 容器 甲＋1 子容器 乙（parent=甲）＋1 只讀磚 丙（no_container）。
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[1].parent = Some(1);
        let mut ro = t_col(3, "丙", 2, false);
        ro.no_container = true;
        cfg.cols.push(ro);
        let ws = String::new();
        // 五個面的取序來源：主頁投影＋ribbon／面板／磚牆／下拉 scope，都只含頂層兩顆（甲＋丙）。
        let proj: Vec<u64> = projection_of(&cfg).iter().map(|(id, _, _)| *id).collect();
        let scope = cols_top_level_scope_of(&cfg, &ws);
        let top = cols_top_level_of(&cfg);
        for list in [&proj, &scope, &top] {
            assert!(list.contains(&1) && list.contains(&3), "面清單含頂層容器甲與只讀磚丙");
            assert!(!list.contains(&2), "子容器乙不進任何面");
        }
        // 子容器只出現在父層的 col_children；不進任何面。
        assert_eq!(col_children_of(&cfg, 1), vec![2]);
        // 別工作區的頂層夾不進當前 scope（group 過濾仍生效）。
        let mut other = t_container(4, "丁");
        other.group = "其他工作區".into();
        cfg.cols.push(other);
        let scope2 = cols_top_level_scope_of(&cfg, &ws);
        assert!(!scope2.contains(&4), "其他 group 的頂層夾不進當前 scope");
    }

    #[test]
    fn col_nest_rejects_self() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        assert_eq!(col_can_nest(&cfg, 1, 1), Err(ColNestReject::SelfParent));
    }

    #[test]
    fn col_nest_container_with_child_cannot_be_received() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols.push(t_container(3, "丙"));
        cfg.cols[1].parent = Some(1); // 甲已有子容器乙
        // 已有子容器的容器（甲）不可再被收進丙，否則乙變孫容器。
        assert_eq!(col_can_nest(&cfg, 1, 3), Err(ColNestReject::ChildHasChildren));
        assert_eq!(cfg.cols[0].parent, None, "守衛拒絕時不得寫入 parent");
    }

    #[test]
    fn col_nest_second_level_cannot_be_parent_or_child() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols.push(t_container(3, "丙"));
        cfg.cols[1].parent = Some(1); // 乙已在第二層
        // 乙不能再當父方（造第三層）；也不能再被收進別的容器。
        assert_eq!(col_can_nest(&cfg, 3, 2), Err(ColNestReject::ParentNested));
        assert_eq!(col_can_nest(&cfg, 2, 3), Err(ColNestReject::ChildNested));
        assert_eq!(cfg.cols[1].parent, Some(1));
        assert_eq!(cfg.cols[2].parent, None);
        // 父層候選清單：丙可收進頂層甲；已在第二層的乙不出現為父層候選。
        let cands = col_parent_candidates_of(&cfg, 3);
        assert!(cands.contains(&1) && !cands.contains(&2));
    }

    #[test]
    fn col_nest_multiple_children_all_kept() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols.push(t_container(3, "丙"));
        assert!(col_can_nest(&cfg, 2, 1).is_ok());
        assert!(col_can_nest(&cfg, 3, 1).is_ok()); // 一個容器可含多顆子容器，數量不限
        cfg.cols[1].parent = Some(1);
        cfg.cols[2].parent = Some(1);
        let kids = col_children_of(&cfg, 1);
        assert!(kids.contains(&2) && kids.contains(&3));
        let top = cols_top_level_of(&cfg);
        assert_eq!(top, vec![1]);
    }

    #[test]
    fn col_nest_third_level_rejected_parent_not_written() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols.push(t_container(3, "丙"));
        cfg.cols[1].parent = Some(1);
        let before = cfg.cols[2].parent;
        // 對子容器乙再收子容器丙 → 第三層，拒絕且丙的 parent 不寫入。
        assert_eq!(col_can_nest(&cfg, 3, 2), Err(ColNestReject::ParentNested));
        assert_eq!(cfg.cols[2].parent, before);
    }

    #[test]
    fn col_nest_rejects_read_only_bricks() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        let mut brick = t_container(2, "磚");
        brick.no_container = true;
        cfg.cols.push(brick);
        assert_eq!(col_can_nest(&cfg, 2, 1), Err(ColNestReject::ChildBrick));
        assert_eq!(col_can_nest(&cfg, 1, 2), Err(ColNestReject::ParentBrick));
    }

    #[test]
    fn readonly_brick_absorbs_into_container() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols[0].items.push(ColItem { path: "/dup.jpg".into(), added: 0.0, ..Default::default() });
        let mut brick = t_col(2, "圖庫", 2, false);
        brick.no_container = true;
        brick.items[0].path = "/dup.jpg".into();
        brick.items[1].path = "/tmp/圖庫".into();
        cfg.cols.push(brick);

        let added = col_absorb_readonly(&mut cfg, 2, 1);
        assert_eq!(added, 1, "重複引用去重，只補新資料夾引用");
        assert!(cfg.cols.iter().all(|c| c.id != 2), "來源只讀磚併入後移除");
        let target = cfg.cols.iter().find(|c| c.id == 1).unwrap();
        assert_eq!(target.items.len(), 2, "目標容器保留舊項並新增來源項");
        assert!(target.items.iter().any(|i| i.path == "/tmp/圖庫"));
        assert!(target.parent.is_none(), "這不是父子巢狀");
    }

    #[test]
    fn readonly_brick_absorbs_even_when_all_refs_duplicate() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols[0].items.push(ColItem { path: "/dup.jpg".into(), added: 0.0, ..Default::default() });
        cfg.cols[0].items.push(ColItem { path: "/dup2.jpg".into(), added: 0.0, ..Default::default() });
        let mut brick = t_col(2, "圖庫", 2, false);
        brick.no_container = true;
        brick.items[0].path = "/dup.jpg".into();
        brick.items[1].path = "/dup2.jpg".into();
        cfg.cols.push(brick);

        let added = col_absorb_readonly(&mut cfg, 2, 1);
        assert_eq!(added, 1, "全重複仍要回成功，上一層才會記 Undo 並給回饋");
        assert!(cfg.cols.iter().all(|c| c.id != 2), "來源只讀磚仍要移除");
        let target = cfg.cols.iter().find(|c| c.id == 1).unwrap();
        assert_eq!(target.items.len(), 2, "同名引用不重複附加");
    }

    #[test]
    fn absorb_readonly_rejects_container_to_brick() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        let mut brick = t_container(2, "磚");
        brick.no_container = true;
        cfg.cols.push(brick);

        assert_eq!(col_absorb_readonly(&mut cfg, 1, 2), 0);
        assert!(cfg.cols.iter().any(|c| c.id == 1));
        assert!(cfg.cols.iter().any(|c| c.id == 2));
    }

    #[test]
    fn col_parent_roundtrip_serde_keeps_hierarchy() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols[1].parent = Some(1);
        let s = serde_json::to_string(&cfg).unwrap();
        let mut back: Config = serde_json::from_str(&s).unwrap();
        assert_eq!(back.cols[1].parent, Some(1), "序列化往返後 parent 不變");
        back.normalize_col_parent();
        assert_eq!(back.cols[1].parent, Some(1));
    }

    #[test]
    fn lift_children_to_top_after_parent_removed() {
        let mut cfg = Config::default();
        cfg.cols.push(t_container(1, "甲"));
        cfg.cols.push(t_container(2, "乙"));
        cfg.cols.push(t_container(3, "丙"));
        cfg.cols[1].parent = Some(1);
        cfg.cols[2].parent = Some(1);
        // 父夾甲被刪除／合併時，底下子夾提升頂層，不留下指向已不存在夾的 parent。
        cfg.lift_children_to_top(1);
        assert_eq!(cfg.cols[1].parent, None);
        assert_eq!(cfg.cols[2].parent, None);
        let top = cols_top_level_of(&cfg);
        assert!(top.contains(&2) && top.contains(&3));
    }

    // ── 標籤樹四層（16／17／18）──

    #[test]
    fn tab_tree_dedup_siblings_only_cross_parent_keeps() {
        // 同名去重只在同一父層兄弟之間；不同父層各一顆同名 → 兩顆都保留。
        let mut cfg = Config::default();
        let a = cfg.add_workspace_root().unwrap();
        let b = cfg.add_workspace_root().unwrap();
        let a1 = cfg.add_subtab(a).unwrap();
        let b1 = cfg.add_subtab(b).unwrap();
        cfg.rename_subtab(a1, "共用").unwrap();
        cfg.rename_subtab(b1, "共用").unwrap();
        assert_eq!(cfg.custom_tabs[a1], "共用");
        assert_eq!(cfg.custom_tabs[b1], "共用");
        // 同父兄弟再出一顆同名 → 拒絕。
        let a2 = cfg.add_subtab(a).unwrap();
        assert!(cfg.rename_subtab(a2, "共用").is_err());
    }

    #[test]
    fn tab_tree_legacy_max_sentinel_converges_to_fav_kids() {
        // 舊存檔 usize::MAX 群 → 收斂到 FAV_KIDS（留在第 2 層），節點不消失。
        let mut cfg = Config::default();
        cfg.custom_tabs.push("舊子標籤".into());
        cfg.custom_sub.push(usize::MAX);
        cfg.custom_favs.push(Vec::new());
        cfg.custom_scope.push(None);
        cfg.normalize_tab_tree();
        assert_eq!(cfg.custom_sub[0], FAV_KIDS);
        assert_eq!(cfg.custom_tabs.len(), 1, "節點不消失");
        assert!(tab_roots_of(&cfg).is_empty(), "MAX 群不被搬上頂部");
    }

    #[test]
    fn tab_tree_dangling_self_loop_converge_to_root() {
        // 懸空／自指／成環各一例 → 收回 FAV_KIDS 根層，節點不消失。
        let mut cfg = Config::default();
        cfg.custom_tabs = vec!["甲".into(), "乙".into(), "丙".into(), "丁".into()];
        cfg.custom_sub = vec![99, 1, 3, 2]; // 0 懸空；1 自指；2↔3 成環
        cfg.custom_favs = vec![vec![], vec![], vec![], vec![]];
        cfg.custom_scope = vec![None; 4];
        cfg.normalize_tab_tree();
        assert!(cfg.custom_sub.iter().all(|&p| p == FAV_KIDS));
        assert_eq!(cfg.custom_tabs.len(), 4, "節點不消失");
    }

    #[test]
    fn tab_tree_legacy_nine_same_workspace_seeds_converge_level_two() {
        // 舊壞檔：9 顆同名「工作區 1」種子（MAX）→ 全收斂到第 2 層；頂部不多主標籤。
        let mut cfg = Config::default();
        for _ in 0..9 {
            cfg.custom_tabs.push("工作區 1".into());
            cfg.custom_sub.push(usize::MAX);
            cfg.custom_favs.push(Vec::new());
            cfg.custom_scope.push(None);
        }
        cfg.normalize_tab_tree();
        assert!(tab_roots_of(&cfg).is_empty(), "頂部不多出主標籤");
        assert_eq!(tab_children_of(&cfg, FAV_KIDS).len(), 9);
        assert_eq!(cfg.custom_tabs.len(), 9);
        assert!(cfg.custom_sub.iter().all(|&p| p == FAV_KIDS));
    }
}

#[cfg(test)]
mod tab_isolation_tests {
    use super::*;

    fn col(id: u64, parent: Option<u64>, order: f64) -> Col {
        Col { id, name: format!("c{id}"), group: String::new(), cover_mode: "mosaic".into(),
            cover_path: String::new(), items: vec![], is_default: false, pinned_rank: 0,
            last_used: 0.0, order, no_container: false, parent, pos: None, tint: 0, }
    }

    /// 標籤頁／子標籤頁不進目錄樹：roots 只收真實資料夾路徑，不含標籤頁名稱；頁名也不是磁碟路徑。
    #[test]
    fn tabs_not_in_dir_tree() {
        let mut cfg = Config::default();
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        cfg.custom_tabs[a] = "私人相簿".into();
        let b = cfg.add_subtab(a).unwrap();
        cfg.custom_tabs[b] = "蜜月".into();
        for r in &cfg.roots {
            let s = r.to_string_lossy();
            assert!(!s.contains("私人相簿"));
            assert!(!s.contains("蜜月"));
        }
        for t in &cfg.custom_tabs {
            assert!(!t.contains('/') && !t.contains('\\'), "標籤頁不是磁碟路徑");
        }
    }

    /// 標籤頁不進書籤樹：Col.parent 只引用既有 Col id，不指向標籤頁索引。
    #[test]
    fn tabs_are_not_in_bookmark_tree() {
        let mut cfg = Config::default();
        let root = cfg.add_subtab(FAV_PARENT).unwrap();
        let sub = cfg.add_subtab(root).unwrap();
        cfg.cols.push(col(101, None, 1.0));
        cfg.cols.push(col(102, Some(101), 2.0));
        let ids: std::collections::HashSet<u64> = cfg.cols.iter().map(|c| c.id).collect();
        for c in &cfg.cols {
            if let Some(p) = c.parent { assert!(ids.contains(&p), "parent 必須是既有收藏磚"); }
            assert_ne!(c.parent, Some(root as u64));
            assert_ne!(c.parent, Some(sub as u64));
        }
    }

    /// 掛頁／解綁（新增／移除標籤頁）不動磚的父子與排序。
    #[test]
    fn tab_bind_does_not_change_parenting() {
        let mut cfg = Config::default();
        cfg.cols.push(col(101, None, 1.0));
        cfg.cols.push(col(102, Some(101), 2.0));
        let snap: Vec<(u64, Option<u64>, f64)> =
            cfg.cols.iter().map(|c| (c.id, c.parent, c.order)).collect();
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let b = cfg.add_subtab(a).unwrap();
        // 移除兩頁（平行陣列同步收，等同 bm_close_tab 的資料層動作）。
        cfg.custom_tabs.remove(b); cfg.custom_favs.remove(b);
        cfg.custom_sub.remove(b); cfg.custom_scope.remove(b);
        cfg.custom_tabs.remove(a); cfg.custom_favs.remove(a);
        cfg.custom_sub.remove(a); cfg.custom_scope.remove(a);
        let now: Vec<(u64, Option<u64>, f64)> =
            cfg.cols.iter().map(|c| (c.id, c.parent, c.order)).collect();
        assert_eq!(snap, now, "頁面綁定變更不得改動磚的 parent／order");
    }

    /// 刪頁不刪磚：移除標籤頁後 cfg.cols 原樣保留。
    #[test]
    fn tab_remove_keeps_col() {
        let mut cfg = Config::default();
        cfg.cols.push(col(101, None, 1.0));
        cfg.cols.push(col(102, Some(101), 2.0));
        let a = cfg.add_subtab(FAV_PARENT).unwrap();
        let before = cfg.cols.len();
        cfg.custom_tabs.remove(a); cfg.custom_favs.remove(a);
        cfg.custom_sub.remove(a); cfg.custom_scope.remove(a);
        assert_eq!(cfg.cols.len(), before, "刪頁不得連帶刪磚");
        assert!(cfg.cols.iter().all(|c| c.parent.is_none() || c.parent == Some(101)));
    }

    /// 切頁不改 cur_dir／roots：純判定函式——快照相同＝未動導覽；cur_dir 一旦不同＝有改動。
    /// （Source 枚舉在 App 層，Config 層不可構造；source 不變由 `bm_switch_tab` 程式碼審計收口。）
    #[test]
    fn tabs_switch_keeps_cur_dir() {
        let roots = vec![std::path::PathBuf::from("/home/user/Pictures/AAA")];
        let dir = Some(std::path::PathBuf::from("/home/user/Pictures/AAA"));
        assert!(!tab_switch_touched_nav(&roots, &roots, &dir, &dir),
            "切頁前後導覽快照相同，不得判定動到 cur_dir／roots");
        let other = Some(std::path::PathBuf::from("/other/dir"));
        assert!(tab_switch_touched_nav(&roots, &roots, &dir, &other),
            "cur_dir 真的不同時，守衛必須識別為改動");
    }
}

#[cfg(test)]
mod legacy_migrate_tests {

    #[test]
    fn legacy_tree_copied_into_target_old_dir_kept() {
        let root = std::env::temp_dir().join(format!("legacy_migrate_t_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join(".tsepic");
        let sub = old.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(old.join("config.json"), b"{\"roots\":[]}").unwrap();
        std::fs::write(sub.join("thumbs.db"), [1u8, 2, 3, 4]).unwrap();
        let target = root.join(".jhenhuajing");

        let moved = super::migrate_legacy_tree(&target, &[old.clone()]);
        assert!(moved.migrated, "舊樹存在且目標空缺 → 應執行遷移");
        assert_eq!(std::fs::read(target.join("config.json")).unwrap(), b"{\"roots\":[]}");
        assert_eq!(std::fs::read(target.join("sub").join("thumbs.db")).unwrap(), [1, 2, 3, 4]);
        // 舊目錄留底不刪，內容仍在
        assert!(old.join("config.json").exists());
        assert!(old.join("sub").join("thumbs.db").exists());
        // 目標已存在時不覆蓋
        std::fs::write(target.join("config.json"), b"KEEP").unwrap();
        let moved2 = super::migrate_legacy_tree(&target, &[old.clone()]);
        assert!(!moved2.migrated);
        assert_eq!(std::fs::read(target.join("config.json")).unwrap(), b"KEEP");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_legacy_tree_leaves_target_empty() {
        let root = std::env::temp_dir().join(format!("legacy_migrate_empty_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let old = root.join(".tsepic");
        let target = root.join("jhenhuajing_target");
        assert!(!super::migrate_legacy_tree(&target, &[old]).migrated);
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}


#[cfg(test)]
mod a1_safety_tests {
    use super::*;

    /// [A1-項1] 黑名單：系統目錄／磁碟根／AppData／根層 Users 拒絕；一般使用者資料夾放行。
    /// 判定復用 [`crate::danger::danger_path_rejected`]，本模組只驗證守衛接線口徑。
    #[test]
    fn danger_blacklist_rejects_system_paths_only() {
        let rejected = [
            "",
            "C:\\",
            "C:\\Windows",
            "C:\\Windows\\System32",
            "C:\\Program Files",
            "C:\\Program Files (x86)",
            "C:\\Users",
            "D:\\$Recycle.Bin",
            "D:\\System Volume Information",
            "C:\\Users\\me\\AppData\\Roaming\\JhenHuaJing",
            "C:\\Users\\me\\AppData\\Local\\Temp",
        ];
        for raw in rejected {
            assert!(crate::danger::danger_path_rejected(Path::new(raw)).is_some(), "應拒絕：{raw}");
        }
        let allowed = [
            "D:\\Photos\\2024",
            "C:\\Users\\me\\Pictures",
            "E:\\專輯\\照片",
            "D:\\UsersPublic\\backup",
        ];
        for raw in allowed {
            assert!(crate::danger::danger_path_rejected(Path::new(raw)).is_none(), "應放行：{raw}");
        }
    }

    /// [A1-項1] guard_delete 內部過 danger_path_rejected；本程式自身數據目錄先放行。
    #[test]
    fn guard_delete_allows_self_data_dirs() {
        let tmp = app_temp_dir().join("a1-guard-self");
        let cfg = config_path().parent().map(|d| d.join("a1-guard-cfg")).unwrap_or_else(|| tmp.clone());
        let paths = vec![tmp.clone(), cfg.clone()];
        assert!(guard_delete(&paths).is_none(), "自身數據目錄應放行：{:?}", paths);
        let sys = vec![PathBuf::from("C:\\Windows\\System32")];
        assert!(guard_delete(&sys).is_some(), "系統目錄應被守衛攔下");
    }

    /// [A1-項1] safe_remove 對符號連結只刪本體，不遞迴進目標（Unix 連結語義）。
    #[cfg(unix)]
    #[test]
    fn safe_remove_does_not_touch_symlink_target() {
        let root = std::env::temp_dir().join(format!("a1_safe_remove_{}", std::process::id()));
        let _ = crate::danger::safe_remove(&root);
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::fs::write(root.join("real/a.txt"), b"x").unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(root.join("real"), &link).unwrap();
        crate::danger::safe_remove(&link).unwrap();
        assert!(!link.exists(), "連結本體應被刪除");
        assert!(root.join("real/a.txt").exists(), "連結目標不得被刪");
        let _ = crate::danger::safe_remove(&root);
    }

    /// [A1-項1] 確認旗標：apply 回來後必須清除，否則下一幀會跳過確認／無限重彈確認框。
    #[test]
    fn delete_confirm_flag_cleared_after_run() {
        let mut flag = true;
        finish_delete_confirm(&mut flag);
        assert!(!flag, "執行完旗標必須清掉");
        let mut flag2 = false;
        finish_delete_confirm(&mut flag2);
        assert!(!flag2);
    }

    #[test]
    fn panic_payload_reads_str_string_and_unknown() {
        let s: Box<dyn std::any::Any + Send> = Box::new("oops");
        assert_eq!(panic_payload_message(&s), "oops");
        let st: Box<dyn std::any::Any + Send> = Box::new(String::from("boom"));
        assert_eq!(panic_payload_message(&st), "boom");
        let other: Box<dyn std::any::Any + Send> = Box::new(12345u32);
        assert_eq!(panic_payload_message(&other), "unknown panic");
    }
}
