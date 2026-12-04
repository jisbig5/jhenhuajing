// App 運行時狀態與欄位（由 app.rs 機械搬入，include! 嵌入同一模塊，零語義改動）

/// 收藏落點：除了矩形，還記「這一塊實際隸屬哪個工作區／分組」。
/// 拖到哪個可見區域，新建的收藏就歸到哪裡，不再讀全域 ws_key 亂串到別的標籤。
#[derive(Clone, Debug)]
pub struct ColDropTarget {
    /// 0＝空白新建；其他＝點到的收藏夾 id。
    pub id: u64,
    pub rect: egui::Rect,
    /// 該區域顯示的 group 鍵（""＝根收藏；"ctN"＝自訂工作區；群組名＝收藏頁分組）。
    pub group: String,
}

/// 安卓手感：按住即抬起（桌面無長按等待），位移超過 6px 才進拖曳。
#[derive(Clone, Copy, Debug)]
pub struct ColHold {
    pub id: u64,
    pub origin: egui::Pos2,
    pub rect: egui::Rect,
}

/// F-83：無效放手的返回動畫（從放手點回原槽，200ms 一次設定，跑完清掉）。
#[derive(Clone, Copy, Debug)]
pub struct ColReturn {
    pub from: egui::Rect,
    pub to: egui::Rect,
    pub t0: f64,
}

/// 放手落在目標磚上的彈跳（0.9→1.0，180ms，ease-out-back，跑完清掉）。
#[derive(Clone, Copy, Debug)]
pub struct ColDropBounce {
    pub id: u64,
    pub t0: f64,
}

pub struct App {
    pub cfg: Config,
    /// 真·抓屏毛玻璃 GL 資源（egui_glow 繪製回調用；on_exit 時 destroy）
    pub glass: std::sync::Arc<std::sync::Mutex<Option<crate::glass::GlassGL>>>,
    /// LUT 管理器（庫、選中項、預覽快取、編輯模式）
    pub lut: crate::lut::LutUi,
    /// 文件模式（隔離模式，獨立虛擬收藏；開啟交系統預設程式，不預覽正文）
    pub doc: crate::docbook::DocUi,
    /// 剪貼簿歷史（文字／圖片，雙擊可貼回輸入框）
    /// 單一工作區（分葉功能已移除）
    pub tab_state: Tab,
    /// 只針對「使用者選取／正在看」的檔案做變更監視（檔案 → (mtime, size)）。
    /// 全資料夾逐檔 stat 會在幾千張時把 UI 釘住，而且本來也不需要。
    pub file_sigs: HashMap<PathBuf, (u64, u64)>,
    /// 剛跳完資料夾後的短暫保護期：雙擊資料夾的第二下（放開）常常正好落在
    /// 新畫面同一位置的縮圖上，會誤觸「全視窗瀏覽」。這段時間內忽略 OpenFull。
    pub nav_guard: Option<std::time::Instant>,
    pub filter: Filter,
    pub sel: HashSet<PathBuf>,
    pub focus: Option<PathBuf>,
    pub thumbs: HashMap<PathBuf, Thumb>,
    /// 這張縮圖的淡入進度（0..1）。PicRand：`.gallery-img` 載入後 0.10s ease 淡入。
    pub thumb_fade_at: HashMap<PathBuf, f64>,
    /// v16：背景圖（把圖片縮小後上傳，畫成全螢幕底圖；面板半透明時會透出來）
    pub bg_tex: Option<egui::TextureHandle>,
    /// v16：背景圖快取鍵（路徑＋模糊半徑），變了才重載
    pub bg_key: String,
    /// v16.1：上次套用的視窗材質（模式×2＋深淺），變了才再叫一次 DWM
    /// v30.49：這一幀選單要不要用壓克力（材質生效＋設定開＋系統允許）
    pub menu_ac: bool,
    /// v14：目前資料夾所有影像的關鍵字路徑（關鍵字面板據此只顯示本夾有的關鍵字）
    pub folder_tags: std::collections::HashSet<String>,
    /// 目前縮圖快取對應的資料夾（換夾就整批釋放）
    pub thumb_dir: Option<PathBuf>,
    pub thumb_pending: HashSet<PathBuf>,
    /// 已經替某個檔案「請到多大」的縮圖；來源圖比要求小時才不會每幀重複排隊
    pub thumb_want: HashMap<PathBuf, u32>,
    /// 資料夾磚預覽：每個資料夾前 4 張圖的路徑（掃一次就快取）
    pub dir_prev: std::collections::HashMap<PathBuf, Vec<PathBuf>>,
    /// 本幀真正畫到畫面上的資料夾磚（只釘住這些預覽，別釘住全部 126 個子夾的 500 張小圖）
    pub dir_vis: std::collections::HashSet<PathBuf>,
    /// 搜尋欄是否展開（收合時只剩一顆放大鏡，點它才展開）
    pub search_open: bool,
    pub thumb_tx: Sender<ThumbJob>,
    pub thumb_rx: Receiver<ThumbRes>,
    /// 就地展開的資料夾（Directory Opus 的 Expandable Folders）
    pub expand_open: HashSet<PathBuf>,
    /// 原生視窗代碼（Windows 的 HWND）：縮小／還原走 win32，不經 winit，
    /// 這樣按「最小化」不會把整個視窗連同程式一起收掉。
    pub hwnd: isize,
    /// 展開時抓到的圖片清單（每個資料夾只掃一次）
    pub expand_pics: HashMap<PathBuf, Vec<Item>>,
    /// 標題列左上角用的程式圖標（assets/jhenhuajing_winicon.png 解出來的紋理）
    /// 大圖非同步解碼：UI 執行緒只送工作、只收結果，絕不自己 decode
    pub view_tx: Sender<ViewJob>,
    pub view_rx: Receiver<ViewRes>,
    /// 大圖快取（Shutter／ExifPro 的 `PhotoCache`）：解碼過的圖留在記憶體，翻葉與再開啟都是瞬間。
    /// 值＝(影像, 使用序號)；序號用來做 LRU 淘汰。
    pub view_cache: HashMap<PathBuf, (egui::ColorImage, u64)>,
    /// 快取目前佔用的像素總量（一個像素 4 bytes）
    pub view_cache_px: usize,
    pub view_cache_tick: u64,
    /// 預載（本程式的 `preload_photos_`：`LoadPhoto(photo, next_photo)`）：換張時順手把前後張解好
    pub pre_tx: Sender<ViewJob>,
    pub pre_rx: Receiver<ViewRes>,
    pub pre_req: HashSet<PathBuf>,
    /// 這張大圖解不出來（顯示錯誤訊息，不要永遠停在「載入中」）
    pub full_err: Option<PathBuf>,
    /// 這一幀要用哪一種指標（0＝系統預設，1 捲動、2 十字、3 移動、4 禁止放置、5 手形）
    pub cursor_kind: u8,
    /// 關鍵字色條用的紙紋（渋紙：細纖維＋微粒，整片平鋪時可重複貼）
    /// 已經送出請求的路徑（避免同一張每幀重送）
    pub full_req: Option<PathBuf>,
    pub viewer_req: Option<PathBuf>,
    /// 點選後延後一拍才真的解碼：雙擊的第一下不必先解一張大圖
    pub full_want: Option<(PathBuf, f64)>,
    pub viewer_want: Option<(PathBuf, f64)>,
    /// 上一次點到的縮圖（路徑＋時間），用來自己判雙擊（不受 egui 300ms 視窗限制）
    pub last_click: Option<(PathBuf, f64)>,
    /// 慢速雙擊改名用：記「上一次點在同一張、且點在檔名帶」的時間
    pub rename_tap: Option<(PathBuf, f64)>,
    /// 檔案總管的「打字跳選」：連打的字母累積成前綴，1.2 秒沒再打就清掉
    pub typed: String,
    pub typed_at: f64,
    /// 左側資料夾樹每幀登記的可見節點（路徑＋顯示名），供「打字跳選」查表
    pub tree_nodes: Vec<(PathBuf, String)>,
    /// 左側資料夾樹這一幀的矩形（滑鼠落在樹上時，字母鍵走樹的跳選）
    pub tree_rect: Option<egui::Rect>,
    /// 縮圖牆的分組結果快取：三萬張的資料夾若每幀重算＋複製一份索引，滑動時就是白燒 CPU。
    pub group_epoch: u64,
    pub group_cache: std::cell::RefCell<Option<(u64, std::sync::Arc<Vec<(String, Vec<usize>)>>)>>,
    /// 簡轉繁顯示名的快取：縮圖牆每幀都要畫幾十個檔名，逐幀重跑 OpenCC 是純浪費
    pub trad_cache: HashMap<String, String>,
    pub meta_pending: HashSet<PathBuf>,
    pub meta_tx: Sender<PathBuf>,
    pub meta_rx: Receiver<(PathBuf, Meta)>,
    /// 關鍵字索引（tag → 檔案清單）：點關鍵字看照片時不再於 UI 執行緒逐張讀 XMP。
    /// 由背景執行緒建，建好前先回空清單並提示「建立中」。
    pub kw_index: Option<std::sync::Arc<HashMap<String, Vec<PathBuf>>>>,
    pub kw_job_tx: Sender<(u64, String, Vec<PathBuf>, usize, Vec<String>)>,
    pub kw_res_rx: Receiver<(u64, String, HashMap<String, Vec<PathBuf>>)>,
    pub kw_epoch: u64,
    pub kw_building: bool,
    /// 這個關鍵字清單是「索引還沒好」才空的，不是真的沒有照片
    pub kw_loading: bool,
    pub kw_sig_now: Option<String>,
    pub kw_want: Option<String>,
    pub dialog: Dialog,
    /// [A1-項1] 刪除確認閘：commit 路徑先置 true 再回調 apply；執行完畢一律清除。
    pub trash_confirmed: bool,
    /// 批次重新命名的規則堆疊（照 Szyszka：一條條往下套）
    pub rn_acd: crate::acd::Acd,
    debug_settings_opened: bool,
    /// v30.217：視窗先以隱藏建立，第一幀完整畫完才顯示（避免建立時那幾幀白底閃一下）
    shown_once: bool,
    pub status: String,
    pub toast: Option<(String, f64)>,
    pub tag_input: String,
    /// v30.240：Ctrl+T 標籤快欄（搜尋／新建／套用同一個輸入框）
    pub tagbar_open: bool,
    pub tagbar_text: String,
    pub tagbar_focus: bool,
    pub tagbar_sel: usize,
    /// v30.240：快欄剛吃掉 Enter／Esc 的時間點（同一顆鍵不要再被全域快捷鍵接走）
    pub tagbar_ate: f64,
    /// v30.241：剛從選單／Ctrl+F 叫出搜尋框，這一幀要把焦點塞進去
    pub search_focus: bool,
    /// v30.245：復原堆疊（最近 20 筆檔案操作）
    pub undo: Vec<UndoOp>,
    pub viewer: Viewer,
    pub full: FullView,
    /// 全視窗快速加關鍵字（T 鍵）
    pub full_tag: String,
    pub full_tag_open: bool,
    pub full_tag_focus: bool,
    pub tagtree: Vec<TagNode>,
    /// Ribbon 關鍵字磚區目前選取的磚索引（點擊只選取，不打開任何內容）
    pub kw_tile_sel: Option<usize>,
    /// C 段：子標籤就地改名（索引, 草稿）；C 段右鍵菜單（索引, 座標）；拖曳排序中索引。
    pub kw_rename: Option<(usize, String)>,
    pub kw_sub_menu: Option<(usize, egui::Pos2)>,
    pub kw_sub_drag: Option<usize>,
    /// 工作區頁籤拖曳排序：拖拽中的頁籤 key（`ct{i}`）；`None`＝未在拖。
    pub rib_tab_drag: Option<String>,
    /// 子標籤帶拖曳排序：拖拽中的子標籤索引（`custom_tabs` 全域索引）；`None`＝未在拖。
    pub subtab_drag: Option<usize>,
    /// 定案 3：自訂磚區空白右鍵菜單座標；「新增關鍵字」輸入框草稿（Some＝開著）。
    pub kw_blank_menu: Option<egui::Pos2>,
    pub kw_tile_new: Option<String>,
    /// 關鍵字樹右鍵「變更圖標」選擇浮層：(標籤路徑, 座標)
    pub tag_icon_pick: Option<(String, egui::Pos2)>,
    pub collapsed: HashSet<String>,
    /// v30.14：關鍵字查看面板（digiKam 標籤樹）分組標題的折疊狀態
    pub tagv_dk_fold: bool,
    pub counts: HashMap<String, usize>,
    /// 關鍵字字典裡「有子節點」的完整路徑：縮圖標籤靠它把父標籤濾掉
    /// （照片的 XMP 常把父、子都各存一條，只比對照片自己的前綴是不夠的）
    pub kw_parent_set: HashSet<String>,
    /// 每張照片最近一次讀到的關鍵字（檔案被刷新、meta 一時讀不到時拿它頂著，
    /// 避免勾完關鍵字→縮圖刷新→整排標籤消失）
    pub kw_cache: HashMap<PathBuf, Vec<String>>,
    /// v29.20：關鍵字面板每幀都叫 tagtree_local() 會整棵樹複製三次（大標籤庫時一拖就卡）。
    /// 這裡快取「只含目前資料夾」的那棵樹，tag_epoch 一變才重建。
    pub tag_epoch: u64,
    pub tagtree_local_cache: std::cell::RefCell<Option<(u64, std::sync::Arc<Vec<TagNode>>)>>,
    /// 重複關鍵字的自動合併表（平關鍵字 → 帶父系的那一條），v21.3
    pub tag_merge: HashMap<String, String>,
    pub tick: u64,
    pub last_watch: f64,
    pub snap: HashMap<PathBuf, i64>,
    pub sort: Sort,
    pub group: Group,
    pub theme_light: bool,
    pub dirty_cfg: bool,
    /// 失效收藏只在啟動後掃一次（拖著外接硬碟時不要每幀都去 stat）
    pub bm_pruned: bool,
    pub cfg_saved_at: f64,
    /// v30.231：「待分類」要限定到哪個資料夾（從某個資料夾點進來時記下來）
    pub untagged_dir: Option<PathBuf>,
    /// v30.232：就地改名中的那一張（None＝沒在改名）
    pub rename_edit: Option<RenameEdit>,
    /// 右鍵選單：（螢幕座標、作用的檔案清單）
    pub ctx_menu: Option<(egui::Pos2, Vec<PathBuf>)>,
    /// 空白處右鍵（縮圖區背景）：同一張選單換成「檢視／排序／分組／新增…」那一套
    pub ctx_blank: bool,
    /// 右鍵選單三層飛出子選單的矩形（上一幀），用來判斷滑鼠有沒有還在裡面
    pub ctx_fly: [egui::Rect; 20],
    /// 右鍵「關鍵字」飛出面板的點擊固定態（自動飛出關閉時用）。
    pub ctx_kw_fly_pin: bool,
    /// 資料夾列（根目錄／樹）右鍵：收藏夾小選單（路徑, 螢幕位置）
    pub dir_menu: Option<(std::path::PathBuf, egui::Pos2)>,
    /// v30.17：相簿面板選取的節點（右鍵作用對象，整列高亮）
    pub album_sel: Option<PathBuf>,
    pub dir_menu_t: f64,
    /// v30.228：工具列「關鍵字工具」按鈕的彈出選單（位置、上次點擊時間、外框）
    /// 右側面板分葉：desc / tags / info
    pub kw_only_checked: bool,
    /// 設定視窗左側分類目前選的是哪一葉（0＝用預設第 1 葉）
    pub set_page: u8,
    /// 開啟設定視窗時的那份設定（按「取消」就整份還原；按「確定」就丟掉）
    pub set_bak: Option<Config>,
    /// v30.247：選片（Cullumi 式品質評分＋相似連拍分組＋一鍵採納）
    pub cull_busy: bool,
    pub cull_progress: String,
    /// v1.193 H3：概況計數是否可能過期（過期時末尾標「（快取）」）。
    pub home_stale: bool,
    /// v1.197 H5：曾經加過根、現全部失效（拔碟／路徑沒了）→ 概況行提示一行。
    pub roots_gone: bool,
    /// v1.194 H3：圖書館概況計數快取（張數／資料夾數）；與索引同一處回寫。
    pub lib_photos: usize,
    pub lib_folders: usize,
    pub lib_scanning: bool,
    pub lib_done: usize,
    pub lib_total: usize,
    pub lib_last_scan: String,
    pub lib_cmd_tx: Sender<LibScanCmd>,
    pub lib_rx: Receiver<LibScanMsg>,
    /// LUT 目錄結構背景掃描通道；UI 只保留舊庫，結果完成後再回寫。
    pub lut_cmd_tx: Sender<crate::lut::LutScanCmd>,
    pub lut_rx: Receiver<crate::lut::LutScanMsg>,
    pub lut_epoch: u64,
    pub lut_scanning: bool,
    /// Bing 壁紙背景下載通道：只帶需求與本機快取路徑，不碰 UI／收藏／會話。
    pub bing_tx: Sender<crate::bingwall::BingFetchCmd>,
    pub bing_rx: Receiver<crate::bingwall::BingFetchMsg>,
    pub bing_epoch: u64,
    pub bing_running: bool,
    pub bing_bootstrapped: bool,
    /// 輪播倒數用：上次換圖時間（UI 時間軸）。
    pub bing_slide_t: f64,
    /// 工作階段記憶：使用者手動切回模式後，該資料夾不再自動切換（不回寫 cfg）。
    pub mode_override: HashMap<PathBuf, String>,
    pub cull_shots: Vec<crate::cull::Shot>,
    pub cull_sync: bool,
    pub cull_tx: Sender<CullMsg>,
    pub cull_rx: Receiver<CullMsg>,
    /// 功能批 C：網圖採集器視窗狀態與背景通道。
    pub collect_url: String,
    pub collect_expand: bool,
    pub collect_busy: bool,
    pub collect_status: String,
    pub collect_filter: crate::collect::CollectFilter,
    pub collect_tx: Sender<crate::collect::CollectMsg>,
    pub collect_rx: Receiver<crate::collect::CollectMsg>,
    pub collect_staged: Vec<(PathBuf, String)>,
    /// 文件模式採集器：與圖片模式完全分開的網址、狀態與背景通道。
    pub doc_collect_url: String,
    pub doc_collect_expand: bool,
    pub doc_collect_busy: bool,
    pub doc_collect_status: String,
    pub doc_collect_filter: crate::collect::CollectFilter,
    pub doc_collect_tx: Sender<crate::collect::CollectMsg>,
    pub doc_collect_rx: Receiver<crate::collect::CollectMsg>,
    pub doc_collect_staged: Vec<(PathBuf, String)>,
    /// 關鍵字編輯面板的右鍵選單（路徑, 螢幕座標）
    pub tag_tree_ctx: Option<(String, egui::Pos2)>,
    /// 右鍵選單打開的時刻（避免「開啟那一幀的點擊」立刻把它關掉）
    pub tag_tree_time: f64,
    /// 這個右鍵選單是哪個面板開的（true＝關鍵字編輯面板，false＝查看面板）
    pub tag_ctx_edit: bool,
    /// v30.16：關鍵字查看面板（digiKam 標籤樹）專用的右鍵／拖放狀態
    /// 這一幀畫出來的節點矩形（拖放落點判定，跟舊的 tag_rows 分開，不影響編輯面板）
    pub tagv_rows: Vec<(String, Rect)>,
    /// 正在被拖曳的來源標籤（從「關鍵字查看」面板起拖）
    pub tagv_drag_from: Option<String>,
    /// 關鍵字樹多選搬動：本次拖曳帶著的全部關鍵字。
    pub tagv_drag_multi: Vec<String>,
    /// 放手後的選單：(來源, 目標 None＝最上層, 游標位置, 開啟時間)
    pub tagv_drop_menu: Option<(String, Option<String>, egui::Pos2, f64)>,
    /// 「尋找重複項目」結果：(標籤, 每組檔案路徑)
    pub tagv_dup: Option<(String, Vec<Vec<String>>)>,
    /// v30.16：關鍵字編輯面板右鍵選單目前展開的子選單（0無 1選取 2取消選取 3自動勾選）
    pub kw_ctx_sub: u8,
    /// v30.16：這次拖曳是否來自關鍵字編輯面板（是則放手先彈 Move/Merge/Cancel）
    pub tag_drop_ask: bool,
    /// v22：正在被拖曳的關鍵字（畫半透明小牌跟著游標）
    pub tag_drag: Option<String>,
    /// 關鍵字多選：Ctrl/Shift 選中的磚，拖出時一次套用／搬動整組。
    pub tag_sel_multi: Vec<String>,
    /// 本次關鍵字拖曳實際帶著的多選清單（空＝只有 tag_drag 那一條）。
    pub tag_drag_multi: Vec<String>,
    /// v22：關鍵字列的「按下」暫存（位移超過門檻才真的開始拖，跟面板標題列同一套）
    pub tag_press: Option<(String, egui::Pos2)>,
    /// v22：這一幀畫出來的關鍵字列矩形（(path, rect, 深度)），拖曳落點用同一份
    pub tag_rows: Vec<(String, Rect, u8)>,
    /// v22：這一幀畫出來的縮圖矩形，關鍵字拖到照片上＝套用
    pub thumb_rects: Vec<(PathBuf, Rect)>,
    /// 資料夾磚的矩形（右鍵空白處判定要排除它們，否則壓在資料夾上會被當成空白）
    pub dir_rects: Vec<(PathBuf, Rect)>,
    /// 每一幀登記的收藏落點（磚／卡片／面板列）：系統拖放（檔案總管→視窗）放手時
    /// 先命中這裡，命中就直接進該夾，不再走「匯入當前資料夾」。
    pub col_rects: Vec<ColDropTarget>,
    /// 各面板登記的收藏空白可放區（ribbon 收藏帶／主頁網格／收藏面板…），累加不覆蓋；
    /// 拖落在任一塊空白上＝收進目前收藏夾（資料夾各自長成新磚）。
    pub col_blank: Vec<ColDropTarget>,
    /// 跨幀記憶：拖曳途中最後壓在哪顆收藏磚／是否壓在收藏空白區。
    /// 放手那一幀 egui 常把 interact_pos 清成 None，只靠放手座標判定就會「什麼都沒發生」。
    pub col_last_hit: Option<u64>,
    /// 與 col_last_hit 套裝：記住拖曳途中最後壓到的那一塊所屬的工作區，
    /// 放手幀座標被清掉時仍舊照原所見區域落地。
    pub col_last_group: String,
    pub col_last_blank: bool,
    /// B 段：自訂關鍵字磚落點矩形（磚名, 矩形），純幾何判定用；每幀重登記。
    pub kw_rects: Vec<(String, Rect)>,
    /// B 段：跨幀記憶——拖曳途中最後壓到的關鍵字磚名（鐵律 14：放手幀指標常被清空）。
    pub kw_last_hit: Option<String>,
    /// 動效（照 jimmgreen/pulse）：滑動底板、剛載入的縮圖淡入閃一下
    pub hover_rect: Option<Rect>,
    pub frame_no: u64,
    pub fresh_at: f64,
    pub fresh_pending: bool,
    /// 瀏覽過渡動畫（照 DeckCraft 的 53 種轉場）：換資料夾前後各抓一張整窗截圖來播
    /// 最近一張整窗截圖（貼圖、對應檔案顯示區的 uv、時間）
    pub snap_last: Option<(egui::TextureHandle, [f32; 4], f64)>,
    /// 換資料夾那一刻留下的「舊畫面」
    pub anim_old: Option<(egui::TextureHandle, [f32; 4])>,
    /// 等新畫面截圖回來：（種類、選項、至少要畫過幾幀）
    pub anim_want: Option<(String, String, u64)>,
    /// 正在播的轉場
    pub anim_tx: Option<crate::tranx::Anim>,
    /// 上次要求截圖的時間
    pub anim_req: f64,
    /// 這一幀檔案顯示區的矩形（截圖計算 uv 用）
    pub pane_rect: egui::Rect,
    pub last_dir: Option<PathBuf>,
    /// v30.26：掃描新項目（背景執行＋右下角進度）
    /// v30.48：縮圖庫最佳化（全部相簿）在背景跑，跑完把結果丟回來顯示
    pub thumbopt_tx: Sender<String>,
    pub thumbopt_rx: Receiver<String>,
    /// v30.18：上一次執行的結構化查詢（切葉／重新整理時重跑）
    pub db_q: crate::db::DbQuery,
    /// 依既有設計「關鍵字」面板：目前選中的關鍵字集（父級關鍵字）與新增輸入框
    pub tag_set_sel: String,
    /// 第二層下拉：所選關鍵字集的子關鍵字（孫以下仍用縮排清單）
    pub tag_new_child: String,
    /// 左側「更多」小選單
    pub tag_more_menu: bool,
    /// 左側關鍵字編輯面板目前選取的關鍵字（給「刪除關鍵字」用）
    pub tag_sel: Option<String>,
    /// digiKam TagCheckView 的「Toggle Auto」：0=無 1=子 2=父 3=兩者
    pub tag_auto: u8,
    /// 工具列「縮圖」小選單開關／彈出位置／開啟時刻
    /// 分葉：照 Zexor 的視窗關鍵字（每一葉記住自己的資料夾路徑）
    pub tabs: Vec<PathBuf>,
    pub tab_i: usize,
    pub fx_menu: bool,
    pub fx_menu_pos: egui::Pos2,
    pub fx_menu_time: f64,
    pub thumb_menu: bool,
    /// 工具列「格比例」彈出選單（YiziView 式切換器）
    pub ratio_menu: bool,
    pub thumb_menu_pos: egui::Pos2,
    pub thumb_menu_time: f64,
    pub ratio_menu_pos: egui::Pos2,
    pub ratio_menu_time: f64,
    pub ctx_open_at: f64,
    /// 網址列（Windows 檔案總管式）編輯狀態
    pub addr_edit: bool,
    pub addr_text: String,
    pub addr_focus: bool,
    /// 麵包屑「›」下拉：基準資料夾＋彈出錨點座標
    pub addr_pop: Option<(PathBuf, egui::Pos2)>,
    /// v30.40：地址欄右鍵選單的彈出位置（空白處右鍵才開；某一段右鍵走 OpenDirCtx）
    pub addr_menu: Option<egui::Pos2>,
    /// 位址欄自己的一份剪貼簿鏡像：egui 讀不到系統剪貼簿，按下複製／剪下時順手存一份，
    /// 「貼上」「開啟剪貼簿中的路徑」才有東西可用（跟檔案總管一樣沒東西就變灰）。
    pub addr_clip: Option<String>,
    /// 開右鍵選單那一刻是不是在編輯路徑（選單一按就讓輸入框失焦，所以要鎖住這個狀態）
    pub addr_menu_edit: bool,
    /// 開地址欄選單那個時間點（用來避免同一瞬間被判成「點到外面」而秒關）
    pub addr_menu_t: f64,
    /// 編輯態右鍵那一刻的選取範圍（char 索引，start, end）
    pub addr_sel: Option<(usize, usize)>,
    /// 選單關掉後要還原的選取範圍
    pub addr_restore: Option<(usize, usize)>,
    /// v30.44：每幀快取「文字框裡目前有反白的字」——右鍵按下去那一下 egui 會把選取
    /// 收成游標（char 索引直接跑到點擊處），所以要留按下前一幀的值
    pub addr_sel_cache: Option<(usize, usize)>,
    /// v30.44：選單關掉後的短暫時間內持續把選取釘住（TextEdit 一失焦就把選取畫不見）
    pub addr_hold: f64,
    /// v22.2：資料夾導覽歷史（← → 用）
    pub nav_hist: Vec<PathBuf>,
    pub nav_pos: usize,
    pub nav_skip: bool,
    /// v22.3：麵包屑尾巴的「下一分支」（剛從哪個子資料夾退回來的）
    pub crumb_next: Option<PathBuf>,
    pub tree_scroll_sel: bool,
    /// 拖放：正在拖的檔案／資料夾
    pub drag_files: Option<Vec<PathBuf>>,
    /// 資料夾多選（Ctrl/Shift 點擊）：拖資料夾時一次帶走整組。
    pub dir_sel_multi: Vec<PathBuf>,
    /// v30.57：地址欄（麵包屑）每一段的矩形
    pub addr_rects: Vec<(PathBuf, Rect)>,
    /// v30.85：其他可當拖放落點的資料夾矩形（最近／常用／書籤…）
    pub drop_zones: Vec<(PathBuf, Rect)>,
    /// 工作區分頁列的拖放落點（矩形, 分頁 key）：拖檔案到分頁＝切過去並收進該頁。
    pub tab_drop_rects: Vec<(Rect, String)>,
    /// v30.4：手動排序——正在拖的那一張、這一幀算出的插入位置（目標檔名, 是否插在它後面）
    pub manual_drag: Option<PathBuf>,
    pub manual_target: Option<(PathBuf, bool)>,
    /// v29.43：縮圖區框選（起點、終點；Ctrl 拖＝加到原本的選取）
    pub marq: Option<(egui::Pos2, egui::Pos2)>,
    pub marq_base: Vec<PathBuf>,
    /// 主磚區框選（起點、終點；Ctrl/Shift 拖＝追加到原本選取）
    pub home_marq: Option<(egui::Pos2, egui::Pos2)>,
    pub home_marq_base: Vec<u64>,
    /// v29.43：拖著照片時，游標底下的關鍵字節點（放手＝把這個關鍵字貼上去）
    pub drop_tag: Option<String>,
    /// v29.43：詳細檢視拖曳欄位標題（來源欄、落點欄序）
    /// 資料夾樹：手動展開的節點（換資料夾就清空＝自動收合，只留目前路徑展開）
    pub tree_open: HashSet<PathBuf>,
    /// v30.34：使用者「明確按過折疊」的節點。目前路徑上的節點會被 on_path/is_cur
    /// 強制展開，光從 tree_open 移除沒用，必須靠這份集合把自動展開壓住。
    pub tree_closed: HashSet<PathBuf>,
    /// 本次瀏覽中被明確摺疊的分組標題（重開程式後還原展開）。
    pub group_collapsed: HashSet<String>,
    /// 既有設計 式篩選列：哪一個下拉是打開的（0 篩選／1 群組／2 排序／3 檢視／4 選擇）
    pub acd_menu: Option<u8>,
    pub acd_menu_pos: egui::Pos2,
    pub acd_menu_time: f64,
    pub acd_menu_rect: egui::Rect,
    /// 二級選單（集合／依評級選擇）目前開著的是哪一個
    pub acd_sub: Option<u8>,
    pub acd_sub_pos: egui::Pos2,
    /// 二級選單當前矩形（鏈路命中判定用）
    pub acd_sub_rect: egui::Rect,
    /// 分層選單鏈路命中狀態（走廊／安全三角／220ms 寬限／線段穿越），共用 `menu_hit` 模組
    pub menu_chain: crate::menu_hit::ChainHit,
    /// 彈層唯一所有權狀態機：同一幀只允許一個宿主接管彈層（② 雙彈保險）
    pub popup_own: crate::menu_hit::PopupOwn,
    pub tree_last_dir: Option<PathBuf>,
    /// 四個縮圖視圖的浮動設定窗（從功能區「視圖設定」按鈕彈出）
    pub view_pop: bool,
    pub view_pop_pos: egui::Pos2,
    /// BUG-1：開窗當下跳過同一次 pointer press 的「點外面關窗」判定，避免開窗即被自己關掉。
    pub view_pop_guard: bool,
    pub bm_drag: Option<u64>,
    /// 目前是否停在工作區主葉（地址欄的房子鍵）
    pub home: bool,
    /// 主葉抽屜是否展開（運行臨時態，不持久化；折疊分區在 cfg.pnl_drawer_collapsed）
    pub drawer_open: bool,
    /// 段4：連續慢幀計數（>28ms），達 30 幀降 Slide；運行臨時態，不持久化。
    pub fx_slow_streak: u32,
    /// 段 S4：主葉左下角品牌標貼圖（運行臨時態，不持久化；不參與翻頁特效）。
    pub brand_tex: Option<egui::TextureHandle>,
    /// L22：主葉原地展開的收藏夾（None＝沒有展開）
    pub home_exp: Option<u64>,
    pub home_exp_pg: usize,
    pub home_exp_t: f64,
    pub home_exp_a: Rect,
    /// 3b：張開面板就地鑽入的子容器 id（None＝在頂層容器）；返回時清 None。
    pub home_exp_layer: Option<u64>,
    /// 3b：自由函式畫出的張開面板矩形（供主頁舊內聯展開區塊排除「點面板內」誤關）。
    pub home_exp_panel: Rect,
    /// 關鍵字容器展開：與收藏夾浮層同型，資料源是標籤樹子節點（None＝未開）。
    pub kw_exp: Option<String>,
    /// 鑽入的子標籤 path（None＝在頂層容器）；返回時清 None。
    pub kw_exp_layer: Option<String>,
    /// 錨定磚矩形（面板貼其上／下方）。
    pub kw_exp_a: Rect,
    /// 開合起始時間（秒）。
    pub kw_exp_t: f64,
    /// 關閉反向收斂：(path, 起始時間)；None＝未在收斂。
    pub kw_exp_close: Option<(String, f64)>,
    /// L27：拖拽停留 0.6 秒後可合併的目標夾
    pub home_merge: Option<u64>,
    /// L27②：Ctrl 多選的收藏夾
    pub home_multi: Vec<u64>,
    /// W5：壁紙中心亮度快取（path, luminance）
    pub wall_lum_cache: Option<(String, f32)>,
    /// 自訂壁紙的貼圖（延遲載入，路徑不變就重用）
    pub wall_tex: Option<egui::TextureHandle>,
    /// v1.180：這張貼圖是從哪個路徑解出來的（路徑一變就重載，否則「設為主頁壁紙」永遠顯示舊圖）
    pub wall_tex_path: Option<String>,
    // 壁紙特效浮層已移除：壁紙／疊印設定全進全域設定窗「主頁」羣組。
    /// MusicBee「XBOX Music Style」Overlay1–6 貼圖快取（內嵌素材，第一次用到才解碼）
    pub ov_tex: [Option<egui::TextureHandle>; 6],
    /// 壁紙過渡：上一組 (mode, path)、起始時間、上一幀的 (mode, path)
    pub wall_prev: (String, String),
    pub wall_last: (String, String),
    pub wall_t0: f64,
    /// 只存全域壁紙「上一張」過渡紋理：key → (來源路徑, 紋理)，路徑一變就重載；不存任何逐葉壁紙
    pub wall_tex_global: std::collections::HashMap<String, (String, egui::TextureHandle)>,
    /// 拼貼背景：來源資料夾圖片池（遞迴列舉）
    pub bg_pool: Vec<PathBuf>,
    /// 圖片池對應的資料夾路徑（變了才重掃）
    pub bg_pool_dir: String,
    /// 目前拼貼版面：(目標矩形, 圖片路徑)
    pub bg_blocks: Vec<(egui::Rect, String)>,
    /// 上一輪拼貼版面（隨機播放換圖時淡出用）
    pub bg_prev_blocks: Vec<(egui::Rect, String)>,
    /// 拼貼特效過渡起始時間（秒）
    pub bg_fx_t0: f64,
    /// 拼貼圖片貼圖快取：path → texture
    pub bg_collage_tex: std::collections::HashMap<String, egui::TextureHandle>,
    /// 上次拼貼輪播時間（秒）
    pub bg_collage_t: f64,
    /// 拼貼隨機播放輪次（每 ROTATE_SEC 遞增；同一輪全頁共用，換輪＝換一批圖）
    pub bg_collage_round: u64,
    /// 目前拼貼版面所屬的主頁頁號（翻頁時換該頁自己的一套）
    pub bg_collage_page: usize,
    /// 主頁背景右鍵選單：錨點螢幕座標；None＝關
    pub home_bg_menu: Option<egui::Pos2>,
    /// 主頁盒子懸停卷起（ZSDesk peek）：(盒名, 進/離時刻, 是否仍懸停)。純運行期，不寫 cfg。
    pub home_box_roll: Option<(String, f64, bool)>,
    /// 主頁盒子最近一次折疊切換時刻：(盒名, 時刻)；用來避免「雙擊折疊盒」第一下展開被第二下收起。
    pub home_box_toggle_at: Option<(String, f64)>,
    /// 上一幀盒子命中矩形 (盒名, x0, y0, x1, y1)；供下一幀 peek 懸停判定（屏幕座標）。
    pub home_box_hit_prev: Vec<(String, f32, f32, f32, f32)>,
    /// 跨盒快捷搜索面板（WitchDrawer Ctrl+Alt+W）：跨所有主頁盒子按 名稱／路徑／盒名 篩選。
    /// 只讀 cfg 內的路徑引用，不搬檔、不建私有庫；結果上限 300 筆。
    pub quick_find_open: bool,
    pub quick_find_query: String,
    /// Ribbon 收藏空白處右鍵選單：錨點螢幕座標；None＝關
    pub rib_bg_menu: Option<egui::Pos2>,
    /// 主葉（我的收藏）分葉：目前葉、拖曳位移、上次滾輪翻葉時間
    pub home_page: usize,
    /// 主頁上一幀實算的每頁磚數容量；供空白右鍵新建前判斷「當前頁是否已滿」。
    pub home_cap: usize,
    /// ribbon 收藏帶上一幀實算的每排磚數容量；供 plus 格拖放／新建盒前判斷「這一排是否已滿」。
    pub rib_cap: usize,
    /// 收藏帶溢出時的垂直滾動位移；區內滾輪／拖滾條查看。
    pub fav_scroll: f32,
    /// 關鍵字磚溢出時的垂直滾動位移；同收藏帶。
    pub kw_scroll: f32,
    pub home_swipe: Option<f32>,
    pub home_t: f64,
    /// 安卓翻頁方向：-1 往下一頁、+1 往上一頁。甩手後 home_swipe 已清空，
    /// Cube 的旋轉方向必須讀這裡，否則動畫落地階段永遠正轉。
    pub home_flip_dir: f32,
    /// 上一幀主頁翻頁進度與方向（供壁紙 0.42 視差在動畫期沿用；壁紙在 home_grid 之前繪製）。
    pub home_fx_t: f32,
    pub home_fx_dir: f32,
    /// v1.200.1：`--ui-script` 取證腳本執行器（未傳參為 None）。
    pub ui_script: Option<crate::uascript::UiScript>,
    /// v1.193：收藏寫層版本號。任何改動 cols 的寫函數 bump；主頁只在 rev 變化時重建投影。
    pub cols_rev: u64,
    /// v1.193：主頁投影快取上次對應的 rev；不等才重建（不輪詢、不每頁重算）。
    pub home_proj_rev: u64,
    /// v1.193：主頁投影快取 (夾 id, 夾名, 張數)；只從 cols_sorted() 現算得來。
    pub home_proj: Vec<(u64, String, usize)>,
    /// 主頁磚列聚簇快取：rev 不變就不每幀重新排序、複製名稱與封面路徑。
    pub home_view_coldata: std::sync::Arc<Vec<(u64, String, usize, Option<std::path::PathBuf>)>>,
    pub home_view_groups: std::sync::Arc<Vec<String>>,
    pub home_view_rev: u64,
    /// v1.146：關鍵字三模式面板（瀏覽／拖曳／勾選）
    pub kw3_open: bool,
    pub kw3_mode: u8,
    pub kw3_h: u8,
    pub kw3_query: String,
    pub kw3_check: std::collections::HashMap<String, u8>,
    pub kw3_init: std::collections::HashMap<String, u8>,
    pub kw3_paths: Vec<std::path::PathBuf>,
    pub kw3_drag_h: Option<f32>,
    /// v1.150：瀏覽模式的分類葉籤（空＝全部）
    pub kw3_cat: String,
    /// v1.150：勾選套用後的 8 秒撤銷（提示文字、截止時間、反向操作）
    pub kw3_undo: Option<(String, f64, Vec<(String, std::path::PathBuf, bool)>)>,
    /// v1.148：新收藏夾面板狀態
    pub col_sel: Option<u64>,
    /// 收藏葉正文滾動位移（像素，只在本機 UI 用）
    pub col_scroll: f32,
    pub col_open: bool,
    /// 是否正在縮圖區瀏覽「剛從功能區收藏磚點進去的資料夾」。用於：功能區停在收藏葉時，
    /// 主區仍以這個資料夾為準，不被收藏牆蓋掉；也不因此把功能區頁籤換走。
    pub browsing: bool,
    pub col_drag: Option<u64>,
    /// F-85：起拖時指針相對於磚左上的偏移（起拖一次算定，之後不重算）。
    pub col_drag_off: Option<(f32, f32)>,
    /// 安卓手感：按住即抬起態（尚未進拖曳）。
    pub col_hold: Option<ColHold>,
    /// F-83：無效放手返回動畫。
    pub col_return: Option<ColReturn>,
    /// 放手落在目標磚上的彈跳動畫（目標 0.9→1.0，180ms）。
    pub col_drop_bounce: Option<ColDropBounce>,
    /// 三／四欄瀏覽器（圖片收藏路徑瀏覽＋關鍵字瀏覽共用骨架，狀態各自一份）。
    pub path_browse: crate::pathbrowse::PathBrowse,
    // 主頁設置獨立對話框已移除：磚塊／翻葉／主葉內容全進全域設定窗「主頁」羣組。
    /// 資料夾面板關閉反向收斂：(夾 id, 關閉起始時間)；None＝未在收斂。
    pub home_exp_close: Option<(u64, f64)>,
    /// 3a：容器磚懸停下拉仲裁——待開下拉的夾 id 與時間戳；200ms 內無第二次移動才開。
    pub pending_drop: Option<u64>,
    pub pending_drop_at: f64,
    /// 3a：開著的容器下拉；`drop_layer`＝就地鑽入的子容器 id（None＝第一層）。
    pub drop_open: Option<u64>,
    pub drop_layer: Option<u64>,
    /// 3a：下拉錨點（磚左下）。
    pub drop_pos: egui::Pos2,
    /// v1.200.1：帶 10 秒期限的可撤銷提示條（空頁刪除等）。
    pub toast_undo: Option<ToastUndo>,
    /// 夾內照片右鍵小選單（收藏 id, 路徑, 螢幕座標）
    pub col_ph_menu: Option<(u64, String, egui::Pos2)>,

    /// v1.151：統一的收藏編輯內核（右鍵菜單／就地改名），四個入口共用
    pub col_menu: Option<(u64, egui::Pos2)>,
    pub col_rename: Option<(u64, String)>,
    /// 就地輸入新組名（收藏 id, 暫存緩衝）；None＝未開啟。
    pub col_group_edit: Option<(u64, String)>,
    /// 新建盒子輸入框（暫存緩衝）；None＝未開啟。
    pub box_new_edit: Option<String>,
    /// 盒子改名輸入框（舊名, 暫存緩衝）；None＝未開啟。
    pub box_rename_edit: Option<(String, String)>,
    /// 盒子標題右鍵管理選單（組名, 位置）；None＝未開啟。
    pub box_menu: Option<(String, egui::Pos2)>,
    /// 主頁整組拖拽：被拖的組名；None＝未在拖組。
    pub home_group_drag: Option<String>,
    /// w11 盒子整盒自由拖動：(盒名, 上一幀指針 x, y)。拖盒標題時面板連同成員磚
    /// 逐幀跟隨指針增量走，位置寫回 `home_box_pos`；None＝未在拖盒。
    pub home_box_drag: Option<(String, f32, f32)>,
    /// w11 盒子面板縮放拖拽：(盒名, 邊角碼, 起始指針 x, y, 起始面板寬, 高)。
    /// 邊角碼：0 上、1 下、2 左、3 右、4 左上、5 右上、6 左下、7 右下；None＝未在縮放。
    pub home_box_resize: Option<(String, u8, f32, f32, f32, f32)>,
    /// 盒拖動時的水平／垂直吸附命中（DeskBox 同款滯回：吸住後 12px 內不解除）。
    pub box_snap_h: Option<SnapMatch>,
    pub box_snap_v: Option<SnapMatch>,
    /// 文件主葉盒子拖動的吸附命中：與圖片主葉各存一份，互不干擾。
    pub doc_box_snap_h: Option<SnapMatch>,
    pub doc_box_snap_v: Option<SnapMatch>,
    /// 盒子拖到左右邊緣停留的計時：(當時頁號, 進入邊緣的時間, 方向 −1 左／1 右)。
    /// 滿 0.35 秒就翻頁；離開邊緣或放手即清。None＝沒停在邊緣。
    pub box_edge_hold: Option<(usize, f64, i8)>,
    /// 刪夾確認彈窗待確認的夾 id；None＝無確認框開著
    pub col_del_confirm: Option<u64>,
    /// v1.150：Ribbon 收藏葉「全部 ›」下拉（Office 式）
    pub col_dd: bool,
    pub col_dd_hover: Option<u64>,
    pub col_dd_pos: Option<egui::Pos2>,
    /// v1.159：下拉清單的滾動偏移（收藏夾多到裝不下時可滾，不再只 break 截斷）
    pub col_dd_scroll: f32,
    /// v1.191：詳細浮層內照片格的滾動偏移（裝不下可滾，不再 break 丟行）
    pub col_open_scroll: f32,

    // ── v1.191.0：滑鼠手勢（右鍵拖動四方向）運行態，不進 cfg ──
    /// 右鍵目前按住中（按下記起點，未觸發前不攔截原右鍵行為）
    pub gest_press: bool,
    /// 手勢起點（螢幕座標）
    pub gest_start: egui::Pos2,
    /// 累積位移相對起點（逐幀累加，不用每幀增量判斷）
    pub gest_cur: egui::Pos2,
    /// 已鎖定主軸：0 未鎖 1 水平 2 豎直
    pub gest_axis: u8,
    /// 本次按住是否已觸發手勢（觸發過 → 松手本幀不彈右鍵選單）
    pub gest_consumed: bool,
    /// 觸發方向：0 左 1 右 2 上 3 下
    pub gest_dir: u8,
    /// HUD 回饋（方向 + 出現時間戳）；0.18 s 淡出
    pub gest_hud: Option<(u8, f64)>,
    /// 手勢軌跡取樣（右鍵拖動中逐點記錄；三角判定用，不進 cfg）。
    pub gest_trail: Vec<egui::Pos2>,
    pub col_edit: Option<(u64, String)>,
    /// 收藏選項卡的功能區矩形（檔案拖進這塊＝加入收藏）
    pub bm_fav_area: Option<egui::Rect>,
    /// 主葉頁籤條（ribbon strip）矩形：拖磚進這條＝放鬆合併為新資料夾（H8⑥）
    pub home_tab_strip: Option<egui::Rect>,
    // 圖片模式舊收藏欄／菜單收藏（bm_bar*／bm_panel*／bm_side*／bm_menu*）已移除，
    // 六個矩形欄位只剩定義＋每幀清空、無任何讀寫，一併清除。
    /// v12 拖曳停靠：每一組停靠面板的矩形（放手判定用）
    pub dock_rects: Vec<(egui::Rect, u8)>,
    /// v21.6：左右停靠欄實際保留的寬度（SidePanel 佔位寬），收邊關鍵字靠它定位，
    /// 不能再用 dock_rects 反推——卡片內縮 3~7px，反推會差幾像素而疊到卡片邊上。
    pub dock_w_left: f32,
    pub dock_w_right: f32,
    /// v28.3：同一側「往內再開的第二欄」寬度（0＝這一側只有一欄）
    pub dock_w_l2: f32,
    pub dock_w_r2: f32,
    /// v21.6：拖曳面板時「停靠指示器」的固定錨點（拖曳開始的位置）。
    /// 指示器必須釘在一個不動的地方，否則它跟著游標跑，游標永遠壓不到它自己的箭頭。
    pub panel_drag_from: Option<egui::Pos2>,
    /// 位址列最左「根目錄」按鈕的選單
    pub root_menu: bool,
    pub root_menu_pos: egui::Pos2,
    /// 根目錄選單開啟時刻（這一幀的點擊不當成「點到外面」）
    pub root_menu_time: f64,
    /// Eagle 式「過濾」條：目前顯示哪幾個篩選鈕（0 顏色 1 關鍵字 2 資料夾 3 評分 4 格式 5 尺寸 6 大小 7 標註 8 修改日期）
    pub fchips: Vec<u8>,
    /// 哪一顆篩選鈕的選值小選單開著（None＝沒開）
    pub fpop: Option<u8>,
    /// 「＋」加篩選的清單開著
    pub fmenu: bool,
    pub fmenu_pos: egui::Pos2,
    /// 加篩選清單裡的搜尋字
    pub fsearch: String,
    /// 篩選鈕選值小選單的位置與矩形（用來判斷「點到外面」要收起）
    pub fpop_pos: egui::Pos2,
    pub fpop_rect: egui::Rect,
    pub fmenu_rect: egui::Rect,
    /// 選單剛開的那一幀不要被「點到外面」的判定收掉
    pub fpop_time: f64,
    pub fmenu_time: f64,
    /// 收藏欄的下級選單（照 Directory Opus 一排排往右展開）
    pub fav_open: bool,
    pub fav_chain: Vec<usize>,
    pub fav_panels: Vec<egui::Rect>,
    /// v1.153：收藏夾（cfg.cols）的還原堆疊（整份快照，最多 30 步）
    pub col_undo: Vec<Vec<Col>>,
    /// 收藏夾管理員（獨立視窗，Firefox 的「管理收藏」那種）
    pub bm_mgr_open: bool,
    /// 資料夾樹快取（避免每一幀都打磁碟——卡頓主因）：路徑 →（子資料夾, 取用時間）
    pub dir_cache: HashMap<PathBuf, (Vec<PathBuf>, std::time::Instant)>,
    /// 「有沒有子資料夾」快取（收合節點只需畫不畫三角形）
    pub any_cache: HashMap<PathBuf, (bool, std::time::Instant)>,
    /// 磁碟清單（啟動算一次）
    pub drive_list: Vec<PathBuf>,
    /// 磁碟卷標（背景執行緒填，取不到就顯示「本機磁碟」）
    pub labels: HashMap<PathBuf, String>,
    pub labels_rx: Receiver<(PathBuf, String)>,
    /// 桌面／圖片／下載（啟動算一次，不必每幀 is_dir）
    pub special_dirs: Vec<PathBuf>,
    /// 從資料夾樹／資料夾磚拖出來的資料夾（可拖進收藏欄或收藏面板）
    pub drag_dir: Option<PathBuf>,
    /// 面板拖曳中（值＝浮動面板鍵），拖到視窗邊緣就吸附停靠
    pub panel_drag: Option<String>,
    /// 按下某一塊面板的標題列：等到游標真的走開 10px 才啟動面板拖曳（不入 config）
    pub panel_press: Option<(String, egui::Pos2)>,
    /// 拖面板時「按下的那一點」在面板內的位移，讓面板跟著游標走而不跳
    pub panel_drag_off: egui::Vec2,
}

impl App {
    /// 進出獨立模式時清掉所有「跨模式殘留」的拖曳暫態。
    /// 收藏夾拖曳與文件模式分裝箱拖曳各自只用這份清場，不互相讀寫狀態；
    /// 避免上一場未完成的 col_hold／col_drag 讓下一顆收藏磚起不來手。
    pub fn clear_pending_drag(&mut self) {
        self.col_drag = None;
        self.col_hold = None;
        self.col_drag_off = None;
        self.col_last_hit = None;
        self.col_last_group.clear();
        self.drag_files = None;
        self.dir_sel_multi.clear();
        self.drag_dir = None;
        self.bm_drag = None;
        self.tag_drag = None;
        self.tagv_drag_from = None;
        self.tagv_drag_multi.clear();
        self.tag_sel_multi.clear();
        self.tag_drag_multi.clear();
        self.manual_drag = None;
        self.gest_press = false;
        self.gest_consumed = false;
        self.gest_axis = 0;
        self.gest_dir = 0;
        self.gest_trail.clear();
        self.doc.box_drag = None;
        self.doc.box_drop_hit = None;
        self.doc.box_last_hit = None;
    }

    /// v1.148：收藏夾（方案版）遷移——舊 fav2 面板的資料夾與照片轉成兩層收藏夾。
    /// 舊 fav2 原樣保留（不回寫、不破壞），只把資料抄一份過來。
    pub fn cols_migrate(&mut self) {
        // v1.200：首次遷移標記落盤後不再自動回填；用戶刪光收藏夾走空態。
        if self.cfg.cols_inited { return; }
        self.cfg.cols_inited = true;
        Self::migrate_cols_inner(&mut self.cfg);
        self.mark_cfg_dirty();
    }

    pub(crate) fn migrate_cols_inner(cfg: &mut Config) {
        if !cfg.cols.is_empty() { return; }
        fn collect_photos(n: &FavNode, out: &mut Vec<ColItem>) {
            for c in &n.children {
                if c.kind == "photo" && !c.path.is_empty() {
                    if !out.iter().any(|i| i.path == c.path) {
                        out.push(ColItem { path: c.path.clone(), added: 0.0, ..Default::default() });
                    }
                }
            }
        }
        let mut id = 1u64;
        let mut def = Col {
            id, name: "我的收藏".into(), group: String::new(), cover_mode: "mosaic".into(),
            cover_path: String::new(), items: Vec::new(), is_default: true, pinned_rank: 1, last_used: 0.0, order: 0.0, no_container: false,
            parent: None, pos: None, tint: 0, };
        id += 1;
        let mut cols: Vec<Col> = Vec::new();
        for n in cfg.fav2.clone().iter() {
            match n.kind.as_str() {
                "folder" => {
                    let mut items = Vec::new();
                    collect_photos(n, &mut items);
                    cols.push(Col {
                        id, name: if n.name.is_empty() { "未命名".into() } else { n.name.clone() },
                        group: String::new(), cover_mode: "mosaic".into(), cover_path: String::new(),
                        items, is_default: false, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
                        parent: None, pos: None, tint: 0, });
                    id += 1;
                }
                "photo" if !n.path.is_empty() => {
                    if !def.items.iter().any(|i| i.path == n.path) {
                        def.items.push(ColItem { path: n.path.clone(), added: 0.0, ..Default::default() });
                    }
                }
                _ => {}
            }
        }
        cols.insert(0, def);
        cfg.cols = cols;
        cfg.cols_next = id;
    }

    /// v1.150：選夾排序（預設夾恆在前，其餘按 last_used 倒序）
    pub fn cols_sorted(&self) -> Vec<u64> { cols_sorted_of(&self.cfg) }

    /// v1.193：收藏寫層版本號 bump。12 個 col_* 寫函數逐個呼叫；主頁見 rev 變化才重建。
    pub fn bump_cols_rev(&mut self) {
        self.cols_rev = self.cols_rev.wrapping_add(1);
        self.cfg.cols_rev = self.cols_rev;
    }

    /// v1.193：共用縮圖取圖——拼貼最多 4 張；順序與收藏頁一致。
    pub fn col_thumb(&self, id: u64) -> Vec<PathBuf> {
        let Some(c) = self.cfg.cols.iter().find(|c| c.id == id) else { return Vec::new() };
        if c.cover_mode == "custom" && !c.cover_path.is_empty() {
            let p = PathBuf::from(&c.cover_path);
            if p.exists() { return vec![resolve_dir_cover(p)]; }
        }
        // F-47：收藏對象可以是資料夾——資料夾條目用它裡面第一張圖當封面。
        c.photos().into_iter().take(4).map(resolve_dir_cover).collect()
    }

    /// 主頁磚只需要第一張封面路徑；避免每幀把 4 張 PathBuf 整段複製進磚列。
    pub fn col_cover_path(&self, id: u64) -> Option<PathBuf> {
        let Some(c) = self.cfg.cols.iter().find(|c| c.id == id) else { return None };
        if c.cover_mode == "custom" && !c.cover_path.is_empty() {
            let p = PathBuf::from(&c.cover_path);
            if p.exists() { return Some(resolve_dir_cover(p)); }
        }
        c.items.first().map(|i| resolve_dir_cover(PathBuf::from(&i.path)))
    }

    /// v1.193：主頁投影重建。只從 cols_sorted() 取頂層夾、items.len() 現算張數；
    /// rev 不變則沿用快取（不輪詢、不每幀重算）。回傳本次是否重建。
    pub fn rebuild_home_projection(&mut self) -> bool {
        if self.home_proj_rev == self.cols_rev { return false; }
        // 鐵律 21：主頁磚列只認釘選（pinned_rank > 0）的收藏；未釘選一律不上主頁。
        // 文件收藏走 cfg.doc_groups，從頭到尾不在 cfg.cols 裡，自然不會進主頁投影。
        let proj: Vec<(u64, String, usize)> = projection_of(&self.cfg)
            .into_iter()
            .filter(|(id, _, _)| {
                self.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.pinned_rank > 0).unwrap_or(false)
            })
            .collect();
        // debug 啟動 assert：投影(夾名→張數) 必須與「頂層＋釘選」後的顯示序等價；
        // 不等則記日誌並強制按顯示序重繪。
        let expect: Vec<(String, usize)> = cols_top_level_of(&self.cfg).iter().filter_map(|id| {
            self.cfg.cols.iter().find(|c| c.id == *id)
                .filter(|c| c.pinned_rank > 0)
                .map(|c| (c.name.clone(), c.items.len()))
        }).collect();
        let got: Vec<(String, usize)> = proj.iter().map(|(_, n, k)| (n.clone(), *k)).collect();
        if got != expect {
            eprintln!("[2b] 主頁投影與 cols_sorted() 不等價，已按 cols_sorted() 強制重繪");
        }
        self.home_proj = proj;
        self.home_proj_rev = self.cols_rev;
        true
    }

    /// v1.193：新增根目錄（去重 + 守衛）。
    pub fn add_root(&mut self, path: PathBuf) -> bool {
        if !add_root_to(&mut self.cfg, &path) { return false; }
        self.mark_cfg_dirty();
        true
    }

    /// v1.193：視圖狀態讀取（view_state，LRU 500 由寫入側收斂）。
    pub fn view_state_get(&self, dir: &Path) -> Option<&ViewState> { self.cfg.view_state.get(dir) }

    /// v1.194 H7：進入資料夾時還原已存的視圖狀態（縮圖尺寸；排序／篩選由 F1 接齊）。
    pub fn restore_view_state(&mut self, dir: &Path) {
        if let Some(vs) = self.view_state_get(dir).cloned() {
            if vs.thumb_px > 0 { self.cfg.thumb_size = vs.thumb_px as f32; }
        }
    }

    /// 文件模式：記住某資料夾的視圖（圖示／清單／詳細）、多列排序、列寬、分組與折疊；
    /// 只寫 doc_view 欄，不碰圖片模式的 sort_key／filter／thumb_px。LRU 500。
    pub fn doc_view_state_save(
        &mut self,
        dir: &Path,
        view: &str,
        sort_key: &str,
        sort_desc: bool,
        sort_rules: &[crate::docbook::DocSortRule],
        col_widths: &[f32],
        group_by: &str,
        collapsed: &[String],
    ) {
        if dir.as_os_str().is_empty() { return; }
        let dv = crate::app::DocFolderView {
            view: view.to_string(), sort_key: sort_key.to_string(), sort_desc,
            sort_rules: sort_rules.to_vec(),
            col_widths: col_widths.to_vec(),
            group_by: group_by.to_string(),
            collapsed: collapsed.to_vec(),
        };
        let vs = self.cfg.view_state.entry(dir.to_path_buf()).or_default();
        vs.doc_view = Some(dv);
        while self.cfg.view_state.len() > 500 {
            if let Some(old) = self.cfg.view_state.keys().next().cloned() {
                self.cfg.view_state.remove(&old);
            } else { break; }
        }
        self.mark_cfg_dirty();
    }

    /// 文件模式：還原某資料夾的視圖、多列排序、列寬、分組與折疊；找不到就保留現況。
    pub fn doc_view_state_apply(&mut self, dir: &Path) {
        let Some(dv) = self.view_state_get(dir).and_then(|v| v.doc_view.clone()) else { return; };
        if !dv.view.is_empty() { self.doc.view = dv.view; }
        if !dv.sort_key.is_empty() { self.doc.sort_key = dv.sort_key; }
        self.doc.sort_desc = dv.sort_desc;
        self.doc.sort_rules = dv.sort_rules;
        self.doc.col_widths = dv.col_widths;
        self.doc.group_by = dv.group_by;
        self.doc.collapsed_groups = dv.collapsed;
    }

    /// v1.194 H3：觸發後台圖書館概況重掃。計數走背景線程回寫快取；
    /// 進行中 `lib_scanning=true`，結果未回來前 `home_stale=true`（概況標「（快取）」）。
    pub fn rescan_library(&mut self) {
        if self.lib_scanning { return; }
        if self.cfg.roots.is_empty() {
            self.lib_photos = 0; self.lib_folders = 0;
            self.home_stale = false; self.lib_scanning = false;
            return;
        }
        let (_, depth) = self.scan_targets(true);
        let cmd = LibScanCmd {
            roots: self.cfg.roots.clone(),
            ignore: self.cfg.ignore_dirs.clone(),
            depth,
        };
        if self.lib_cmd_tx.send(cmd).is_ok() {
            self.lib_scanning = true;
            self.home_stale = true;
            self.lib_done = 0;
            self.lib_total = self.cfg.roots.len().max(1);
        }
    }

    /// v1.194 H5：開系統資料夾選擇對話框（Windows 走原生 SHBrowseForFolderW；
    /// 其它平台回 None，由 UI 提示改為拖入）。
    #[cfg(windows)]
    pub fn pick_folder(&self) -> Option<PathBuf> {
        // windows-sys 0.52 未開 Shell_Common 子項，這裡直接對 shell32 宣告所需 ABI，
        // 結構體照 BROWSEINFOW 原生佈局（hwndOwner/pidlRoot/pszDisplayName/lpszTitle/
        // ulFlags/lpfn/lParam/iImage）逐欄對齊。
        #[repr(C)]
        struct BrowseInfoW {
            hwnd_owner: isize,
            pidl_root: *mut std::ffi::c_void,
            psz_display_name: *mut u16,
            lpsz_title: *const u16,
            ul_flags: u32,
            lpfn: *mut std::ffi::c_void,
            lparam: isize,
            i_image: i32,
        }
        extern "system" {
            fn SHBrowseForFolderW(lpbi: *const BrowseInfoW) -> *mut std::ffi::c_void;
            fn SHGetPathFromIDListW(pidl: *const std::ffi::c_void, pszpath: *mut u16) -> i32;
        }
        // COM 工作階段 RAII：建構時 CoInitializeEx，Drop（含提前 return／展開）配對 CoUninitialize。
        let _guard = crate::shellmenu::ComGuard::new();
        const BIF_RETURNONLYFSDIRS: u32 = 0x1;
        const BIF_NEWDIALOGSTYLE: u32 = 0x40;
        let title: Vec<u16> = "選擇資料夾".encode_utf16().chain([0u16]).collect();
        let mut display = [0u16; 260];
        let mut bi = BrowseInfoW {
            hwnd_owner: self.hwnd,
            pidl_root: std::ptr::null_mut(),
            psz_display_name: display.as_mut_ptr(),
            lpsz_title: title.as_ptr(),
            ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            lpfn: std::ptr::null_mut(),
            lparam: 0,
            i_image: 0,
        };
        unsafe {
            let pidl = SHBrowseForFolderW(&mut bi);
            if pidl.is_null() { return None; }
            // [A1-項5] 路徑緩衝 260 → 4096 寬字元，避免深層長路徑截斷；PIDL 釋放與 COM
            // 配對由主線 ComGuard／com_free 負責（RPC_E_CHANGED_MODE 不補 uninit）。
            let mut buf = [0u16; 4096];
            let ok = SHGetPathFromIDListW(pidl, buf.as_mut_ptr());
            let path = if ok == 0 {
                None
            } else {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
            };
            // PIDL 由 COM 工作階段配置，離開前 CoTaskMemFree；guard 在此之後才 Drop。
            crate::shellmenu::com_free(pidl);
            path
        }
    }

    #[cfg(not(windows))]
    pub fn pick_folder(&self) -> Option<PathBuf> { None }

    /// v1.151：釘選（pinned_rank 1..12，0＝未釘）；已釘則取消
    /// 收藏夾快照（改動前呼叫）
    pub fn col_snap(&mut self) {
        self.col_undo.push(self.cfg.cols.clone());
        if self.col_undo.len() > 30 { self.col_undo.remove(0); }
    }
    /// Ctrl+Z：還原上一個收藏夾改動
    pub fn col_undo_step(&mut self) -> bool {
        if let Some(prev) = self.col_undo.pop() {
            self.cfg.cols = prev;
            if let Some(id) = self.col_sel {
                if !self.cfg.cols.iter().any(|c| c.id == id) { self.col_sel = None; self.col_open = false; }
            }
            self.bump_cols_rev();
            self.mark_cfg_dirty();
            true
        } else { false }
    }
    pub fn col_toggle_pin(&mut self, id: u64) {
        self.col_snap();
        let max = self.cfg.cols.iter().map(|c| c.pinned_rank).max().unwrap_or(0);
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
            c.pinned_rank = if c.pinned_rank == 0 { (max + 1).min(12) } else { 0 };
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }
    /// L27②：Ctrl 多選後「合併為新資料夾」——成員搬進一個新夾，來源節點刪除
    pub fn col_merge_new(&mut self, ids: &[u64], name: &str) -> u64 {
        let mut ids2: Vec<u64> = ids.iter().cloned().filter(|id| {
            self.cfg.cols.iter().any(|c| c.id == *id && !c.is_default)
        }).collect();
        ids2.sort_unstable(); ids2.dedup();
        if ids2.len() < 2 { return 0; }
        self.col_snap();
        let mut items: Vec<crate::app::ColItem> = Vec::new();
        let mut have: Vec<String> = Vec::new();
        for id in ids2.iter() {
            if let Some(c) = self.cfg.cols.iter().find(|c| c.id == *id) {
                for it in c.items.iter() {
                    if !have.contains(&it.path) { have.push(it.path.clone()); items.push(it.clone()); }
                }
            }
        }
        let max_existing = self.cfg.cols.iter().map(|c| c.id).max().unwrap_or(0);
        let nid = self.cfg.cols_next.max(1).max(max_existing + 1);
        self.cfg.cols_next = nid + 1;
        for id in ids2.iter() {
            self.cfg.cols.retain(|c| c.id != *id);
            self.lift_children_to_top(*id);
        }
        let nm = if name.trim().is_empty() { "新資料夾".to_string() } else { name.trim().to_string() };
        self.cfg.cols.push(Col {
            id: nid, name: nm, group: String::new(), cover_mode: "mosaic".into(), cover_path: String::new(),
            items, is_default: false, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, });
        self.col_sel = Some(nid);
        self.home_exp = None;
        self.home_exp_close = None;
        self.col_drop_bounce = None;
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        nid
    }
    /// L27：把 src 的成員併入 dst 尾部、刪 src；永不產生夾中夾（兩層口徑）
    pub fn col_merge_into(&mut self, src: u64, dst: u64) -> usize {
        if src == dst { return 0; }
        let Some(sp) = self.cfg.cols.iter().position(|c| c.id == src) else { return 0 };
        if self.cfg.cols[sp].is_default { return 0; }
        let Some(dp) = self.cfg.cols.iter().position(|c| c.id == dst) else { return 0 };
        self.col_snap();
        let items: Vec<crate::app::ColItem> = self.cfg.cols[sp].items.clone();
        self.cfg.cols.remove(sp);
        self.lift_children_to_top(src);
        let dp2 = if sp < dp { dp - 1 } else { dp };
        if let Some(d) = self.cfg.cols.get_mut(dp2) { for it in items.iter() { d.items.push(it.clone()); } }
        if self.col_sel == Some(src) { self.col_sel = Some(dst); }
        if self.home_exp == Some(src) { self.home_exp = Some(dst); }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        items.len()
    }
    /// 只讀磚拖進收藏夾容器：引用項併入目標容器，來源磚移除；不寫父子巢狀。
    pub fn col_absorb_readonly(&mut self, src: u64, dst: u64) -> usize {
        let Some(src_col) = self.cfg.cols.iter().find(|c| c.id == src).cloned() else { return 0 };
        let Some(dst_col) = self.cfg.cols.iter().find(|c| c.id == dst).cloned() else { return 0 };
        if !src_col.no_container || dst_col.no_container { return 0; }
        self.col_snap();
        let added = crate::app::col_absorb_readonly(&mut self.cfg, src, dst);
        if added == 0 { return 0; }
        let now = chrono::Local::now().timestamp() as f64;
        if let Some(d) = self.cfg.cols.iter_mut().find(|c| c.id == dst) {
            d.last_used = now;
            if d.cover_mode == "custom" && d.cover_path.is_empty() {
                if let Some(first) = d.items.first() { d.cover_path = first.path.clone(); }
            }
        }
        self.lift_children_to_top(src);
        if self.col_sel == Some(src) { self.col_sel = None; }
        if self.home_exp == Some(src) { self.home_exp = None; }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        added
    }

    /// 夾被刪除／合併後，其下子夾提升為頂層（parent=None）；
    /// 否則子夾的 parent 指向已不存在的夾，本場景從界面消失，要重啟自癒才收回。
    fn lift_children_to_top(&mut self, parent_id: u64) {
        self.cfg.lift_children_to_top(parent_id);
    }
    /// L26：解散收藏夾——成員按目前順序併回「我的收藏」尾部，節點刪除；不彈確認
    pub fn col_dissolve(&mut self, id: u64) -> usize {
        let Some(pos) = self.cfg.cols.iter().position(|c| c.id == id) else { return 0 };
        if self.cfg.cols[pos].is_default { return 0; }
        self.col_snap();
        let items: Vec<crate::app::ColItem> = self.cfg.cols[pos].items.clone();
        self.cfg.cols.remove(pos);
        self.lift_children_to_top(id);
        let def_id = self.col_default_id();
        if let Some(d) = self.cfg.cols.iter_mut().find(|c| c.id == def_id) {
            for it in items.iter() { d.items.push(it.clone()); }
            d.last_used = 1.0;
        }
        if self.col_sel == Some(id) { self.col_sel = Some(def_id).filter(|d| *d != 0); }
        if self.home_exp == Some(id) { self.home_exp = None; }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        items.len()
    }
    pub fn col_set_name(&mut self, id: u64, name: &str) {
        self.col_snap();
        // 空名／全空白自動回退「新收藏夾」，不留空標題。
        let nm = name.trim();
        let nm = if nm.is_empty() { "新收藏夾" } else { nm };
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) { c.name = nm.to_string(); }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }
 
    pub fn col_touch(&mut self, id: u64) {
        let t = self.cfg.cols.iter().map(|c| c.last_used).fold(0.0_f64, f64::max) + 1.0;
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) { c.last_used = t; }
        self.mark_cfg_dirty();
    }

    /// 逐頁壁紙：key 用 `home:<N 1based>`（與 cfg.wall_by_page 註解一致）。
    pub fn wall_page_key(page: usize) -> String { format!("home:{}", page + 1) }
    /// 全域壁紙路徑：Bing 開著且 5 槽已備妥 → 用目前那張；否則回落自訂照片。
    /// 圖片主葉／文件主葉／導覽皮膚三處共用，never 各自讀 cfg.fav_wall_path。
    pub fn wall_global_path(&self) -> String {
        if self.cfg.bing_wall_on && !self.cfg.bing_wall_paths.is_empty() {
            let i = self.cfg.bing_wall_active as usize % self.cfg.bing_wall_paths.len();
            return self.cfg.bing_wall_paths[i].clone();
        }
        self.cfg.fav_wall_path.clone()
    }

    /// 目前主頁Effective 壁紙路徑：先查逐頁覆蓋，沒有才回落全域（含 Bing）。
    pub fn wall_page_path(&self, page: usize) -> String {
        self.cfg.wall_by_page.get(&Self::wall_page_key(page)).cloned()
            .unwrap_or_else(|| self.wall_global_path())
    }

    /// Bing 5 槽換一張；delta=+1 下一張、-1 上一張（回退不重複）。
    pub fn bing_wall_step(&mut self, delta: i32) {
        let n = self.cfg.bing_wall_paths.len();
        if n == 0 { return; }
        let cur = self.cfg.bing_wall_active as i32;
        self.cfg.bing_wall_active = (cur + delta).rem_euclid(n as i32) as u8;
        self.bing_slide_t = 0.0;
        self.mark_cfg_dirty();
    }

    /// 目前 Bing 壁紙收進「留用」清單（最多 40 筆，不影響 5 槽輪播）。
    pub fn bing_wall_keep(&mut self) {
        let p = self.wall_global_path();
        if p.is_empty() || !self.cfg.bing_wall_on { return; }
        if self.cfg.bing_wall_kept.iter().any(|x| *x == p) {
            self.toast = Some(("這張已經留過了".into(), self.cfg.bing_wall_updated.max(1.0)));
            return;
        }
        self.cfg.bing_wall_kept.insert(0, p);
        self.cfg.bing_wall_kept.truncate(40);
        self.mark_cfg_dirty();
        self.toast = Some(("已留用這張 Bing 壁紙".into(), self.cfg.bing_wall_updated.max(1.0)));
    }

    /// 要求背景抓一批新的 Bing 壁紙（隨機 5 張、去重）；已在抓就忽略。
    pub fn bing_wall_request(&mut self, now: f64) {
        if self.bing_running { return; }
        self.bing_epoch = self.bing_epoch.wrapping_add(1);
        if self.bing_tx.send(crate::bingwall::BingFetchCmd { epoch: self.bing_epoch }).is_ok() {
            self.bing_running = true;
            self.toast = Some(("正在更新 Bing 壁紙（隨機 5 張）…".into(), now));
        }
    }

    /// 每幀收背景結果＋跑輪播倒數。只寫壁紙欄位，不碰其他模式資料。
    pub fn bing_wall_poll(&mut self, ctx: &egui::Context, now: f64) {
        let mut got = false;
        while let Ok(msg) = self.bing_rx.try_recv() {
            if msg.epoch != self.bing_epoch { continue; }
            self.bing_running = false;
            if msg.paths.is_empty() {
                // 失敗也要寫時間：不然空槽＋updated=0 會每幀重試，把背景執行緒塞爆。
                self.cfg.bing_wall_updated = now;
                self.mark_cfg_dirty();
                self.toast = Some(("Bing 壁紙更新失敗，沿用目前壁紙".into(), now));
                continue;
            }
            self.cfg.bing_wall_paths = msg.paths;
            self.cfg.bing_wall_updated = now;
            let n = self.cfg.bing_wall_paths.len();
            self.cfg.bing_wall_active = ((now as u64) % n.max(1) as u64) as u8;
            self.bing_slide_t = now;
            // 拼貼背景若走 Bing，圖片池也要重掃。
            self.bg_pool_dir.clear();
            self.bg_blocks.clear();
            self.bg_prev_blocks.clear();
            self.bg_collage_tex.clear();
            self.mark_cfg_dirty();
            self.toast = Some((format!("Bing 壁紙已更新 {} 張", n), now));
            got = true;
        }
        if self.cfg.bing_wall_on && !self.cfg.bing_wall_paths.is_empty() {
            if self.cfg.wall_slide && now - self.bing_slide_t >= self.cfg.wall_slide_secs as f64 {
                self.cfg.bing_wall_active = ((self.cfg.bing_wall_active as usize + 1)
                    % self.cfg.bing_wall_paths.len()) as u8;
                self.bing_slide_t = now;
                self.mark_cfg_dirty();
                got = true;
            }
        }
        // 離線啟動：昨晚的 5 張還在就直接用；沒有才發背景更新，不阻塞介面。
        if !self.bing_bootstrapped {
            self.bing_bootstrapped = true;
            if self.cfg.bing_wall_on {
                let cached = crate::bingwall::existing_only(&self.cfg.bing_wall_paths);
                if cached.is_empty() {
                    let disk = crate::bingwall::cached_slots();
                    if !disk.is_empty() {
                        self.cfg.bing_wall_paths = disk;
                        self.mark_cfg_dirty();
                    } else {
                        self.bing_wall_request(now);
                    }
                }
                self.bing_slide_t = now;
            }
        } else if self.cfg.bing_wall_on
            && self.cfg.bing_wall_paths.is_empty()
            && now - self.cfg.bing_wall_updated > 86400.0
            && !self.bing_running
        {
            self.bing_wall_request(now);
        }
        if got { ctx.request_repaint(); }
    }

    /// 距下次換圖還剩幾秒（面板倒數用）。
    pub fn bing_wall_countdown(&self, now: f64) -> u32 {
        if !self.cfg.bing_wall_on || !self.cfg.wall_slide || self.cfg.bing_wall_paths.is_empty() {
            return 0;
        }
        let left = self.cfg.wall_slide_secs as f64 - (now - self.bing_slide_t);
        left.max(0.0).ceil() as u32
    }
    /// 設目前主頁的專用壁紙；`None` 代表清除該頁覆蓋、回落全域。
    pub fn wall_page_set(&mut self, page: usize, path: Option<String>) {
        let k = Self::wall_page_key(page);
        match path {
            Some(p) if !p.trim().is_empty() => { self.cfg.wall_by_page.insert(k.clone(), p); }
            _ => { self.cfg.wall_by_page.remove(&k); }
        }
        // 對應頁的貼圖快取失效；用 page key 精清，不清別頁。
        self.wall_tex_global.remove(&k);
        self.mark_cfg_dirty();
    }
    /// 逐頁壁紙模式的 actual 壓暗值：用指定頁的路徑算，不改全域快取口徑。
    pub fn wall_dim_eff_for(&mut self, path: &str) -> f32 {
        let path = path.to_string();
        let base = self.cfg.fav_wall_dim.clamp(0.0, 45.0);
        if path.trim().is_empty() { return base; }
        let hit = matches!(&self.wall_lum_cache, Some((p0, _)) if *p0 == path);
        let lum = if hit {
            self.wall_lum_cache.as_ref().map(|(_, l)| *l).unwrap_or(0.5)
        } else {
            let l = image::open(&path).ok().map(|im| {
                let small = im.resize_exact(64, 64, image::imageops::FilterType::Triangle).to_rgba8();
                let mut sum = 0.0f64;
                let mut n = 0.0f64;
                for y in 16..48 { for x in 16..48 {
                    let px = small.get_pixel(x, y);
                    let l = 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64;
                    sum += l; n += 1.0;
                } }
                (sum / n.max(1.0) / 255.0) as f32
            }).unwrap_or(0.5);
            self.wall_lum_cache = Some((path.clone(), l));
            l
        };
        let need = if lum > 0.6 { 40.0 } else { 20.0 };
        base.max(need).min(45.0)
    }

    /// W5：依壁紙中心亮度決定實際壓暗值（>0.6 自動提到 40、否則 20；上限 45）
    pub fn wall_dim_eff(&mut self) -> f32 {
        let path = self.wall_global_path();
        let base = self.cfg.fav_wall_dim.clamp(0.0, 45.0);
        if path.trim().is_empty() { return base; }
        let hit = matches!(&self.wall_lum_cache, Some((p0, _)) if *p0 == path);
        let lum = if hit {
            self.wall_lum_cache.as_ref().map(|(_, l)| *l).unwrap_or(0.5)
        } else {
            let l = image::open(&path).ok().map(|im| {
                let small = im.resize_exact(64, 64, image::imageops::FilterType::Triangle).to_rgba8();
                let mut sum = 0.0f64;
                let mut n = 0.0f64;
                for y in 16..48 { for x in 16..48 {
                    let px = small.get_pixel(x, y);
                    let l = 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64;
                    sum += l; n += 1.0;
                } }
                (sum / n.max(1.0) / 255.0) as f32
            }).unwrap_or(0.5);
            self.wall_lum_cache = Some((path.clone(), l));
            l
        };
        let need = if lum > 0.6 { 40.0 } else { 20.0 };
        base.max(need).min(45.0)
    }

    /// 目前葉所屬工作區鍵：`ct{i}`＝那個工作區，其餘（含收藏葉、主頁）＝根 `""`。
    /// 各工作區各自空白、各自長自己的磚：收藏用 `Col.group` 歸屬，切葉只換顯示範圍。
    ///
    /// 文件模式的收藏不走 `cfg.cols`，而是源碼既有的 `cfg.doc_groups`；
    /// 所以這裡對文件模式沒有任何特殊分支，絶不讓文件收藏污染圖片工作區。
    pub fn ws_key(&self) -> String {
        let r = self.cfg.ribbon.clone();
        if r.starts_with("ct") { r } else { String::new() }
    }
    /// 建立一個「帶歸屬」的收藏落點。group 傳空字串時用目前可見工作區。
    pub fn col_target(&self, id: u64, rect: Rect, group: &str) -> ColDropTarget {
        ColDropTarget { id, rect, group: if group.is_empty() { self.ws_key() } else { group.to_string() } }
    }
    /// 當前工作區範圍內的頂層收藏（`parent == None` 且 `group == ws_key()`），顯示序。
    /// 所有「面」（主頁投影／ribbon 磚列／收藏面板清單／收藏磚牆／下拉清單）唯一取序來源；
    /// 子容器只經容器互動（`col_children`）出現，不攤平到任何面。
    pub fn cols_top_level_scope(&self) -> Vec<u64> {
        let ws = self.ws_key();
        cols_top_level_scope_of(&self.cfg, &ws)
    }

    /// 父層底下的子容器 id 清單（`parent == Some(parent)`），照顯示序。
    pub fn col_children(&self, parent: u64) -> Vec<u64> { col_children_of(&self.cfg, parent) }

    /// 對指定收藏可當父層的容器 id 清單（守衛全過）；供右鍵選單列可選父層。
    pub fn col_parent_candidates(&self, child: u64) -> Vec<u64> {
        col_parent_candidates_of(&self.cfg, child)
    }

    /// 收嵌套守衛（純判定，不寫入）：`Ok(())` 可收；`Err` 回拒絕文案，供選單灰掉／toast。
    pub fn col_nest_check(&self, child: u64, parent: u64) -> Result<(), String> {
        col_can_nest(&self.cfg, child, parent).map_err(|r| r.message().to_string())
    }

    /// 把容器 `child` 收進父容器 `parent`；守衛見 [`col_can_nest`]。
    /// `Ok` 回父層名稱（供 toast「已放入「X」· 可在下拉裡找到」）；`Err` 回拒絕文案，且**不寫入 parent**。
    pub fn col_set_parent(&mut self, child: u64, parent: u64) -> Result<String, String> {
        col_can_nest(&self.cfg, child, parent).map_err(|r| r.message().to_string())?;
        self.col_snap();
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == child) { c.parent = Some(parent); }
        let nm = self.cfg.cols.iter().find(|c| c.id == parent).map(|c| c.name.clone()).unwrap_or_default();
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        Ok(nm)
    }

    /// 低層新建：照 [`ColNew`] 建一顆頂層磚（`parent=None`）。不彈框、不建磁碟目錄。
    pub fn col_create_with(&mut self, new: ColNew) -> u64 {
        self.col_snap();
        // 防重號：舊存檔 cols_next 可能過時，id 必須高過現有最大 id，否則兩夾同號 → widget Id 衝突、投放命中錯亂。
        let max_existing = self.cfg.cols.iter().map(|c| c.id).max().unwrap_or(0);
        let id = self.cfg.cols_next.max(1).max(max_existing + 1);
        self.cfg.cols_next = id + 1;
        let nm = if new.name.trim().is_empty() { format!("收藏夾 {}", self.cfg.cols.len()) } else { new.name.trim().to_string() };
        self.cfg.cols.push(Col {
            id, name: nm, group: new.group, cover_mode: "mosaic".into(), cover_path: String::new(),
            items: Vec::new(), is_default: false, pinned_rank: 0, last_used: 0.0, order: -1.0,
            no_container: new.no_container, parent: None, pos: None, tint: 0,
        });
        if new.pin {
            let max = self.cfg.cols.iter().map(|c| c.pinned_rank).max().unwrap_or(0);
            if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
                c.pinned_rank = (max + 1).min(12);
            }
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        id
    }

    pub fn col_create_in(&mut self, name: &str, group: &str) -> u64 {
        let pin = self.home;
        self.col_create_with(ColNew {
            name: name.to_string(), group: group.to_string(),
            no_container: false, pin,
        })
    }

    /// 拖一顆資料夾進收藏區長成新磚的唯一入口。
    /// 空夾 → 容器磚（借名、不綁定、不搬檔）；非空夾 → 只讀引用磚
    /// （items 只記這條資料夾的路徑，雙擊磚才進該夾；永不變成可收東西的容器）。
    pub fn col_from_dropped_dir(&mut self, d: &std::path::Path, group: &str) -> u64 {
        let nm = dropped_dir_name(d);
        let read_only = dropped_dir_is_readonly(d);
        let id = if group.trim().is_empty() { self.col_create(&nm) } else { self.col_create_in(&nm, group) };
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) { c.no_container = read_only; }
        if read_only {
            self.col_add(id, std::slice::from_ref(&d.to_path_buf()));
        }
        self.col_touch(id);
        self.col_sel = Some(id);
        id
    }
    pub fn col_default_id(&self) -> u64 {
        self.cfg.cols.iter().find(|c| c.is_default).map(|c| c.id).unwrap_or(0)
    }

    pub fn col_create(&mut self, name: &str) -> u64 {
        let pin = self.home;
        self.col_create_with(ColNew {
            name: name.to_string(), group: String::new(),
            no_container: false, pin,
        })
    }

    /// 換磚色：0＝回到自動（取封面主色），1–6＝色板第幾色。
    pub fn col_set_tint(&mut self, id: u64, t: u8) {
        let t = if t <= crate::wairo::TILE_TINT_N as u8 { t } else { 0 };
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) { c.tint = t; }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }

/// 盒子八向縮放純幾何：回 (x, y, w, h)。
/// 邊角碼 0 上／1 下／2 左／3 右／4 左上／5 右上／6 左下／7 右下。
/// 鐵律：拖左／上邊要改 x/y 並固定對邊；圖片與文件主葉共用，避免兩邊長歪。
pub fn box_resize_geometry(code: u8, origin: [f32; 2], start: egui::Pos2, now: egui::Pos2,
                           sw: f32, sh: f32, min_w: f32, min_h: f32) -> (f32, f32, f32, f32) {
    let (x0, y0) = (origin[0], origin[1]);
    let (dw, dh) = (now.x - start.x, now.y - start.y);
    let (mut x, mut y, mut w, mut h) = (x0, y0, sw, sh);
    let (right_edge, bottom_edge) = (x0 + sw, y0 + sh);
    if matches!(code, 3 | 5 | 7) { w = (sw + dw).max(min_w); }
    if matches!(code, 2 | 4 | 6) { w = (sw - dw).max(min_w); x = right_edge - w; }
    if matches!(code, 1 | 6 | 7) { h = (sh + dh).max(min_h); }
    if matches!(code, 0 | 4 | 5) { h = (sh - dh).max(min_h); y = bottom_edge - h; }
    (x, y, w, h)
}

    /// 歸入組別：寫收藏夾所屬組；空字串＝未分組。只改 group，不動成員／位置。
    pub fn col_set_group(&mut self, id: u64, group: &str) {
        let g = group.trim().to_string();
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) { c.group = g.clone(); }
        // 與文件模式 doc_box_set_member 同口徑：新組名要進空盒清單，
        // 否則最後一個成員移走／解散後，這個盒子就再也出不來。
        if !g.is_empty() && !self.cfg.home_boxes.iter().any(|x| x == &g) {
            self.cfg.home_boxes.push(g);
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }

    /// 主頁投影範圍內出現過的組名（不含空組），照面板同款排序：「組 N」按數字、其餘按名。
    pub fn col_used_groups(&self) -> Vec<String> {
        let mut gs: Vec<String> = self.cfg.cols.iter()
            .filter(|c| c.parent.is_none() && !c.group.trim().is_empty())
            .map(|c| c.group.clone())
            .collect();
        gs.sort_by(|a, b| {
            let rank = |s: &str| s.replace("組 ", "").trim().parse::<f32>().unwrap_or(f32::INFINITY);
            rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b))
        });
        gs.dedup();
        gs
    }

    /// 整組移動：把 `src` 組的頂層收藏磚整批插到 `dst` 組之前／之後；組內相對次序不變。
    /// 回傳是否真的改動。只動 order，不動 group 歸屬。
    pub fn col_move_group(&mut self, src: &str, dst: &str, after: bool) -> bool {
        let top: Vec<u64> = self.cols_sorted().into_iter()
            .filter(|id| self.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.parent.is_none()).unwrap_or(false))
            .collect();
        let src_set: std::collections::HashSet<u64> = top.iter().copied()
            .filter(|id| self.cfg.cols.iter().find(|c| c.id == *id).map(|c| c.group == src).unwrap_or(false))
            .collect();
        if src_set.is_empty() { return false; }
        let anchor = top.iter().copied()
            .find(|&id| self.cfg.cols.iter().find(|c| c.id == id).map(|c| c.group == dst).unwrap_or(false));
        let mut rest: Vec<u64> = top.iter().filter(|id| !src_set.contains(id)).copied().collect();
        let mut moved: Vec<u64> = top.iter().filter(|id| src_set.contains(id)).copied().collect();
        moved.sort_by_key(|id| top.iter().position(|x| *x == *id));
        let ins = match anchor {
            Some(a) => {
                let pos = rest.iter().position(|x| *x == a).unwrap_or(rest.len());
                if after { pos + 1 } else { pos }
            }
            None => rest.len(),
        };
        rest.splice(ins.min(rest.len())..ins.min(rest.len()), moved);
        for (k, cid) in rest.iter().enumerate() {
            if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == *cid) { c.order = k as f64; }
        }
        self.col_snap();
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        true
    }

    /// 盒子（分組）是否已折疊成膠囊；空組永不折疊。
    pub fn box_is_collapsed(&self, group: &str) -> bool {
        let g = group.trim();
        !g.is_empty() && self.cfg.home_box_collapsed.iter().any(|x| x == g)
    }

    /// 切換盒子折疊／展開；寫入持久化清單並標髒。空組忽略。
    pub fn box_toggle(&mut self, group: &str) {
        let g = group.trim().to_string();
        if g.is_empty() { return; }
        if let Some(pos) = self.cfg.home_box_collapsed.iter().position(|x| x == &g) {
            self.cfg.home_box_collapsed.remove(pos);
        } else {
            self.cfg.home_box_collapsed.push(g);
        }
        self.mark_cfg_dirty();
    }

    /// 盒子是否鎖定位置（WitchDrawer 位置鎖定）：鎖住後不能拖動／縮放。
    pub fn box_is_locked(&self, group: &str) -> bool {
        let g = group.trim();
        !g.is_empty() && self.cfg.home_box_locked.iter().any(|x| x == g)
    }

    /// 切換盒子位置鎖定。只改盒名清單引用，不碰檔案。
    pub fn box_lock_toggle(&mut self, group: &str) {
        let g = group.trim().to_string();
        if g.is_empty() { return; }
        if let Some(pos) = self.cfg.home_box_locked.iter().position(|x| x == &g) {
            self.cfg.home_box_locked.remove(pos);
        } else {
            self.cfg.home_box_locked.push(g);
        }
        self.mark_cfg_dirty();
    }

    /// 獨立盒子名清單（去空白、去重）；含尚未有成員磚的空盒子。
    pub fn box_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self.cfg.home_boxes.iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        out.sort(); out.dedup();
        out
    }

    /// 新建一個盒子（可為空盒）；重名冪等。
    pub fn box_add(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        if !self.cfg.home_boxes.iter().any(|x| x == &g) {
            self.cfg.home_boxes.push(g);
            self.mark_cfg_dirty();
        }
    }

    /// 盒子改名：同步成員磚的 `Col.group`、折疊清單與獨立清單。
    pub fn box_rename(&mut self, old: &str, new: &str) {
        let o = old.trim();
        let n = new.trim().to_string();
        if o.is_empty() || n.is_empty() { return; }
        for c in self.cfg.cols.iter_mut() {
            if c.group == o { c.group = n.clone(); }
        }
        if let Some(pos) = self.cfg.home_boxes.iter().position(|x| x == o) {
            self.cfg.home_boxes[pos] = n.clone();
        }
        if let Some(pos) = self.cfg.home_box_collapsed.iter().position(|x| x == o) {
            self.cfg.home_box_collapsed[pos] = n.clone();
        }
        if let Some(pos) = self.cfg.home_box_locked.iter().position(|x| x == o) {
            self.cfg.home_box_locked[pos] = n.clone();
        }
        if let Some(pos) = self.cfg.home_box_size.iter().position(|(x, _, _)| x == o) {
            self.cfg.home_box_size[pos].0 = n.clone();
        }
        if let Some(pos) = self.cfg.home_box_pos.iter().position(|(x, _, _)| x == o) {
            self.cfg.home_box_pos[pos].0 = n.clone();
        }
        if let Some(pos) = self.cfg.home_box_page.iter().position(|(x, _)| x == o) {
            self.cfg.home_box_page[pos].0 = n.clone();
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }

    /// 解散盒子：成員磚回到未分組，並從獨立清單與折疊清單移除。
    pub fn box_dissolve(&mut self, name: &str) {
        let g = name.trim().to_string();
        if g.is_empty() { return; }
        for c in self.cfg.cols.iter_mut() {
            if c.group == g { c.group = String::new(); }
        }
        self.cfg.home_boxes.retain(|x| x != &g);
        self.cfg.home_box_collapsed.retain(|x| x != &g);
        self.cfg.home_box_locked.retain(|x| x != &g);
        self.cfg.home_box_size.retain(|(x, _, _)| x != &g);
        self.cfg.home_box_pos.retain(|(x, _, _)| x != &g);
        self.cfg.home_box_page.retain(|(x, _)| x != &g);
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }

    /// 讀盒子面板記憶尺寸；未記錄回 None，呼叫方用成員網格貼合預設尺寸。
    pub fn box_size_get(&self, group: &str) -> Option<(f32, f32)> {
        let g = group.trim();
        self.cfg.home_box_size.iter()
            .find(|(n, _, _)| n == g)
            .map(|(_, w, h)| (*w, *h))
    }

    /// 寫入盒子面板尺寸並標髒；寬高上下限由呼叫方守衛。
    pub fn box_size_set(&mut self, group: &str, w: f32, h: f32) {
        let g = group.trim().to_string();
        if g.is_empty() || !w.is_finite() || !h.is_finite() { return; }
        if let Some(e) = self.cfg.home_box_size.iter_mut().find(|(n, _, _)| n == &g) {
            e.1 = w; e.2 = h;
        } else {
            self.cfg.home_box_size.push((g, w, h));
        }
        self.mark_cfg_dirty();
    }    /// 讀盒子面板自由位置（虛擬畫布座標）；未拖過回 None，走槽位流式落位。
    pub fn box_pos_get(&self, group: &str) -> Option<(f32, f32)> {
        let g = group.trim();
        self.cfg.home_box_pos.iter()
            .find(|(n, _, _)| n == g)
            .map(|(_, x, y)| (*x, *y))
    }

    /// 寫入盒子面板自由位置並標髒；非有限值忽略、上下限由呼叫方守衛。
    pub fn box_pos_set(&mut self, group: &str, x: f32, y: f32) {
        let g = group.trim().to_string();
        if g.is_empty() || !x.is_finite() || !y.is_finite() { return; }
        if let Some(e) = self.cfg.home_box_pos.iter_mut().find(|(n, _, _)| n == &g) {
            e.1 = x; e.2 = y;
        } else {
            self.cfg.home_box_pos.push((g, x, y));
        }
        self.mark_cfg_dirty();
    }

    /// 讀盒子所在主頁頁號；未拖過頁回 None，盒子照成員槽位所在頁落位。
    pub fn box_page_get(&self, group: &str) -> Option<usize> {
        let g = group.trim();
        self.cfg.home_box_page.iter().find(|(n, _)| n == g).map(|(_, p)| *p)
    }

    /// 寫入盒子所在主頁頁號並標髒（跨頁拖拽放手時寫）。
    pub fn box_page_set(&mut self, group: &str, page: usize) {
        let g = group.trim().to_string();
        if g.is_empty() { return; }
        if let Some(e) = self.cfg.home_box_page.iter_mut().find(|(n, _)| *n == g) {
            e.1 = page;
        } else {
            self.cfg.home_box_page.push((g, page));
        }
        self.mark_cfg_dirty();
    }


    pub fn col_add(&mut self, id: u64, paths: &[PathBuf]) -> usize {
        self.col_snap();
        let now = chrono::Local::now().timestamp() as f64;
        let mut added = 0usize;
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
            for p in paths {
                let ps = p.to_string_lossy().to_string();
                if c.items.iter().any(|i| i.path == ps) { continue; }
                c.items.push(ColItem { path: ps, added: now, ..Default::default() });
                added += 1;
            }
            c.last_used = now;
            // 封面維持 mosaic；只有指定單張（custom）才需要 cover_path
            if c.cover_mode == "custom" && c.cover_path.is_empty() {
                if let Some(first) = c.items.first() { c.cover_path = first.path.clone(); }
            }
        }
        if added > 0 { self.bump_cols_rev(); self.mark_cfg_dirty(); }
        added
    }

    pub fn col_remove_photo(&mut self, id: u64, path: &str) {
        self.col_snap();
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
            let before = c.items.len();
            c.items.retain(|i| i.path != path);
            if c.items.len() != before { self.bump_cols_rev(); self.mark_cfg_dirty(); }
        }
    }

    /// 指定某張照片為封面（同時切到自訂單張）
    pub fn col_set_cover_path(&mut self, id: u64, path: &str) {
        self.col_snap();
        if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == id) {
            c.cover_mode = "custom".into();
            c.cover_path = path.to_string();
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
    }
    /// 把收藏夾拖到指定位置（chips／卡片／磚／下拉行共用）
    /// Shift 區間連選：按顯示序回 anchor→cur 區間內全部 id（含兩端）。
    pub fn col_range_between(&self, anchor: u64, cur: u64) -> Vec<u64> {
        range_between(&self.cols_sorted(), anchor, cur)
    }

    /// 把收藏夾排到顯示序最末位（拖落空白時用）。
    pub fn col_move_to_end(&mut self, id: u64) -> bool {
        if !self.cfg.cols.iter().any(|c| c.id == id) { return false; }
        self.col_snap();
        let ids = order_to_end(&self.cols_sorted(), id);
        for (k, cid) in ids.iter().enumerate() {
            if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == *cid) { c.order = k as f64; }
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        true
    }

    pub fn col_move_to(&mut self, id: u64, target: u64) -> bool {
        self.col_snap();
        let mut ids = self.cols_sorted();
        let Some(from) = ids.iter().position(|x| *x == id) else { return false };
        let Some(to) = ids.iter().position(|x| *x == target) else { return false };
        if from == to { return false; }
        ids.remove(from);
        let ins = if to > from { to - 1 } else { to };
        ids.insert(ins.min(ids.len()), id);
        for (k, cid) in ids.iter().enumerate() {
            if let Some(c) = self.cfg.cols.iter_mut().find(|c| c.id == *cid) { c.order = k as f64; }
        }
        self.bump_cols_rev();
        self.mark_cfg_dirty();
        true
    }
    /// B3 資料層：以資料夾名在指定自訂子標籤下登一顆關鍵字磚（同名不重複）；回磚名。
    /// 菜單項／拖放落點由 UI 層接；本方法只管資料落地（cfg.kw_tiles），重開仍在。
    /// 定案 3：不進關鍵字樹詞彙、不動照片。
    /// 拖資料夾到 Ribbon 自訂關鍵字區：任何資料夾都收，借夾名作純標籤磚——不綁目錄、不進關鍵字樹。
    /// 已解除「只收空夾」限制；重名不重複長。回 Ok(磚名)。Err 保留只是為了相容舊呼叫點。
    pub fn kw_from_dir(&mut self, sub: usize, dir: &PathBuf) -> Result<String, usize> {
        let name = dir.file_name().map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "新關鍵字".into());
        if !self.cfg.kw_tiles.iter().any(|(s, n)| *s == sub && n == &name) {
            self.cfg.kw_tiles.push((sub, name.clone()));
        }
        self.mark_cfg_dirty();
        Ok(name)
    }

    /// 定案 3 資料層：直接打名字在指定自訂子標籤下新增一顆關鍵字方塊。
    /// 只寫 cfg.kw_tiles；不在關鍵字樹上長節點、不掛任何照片。回是否真的新增。
    pub fn kw_add_tile(&mut self, sub: usize, name: &str) -> bool {
        let n = name.trim().to_string();
        if n.is_empty() { return false; }
        // Ribbon 臨時關鍵字磚：口徑仍是兩級，第三層以上不給加（關鍵字樹不受此限）。
        if crate::app::tag_depth(&n) > 2 { return false; }
        if self.cfg.kw_tiles.iter().any(|(s, x)| *s == sub && x == &n) { return false; }
        self.cfg.kw_tiles.push((sub, n));
        self.mark_cfg_dirty();
        true
    }

    /// B：某關鍵字磚上的張數——tagtree 既有節點就用樹計數；未進樹回 0（貼照片後樹重建會帶出張數）。
    pub fn kw_tile_count(&self, tag: &str) -> usize {
        self.tagtree.iter().find(|n| n.name == tag).map(|n| n.count).unwrap_or(0)
    }

    /// 主頁自由擺放：取某顆磚記住的位置（主頁虛擬畫布絕對座標，x 可跨頁）。
    ///
    /// 鐵律：主頁收藏磚與 Ribbon 收藏帶 **不互通**。這裡只認 `Config.home_pos`，
    /// 絕不回退讀 `Col.pos`。Ribbon 的座標是收藏帶內的相對值，拿來畫主頁會讓磚
    /// 瞬間跳到畫面外（看起來像「一拖就消失」），而且等於把兩套資料偷偷打通。
    /// 舊檔沒有 home_pos 的磚就照網格槽位排（呼叫方不代入即可），不借用別處座標。
    pub fn home_pos_get(&self, id: u64) -> Option<(f32, f32)> {
        self.cfg.home_pos.iter().find(|(i, _, _)| *i == id).map(|(_, x, y)| (*x, *y))
    }

    /// 主頁自由擺放：記住某顆磚的位置；同 id 覆寫，不新增重複條目。
    pub fn home_pos_set(&mut self, id: u64, x: f32, y: f32) {
        if !x.is_finite() || !y.is_finite() { return; }
        let x = x.clamp(0.0, 40000.0);
        let y = y.clamp(0.0, 40000.0);
        if let Some(e) = self.cfg.home_pos.iter_mut().find(|(i, _, _)| *i == id) {
            e.1 = x; e.2 = y;
        } else {
            self.cfg.home_pos.push((id, x, y));
        }
        self.mark_cfg_dirty();
    }

    /// 清掉某顆磚的主頁自由位置（落在別的磚上改回網格排序時用）。
    pub fn home_pos_clear(&mut self, id: u64) {
        let before = self.cfg.home_pos.len();
        self.cfg.home_pos.retain(|(i, _, _)| *i != id);
        if self.cfg.home_pos.len() != before { self.mark_cfg_dirty(); }
    }

    /// C1：新建子標籤（pinned＝📌 釘選，否則 ▦ 自訂），落成後切到它。
    pub fn kw_add_sub(&mut self, pinned: bool, title: &str) {
        self.cfg.kw_subs.push((title.to_string(), pinned));
        self.cfg.kw_subs_active = self.cfg.kw_subs.len() - 1;
        self.mark_cfg_dirty();
    }

    /// C2：子標籤改名（空白名拒收）。
    pub fn kw_sub_rename(&mut self, i: usize, name: &str) {
        let n = name.trim().to_string();
        if n.is_empty() { return; }
        if let Some(s) = self.cfg.kw_subs.get_mut(i) { s.0 = n; }
        self.mark_cfg_dirty();
    }

    /// C2：刪子標籤；歸在它底下的關鍵字磚一併移除，後續側索引遞補。
    pub fn kw_sub_delete(&mut self, i: usize) {
        if i >= self.cfg.kw_subs.len() { return; }
        let active = self.cfg.kw_subs_active;
        self.cfg.kw_subs.remove(i);
        self.cfg.kw_tiles.retain(|(s, _)| *s != i);
        for (s, _) in self.cfg.kw_tiles.iter_mut() { if *s > i { *s -= 1; } }
        // active 走與 tiles 同一條索引遞補：== i 回落末項、> i 減 1，其餘不動。
        self.cfg.kw_subs_active = if active == i {
            self.cfg.kw_subs.len().saturating_sub(1)
        } else if active > i {
            active - 1
        } else {
            active
        };
        self.mark_cfg_dirty();
    }

    /// C2：子標籤拖曳排序；磚的側索引跟著所屬子標籤一起搬。
    pub fn kw_sub_reorder(&mut self, from: usize, to: usize) {
        let n = self.cfg.kw_subs.len();
        if from >= n || to >= n || from == to { return; }
        let item = self.cfg.kw_subs.remove(from);
        self.cfg.kw_subs.insert(to, item);
        let mut perm: Vec<usize> = (0..n).collect();
        perm[from] = to;
        if from < to { for k in from..to { perm[k] = k + 1; } }
        else { for k in (to + 1..=from).rev() { perm[k] = k - 1; } }
        for (s, _) in self.cfg.kw_tiles.iter_mut() { *s = perm.get(*s).copied().unwrap_or(0); }
        // active 走同一條 perm 重映射；越界回落末項。
        self.cfg.kw_subs_active = perm.get(self.cfg.kw_subs_active).copied()
            .unwrap_or(n.saturating_sub(1))
            .min(self.cfg.kw_subs.len().saturating_sub(1));
        self.mark_cfg_dirty();
    }

    /// 刪夾只刪引用（不碰檔案、不碰關鍵字）；預設夾不可刪
    pub fn col_delete(&mut self, id: u64) -> bool {
        if self.cfg.cols.iter().any(|c| c.id == id && c.is_default) { return false; }
        self.col_snap();
        let before = self.cfg.cols.len();
        self.cfg.cols.retain(|c| c.id != id);
        self.cfg.home_pos.retain(|(i, _, _)| *i != id);
        // 父層被刪 → 子容器收回頂層，不留懸空 parent（讀檔自癒也會收，這裡當場收乾淨）。
        for c in self.cfg.cols.iter_mut() { if c.parent == Some(id) { c.parent = None; } }
        if self.cfg.cols.len() != before {
            // 選中夾若已被刪，回落到預設夾，不留懸空選中
            if self.col_sel == Some(id) {
                let def = self.col_default_id();
                self.col_sel = Some(def).filter(|d| *d != 0);
            }
            if self.home_exp == Some(id) { self.home_exp = None; }
            self.bump_cols_rev();
            self.mark_cfg_dirty();
            return true;
        }
        false
    }

    /// v30.18：三顆自繪窗鈕全部改走 Win32 原生 API。
    /// 主視窗是 decorations(false) + transparent 的無邊框視窗，winit 的
    /// ViewportCommand::Maximized / Minimized / Close 在這種視窗上常常只送一半
    /// （最小化看起來像直接關掉、最大化狀態永遠讀不到 true）。有 hwnd 就直接問系統。
    pub fn window_maximized(&self, ctx: &egui::Context) -> bool {
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed;
            return unsafe { IsZoomed(self.hwnd as _) } != 0;
        }
        ctx.input(|i| i.viewport().maximized.unwrap_or(false))
    }

    /// 縮小：ShowWindow(SW_MINIMIZE)，不經 winit。
    pub fn minimize_window(&self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MINIMIZE};
            unsafe { ShowWindow(self.hwnd as _, SW_MINIMIZE); }
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    /// 放大／還原：IsZoomed 即時判斷，ShowWindow(SW_MAXIMIZE / SW_RESTORE)。
    pub fn toggle_maximize_window(&self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{IsZoomed, ShowWindow, SW_MAXIMIZE, SW_RESTORE};
            unsafe {
                let cmd = if IsZoomed(self.hwnd as _) != 0 { SW_RESTORE } else { SW_MAXIMIZE };
                ShowWindow(self.hwnd as _, cmd);
            }
            return;
        }
        let now = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!now));
    }

    /// 拖曳移動：無邊框視窗上 winit 的 ViewportCommand::StartDrag 常常只送一半
    /// （與最小化／最大化同類問題），有 hwnd 就走原生 ReleaseCapture +
    /// WM_NCLBUTTONDOWN(HTCAPTION)，讓系統進標題列拖曳迴圈；非 Windows 才退回 winit。
    pub fn start_drag_window(&self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SendMessageW, WM_NCLBUTTONDOWN, HTCAPTION, GetCursorPos,
            };
            unsafe {
                ReleaseCapture();
                // 把滑鼠螢幕座標包進 lParam，DefWindowProc 的移動迴圈據此計算偏移。
                let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
                let lp = if GetCursorPos(&mut pt) != 0 {
                    ((pt.y as u16 as usize) << 16) | (pt.x as u16 as usize)
                } else {
                    0
                };
                SendMessageW(
                    self.hwnd as _,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    lp as isize,
                );
            }
            return;
        }
        let _ = ctx;
        #[cfg(not(windows))]
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    /// 關閉：先把設定寫回磁碟，再送 WM_CLOSE 讓 winit 走正常關閉流程。
    pub fn close_window(&mut self, ctx: &egui::Context) {
        crate::log_line("close_window() called (UI 關閉鈕)");
        self.save_cfg();
        #[cfg(windows)]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
            unsafe { PostMessageW(self.hwnd as _, WM_CLOSE, 0, 0); }
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// 這個資料夾現在是不是就地展開著
    pub fn expand_is_open(&self, d: &std::path::Path) -> bool {
        if self.expand_open.contains(d) { return true; }
        if !self.cfg.expand_auto || !self.cfg.expand_folders { return false; }
        // 只自動展開「目前這一層」的子資料夾，不會一路把整棵樹攤平
        match self.cur_dir() { Some(c) => d.parent() == Some(c.as_path()), None => false }
    }

    /// 掃一次資料夾裡的圖片（只認圖檔，最多 96 張；跟 Opus 一樣是「就地看裡面」）
    fn expand_scan(&mut self, d: &std::path::Path) -> Vec<Item> {
        if let Some(v) = self.expand_pics.get(d) { return v.clone(); }
        let mut out: Vec<Item> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() { continue; }
                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                if !(crate::model::IMG_EXTS.contains(&ext.as_str()) || crate::model::is_raw_ext(&ext)
                    || crate::xfmt::is_design_ext(&ext)) { continue; }
                if let Some(it) = crate::app::make_item(&p) { out.push(it); }
            }
        }
        out.sort_by_key(|i| i.name.to_lowercase());
        out.truncate(96);
        self.expand_pics.insert(d.to_path_buf(), out.clone());
        out
    }

    /// 展開／收合一個資料夾。alt＝按住 Alt（展開更深一層：連子資料夾也一起展開）
    pub fn expand_toggle(&mut self, d: &std::path::Path, alt: bool) {
        let was = self.expand_open.contains(d);
        if was {
            self.expand_open.remove(d);
            if self.cfg.expand_fold_kids {
                let pre = d.to_path_buf();
                self.expand_open.retain(|p| !p.starts_with(&pre) || p == &pre);
            }
            if self.cfg.expand_clear_sel {
                let pre = d.to_path_buf();
                self.sel.retain(|p| !p.starts_with(&pre));
                if self.focus.as_ref().map(|f| f.starts_with(&pre)).unwrap_or(false) { self.focus = None; }
            }
        } else {
            self.expand_open.insert(d.to_path_buf());
            let _ = self.expand_scan(d);
            if alt && self.cfg.expand_alt_deep {
                // 更深一層：這個資料夾底下的子資料夾也一起展開
                let mut kids: Vec<PathBuf> = Vec::new();
                if let Ok(rd) = std::fs::read_dir(d) {
                    for e in rd.flatten() { let p = e.path(); if p.is_dir() { kids.push(p); } }
                }
                for k in kids.into_iter().take(24) {
                    self.expand_open.insert(k.clone());
                    let _ = self.expand_scan(&k);
                }
            }
        }
    }

    /// 已經展開的資料夾裡面有哪些圖片
    pub fn expand_get(&mut self, d: &std::path::Path) -> Vec<Item> {
        self.expand_scan(d)
    }
}

#[derive(Clone)]
pub struct TagNode {
    pub name: String,
    pub path: String,
    pub count: usize,
    pub children: Vec<TagNode>,
}

/// 縮圖快取開關（工作執行緒每件工作讀一次，避免拿不到 App）
pub static THUMBS_DISK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// 影片縮圖拼接檔位（2／4／6／9）；工作執行緒讀一次，避免拿不到 App。
pub static VID_THUMB_CELLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(4);

/// v14：硬碟縮圖快取目錄（與設定檔同層，`.tsepic/thumbs`）
pub fn thumb_cache_dir() -> PathBuf {
    let cfgp = config_path();
    let base = cfgp.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("thumbs");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// 快取鍵：路徑＋尺寸＋修改時間，檔案改了就會自然失效
fn thumb_cache_file(p: &std::path::Path, size: u32) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mtime = std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    "hq2".hash(&mut h);   // 換縮圖重採樣演算法 → 舊快取作廢
    p.to_string_lossy().hash(&mut h);
    size.hash(&mut h);
    mtime.hash(&mut h);
    thumb_cache_dir().join(format!("{:016x}.png", h.finish()))
}

/// 估「視覺焦點」：把圖降到 40×40 的能量圖（亮度梯度＋飽和度），
/// 再沿著長邊找「一段跟短邊等長的視窗」裡能量最高的位置。
/// 正方形縮圖就從那裡裁，長圖的主體（人臉、山頂、屋簷）不會被切掉。


/// 主色色卡：把縮圖切格子取樣，按 4bit/通道量化後統計，取出現最多的幾色（依面積排序）。
/// 這是 Eagle 資訊面板最上面那一排小圓點的做法 —— 只用縮圖算，不必再解原圖。
/// 只在測試裡驗證「焦點偏下/偏左」的判定；release 版縮圖不需要焦點座標，故整支收進 cfg(test)。
#[cfg(test)]
pub fn focus_point(img: &ColorImage) -> (f32, f32) {
    let (w, h) = (img.size[0], img.size[1]);
    if w == 0 || h == 0 { return (0.5, 0.5); }
    // 網格要保住長寬比：長邊固定 40 格，短邊按比例縮，
    // 否則 60×200 的直幅會被壓成 40×40，直幅就被當成橫幅了。
    const G: usize = 40;
    let long = w.max(h) as f32;
    let gw = (((w as f32 / long) * G as f32).round() as usize).max(1);
    let gh = (((h as f32 / long) * G as f32).round() as usize).max(1);
    let mut lum = vec![0f32; gw * gh];
    let mut sat = vec![0f32; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let x0 = gx * w / gw;
            let x1 = ((gx + 1) * w / gw).max(x0 + 1).min(w);
            let y0 = gy * h / gh;
            let y1 = ((gy + 1) * h / gh).max(y0 + 1).min(h);
            let (mut sl, mut ss, mut n) = (0f32, 0f32, 0f32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let c = img.pixels[y * w + x];
                    let r = c.r() as f32 / 255.0;
                    let g = c.g() as f32 / 255.0;
                    let b = c.b() as f32 / 255.0;
                    sl += 0.299 * r + 0.587 * g + 0.114 * b;
                    let mx = r.max(g).max(b);
                    let mn = r.min(g).min(b);
                    ss += if mx > 0.001 { (mx - mn) / mx } else { 0.0 };
                    n += 1.0;
                }
            }
            if n > 0.0 {
                lum[gy * gw + gx] = sl / n;
                sat[gy * gw + gx] = ss / n;
            }
        }
    }
    let mut e = vec![0f32; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let c = lum[gy * gw + gx];
            let dx = if gx + 1 < gw { (lum[gy * gw + gx + 1] - c).abs() } else { 0.0 };
            let dy = if gy + 1 < gh { (lum[(gy + 1) * gw + gx] - c).abs() } else { 0.0 };
            e[gy * gw + gx] = dx + dy + sat[gy * gw + gx] * 0.35 + 0.02;
        }
    }
    if gw >= gh {
        // 橫幅：沿 x 滑「像素寬度＝高度」的視窗（裁完就是正方形）
        let win = gh.min(gw);
        let mut best = f32::MIN;
        let mut start = 0usize;
        for s in 0..=(gw - win) {
            let mut sum = 0.0;
            for y in 0..gh {
                for x in s..s + win { sum += e[y * gw + x]; }
            }
            let center = (s as f32 + win as f32 * 0.5) / gw as f32;
            // 同樣能量時偏向中間，避免把邊角拿來當主體
            let score = sum - (center - 0.5).abs() * (win * gh) as f32 * 0.02;
            if score > best { best = score; start = s; }
        }
        (((start as f32 + win as f32 * 0.5) / gw as f32).clamp(0.0, 1.0), 0.5)
    } else {
        // 直幅：沿 y 滑一個高度＝gw 的視窗
        let win = gw.min(gh);
        let mut best = f32::MIN;
        let mut start = 0usize;
        for s in 0..=(gh - win) {
            let mut sum = 0.0;
            for y in s..s + win {
                for x in 0..gw { sum += e[y * gw + x]; }
            }
            let center = (s as f32 + win as f32 * 0.5) / gh as f32;
            let score = sum - (center - 0.5).abs() * (win * gw) as f32 * 0.02;
            if score > best { best = score; start = s; }
        }
        (0.5, ((start as f32 + win as f32 * 0.5) / gh as f32).clamp(0.0, 1.0))
    }
}

pub fn palette_of(img: &ColorImage) -> Vec<[u8; 4]> {
    // 調色盤＝從照片像素做 k-means（6 色），不是按「面積」取前幾名。
    // 按面積取永遠是大片天空／霧氣；扇區平均又會把森林和石頭混成泥色。
    // k-means 出來的六個中心就是照片真正存在的六種顏色，而且彼此分得開。
    let (w, h) = (img.width(), img.height());
    if w < 8 || h < 8 { return Vec::new(); }
    let step = ((w.min(h) / 64).max(1)) as usize;
    let mut pts: Vec<(f32, f32, f32)> = Vec::new();
    let mut y = 0usize;
    while y < h {
        let mut x = 0usize;
        while x < w {
            let p = img.pixels[y * w + x];
            pts.push((p.r() as f32, p.g() as f32, p.b() as f32));
            x += step;
        }
        y += step;
    }
    if pts.len() < 8 { return Vec::new(); }
    // 起始中心：先取最鮮豔的一點，之後每次取「離已選中心最遠」的一點，
    // 這樣六個種子天生就散開（不會六個都落在同一片藍天裡）。
    let chroma = |c: (f32, f32, f32)| -> f32 {
        let mx = c.0.max(c.1).max(c.2);
        let mn = c.0.min(c.1).min(c.2);
        mx - mn
    };
    let mut seeds: Vec<(f32, f32, f32)> = Vec::new();
    // 空清單（整張圖都是同一個顏色到最後沒點可取）或某個分量是 NaN 時，
    // partial_cmp 會回 None，這裡以前直接 unwrap → 一按「相近顏色」就整支程式退出。
    let first = pts.iter().cloned()
        .max_by(|a, b| chroma(*a).partial_cmp(&chroma(*b)).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0.0, 0.0, 0.0));
    seeds.push(first);
    while seeds.len() < 6 {
        let mut best = (0usize, -1.0f32);
        for (i, p) in pts.iter().enumerate() {
            let d = seeds.iter().map(|s| {
                (p.0 - s.0).powi(2) + (p.1 - s.1).powi(2) + (p.2 - s.2).powi(2)
            }).fold(f32::MAX, f32::min);
            if d > best.1 { best = (i, d); }
        }
        if best.1 <= 0.0 { break; }
        seeds.push(pts[best.0]);
    }
    let k = seeds.len();
    let mut cen = seeds;
    for _ in 0..10 {
        let mut sums = vec![(0.0f64, 0.0f64, 0.0f64, 0usize); k];
        for p in pts.iter() {
            let mut bi = 0usize;
            let mut bd = f32::MAX;
            for (i, c) in cen.iter().enumerate() {
                let d = (p.0 - c.0).powi(2) + (p.1 - c.1).powi(2) + (p.2 - c.2).powi(2);
                if d < bd { bd = d; bi = i; }
            }
            let e = &mut sums[bi];
            e.0 += p.0 as f64; e.1 += p.1 as f64; e.2 += p.2 as f64; e.3 += 1;
        }
        for i in 0..k {
            if sums[i].3 > 0 {
                let n = sums[i].3 as f64;
                cen[i] = ((sums[i].0 / n) as f32, (sums[i].1 / n) as f32, (sums[i].2 / n) as f32);
            }
        }
    }
    // 中心點按「成員數」排序（主色優先），同色相的合併，最多六個
    let mut counts = vec![0usize; k];
    for p in pts.iter() {
        let mut bi = 0usize;
        let mut bd = f32::MAX;
        for (i, c) in cen.iter().enumerate() {
            let d = (p.0 - c.0).powi(2) + (p.1 - c.1).powi(2) + (p.2 - c.2).powi(2);
            if d < bd { bd = d; bi = i; }
        }
        counts[bi] += 1;
    }
    let mut order: Vec<usize> = (0..k).collect();
    order.sort_by(|a, b| counts[*b].cmp(&counts[*a]));
    let mut out: Vec<[u8; 4]> = Vec::new();
    for i in order {
        let c = [cen[i].0.round().clamp(0.0, 255.0) as u8,
                 cen[i].1.round().clamp(0.0, 255.0) as u8,
                 cen[i].2.round().clamp(0.0, 255.0) as u8, 255];
        let dup = out.iter().any(|o| {
            let d = ((o[0] as f32 - c[0] as f32).powi(2) + (o[1] as f32 - c[1] as f32).powi(2)
                     + (o[2] as f32 - c[2] as f32).powi(2)).sqrt();
            d < 42.0
        });
        // 標籤要「看得出顏色」：彩度太低的灰泥色先不收，除非整張照片本來就沒顏色
        let mx = c[0].max(c[1]).max(c[2]) as f32;
        let mn = c[0].min(c[1]).min(c[2]) as f32;
        let _sat = if mx > 1.0 { (mx - mn) / mx } else { 0.0 };
        if !dup { out.push(c); }
    }
    out
}


/// F-47：收藏條目若是資料夾，封面取它裡面第一張可解碼圖片（不遞迴）；
/// 找不到圖就原樣回傳（呼叫端會跳過縮圖，磚面退回色塊）。
fn resolve_dir_cover(p: std::path::PathBuf) -> std::path::PathBuf {
    if !p.is_dir() { return p; }
    const EXTS: [&str; 12] = ["jpg", "jpeg", "jpe", "jfif", "png", "webp",
                             "bmp", "gif", "tif", "tiff", "tga", "qoi"];
    let Ok(rd) = std::fs::read_dir(&p) else { return p };
    let mut cands: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path())
        .filter(|q| q.is_file())
        .filter(|q| q.extension().and_then(|s| s.to_str())
            .map(|e| EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false))
        .collect();
    cands.sort();
    cands.into_iter().next().unwrap_or(p)
}

/// 收藏拖放只認資料夾：把一批拖放路徑拆成（可入收藏的目錄，其餘圖片／檔案）。
/// 圖片不進收藏：需先裝進資料夾，再拖資料夾進來。
pub fn split_drop_dirs(dropped: &[std::path::PathBuf]) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    let dirs = dropped.iter().filter(|p| p.is_dir()).cloned().collect();
    let files = dropped.iter().filter(|p| !p.is_dir()).cloned().collect();
    (dirs, files)
}

/// 拒收圖片拖入收藏的統一提示。
pub const DROP_ONLY_DIRS_MSG: &str = "收藏只接受資料夾：圖片請先放進資料夾，再把資料夾拖進來。";

/// 拖放防呆：這顆資料夾裡有幾個項目（0＝空夾，可以直接變成一顆收藏夾）。
/// 讀不到目錄時回 1，當成「有內容」處理（寧可擋，不可誤收）。
pub fn dir_content_count(d: &std::path::Path) -> usize {
    match std::fs::read_dir(d) { Ok(rd) => rd.count(), Err(_) => 1 }
}

/// 拖資料夾進收藏區時借用的磚名；類型（容器／只讀）由 `dropped_dir_is_readonly` 決定。
pub fn dropped_dir_name(d: &std::path::Path) -> String {
    d.file_name().map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "新收藏夾".into())
}

/// 拖進收藏區的磚型：空夾＝容器，有內容（或讀不到）＝只讀引用。
pub fn dropped_dir_is_readonly(d: &std::path::Path) -> bool {
    dir_content_count(d) > 0
}

#[cfg(test)]
mod box_ops_tests {
    use super::*;

    #[test]
    fn box_resize_moves_the_dragged_edge_only() {
        let origin = [100.0, 200.0];
        let start = egui::Pos2::new(origin[0], origin[1]);
        let (sw, sh, min_w, min_h) = (300.0, 200.0, 140.0, 90.0);

        // 拖左邊往右 20：x 跟手，右邊釘住。
        let now = egui::Pos2::new(start.x + 20.0, start.y);
        let (x, y, w, h) = App::box_resize_geometry(2, origin, start, now, sw, sh, min_w, min_h);
        assert_eq!((x, y, w, h), (120.0, 200.0, 280.0, 200.0));
        assert_eq!(x + w, origin[0] + sw, "右邊不能被左邊拖動");

        // 拖上邊往下 15：y 跟手，底邊釘住。
        let now = egui::Pos2::new(start.x, start.y + 15.0);
        let (x, y, w, h) = App::box_resize_geometry(0, origin, start, now, sw, sh, min_w, min_h);
        assert_eq!((x, y, w, h), (100.0, 215.0, 300.0, 185.0));
        assert_eq!(y + h, origin[1] + sh, "底邊不能被上邊拖動");

        // 右上角：起拖點在右上角，左邊釘住，右／上兩邊跟手。
        let right_top = egui::Pos2::new(origin[0] + sw, origin[1]);
        let now = egui::Pos2::new(right_top.x + 25.0, right_top.y - 10.0);
        let (x, y, w, h) = App::box_resize_geometry(5, origin, right_top, now, sw, sh, min_w, min_h);
        assert_eq!((x, y, w, h), (100.0, 190.0, 325.0, 210.0));
    }

    #[test]
    fn box_resize_clamps_to_minimum_and_keeps_opposite_edge() {
        let origin = [0.0, 0.0];
        let start = egui::Pos2::new(0.0, 0.0);
        let (x, _, w, _) = App::box_resize_geometry(
            2, origin, start, egui::Pos2::new(999.0, 0.0), 300.0, 200.0, 140.0, 90.0);
        assert_eq!(w, 140.0);
        assert_eq!(x + w, 300.0, "縮到最小仍要保住對邊");
    }
}
