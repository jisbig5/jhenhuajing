// 配置資料結構／預設值／遷移／設定檔 IO（由 app.rs 機械搬入，include! 嵌入同一模塊，零語義改動）

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub roots: Vec<PathBuf>,
    pub theme: String,
    /// 外觀版本：舊使用者設定（theme_ver 缺省 0）在啟動時遷移到 PhotoImpact X3 主題
    #[serde(default)]
    pub theme_ver: u8,
    /// v30.173：佈局版本。舊設定檔沒有這欄（=0）時，啟動就把停駐欄套成
    /// 「所有面板都顯示、側邊停駐欄自動摺疊」這個預設佈局，只遷移一次。
    #[serde(default)]
    pub layout_ver: u8,
    pub view: String,
    /// ribbon 目前選中的選項卡（空字串＝跟著 view 走）
    pub ribbon: String,
    /// LUT 庫根目錄（可多個）：像媒體庫一樣自動掃描、自動更新
    #[serde(default)]
    pub lut_roots: Vec<std::path::PathBuf>,
    /// 使用者自訂的工作區選項卡（每張＝跟「收藏」葉完全一樣的另一個入口）。
    /// 這裡只存名字：改名不影響收藏系統，工作區裡的資料夾與收藏資料完全同步。
    #[serde(default)]
    pub custom_tabs: Vec<String>,
    /// 文件模式功能區「收藏」主標籤可新建多張（臨時入口，不進收藏樹／關鍵字樹）。
    /// 每張一個名字；畫面 key 用 `dfav{索引}` 指向這裡，與圖片模式 custom_tabs 完全隔離。
    #[serde(default)]
    pub doc_main_tabs: Vec<String>,
    /// ribbon 功能區是否收起（雙擊空白處切換，照 Office）
    #[serde(default)]
    pub rib_collapsed: bool,
    /// v1.200.1：主葉目前頁碼點（重啟保持；頁是 cols order 的切片）。
    #[serde(default)]
    pub home_page: usize,
    /// v1.200.1：每頁滾動偏移（按頁存，重啟保持）。
    #[serde(default)]
    pub home_scroll: std::collections::HashMap<usize, f32>,
    /// v1.200.2：主葉預設最少頁數（磚不足時仍保留的頁數下限；舊配置缺欄補 5）。
    #[serde(default = "d_home_pages_min")]
    pub home_pages_min: usize,
    /// 主葉每頁磚數（0＝自動；3–6 指定值；舊配置缺欄補 0）。
    #[serde(default)]
    pub home_per_page: usize,
    /// w11 盒子（分組）折疊清單：組名即盒子名；列在這裡的盒子收成膠囊，其餘展開。
    /// 盒子不另存成員、不進收藏樹，成員歸屬仍讀 `Col.group`。舊配置缺欄回落空。
    #[serde(default)]
    pub home_box_collapsed: Vec<String>,
    /// 盒子位置鎖定清單（WitchDrawer BoxPositionLockStateStore）：鎖住後整盒不能拖動、
    /// 四邊四角也不能縮放；右鍵「鎖定位置／解鎖」切換。只存盒名引用，不碰檔案。
    #[serde(default)]
    pub home_box_locked: Vec<String>,
    /// 獨立盒子名清單：允許還沒有成員磚的空盒子先建好。成員歸屬仍讀 `Col.group`；
    /// 渲染時盒子集合＝此清單 ∪ 成員磚所屬組。
    #[serde(default)]
    pub home_boxes: Vec<String>,
    /// w11 盒子面板記憶尺寸：(盒名, 面板寬, 面板高)。未記錄的盒用成員網格貼合預設尺寸；
    /// 成員磚本身大小不隨面板縮放，只在框內按寬重排。舊配置缺欄回落空。
    #[serde(default)]
    pub home_box_size: Vec<(String, f32, f32)>,
    /// w11 盒子面板自由位置：(盒名, 面板左上角 x, y)。座標為「主頁虛擬畫布」座標，
    /// 原點＝內容區左上、x 含翻頁位移（同磚的 home_pos）；未記錄的盒走槽位流式落位。
    /// 舊配置缺欄回落空。
    #[serde(default)]
    pub home_box_pos: Vec<(String, f32, f32)>,
    /// w11 盒子所在主頁頁號：(盒名, 頁號)。盒子可跨頁拖拽——拖到左右邊緣翻頁後放手，
    /// 整盒（連同成員）就住在那一頁；頁號單獨存，換視窗寬度重算頁寬也不會跑頁。
    /// 座標仍是 `home_box_pos`（頁內局部），未記錄頁號的盒照成員槽位所在頁落位。
    #[serde(default)]
    pub home_box_page: Vec<(String, usize)>,
    /// 主葉頁面指示點是否顯示（舊配置缺欄補 true）。
    #[serde(default = "d_home_dots")]
    pub home_dots: bool,
    pub tags: Vec<String>,
    pub aliases: HashMap<String, String>,
    pub author: String,
    pub copyright: String,
    pub history: Vec<PathBuf>,
    pub thumb_size: f32,
    /// 影片縮圖拼接檔位：2／4／6／9 張關鍵幀拼成一張；只管縮圖，懸停預覽固定顯示全部。
    #[serde(default = "d_vid_thumb_cells")]
    pub vid_thumb_cells: u8,
    /// 圖片牆滑過大預覽卡的長邊上限（px）；在設定裡可調
    pub hover_prev: f32,
    /// 圖片牆滑過要不要彈完整預覽卡（設定與工具列「縮圖」選單共用）
    #[serde(default = "default_true")]
    pub hover_prev_on: bool,
    /// 縮圖特效（照 Picrand 的縮圖設定）：圓角、間距、陰影、選中發光
    #[serde(default = "d_radius")]
    pub thumb_radius: f32,
    #[serde(default = "d_gap")]
    pub thumb_gap: f32,
    /// v30.175：自適應視圖專用的圖片間距（4～60）。跟瀑布流的 thumb_gap 分開，
    /// 使用者要求「自適應調間距要單獨設置、不能跟瀑布流共用」。
    #[serde(default = "d_fit_gap")]
    pub fit_gap: f32,
    /// 網格視圖（照 YiziView 的增強型圖像網格）自己的縮圖邊長與間距，
    /// 完全獨立於瀑布流的 thumb_size／thumb_gap 與自適應的 fit_gap。
    #[serde(default = "d_grid_size")]
    pub grid_size: f32,
    #[serde(default = "d_grid_gap")]
    pub grid_gap: f32,
    /// 三個縮圖視圖各自的「關鍵字」開關（顯示縮圖上的關鍵字膠囊）
    #[serde(default = "d_true")]
    pub kw_grid: bool,
    #[serde(default = "d_true")]
    pub kw_fit: bool,
    #[serde(default = "d_true")]
    pub kw_mason: bool,
    /// 其餘檢視（清單／詳細／圖片牆…）的「關鍵字標籤」開關
    #[serde(default = "d_true")]
    pub kw_other: bool,
    /// v30.231：側欄「待分類」只列目前這個資料夾（關＝全資料庫的未標關鍵字照片）
    #[serde(default)]
    pub untagged_cur_dir: bool,
    /// 普通視圖自己的「圖片陰影」強度（0＝無、越大越深）；跟其它視圖的縮圖陰影完全分開
    #[serde(default = "d_plain_shadow")]
    pub plain_shadow: f32,
    /// 普通視圖的關鍵字標籤位置：true＝追蹤（自己找空白帶）、false＝預設（舊排版、貼最右格線）
    #[serde(default = "d_true")]
    pub plain_kw_track: bool,
    /// 普通視圖（LightCraft 正方形格狀檢視）的「顯示檔名與格式」
    #[serde(default)]
    pub plain_names: bool,
    /// 普通視圖的「評分與旗標」：auto（有評分／滑過時）／always／never
    #[serde(default)]
    pub plain_badges: String,
    #[serde(default = "d_shadow")]
    pub thumb_shadow: String,
    #[serde(default = "default_true")]
    pub thumb_glow: bool,
    /// v30.18：PicRand gallery.colorRef —— 最近色名要用哪一池參照色
    /// "traditional"＝中＋日傳統色、"pantone"＝商用色票、"all"＝全部
    #[serde(default = "d_color_ref")]
    pub color_ref: String,
    /// 瀏覽過渡動畫（照 Directory Opus 的「過渡動畫」）
    #[serde(default = "default_true")]
    pub anim_on: bool,
    #[serde(default = "d_anim_in")]
    pub anim_in: String,
    #[serde(default = "d_anim_up")]
    pub anim_up: String,
    #[serde(default = "d_anim_back")]
    pub anim_back: String,
    #[serde(default = "d_anim_fwd")]
    pub anim_fwd: String,
    #[serde(default = "d_anim_other")]
    pub anim_other: String,
    /// 過渡動畫播放速度倍率（1.0＝原本時長；越大越快）
    #[serde(default = "d_anim_speed")]
    pub anim_speed: f32,
    /// 瀑布流固定欄數（0＝自動，按縮圖大小算）
    #[serde(default)]
    pub mason_cols: u8,
    /// 網格檢視的格子縱橫比（照 YiziView 的增強型圖像網格）：1:1／16:9／9:16／4:3／3:4
    #[serde(default = "d_wall_ratio")]
    pub wall_ratio: String,
    #[serde(default = "default_true")]
    pub expand_folders: bool,
    /// 「自動展開子資料夾」：開啟後，目前資料夾底下的每個子資料夾都直接就地展開
    ///（工具列那顆資料夾鈕切換的就是這個；只開 expand_folders 還要一顆顆點才會展開）
    #[serde(default)]
    pub expand_auto: bool,
    /// 「按住 Alt ＋ 單擊展開按鈕以展開更深一層」
    #[serde(default = "default_true")]
    pub expand_alt_deep: bool,
    /// 「摺疊時清除摺疊資料夾中的選取項」
    #[serde(default)]
    pub expand_clear_sel: bool,
    /// 「摺疊時摺疊資料夾中的子資料夾」
    #[serde(default = "default_true")]
    pub expand_fold_kids: bool,
    /// 「父資料夾使用子資料夾的行內顏色」：展開出來的圖片墊一層底色
    #[serde(default = "default_true")]
    pub expand_tint: bool,
    pub viewer_h: f32,
    pub recursive: bool,
    /// v8：中控面板改走 既有設計 邏輯（先列子資料夾、預設不遞迴）時的一次性遷移旗標
    /// v8：清掉舊版「導覽過就自動加進 roots」留下的磁碟根條目時用（一次性）
    #[serde(default)]
    pub roots_cleaned: bool,
    /// v1.197 H5：使用者是否曾經成功加入過根目錄。fresh（false）且 roots 為空 → 不回填預設根，
    /// 顯示無根落區；seen=true 後所有根失效（拔碟／路徑沒了）才保留回填，並在概況行提示。
    #[serde(default)]
    pub roots_seen: bool,
    pub group: String,
    pub desc: bool,
    /// v30.7：每個資料夾被開啟過幾次（面板上的「常用」自動清單用）
    #[serde(default)]
    pub dir_visits: HashMap<String, u32>,
    /// v30.4：記住上次用的排序方式（重開程式不用每次重選）
    #[serde(default = "d_sort_key")]
    pub sort: String,
    /// v30.4：手動排序——每個資料夾各自記住一組檔名順序
    ///（鍵＝資料夾完整路徑，值＝檔名由前到後）。搬資料夾或改檔名就自然失效，
    /// 不影響其他資料夾，也不會寫進照片本身。
    #[serde(default)]
    pub manual_order: HashMap<String, Vec<String>>,
    pub overlay: bool,
    /// v30.5：設定視窗換葉的過渡動畫（照「首選項葉面」那組：none/fade/slide/flip）
    #[serde(default = "d_set_anim")]
    pub set_anim: String,
    /// 檔名自動簡→繁（僅改名，不動內容）
    pub auto_trad_filename: bool,
    /// 收藏夾（Firefox 式樹狀書籤：資料夾／照片／群組資料夾）
    #[serde(default)]
    pub bookmarks: Vec<BmNode>,
    /// 新的「釘選板」：完全獨立的一套收藏（不與舊書籤、工作區互通）
    #[serde(default)]
    pub pin_tree: Vec<BmNode>,
    /// 主「收藏」葉的樹（在自訂工作區裡時，bookmarks 暫時換成那一葉的樹，主樹放這裡）
    #[serde(default)]
    pub fav_main: Vec<BmNode>,
    /// 新的獨立收藏面板（v1.144）：不與上面的書籤樹／釘選板互通。
    #[serde(default)]
    pub fav2: Vec<FavNode>,
    /// v1.148：收藏夾（方案版）——兩層結構鎖死，只存圖片引用，不寫 XMP
    #[serde(default)]
    pub cols: Vec<Col>,
    #[serde(default)]
    pub cols_next: u64,
    /// v1.197：收藏寫層版本號（cfg 側鏡像）。遷移在 Config 方法內完成，末尾在此 bump；
    /// App 側 cols_rev 啟動時從此同步，寫函數兩側一起加。
    #[serde(default)]
    pub cols_rev: u64,
    /// v1.200：收藏夾首次遷移標記。true 後 cols_migrate 不再自動回填預設夾；
    /// 用戶把收藏夾全刪光後走空態，不重建。
    #[serde(default)]
    pub cols_inited: bool,
    /// 文件模式虛擬群組收藏（與圖片 Col 完全分開；只記參照，不搬檔）。
    #[serde(default)]
    pub doc_groups: Vec<crate::docbook::DocGroup>,
    #[serde(default)]
    pub doc_next: u64,
    /// 文件「主頁」專屬收藏夾：與瀏覽頁的 doc_groups 是兩批完全獨立的資料，
    /// 主頁磚只讀這份，拖放／新增／改名／刪除都不會影響瀏覽頁收藏夾，反之亦然。
    #[serde(default)]
    pub doc_home_favs: Vec<crate::docbook::DocGroup>,
    #[serde(default)]
    pub doc_home_next: u64,
    /// 文件「地址欄收藏菜單」專屬收藏夾：地址欄「▼ → 收藏欄 ▶」飛出視圖的唯一資料源。
    /// 與瀏覽頁 Ribbon 的 doc_groups、主頁的 doc_home_favs 三者完全隔離：
    /// 只由地址欄菜單自己新增／拖入／讀取，任一方增刪改名都不影響另外兩方。
    #[serde(default)]
    pub doc_addr_favs: Vec<crate::docbook::DocGroup>,
    #[serde(default)]
    pub doc_addr_next: u64,
    // ── 文件主頁：圖標自由擺放 + 盒子（全部獨立於圖片 app.home_pos / home_box_*，絶不互通）──
    /// 文件主頁磚自由擺放座標：(磚 id, x, y)；主頁虛擬畫布絕對座標，x 含翻頁位移。
    /// 只服務文件主頁，與圖片的 `home_pos`、Ribbon 收藏帶座標都不相通。
    #[serde(default)]
    pub doc_home_pos: Vec<(u64, f32, f32)>,
    /// 文件主頁盒子名清單（分組即盒子；空盒也先建好）。成員歸屬讀 `DocGroup` 之外的
    /// 盒子指派表 `doc_home_box_members`，不進瀏覽頁收藏 doc_groups。
    #[serde(default)]
    pub doc_home_boxes: Vec<String>,
    /// 文件主頁盒子折疊清單：列在這裡的盒子收成膠囊。
    #[serde(default)]
    pub doc_home_box_collapsed: Vec<String>,
    /// 文件主頁盒子位置鎖定清單：鎖住後不能拖動／縮放。只存盒名引用。
    #[serde(default)]
    pub doc_home_box_locked: Vec<String>,
    /// 文件主頁盒子成員：(盒名, 磚 id 列表)。一個磚只屬一個盒。
    #[serde(default)]
    pub doc_home_box_members: Vec<(String, Vec<u64>)>,
    /// 文件主頁盒子面板記憶尺寸：(盒名, 寬, 高)。
    #[serde(default)]
    pub doc_home_box_size: Vec<(String, f32, f32)>,
    /// 文件主頁盒子面板自由位置：(盒名, x, y)；畫布座標，含翻頁位移。
    #[serde(default)]
    pub doc_home_box_pos: Vec<(String, f32, f32)>,
    /// 文件主頁盒子所在頁號：(盒名, 頁號)；跨頁拖放手時寫。
    #[serde(default)]
    pub doc_home_box_page: Vec<(String, usize)>,
    /// 文件模式壓縮設定（存檔；右鍵「壓縮」用這份已保存的設定）。
    #[serde(default)]
    pub doc_zip: crate::docbook::DocZip,
    /// 文件模式常用目錄書籤（Double Commander Hot Directories；只記參照，不搬檔）。
    #[serde(default)]
    pub doc_hot_dirs: Vec<crate::docbook::DocHotDir>,
    /// 文件模式雙視窗工作階段（Double Commander cm_SaveTabs）：退出自動存、進入自動還原。
    #[serde(default)]
    pub doc_session_auto: Option<crate::docbook::DocSession>,
    /// 文件模式命名工作階段（使用者 Ctrl+Shift+S 手動存檔）。
    #[serde(default)]
    pub doc_sessions: Vec<crate::docbook::DocSession>,
    /// 文件模式會話回收桶（Pulse closedWindows：最近刪除的會話，最多 5 筆）。
    /// 獨立於 doc_sessions，不進 ribbon 色塊帶；重啟後仍可還原。
    #[serde(default)]
    pub doc_session_trash: Vec<crate::docbook::DocSession>,
    /// 文件模式分裝箱（FileOrganizer BoxItem；只記目標資料夾，不搬檔）。
    #[serde(default)]
    pub doc_boxes: Vec<crate::docbook::DocBox>,
    /// 多欄瀏覽器已儲存的濾鏡（只篩顯示，_GROUPS／收藏資料一個字不改）。
    #[serde(default)]
    pub doc_pb_lenses: Vec<crate::docbook::PbLens>,
    /// 分裝箱拖放預設模式：false＝移動，true＝複製（FileOrganizer 模式藥丸）。
    #[serde(default)]
    pub doc_box_copy: bool,
    /// v1.200.3：舊主葉排序偏好（name／count）已退役。此欄僅供一次性遷移讀取：
    /// `migrate_home_sort_order` 把舊顯示序固化進 `order` 後清空，之後不再寫回；
    /// 舊 JSON 殘留鍵由 serde 靜默忽略。
    #[serde(default)]
    pub home_sort: String,
    /// v1.193（F1 前置落地）：每個資料夾的視圖狀態記憶；LRU 上限 500。
    #[serde(default)]
    pub view_state: HashMap<PathBuf, ViewState>,
    #[serde(default = "d_fav2_next")]
    pub fav2_next: u64,
    /// v1.190（V1）：設定檔結構版本。舊檔讀不到此欄＝0，載入時視為 146；新寫一律 148。
    /// 不靠檔名、不靠 exe 版本推斷。
    #[serde(default)]
    pub schema: u32,
    /// v1.190（舊鍵相容，只讀）：上一輪試探性遷移標記；存在即視為已遷移，不重跑。
    #[serde(default)]
    pub fav_merge_v147: bool,
    /// v1.190（收藏數據模型定稿）：一次性遷移 `migrate_legacy_favs_v1` 已跑過的冪等鍵。
    /// 舊欄位（bookmarks／fav2／custom_favs／pin_tree）保留只讀，不再寫、不再顯示。
    #[serde(default)]
    pub col_mig_v1: bool,
    /// 僅記憶體：本次啟動是否從 config.json.bak 還原（不落盤）。
    #[serde(skip)]
    pub restored_from_bak: bool,
    /// 收藏面板折疊狀態（照 LumaShot 的剪貼板折疊：收成右側三張疊卡）
    #[serde(default)]
    pub fav2_fold: bool,
    #[serde(default = "d_tile")]
    pub fav2_tile: String,
    /// 每個自訂工作區（葉籤）自己的收藏樹：跟主收藏完全獨立，互不同步
    #[serde(default)]
    pub custom_favs: Vec<Vec<BmNode>>,
    /// 子工作區：每張葉籤的父葉籤索引（usize::MAX＝頂層）。長度跟 custom_tabs 對齊。
    #[serde(default)]
    pub custom_sub: Vec<usize>,
    /// 每個二級子類的內容範圍：指向 `cfg.cols` 的 Col id；`None`＝該葉全部。
    /// 長度跟 custom_tabs 對齊；舊設定檔缺這欄時遷移補 `None`，不炸。
    #[serde(default)]
    pub custom_scope: Vec<Option<u64>>,
    /// 收藏葉籤的顯示名覆蓋；`None`／空 → 預設 `收藏`。只改標籤，不動收藏資料。
    #[serde(default)]
    pub fav_tab_name: Option<String>,
    /// 場景 3 釘選：主葉磚／ribbon chip／收藏夾菜單，各存絕對路徑（與 `cols.pinned_rank` 不同語義，不合併）。
    #[serde(default)]
    pub pin_home: Vec<String>,
    #[serde(default)]
    pub pin_ribbon: Vec<String>,
    #[serde(default)]
    pub pin_bm: Vec<String>,
    /// 主葉抽屜：已折疊的分區 key（`ribbon`／`cols`／`home`／`menu`）；默認全展。
    #[serde(default)]
    pub pnl_drawer_collapsed: Vec<String>,
    /// 主葉各頁專用圖：key 只允許 `home:<N 1based>`；無值回落全局 `fav_wall`。
    #[serde(default)]
    pub wall_by_page: std::collections::BTreeMap<String, String>,
    /// 段4：主葉翻頁特效 `slide`／`cube`／`depth`，默認 `slide`。
    #[serde(default = "default_page_fx")]
    pub page_fx: String,
    /// 工作區磚要「點兩下」才進入（預設單擊就進去，跟 Win11 開始選單一致）
    #[serde(default)]
    pub bm_two_click: bool,
    /// 浮層的排序小選單是否展開
    #[serde(skip)]
    pub bm_sort_menu: bool,
    /// 工作區的「桌面壁紙」樣式（none／aurora／mist／night），照 Android 桌面背景
    #[serde(default = "default_wall")]
    pub fav_wall: String,
    /// 自訂壁紙圖片路徑（空＝用上面的漸層配色）
    #[serde(default)]
    pub fav_wall_path: String,
    /// 壁紙來源：預設接入 Bing 每日壁紙；關掉才回落自訂照片／純色底。
    #[serde(default = "default_true")]
    pub bing_wall_on: bool,
    /// 最近一次從 Bing 隨機抽的 5 張（本機快取路徑，不是網址）。
    #[serde(default)]
    pub bing_wall_paths: Vec<String>,
    /// 目前使用第幾張（0 起算）。
    #[serde(default)]
    pub bing_wall_active: u8,
    /// 上次更新時間（UNIX 秒）；隔天自動換一批。
    #[serde(default)]
    pub bing_wall_updated: f64,
    /// 自訂壁紙的模糊程度（0–20，卷積半徑）
    #[serde(default)]
    pub fav_wall_blur: f32,
    /// 自訂壁紙的暗化強度（0–100）
    #[serde(default = "d_dim")]
    pub fav_wall_dim: f32,
    /// 主頁拼貼背景來源資料夾（空＝無拼貼背景，回落純色底）；遞迴取裡面的圖隨機拼貼。
    #[serde(default)]
    pub home_bg_dir: String,
    /// 主葉磚大小：s／m／l（Android 桌面的圖示密度）
    #[serde(default = "d_tile")]
    pub fav_tile: String,
    /// F-23：主頁磚尺寸（88–176，步進 1，預設 104）；fav_tile 僅留向後兼容讀取。
    #[serde(default = "d_home_tile")]
    pub home_tile: f32,
    /// 壁紙切換特效（crossfade／focus／drift／parallax）
    #[serde(default = "d_wfx")]
    pub wall_fx: String,
    /// 主頁壁紙 5 槽（只存路徑，不存副本）；空字串＝空槽
    #[serde(default)]
    pub home_wall_slots: Vec<String>,
    /// 目前使用中的壁紙槽（0＝沒用槽，1–5）
    #[serde(default)]
    pub home_wall_active: u8,
    /// 疊印層套數 0–5（A–F）
    #[serde(default)]
    pub overlay_set: u8,
    /// 疊印層級：1＝幾何＋斜紋（預設）／2＝再加網格印刷層
    #[serde(default = "d_ovl")]
    pub overlay_fx_level: u8,
    /// 疊印整體強度 0.5–1.0（預設 0.70）
    #[serde(default = "d_ovs")]
    pub overlay_strength: f32,
    /// 真·抓屏毛玻璃：開關（主頁盒子／導覽格子框的底下像素即時模糊）
    #[serde(default)]
    pub glass_on: bool,
    /// 真·抓屏毛玻璃：高斯半徑（邏輯點 1–24）
    #[serde(default = "d_glass_r")]
    pub glass_radius: f32,
    /// 真·抓屏毛玻璃：色調覆蓋強度 0–0.6（越大越白、越遮背景）
    #[serde(default = "d_glass_tint")]
    pub glass_tint: f32,
    /// 疊印範圍：full（全屏）／dock（斜紋只鋪收藏行）
    #[serde(default = "d_ovscope")]
    pub overlay_scope: String,
    /// 可選網點層（原版沒有，預設 off）
    #[serde(default)]
    pub overlay_dots: bool,
    /// 特效1 的幾何圖編號 0–5（照 MusicBee XBOX 皮膚的 Overlay1–6：三角／矩形／六角／立方／…）
    #[serde(default)]
    pub ov_geom: u8,
    /// W14：主頁壁紙輪播（預設開；Bing 5 槽依間隔自動換下一張）
    #[serde(default = "default_true")] pub wall_slide: bool,
    /// 輪播間隔（秒）：10／20／60／300／900／3600；面板上直接顯示倒數。
    #[serde(default = "d_wall_slide_secs")] pub wall_slide_secs: u32,
    /// Bing 5 張中收藏起來的（不輪播剔除，只是另存一組，方便回來找）。
    #[serde(default)] pub bing_wall_kept: Vec<String>,
    /// 三面板自由停靠（既有設計 邏輯）：左側面板顯示／靠左、右側面板顯示／靠左
    #[serde(default = "default_true")]
    pub left_dock: bool,
    #[serde(default = "default_true")]
    pub right_dock: bool,
    /// 關鍵字面板的停靠狀態與浮動位置（收藏欄／資訊面板已移除）
    #[serde(default = "pnl_side_default")]
    pub pnl_tags: PanelState,
    /// Ribbon「關鍵字」的子標籤：只存 (名稱, 是否釘選)。預設空，由使用者自己新建。
    #[serde(default)] pub kw_subs: Vec<(String, bool)>,
    /// 目前作用中的子標籤索引
    #[serde(default)] pub kw_subs_active: usize,
    /// B 段：自訂子標籤內的關鍵字磚：(子標籤索引, 關鍵字名)。舊存檔無此欄位預設空，讀取相容。
    #[serde(default)] pub kw_tiles: Vec<(usize, String)>,
    /// 安卓式主頁自由擺放：收藏磚在主頁虛擬畫布上的絕對位置（id, x, y）。
    /// x 可大於一頁寬（跨頁），y 相對工作區頂。和 `Col.pos`（ribbon 收藏帶內的相對
    /// 座標）完全分開，兩個面拖曳不再互相覆蓋；舊檔沒這欄時回退讀 `Col.pos`。
    #[serde(default)] pub home_pos: Vec<(u64, f32, f32)>,
    /// v24.6（照 Eagle）：右側「資訊」面板 —— 擱置保留：骨架在、隨時可開，內容本版不繪製。
    /// 與關鍵字面板一樣可拆離／合併／停靠／縮放，面板組合做全時它是第二塊。
    #[serde(default = "pnl_info_default")]
    pub pnl_info: PanelState,
    /// v30.18：獨立「相簿」面板（digiKam Album 樹：根相簿 + 子相簿 + 右鍵選單）。

    /// P21：關鍵字面板唯一搜尋字（套用面／瀏覽面共用；舊 tagv_search 已併入）
    #[serde(default)]
    pub kw_search: String,
    /// P21：關鍵字面板雙模式（0＝套用／編輯，1＝瀏覽）
    #[serde(default)]
    pub kw_mode: u8,
    /// v13：搜尋／集合的掃描範圍　0＝只掃目前資料夾　1＝已加入的資料夾含子夾　2＝已加入的資料夾只掃本層
    #[serde(default = "default_scan_scope")]
    pub scan_scope: u8,
    /// v13：檔案監視範圍　0＝只監視選取的檔案　1＝目前資料夾全部
    #[serde(default)]
    pub watch_all: bool,
    /// v14：縮圖快取是否落硬碟
    #[serde(default = "default_true")]
    pub thumbs_disk: bool,
    /// v30.46：縮圖庫跟隨來源資料夾（<資料夾>/.folio/thumbs.db，只存縮圖）
    #[serde(default = "default_true")]
    pub thumbs_sidecar: bool,
    /// v15：強調色（#RRGGBB，空＝用主題預設色）
    #[serde(default)]
    pub accent: String,
    /// v16：面板不透明度（0.45~1.0，越小越透出背景）
    #[serde(default = "default_ui_alpha")]
    pub ui_alpha: f32,
    /// v16：背景圖路徑（空＝純色底）
    #[serde(default)]
    pub bg_image: String,
    /// v16：背景圖模糊半徑（px，用縮小再放大模擬）
    #[serde(default)]
    pub bg_blur: f32,
    /// v16：浮動面板／收邊關鍵字用半透明材質
    #[serde(default = "default_true")]
    pub menu_glass: bool,
    /// v16：收邊面板展開寬度（可拖）
    #[serde(default = "default_autohide_w")]
    pub autohide_w: f32,
    /// v16.1：真正的系統毛玻璃（0 無、1 亞克力、2 Mica）；非 0 時視窗本身要透明
    #[serde(default)]
    pub glass_mode: u8,
    /// v22（digiKam 邏輯）：每個關鍵字自己挑的圖示
    #[serde(default)]
    pub tag_icons: HashMap<String, String>,
    /// LightCraft「Put New Keywords Inside This Keyword」：新關鍵字自動放到這裡（路徑）
    #[serde(default)] pub tag_default_parent: Option<String>,
    /// LightCraft KeywordInfo.synonyms：每個關鍵字的同義詞
    #[serde(default)] pub tag_synonyms: HashMap<String, Vec<String>>,
    /// LightCraft KeywordInfo.person：標記為人名的關鍵字
    #[serde(default)] pub tag_person: HashSet<String>,
    /// v22（digiKam 邏輯）：每個關鍵字的快捷鍵（按這個鍵就套用該關鍵字）
    #[serde(default)]
    pub tag_keys: HashMap<String, String>,
    // ── v30.17：digiKam「相簿設定」（SetupCollections）──
    /// 本機相簿：(顯示名稱, 路徑, 是否啟用)
    #[serde(default)] pub collections_local: Vec<(String, String, bool)>,
    /// 抽取式媒體上的相簿
    #[serde(default)] pub collections_removable: Vec<(String, String, bool)>,
    /// 網路分享上的相簿
    #[serde(default)] pub collections_network: Vec<(String, String, bool)>,
    /// 忽略目錄（不掃描的資料夾路徑）
    #[serde(default)] pub ignore_dirs: Vec<String>,
    // ── 功能批 C：網圖採集器（外部進程 gallery-dl，本程式只調度＋匯入）──
    /// 採集落地與 `task.json`／`archive.sqlite3` 所在目錄；空＝使用者目錄下獨立資料夾（不進 assets/）。
    #[serde(default)] pub collect_dir: String,
    /// gallery-dl 可執行檔路徑；未設定或檔案不存在 → 就地提示，不啟動。
    #[serde(default)] pub gallery_dl_path: String,
    // ── 文件模式「工具」頁的獨立程式路徑覆寫（空＝用內附／exe 同層）──
    /// 漢字工具 TypeSwap 可執行檔路徑覆寫。
    #[serde(default)] pub typeswap_path: String,
    // ── 字形替換（2026-12-02 從 TypeSwap 搬進主程序；最後套用，優先於 OpenCC）──
    /// 勾選的異體字形：`來源字\t目標字形`；一個字頭只留一個。`來源\t來源`＝保持原字形。
    #[serde(default)] pub glyph_sel: Vec<String>,
    /// 自訂字對補充，每行 `來源=目標`（後寫蓋過勾選）。
    #[serde(default)] pub glyph_custom: String,
    /// 在字形表裡整列刪掉的字頭，不參與替換。
    #[serde(default)] pub glyph_hidden: Vec<String>,
    /// 最多保留張數檔：0＝200、1＝500、2＝全部、3＝1000（按保留數計，被過濾的不計入）。
    /// 作者定案：預設 2＝全部；下拉仍保留，與文件模式同檔位。
    #[serde(default = "default_limit_all")] pub collect_limit: u8,
    /// 一次性遷移標記：老設定檔已存 200／20 的，升級時改成「全部／不限」；
    /// 只做一次，之後使用者自己選的檔位不再被覆蓋。
    #[serde(default)] pub collect_all_migrated: bool,
    /// 最小短邊像素檔：0＝512、1＝720（預設）、2＝1080、3＝不過濾。
    #[serde(default = "default_min_side")] pub collect_min_side: u8,
    /// 視頻是否保留（預設收；高度 ≥720 才留，寬度不設限）。
    #[serde(default = "default_true")] pub collect_keep_long: bool,
    /// 轉推／引用是否保留（預設不收；回覆帶圖算原創）。
    #[serde(default)] pub collect_keep_retweets: bool,
    /// 收「用戶在別的帖文下回覆帶的圖」（X：with_replies＋replies=true）。
    #[serde(default = "default_true")] pub collect_include_replies: bool,
    /// 收「群組／社群時間線的貼文」（X：已加入 Communities 時間線）。
    #[serde(default = "default_true")] pub collect_include_communities: bool,
    /// 收「單帖下面別人的回覆圖片」（X：conversations=true）。
    #[serde(default = "default_true")] pub collect_include_conversations: bool,
    /// 上次落地的收藏夾 id；首次無紀錄落第一個收藏夾，不新建預設夾。
    #[serde(default)] pub collect_last_col: u64,
    /// 採集來源：0＝X 帳號／群組／貼文，1＝gallery-dl 通用網址（與文件模式一致）。
    #[serde(default)] pub collect_source: u8,
    /// 請求間隔（秒）：0／2／4／8（與文件模式一致，預設 4）。
    #[serde(default = "default_collect_sleep")] pub collect_sleep: u8,
    /// gallery-dl `--range` 前 N 個檔案；0＝不限（抓取範圍全部）。
    #[serde(default = "default_collect_pages")] pub collect_pages: u16,
    /// 是否收 GIF（與文件模式一致，預設不收）。
    #[serde(default)] pub collect_allow_gif: bool,
    /// 是否寫入中繼資料（與文件模式一致，預設開）。
    #[serde(default = "default_true")] pub collect_write_meta: bool,
    /// 是否按來源改名（與文件模式一致，預設開）。
    #[serde(default = "default_true")] pub collect_rename: bool,
    // ── 文件模式採集器：與圖片模式分開，只存路徑引用與選項，不搬檔 ──
    /// 文件採集中轉目錄；空白＝使用者目錄下的 `jhenhuajing/collect/doc`。
    #[serde(default)] pub doc_collect_dir: String,
    #[serde(default)] pub doc_collect_source: u8,
    /// 同 collect_limit：預設 2＝全部，下拉保留。
    #[serde(default = "default_limit_all")] pub doc_collect_limit: u8,
    #[serde(default = "default_min_side")] pub doc_collect_min_side: u8,
    #[serde(default = "default_true")] pub doc_collect_keep_long: bool,
    #[serde(default)] pub doc_collect_keep_retweets: bool,
    #[serde(default = "default_true")] pub doc_collect_include_replies: bool,
    #[serde(default = "default_true")] pub doc_collect_include_communities: bool,
    #[serde(default = "default_true")] pub doc_collect_include_conversations: bool,
    #[serde(default)] pub doc_collect_allow_gif: bool,
    #[serde(default = "default_true")] pub doc_collect_write_meta: bool,
    #[serde(default = "default_true")] pub doc_collect_rename: bool,
    #[serde(default = "default_collect_sleep")] pub doc_collect_sleep: u8,
    #[serde(default = "default_collect_pages")] pub doc_collect_pages: u16,
    /// 0＝只下載、1＝Ribbon收藏、2＝主葉收藏、3＝菜單收藏。
    #[serde(default)] pub doc_collect_target_kind: u8,
    #[serde(default)] pub doc_collect_target_id: u64,
    /// v30.33：舊「素材夾」葉的 cfg.roots 只遷移一次。
    /// digiKam 的 loadCollections() 只讀 CollectionManager 裡還存在的集合，
    /// 不能每次開「相簿設定」都把第二份路徑清單灌回來（會讓刪掉的目錄復活）。
    #[serde(default)] pub collections_migrated: bool,
    /// 已存資料強制繁體遷移版本（2026-12-02 定案）：0＝舊檔需遷移一次；≥1＝已轉過。
    /// 只轉使用者命名文字（name/tags/keywords…），路徑與枚舉鍵不動。見 load_config_inner。
    #[serde(default)] pub opencc_trad_ver: u8,
    // ── v30.17：LightCraft KeywordInfo 中本程式原本缺少的兩項 ──
    /// KeywordInfo.keyword_shortcut：⇧K 一次套用／移除的關鍵字組
    #[serde(default)] pub tag_shortcut: Vec<String>,
    // ── 管理模式（依既有設計「工具 → 選項 → 管理模式」）──
    /// 記住上次工作階段的結果（開程式回到上次停留的資料夾）
    #[serde(default = "default_true")] pub remember_dir: bool,
    /// v30.49（照 Pulse）：視窗材質 無／壓克力／Mica／Mica Alt（none/acrylic/mica/mica_alt）
    /// 主資料夾：沒記住上次時就開這裡
    #[serde(default)] pub start_dir: String,
    /// 開始資料夾不存在時顯示警告
    #[serde(default)] pub warn_missing_start: bool,
    /// 結束時清除路徑記錄（不寫 history）
    #[serde(default)] pub clear_hist_exit: bool,
    /// 在標題列中顯示完整路徑
    /// 在標題列顯示資料庫檔名
    /// 資料夾樹狀目錄顯示密度：roomy/comfortable/compact
    /// 使用加號展開資料夾樹狀目錄
    #[serde(default)] pub tree_plus: bool,
    /// 發生錯誤時不顯示系統錯誤報告對話方塊
    // ── 資料夾（依既有設計「工具 → 選項 → 資料夾」）──
    /// 顯示「輕鬆選擇」
    /// 工具列自訂：要顯示哪些按鈕（順序即顯示順序；可在設定→工具列 勾選增刪）
    #[serde(default = "default_toolbar_items")] pub toolbar_items: Vec<String>,
    /// 詳細檢視要顯示哪些欄位（key 清單，順序即由左到右的順序）
    #[serde(default = "default_detail_cols")] pub detail_cols: Vec<String>,
    /// 啟用「輕鬆選擇」工具提示
    /// 在「資料夾窗格」中顯示保存檔
    /// 確認資料夾檢視內的拖放移動
    /// 給排除的資料夾顯示重疊圖示
    // ── 檔案管理（依既有設計「工具 → 選項 → 檔案管理」）──
    /// 確認資料夾刪除
    /// 確認檔案刪除
    /// 覆寫重複的檔案：ask／rename／replace／ignore
    #[serde(default = "d_overwrite")] pub overwrite_mode: String,
    /// 重新命名的分隔字元
    #[serde(default = "d_sep")] pub overwrite_sep: String,
    /// 批次編輯時儲存原始檔案的複本
    /// 按一下編輯檔名
    /// 使用資源回收筒
    #[serde(default = "default_true")] pub use_recycle_bin: bool,
    /// 複製檔案時保留資料庫資訊
    // ── 資料夾樹／展開·折疊（照 Directory Opus「資料夾樹 → 展開/折疊」）──
    /// 為展開分支添加動畫效果
    /// 自動展開到目前資料夾
    /// 內容：local／all／none（僅為本地設備填充內容）
    /// 折疊未選中的分支
    #[serde(default)] pub tree_collapse_unsel: bool,
    /// 除非在其他關鍵字葉中打開
    #[serde(default)] pub tree_collapse_unsel_other: bool,
    /// 自動展開已選分支
    /// 切換關鍵字葉時展開選中的分支
    /// 雙擊展開按鈕時，同時展開／折疊所有子分支
    #[serde(default)] pub tree_dbl_expand_all: bool,
    /// 展開分支時防止滾動
    #[serde(default)] pub tree_no_scroll: bool,
    /// 在佈局中記住根項目的展開狀態
    /// 記住所有展開的項目
    /// 僅當固定時記住
    /// 記住關鍵字葉的展開項目
    /// 拖動到資料夾樹時展開分支
    #[serde(default = "default_true")] pub tree_drag_expand: bool,
    /// 拖動完成後自動折疊（彈簧式加載）
    #[serde(default)] pub tree_drag_collapse: bool,
    /// 選中圖片右鍵「關鍵字」列是否自動飛出子選單。
    /// 預設關閉：避免選圖後子選單自動彈出；關閉時點一下「關鍵字」才展開。
    #[serde(default)] pub ctx_kw_fly_auto: bool,
    /// 展開延遲（毫秒）
    #[serde(default = "d_tree_delay")] pub tree_expand_delay: u32,
    /// 「記住所有展開的項目」實際存放的清單（資料夾樹展開過的路徑）
    #[serde(default)] pub tree_open_saved: Vec<String>,
    /// XYplorer「目錄樹和列表」：檢查子資料夾是否存在
    #[serde(default = "default_true")] pub tree_check_kids: bool,
    /// 記住資料夾樹的狀態
    #[serde(default = "default_true")] pub tree_remember_state: bool,
    /// 顯示本地化的資料夾名稱（Desktop→桌面…）
    #[serde(default)] pub tree_local_names: bool,
    /// 選中的資料夾滾動到頂部
    #[serde(default)] pub tree_scroll_top: bool,
    /// 移動／刪除後自動選父資料夾
    /// 列表：載入後自動選第一項
    #[serde(default)] pub list_sel_first: bool,
    /// 列表：刪除後自動選下一個
    #[serde(default = "default_true")] pub list_sel_next: bool,
    /// 列表：顯示項目數
    #[serde(default = "default_true")] pub list_show_count: bool,
}

/// 面板 key 清單。收藏欄（bm）已砍掉；資訊（info）面板擱置保留骨架，
/// 與關鍵字（tags）一起參與面板組合。兩塊都是同一套停靠／合併／縮放骨架。
pub const PNL_KEYS: [&str; 2] = ["tags", "info"];

/// 收藏葉的 ribbon 鍵（一級葉籤固定 id，不用魔數）。
pub const TAB_FAV: &str = "fav";
/// 文件模式收藏落點的 namespace 前綴。
/// 文件收藏資料走 `cfg.doc_groups`，絶不進圖片模式的 `cfg.cols`；
/// 這裡只拿來標記 col_rects／col_blank 的歸屬，讓共用拖放收尾知道要寫哪一邊。
pub const DOC_FAV_DROP_PREFIX: &str = "doc:";
/// 文件「主頁」收藏磚的落點前綴：資料走 cfg.doc_home_favs，
/// 與瀏覽頁的 `doc:`（cfg.doc_groups）完全不通——拖到主頁磚絶不進瀏覽頁收藏夾。
pub const DOC_HOME_FAV_DROP_PREFIX: &str = "dochome:";
/// `custom_sub` 中指向「收藏葉」的父索引哨兵（`usize::MAX` 是頂層根，另闕一值給收藏葉）。
pub const FAV_PARENT: usize = usize::MAX - 1;
/// 收藏葉自己的子標籤群：頂層工作區用 FAV_PARENT，收藏的子標籤用這個，兩者不再混在一條帶。
pub const FAV_KIDS: usize = usize::MAX - 2;
/// `custom_sub` 的根哨兵判斷：FAV_PARENT／FAV_KIDS／舊檔 usize::MAX 都視為根層。
fn tab_is_root(v: usize) -> bool { v == FAV_PARENT || v == FAV_KIDS || v == usize::MAX }

#[cfg(test)]
/// 切頁隔離純判定：切換標籤頁只改頁面綁定，不得動到導覽位置。
/// 輸入切頁前／後的 `roots` 與 `cur_dir` 路徑快照；任一不同回 `true`（導覽被動到）。
/// `Source` 枚舉在 App 層持有、Config 層不可構造，故這裡只比對可序列化的路徑快照；
/// source 本身的不變式由程式碼審計 `bm_switch_tab` 未寫 `tab_state.source` 收口。
pub fn tab_switch_touched_nav(
    roots_before: &[PathBuf],
    roots_after: &[PathBuf],
    dir_before: &Option<PathBuf>,
    dir_after: &Option<PathBuf>,
) -> bool {
    roots_before != roots_after || dir_before != dir_after
}

#[cfg(test)]
/// ribbon 分組註冊鍵：`(一級葉籤, 二級子類)`。
/// 二級為 `None` ＝該葉無子類時的預設分組套；每個二級子類擁有獨立整套 ribbon 分組，
/// 切子類＝切該鍵整套分組（spec 子類頁籤 v2 §4）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RibbonGroupKey {
    pub leaf: String,
    pub sub: Option<usize>,
}

#[cfg(test)]
impl RibbonGroupKey {
    pub fn new(leaf: &str, sub: Option<usize>) -> Self {
        Self { leaf: leaf.to_string(), sub }
    }
}

#[cfg(test)]
/// 分組註冊表：依 `(一級,二級)` 鍵回傳該套 ribbon 分組名稱。
/// 分組內容由註冊表查表提供，渲染層不對某個子類寫特例（spec §4）。
/// 內建葉（無二級）回空切片：其分組沿用既有渲染路徑，完整註冊表遷移歸 P-SUB。
pub fn ribbon_groups_for(key: &RibbonGroupKey) -> &'static [&'static str] {
    match (key.leaf.as_str(), key.sub) {
        // 收藏葉下的子類默認三組：收藏 / 排序 / 縮圖
        (TAB_FAV, Some(_)) => &["收藏", "排序", "縮圖"],
        _ => &[],
    }
}

#[cfg(test)]
/// 僅四個縮圖視圖葉籤在 ribbon 功能區最左註冊主葉鈕；篩選／設定／收藏／工作區不註冊。
pub fn ribbon_home_enabled(key: &str) -> bool {
    matches!(key, "view" | "plain" | "grid" | "fit" | "mason")
}

/// 每塊面板「本來住哪一欄、第幾個」——照 既有設計：面板叫回來時回它自己的窩，
/// 不是一律塞到右邊（那正是面板互相打架、把別人的位置頂掉的原因）。
pub fn pnl_natural(key: &str) -> (u8, u8) {
    match key {
        "tags" => (1, 1),     // 關鍵字：左欄第二塊
        "info" => (2, 10),    // 資訊：右欄第二塊（擱置保留骨架）
        _ => (2, 20),
    }
}

/// 把同一欄／同一組裡「撞號」的順序重新排開：兩塊面板拿到同一個 order 時，
/// 繪製時會互相覆蓋、拖一動就跳到對方位置——這裡一次性壓平。
pub fn pnl_fix_orders(c: &mut Config) {
    let keys = PNL_KEYS;
    let mut buckets: Vec<(u8, u8)> = Vec::new();
    for k in keys {
        let st = pnl_of(c, k);
        if st.dock != 0 && st.dock != 3 && st.dock != 6 {
            let key = (st.dock, st.group);
            if !buckets.contains(&key) { buckets.push(key); }
        }
    }
    for (dock, g) in buckets {
        let mut items: Vec<(u8, &'static str)> = Vec::new();
        for k2 in keys {
            let st = pnl_of(c, k2);
            if st.dock == dock && st.group == g { items.push((st.order, k2)); }
        }
        items.sort_by_key(|(o, _)| *o);
        for (i, (_, k2)) in items.iter().enumerate() {
            let st = pnl_of_mut(c, k2);
            st.order = i as u8;
        }
    }
}

/// 叫回一塊面板：先回它自己的欄位，再看有沒有跟別人撞位置
pub fn restore_panel(c: &mut Config, key: &str) {
    let (nat_dock, nat_order) = pnl_natural(key);
    let st = pnl_of_mut(c, key);
    st.fold = false;
    st.solo = false;
    st.tab = 0;
    // dock 5 是舊版「併在左側欄內」的殘留值——左側欄早就拆成獨立面板，
    // 留著它會讓面板既不屬於左欄也不屬於右欄，叫回來時和正常側欄互相打架
    if st.dock == 5 { st.dock = 1; }
    if st.dock == 0 || st.dock == 6 { st.dock = nat_dock; }
    if st.order == 0 { st.order = nat_order; }
    pnl_fix_orders(c);
}

pub fn pnl_of<'a>(c: &'a Config, k: &str) -> &'a PanelState {
    match k { "info" => &c.pnl_info, _ => &c.pnl_tags }
}
pub fn pnl_of_mut<'a>(c: &'a mut Config, k: &str) -> &'a mut PanelState {
    match k { "info" => &mut c.pnl_info, _ => &mut c.pnl_tags }
}

fn default_ui_alpha() -> f32 { 1.0 }
fn default_autohide_w() -> f32 { 262.0 }

fn default_true() -> bool { true }
/// 最小短邊預設 720（tier 1）。
fn default_min_side() -> u8 { 1 }
/// 採集請求間隔預設 4 秒，避免把來源站打爆。
fn default_collect_sleep() -> u8 { 4 }
/// 最多張數預設「全部」（tier 2）。
fn default_limit_all() -> u8 { 2 }
    /// 採集 `--range` 預設 0＝不限，抓完整時間線（作者定案）。
    fn default_collect_pages() -> u16 { 0 }

fn d_home_pages_min() -> usize { 5 }
fn d_home_dots() -> bool { true }
fn default_wall() -> String { "photo".to_string() }
fn d_dim() -> f32 { 90.0 }
fn d_tile() -> String { "m".to_string() }
fn d_home_tile() -> f32 { 104.0 }
fn d_wfx() -> String { "crossfade".to_string() }
fn d_wall_slide_secs() -> u32 { 20 }
fn default_page_fx() -> String { "slide".to_string() }
fn d_ovl() -> u8 { 1 }
fn d_ovs() -> f32 { 0.70 }
fn d_glass_r() -> f32 { 10.0 }
fn d_glass_tint() -> f32 { 0.18 }
fn d_ovscope() -> String { "full".to_string() }
fn d_vid_thumb_cells() -> u8 { 4 }
fn d_radius() -> f32 { 8.0 }
fn d_gap() -> f32 { 12.0 }
fn d_wall_ratio() -> String { "1:1".into() }
fn d_shadow() -> String { "heavy".into() }
/// 自適應視圖的圖片間距（獨立於瀑布流的 thumb_gap）
fn d_fit_gap() -> f32 { 12.0 }
/// 網格視圖的縮圖邊長（YiziView `--grid-item-size` 預設 200，Ctrl＋滾輪 100～600）
fn d_grid_size() -> f32 { 200.0 }
/// 網格視圖的卡片間距（YiziView Tailwind `gap-4` ＝ 16px）
fn d_grid_gap() -> f32 { 16.0 }
fn d_true() -> bool { true }
fn d_plain_shadow() -> f32 { 18.0 }
fn d_color_ref() -> String { "traditional".into() }
fn d_overwrite() -> String { "ask".into() }
fn d_sep() -> String { "_".into() }
fn d_tree_delay() -> u32 { 1000 }
fn d_anim_in() -> String { "zoom:in".into() }
/// Pulse 預設：系統支援就用 Mica Alt，不支援就退回無
fn d_anim_up() -> String { "zoom:out".into() }
fn d_anim_back() -> String { "push:r".into() }
fn d_anim_fwd() -> String { "push:l".into() }
fn d_anim_other() -> String { "fade:smoothly".into() }
fn d_anim_speed() -> f32 { 1.0 }
fn default_scan_scope() -> u8 { 1 }

fn d_sort_key() -> String { "date".into() }
fn d_set_anim() -> String { "slide".into() }
fn pnl_side_default() -> PanelState { PanelState { dock: 1, x: 150.0, y: 150.0, w: 236.0, h: 460.0, group: 0, tab: 0, order: 0, solo: false, fold: true, col: 0 } }
/// 資訊面板擱置：骨架在、dock 預設 0（不自動顯示），使用者要開再開。
fn pnl_info_default() -> PanelState { PanelState { dock: 0, x: 1400.0, y: 120.0, w: 268.0, h: 620.0, group: 0, tab: 0, order: 10, solo: false, fold: false, col: 0 } }

/// 可拆離面板的狀態。dock：0=隱藏 1=停靠左 2=停靠右 3=浮動 4=頂部條（只有收藏欄用）
/// 5=併在左側欄內 6=收邊（只留一條貼邊標籤，點一下展開、再點一下收起；開別塊自動關這塊）
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct PanelState {
    pub dock: u8,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 0=自己一組；>0 同號的併成同一個面板，用選項卡切換（既有設計的分葉停駐）
    pub group: u8,
    /// 組內目前顯示第幾個（記在組長身上）
    pub tab: usize,
    /// v16：同一側上下堆疊時的次序（0 在最上面）
    #[serde(default)]
    pub order: u8,
    /// v16：是否已和其他面板分開、自己一組（分開後浮動／收邊只影響自己）
    #[serde(default)]
    pub solo: bool,
    /// v19：摺疊（照 既有設計的邏輯：按摺疊鈕只收掉身體，留下標題列；再按一次展開）
    #[serde(default)]
    pub fold: bool,
    /// v28.3：同一側的第幾欄（0＝靠窗邊的第一欄，1＝往內再開一欄）。
    /// 照 DesignCraft 的停靠模型，拖到欄的內緣就「開一條新的停靠欄」，
    /// 面板從此獨佔那一欄，不再被塞進既有側欄跟別的面板擠在一起。
    #[serde(default)]
    pub col: u8,
}

impl Default for PanelState {
    fn default() -> Self { PanelState { dock: 5, x: 150.0, y: 150.0, w: 236.0, h: 460.0, group: 0, tab: 0, order: 0, solo: false, fold: false, col: 0 } }
}

/// v30.6：虛擬收藏的篩選條件（照 gThumb 的 Catalogs、digiKam 的收藏維度）——
/// 收藏的不只是「一個資料夾」，而是「資料夾＋一組條件」；點開時現場套用，
/// 所以資料夾後來新增檔案、改了評級或關鍵字，虛擬收藏看到的東西會跟著變。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BmFilter {
    /// 檔名／路徑含這段文字
    #[serde(default)] pub text: String,
    /// 評級下限（0＝不限）
    #[serde(default)] pub min_stars: u8,
    /// 副檔名白名單（小寫、不含點；空＝不限）
    #[serde(default)] pub exts: Vec<String>,
    /// 關鍵字（要全部命中）
    #[serde(default)] pub keywords: Vec<String>,
    /// 顏色標籤（照 digiKam／XnView MP 的 colour label），存 xmp 名："Red"…"Purple"
    #[serde(default)] pub colors: Vec<String>,
    /// 尺寸桶（依既有設計 篩選列）0 不限 1 大 2 中 3 小
    #[serde(default)] pub size_bucket: u8,
    /// 檔案大小桶 0 不限 1 >10MB 2 1–10MB 3 <1MB
    #[serde(default)] pub file_bucket: u8,
    /// 修改日期 0 不限 1 今天 2 本週 3 本月 4 今年
    #[serde(default)] pub date_range: u8,
}

impl BmFilter {
}

/// 獨立收藏系統（v1.144）：與舊書籤／釘選板／我的收藏完全不互通。
/// 一個節點不是資料夾（帶 children 與 path 供 3×3 預覽）就是一張照片。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FavNode {
    #[serde(default)] pub id: u64,
    /// folder（資料夾磚）／photo（照片磚）／sep（分隔線）
    #[serde(default)] pub kind: String,
    #[serde(default)] pub name: String,
    #[serde(default)] pub path: String,
    #[serde(default)] pub children: Vec<FavNode>,
}

/// v1.148：收藏夾（Col）與其圖片引用。結構鎖死兩層：組 → 夾 → 圖片，沒有第三層。
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct ColItem {
    #[serde(default)] pub path: String,
    #[serde(default)] pub added: f64,
    /// 功能批 A：唯一身份 (卷, 檔案 id)；舊資料缺省 None，啟動對賬補寫。
    #[serde(default)] pub id: Option<crate::app::FileId>,
    /// 失效寬限時間戳（秒）；逾 24h 才真正清除，無手動清除入口。
    #[serde(default)] pub pending_since: Option<f64>,
    /// 功能批 C：網圖來源網址（版權可追溯）；本機匯入的條目為空。
    #[serde(default)] pub source_url: String,
}

/// 文件模式專用的一格視圖記憶：與圖片模式共用 `view_state` 表，但放在獨立欄位，
/// 同一資料夾在兩模式來回走也不互相覆蓋。
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct DocFolderView {
    #[serde(default)] pub view: String,
    #[serde(default)] pub sort_key: String,
    #[serde(default)] pub sort_desc: bool,
    /// 多列排序規則（空＝沿用單鍵）；Details 表頭拖列寬、Shift+點排序都隨資料夾記憶。
    #[serde(default)] pub sort_rules: Vec<crate::docbook::DocSortRule>,
    /// 詳細視圖列寬：類型／大小／修改日期。
    #[serde(default)] pub col_widths: Vec<f32>,
    /// 分組欄位與已折疊的組名。
    #[serde(default)] pub group_by: String,
    #[serde(default)] pub collapsed: Vec<String>,
}

/// v1.193（F1 前置）：單個資料夾的視圖狀態記憶。
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct ViewState {
    #[serde(default)] pub sort_key: u8,
    #[serde(default)] pub sort_desc: bool,
    #[serde(default)] pub thumb_px: u16,
    #[serde(default)] pub filter: u8,
    #[serde(default)] pub doc_view: Option<DocFolderView>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Col {
    #[serde(default)] pub id: u64,
    #[serde(default)] pub name: String,
    /// 純視覺分組（最多 6 組），空字串＝未分組
    #[serde(default)] pub group: String,
    /// mosaic / custom / count
    #[serde(default = "d_cover")] pub cover_mode: String,
    #[serde(default)] pub cover_path: String,
    #[serde(default)] pub items: Vec<ColItem>,
    #[serde(default)] pub is_default: bool,
    #[serde(default)] pub pinned_rank: u8,
    #[serde(default)] pub last_used: f64,
    /// v1.151：手動排序序號（-1＝未指定）；上移／下移會寫入
    #[serde(default = "d_neg")] pub order: f64,
    /// 使用者規定：把資料夾「拖進來」長成的那顆收藏磚不是容器——
    /// 之後任何檔案／資料夾拖到它上面一律失敗，不准再往裡面疊。
    #[serde(default)] pub no_container: bool,
    /// v1.201.9：父容器 id；`None`＝頂層。最多兩層：頂層容器 → 子容器 → 只讀磚，
    /// 不准孫容器；子容器是中轉，不放照片。父子層級只記引用，不搬檔。
    #[serde(default)] pub parent: Option<u64>,
    /// 定案 7：ribbon 收藏帶內的自由定位（相對收藏帶原點的左上 x/y）；None＝依序預設排版。
    /// 舊存檔無此欄位預設 None，讀取相容。
    #[serde(default)] pub pos: Option<(f32, f32)>,
    /// 使用者指定的磚色：0＝不指定（自動取封面主色），1–6＝內建和色色板第幾色（原色直填）。
    #[serde(default)] pub tint: u8,
}


pub fn d_neg() -> f64 { -1.0 }

pub fn d_cover() -> String { "mosaic".to_string() }

impl Col {
    pub fn photos(&self) -> Vec<std::path::PathBuf> {
        self.items.iter().map(|i| std::path::PathBuf::from(&i.path)).collect()
    }
}

/// 新建收藏磚的資料層選項（v1.201.9）。
pub struct ColNew {
    pub name: String,
    pub group: String,
    /// true＝只讀磚（`no_container`），不收東西；false＝容器。
    pub no_container: bool,
    /// 建立後是否立即釘選（pinned_rank = max+1）。
    pub pin: bool,
}

#[cfg(test)]
/// 跨頁落點全局索引（純函式）：目標頁（0 基）×每頁容量 ＋ 頁內槽位；
/// 現有磚數為 0 回 0，否則 clamp 到末槽（`n-1`）。不寫死頁數上限。
pub fn home_global_index(page: usize, cap: usize, idx_local: usize, n: usize) -> usize {
    let raw = page.saturating_mul(cap) + idx_local;
    if n == 0 { 0 } else { raw.min(n - 1) }
}

/// 一排是否放得下一顆新項目（容量＝可用面板空間現算，不寫死數量上限）。
/// `avail`＝可用寬；`used`＝目前游標已佔寬；`new_w`＝新項目實測寬；`gap`＝項目間距；`plus_w`＝尾部「＋」鈕寬。
pub fn row_slot_fits(avail: f32, used: f32, new_w: f32, gap: f32, plus_w: f32) -> bool {
    used + gap + new_w + gap + plus_w <= avail
}


/// 主頁每頁磚數：依可用寬度現算，clamp 3..6；`per_page=0` 自動，指定值不超過放得下的上限。
pub fn home_page_cap(avail_w: f32, tile: f32, gap: f32, per_page: usize) -> usize {
    let fit = ((avail_w / (tile + gap)).floor() as usize).clamp(3usize, 6usize);
    match per_page {
        0 => fit,
        k => k.clamp(3usize, 6usize).min(fit),
    }
}

#[cfg(test)]
/// 當前頁已用槽位（0..=cap）；供「當前頁已滿則拒收新磚」判定。
pub fn page_slots_used(n: usize, page: usize, cap: usize) -> usize {
    n.saturating_sub(page.saturating_mul(cap)).min(cap)
}

/// 下拉「＋新建收藏夾」兩態純判定：名稱量寬放得下、可見列數未塞滿，且結構守衛允許在指定父層新建。
/// `parent=None`＝頂層新建；`Some(pid)`＝掛進該父層（複用兩層上限／只讀磚守衛）。
/// 只判定、不寫入；面板每次開啟時現算。不靠縮字／橫滾容納新增。
pub fn col_create_allowed(
    cfg: &Config,
    parent: Option<u64>,
    avail_w: f32,
    used_w: f32,
    new_w: f32,
    gap: f32,
    plus_w: f32,
    count: usize,
    capacity: usize,
) -> bool {
    if !row_slot_fits(avail_w, used_w, new_w, gap, plus_w) { return false; }
    if count >= capacity { return false; }
    match parent {
        None => true,
        Some(pid) => {
            let Some(pa) = cfg.cols.iter().find(|c| c.id == pid) else { return false };
            if pa.no_container { return false; }       // 只讀磚不能收東西
            if pa.parent.is_some() { return false; }   // 子容器裡不能再收（第三層）
            true
        }
    }
}

/// v1.194 H5：根目錄守衛純函數——拒空路徑、磁碟機根、系統目錄。去重在 add_root 內做。
fn root_rejected(p: &Path) -> bool {
    let s = p.to_string_lossy().trim().to_string();
    if s.is_empty() { return true; }
    // 磁碟機根（如 C:\、D:\、/）：父層為空
    if p.parent().map(|x| x.as_os_str().is_empty()).unwrap_or(true) { return true; }
    let low = s.to_lowercase();
    let sys = ["windows", "program files", "program files (x86)", "system32",
        "appdata", "system volume information", "$recycle.bin", "users\\public\\documents"];
    sys.iter().any(|k| low.contains(k))
}

/// [A1-項1] 本程式自身數據：設定目錄、共享設定目錄、app 暫存目錄、各 root 的 `.shutter`／`.tsepic`。
/// 這些路徑即使名稱命中黑名單片段也放行，避免守衛誤擋內部回收匣／快取清理。
fn is_self_data_path(p: &Path) -> bool {
    if let Some(dir) = config_path().parent() { if p.starts_with(dir) { return true; } }
    if p.starts_with(shared_config_path()) { return true; }
    if p.starts_with(app_temp_dir()) { return true; }
    p.components().any(|c| c.as_os_str() == ".jhenhuajing" || c.as_os_str() == ".shutter" || c.as_os_str() == ".tsepic" || c.as_os_str() == ".chengming")
}

/// [A1-項1] 批量刪除前的黑名單守衛：任一項命中即回拒絕原因（含路徑）；全部放行回 `None`。
/// 黑名單判定復用 [`crate::danger::danger_path_rejected`]；本程式自身數據先放行。
fn guard_delete(paths: &[PathBuf]) -> Option<String> {
    for p in paths {
        if is_self_data_path(p) { continue; }
        if let Some(why) = crate::danger::danger_path_rejected(p) {
            return Some(format!("{}（{}）", why, p.display()));
        }
    }
    None
}

/// v1.194 H5：去重 + 守衛後加入根列表（純邏輯，便於單測）。
fn add_root_to(cfg: &mut Config, p: &Path) -> bool {
    if root_rejected(p) { return false; }
    if cfg.roots.iter().any(|r| r == p) { return false; }
    cfg.roots.push(p.to_path_buf());
    cfg.roots_seen = true;
    true
}

/// v1.197 H5：fresh（未加過根）roots 空 → 不回填，顯示落區；seen 後全失效（拔碟／路徑沒了）才回填。
fn roots_need_backfill(cfg: &Config) -> bool { cfg.roots.is_empty() && cfg.roots_seen }

/// 共用排序真源：預設夾恒在前、pinned 優先、再手動序、名稱。
fn cols_sorted_of(cfg: &Config) -> Vec<u64> {
    let mut v: Vec<&Col> = cfg.cols.iter().collect();
    v.sort_by(|a, b| (b.pinned_rank > 0).cmp(&(a.pinned_rank > 0))
        .then((a.order < 0.0).cmp(&(b.order < 0.0)))
        .then(a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal))
        .then(b.is_default.cmp(&a.is_default))
        .then(a.name.cmp(&b.name)));
    v.iter().map(|c| c.id).collect()
}

/// 按顯示序取 anchor→cur 區間 id（含兩端）；錨或當前項不在序內回單項。
pub(crate) fn range_between(order: &[u64], anchor: u64, cur: u64) -> Vec<u64> {
    let Some(a) = order.iter().position(|x| *x == anchor) else { return vec![cur]; };
    let Some(c) = order.iter().position(|x| *x == cur) else { return vec![cur]; };
    let (lo, hi) = if a <= c { (a, c) } else { (c, a) };
    order[lo..=hi].to_vec()
}

/// 把指定 id 排到顯示序最末位，回新序；id 不在序內回原序。
pub(crate) fn order_to_end(order: &[u64], id: u64) -> Vec<u64> {
    let Some(from) = order.iter().position(|x| *x == id) else { return order.to_vec(); };
    let mut v = order.to_vec();
    v.remove(from);
    v.push(id);
    v
}

/// 主頁投影純函數（夾 id／名／張數）；序＝`cols_top_level_of` 唯一真源（子容器不進主頁），測試可直接呼叫。
fn projection_of(cfg: &Config) -> Vec<(u64, String, usize)> {
    let proj: Vec<(u64, String, usize)> = cols_top_level_of(&cfg).iter().filter_map(|id| {
        cfg.cols.iter().find(|c| c.id == *id).map(|c| (c.id, c.name.clone(), c.items.len()))
    }).collect();
    proj
}

/// 頂層收藏（`parent == None`）id 清單，照 `cols_sorted_of` 顯示序。
/// 主頁磚列／ribbon 磚列只該用這份；子容器不進主頁、不進磚列、不參與釘選排序。
pub(crate) fn cols_top_level_of(cfg: &Config) -> Vec<u64> {
    cols_sorted_of(cfg).into_iter()
        .filter(|id| cfg.cols.iter().find(|c| c.id == *id)
            .map(|c| c.parent.is_none()).unwrap_or(false))
        .collect()
}

/// 當前工作區範圍內的頂層收藏（`parent == None` 且 `group == ws`），顯示序。
/// 所有「面」（ribbon 磚列／收藏面板清單／收藏磚牆／下拉清單）唯一取序來源。
pub(crate) fn cols_top_level_scope_of(cfg: &Config, ws: &str) -> Vec<u64> {
    cols_top_level_of(cfg).into_iter()
        .filter(|id| cfg.cols.iter().any(|c| c.id == *id && c.group == ws))
        // 只釘到主頁的資料夾引用磚：路徑記在 pin_home，只在主頁投影出現，
        // 不進 ribbon 功能區（收藏帶／收藏牆／下拉清單／面板清單）。
        .filter(|id| cfg.cols.iter().find(|c| c.id == *id).map(|c| {
            !c.items.iter().any(|it| cfg.pin_home.contains(&it.path))
        }).unwrap_or(false))
        .collect()
}

/// 某父層底下的子容器 id 清單（`parent == Some(parent_id)`），照顯示序。
pub(crate) fn col_children_of(cfg: &Config, parent_id: u64) -> Vec<u64> {
    cols_sorted_of(cfg).into_iter()
        .filter(|id| cfg.cols.iter().find(|c| c.id == *id)
            .map(|c| c.parent == Some(parent_id)).unwrap_or(false))
        .collect()
}

/// 收嵌套守衛的拒絕原因；文案直接對右鍵選單 toast。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColNestReject {
    NotFound,
    SelfParent,
    ChildNested,
    ParentNested,
    ParentBrick,
    ChildBrick,
    ChildHasChildren,
    Cycle,
}

impl ColNestReject {
    pub fn message(&self) -> &'static str { match self {
        Self::NotFound => "找不到收藏夾",
        Self::SelfParent => "不能收自己",
        Self::ChildNested => "已經在子收藏夾層，不能再被收",
        Self::ParentNested => "只能收兩層：子收藏夾裡面不能再放收藏夾",
        Self::ParentBrick => "只讀磚不能收東西",
        Self::ChildBrick => "只讀磚不進父子層級",
        Self::ChildHasChildren => "它裡面已經有子收藏夾，只能再收一層",
        Self::Cycle => "會造成循環",
    }}
}

/// 純判定：`child` 能不能收進 `parent`。規則：
/// - 兩邊都必須存在；不能收自己；不能成環；
/// - 父子都得是容器（`no_container == false`），只讀磚不進父子層級；
/// - `parent` 必須在頂層（`parent == None`），否則造成第三層（不准孫容器）；
/// - `child` 必須在頂層，且自己還沒有子容器——否則牠的子容器會變孫容器；
/// - 一個容器可含多顆子容器（數量不限），但子容器不能再有子容器。
pub(crate) fn col_can_nest(cfg: &Config, child: u64, parent: u64) -> Result<(), ColNestReject> {
    if child == parent { return Err(ColNestReject::SelfParent); }
    let Some(ch) = cfg.cols.iter().find(|c| c.id == child) else { return Err(ColNestReject::NotFound) };
    let Some(pa) = cfg.cols.iter().find(|c| c.id == parent) else { return Err(ColNestReject::NotFound) };
    if ch.no_container { return Err(ColNestReject::ChildBrick); }
    if pa.no_container { return Err(ColNestReject::ParentBrick); }
    if ch.parent.is_some() { return Err(ColNestReject::ChildNested); }
    if pa.parent.is_some() { return Err(ColNestReject::ParentNested); }
    if cfg.cols.iter().any(|c| c.parent == Some(child)) { return Err(ColNestReject::ChildHasChildren); }
    // 成環：從 parent 沿 parent 鏈往上走得到 child。
    let mut cur = Some(parent);
    let mut steps = 0usize;
    while let Some(cid) = cur {
        if cid == child { return Err(ColNestReject::Cycle); }
        let Some(next) = cfg.cols.iter().find(|x| x.id == cid) else { break };
        cur = next.parent;
        steps += 1;
        if steps > cfg.cols.len() { return Err(ColNestReject::Cycle); }
    }
    Ok(())
}

/// 只讀磚拖進收藏夾容器：把來源磚自己的引用項併入目標容器，再移除來源磚。
/// 這不是父子巢狀：目標仍是頂層容器，來源只讀磚不進 `parent` 層級。
pub(crate) fn col_absorb_readonly(cfg: &mut Config, src: u64, dst: u64) -> usize {
    if src == dst { return 0; }
    let Some(src_col) = cfg.cols.iter().find(|c| c.id == src).cloned() else { return 0 };
    let Some(dst_col) = cfg.cols.iter().find(|c| c.id == dst).cloned() else { return 0 };
    if !src_col.no_container || dst_col.no_container { return 0; }

    let mut added = 0usize;
    if let Some(dst) = cfg.cols.iter_mut().find(|c| c.id == dst) {
        for item in src_col.items {
            if dst.items.iter().any(|i| i.path == item.path) { continue; }
            dst.items.push(item);
            added += 1;
        }
    }
    // 來源磚已經被吸收，就算引用全是重複也必須移除；回傳至少 1 告訴上一層「這次拖放成功」。
    // 舊碼在全是重複時回 0，上一層以為失敗，但來源其實已被 retain 刪掉，Undo 也沒記到。
    cfg.cols.retain(|c| c.id != src);
    added.max(1)
}

/// 對指定 `child` 可當父層的容器 id 清單（守衛全過），照顯示序；
/// 供右鍵「移到收藏夾」二級清單列可選父層，不通過的列由 UI 灰掉／不出現。
pub(crate) fn col_parent_candidates_of(cfg: &Config, child: u64) -> Vec<u64> {
    cols_sorted_of(cfg).into_iter()
        .filter(|&p| col_can_nest(cfg, child, p).is_ok())
        .collect()
}

// ── 標籤樹（custom_tabs ＋ custom_sub 扁平陣列，維持兩層：標籤頁／子標籤頁；
//    標籤頁不進目錄樹、不進書籤收藏結構，切頁不改 cur_dir、不重掃）──

/// 某節點（或根哨兵）的直接子節點索引清單，照索引序。`parent` 可為節點索引或根哨兵。
pub(crate) fn tab_children_of(cfg: &Config, parent: usize) -> Vec<usize> {
    (0..cfg.custom_tabs.len())
        .filter(|&j| cfg.custom_sub.get(j).copied() == Some(parent))
        .collect()
}

#[cfg(test)]
/// 根層清單（第 1 層 主標籤）：父指標為 `FAV_PARENT` 的節點，照索引序。
/// `FAV_KIDS` 收藏子標籤群是第 2 層舊檔帶，不算頂部主標籤。
pub(crate) fn tab_roots_of(cfg: &Config) -> Vec<usize> {
    (0..cfg.custom_tabs.len())
        .filter(|&j| cfg.custom_sub.get(j).copied() == Some(FAV_PARENT))
        .collect()
}

/// 收藏夾節點。kind = "folder" | "photo" | "group"（純分類資料夾）。
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct BmNode {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub path: Option<PathBuf>,
    /// kind = "virtual" 時這條收藏帶的篩選條件（其他類型不填）
    #[serde(default)]
    pub filt: Option<BmFilter>,
    #[serde(default)]
    pub children: Vec<BmNode>,
}

// ── 舊收藏樹一次性遷移專用快照 ──
// 只在從舊設定檔 JSON 反序列化、餵給 `migrate_legacy_favs_v1` 時存在；不進 Config 落盤。
// 測試模組同樣走這組類型（`serde_json::from_str`），不再直接構造宿主 `BmNode`。

/// 舊 virtual 節點的篩選條件（欄位照舊檔 JSON，與已退役的 `BmFilter` 同形）。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LegacyBmFilter {
    #[serde(default)] pub text: String,
    #[serde(default)] pub min_stars: u8,
    #[serde(default)] pub exts: Vec<String>,
    #[serde(default)] pub keywords: Vec<String>,
    #[serde(default)] pub colors: Vec<String>,
    #[serde(default)] pub size_bucket: u8,
    #[serde(default)] pub file_bucket: u8,
    #[serde(default)] pub date_range: u8,
}

/// 舊收藏樹節點（folder／photo／group／sep／virtual）。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LegacyBm {
    #[serde(default)] pub id: u64,
    #[serde(default)] pub name: String,
    #[serde(default)] pub kind: String,
    #[serde(default)] pub path: Option<PathBuf>,
    #[serde(default)] pub filt: Option<LegacyBmFilter>,
    #[serde(default)] pub children: Vec<LegacyBm>,
}

/// 四棵舊 BmNode 樹 + 舊工作區名，一次遷移的輸入快照。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LegacyFavSnapshot {
    #[serde(default)] pub bookmarks: Vec<LegacyBm>,
    #[serde(default)] pub fav_main: Vec<LegacyBm>,
    #[serde(default)] pub pin_tree: Vec<LegacyBm>,
    #[serde(default)] pub custom_favs: Vec<Vec<LegacyBm>>,
    #[serde(default)] pub custom_tabs: Vec<String>,
}

impl LegacyFavSnapshot {
    /// 過渡適配：在舊欄位還留在 Config 上的階段，從 `&Config` 鏡像出快照。
    /// 步 1 拔掉舊欄位後，此適配改由載入路徑直接對原始 JSON 反序列化。
    pub fn from_cfg(c: &Config) -> Self {
        fn conv(n: &BmNode) -> LegacyBm {
            LegacyBm {
                id: n.id, name: n.name.clone(), kind: n.kind.clone(), path: n.path.clone(),
                filt: n.filt.as_ref().map(|f| LegacyBmFilter {
                    text: f.text.clone(), min_stars: f.min_stars, exts: f.exts.clone(),
                    keywords: f.keywords.clone(), colors: f.colors.clone(),
                    size_bucket: f.size_bucket, file_bucket: f.file_bucket, date_range: f.date_range,
                }),
                children: n.children.iter().map(conv).collect(),
            }
        }
        LegacyFavSnapshot {
            bookmarks: c.bookmarks.iter().map(conv).collect(),
            fav_main: c.fav_main.iter().map(conv).collect(),
            pin_tree: c.pin_tree.iter().map(conv).collect(),
            custom_favs: c.custom_favs.iter().map(|t| t.iter().map(conv).collect()).collect(),
            custom_tabs: c.custom_tabs.clone(),
        }
    }
}

pub fn default_detail_cols() -> Vec<String> {
    // （kDetailsColumnsDefault＝Modified|Type|Size|Status，Status 是雲端檔專用，本機略過），
    // 顯示順序也照 `kDetailsColumnOrderDefault{7,2,5,6,3,4}`：狀態 → 修改 → 建立 → 存取 → 類型 → 大小。
    // 名稱永遠在最前（Pulse 註解：Name is always shown）。
    // 建立／存取兩欄在 Pulse 預設是「可選而不顯示」，這裡同樣不預設顯示，可在欄位選單開回來。
    vec!["name".into(), "mdate".into(), "ext".into(), "size".into()]
}

fn default_toolbar_items() -> Vec<String> {
    // 收藏欄（p_fav／bm）已砍；資訊面板 p_info 擱置保留（骨架在、隨時可開）。
    // p_kt（假選單）／p_ktree（無繪製落點）是失效鍵，不再出現在工具列。
    // p_collect（採集網圖）是圖片模式主葉工具列的真入口：home.rs 有圖標／動作／tooltip，
    // 但白名單與預設列都漏了它，retain 還會把老設定裡的鍵剔掉 → 採集入口徹底消失。
    ["star", "thumb", "p_kw", "p_kwb", "p_collect", "p_info", "sliders", "trash", "db"]
        .iter().map(|s| s.to_string()).collect()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            roots: vec![],
            theme: "light".into(),
            theme_ver: 6,
            layout_ver: 1,
            opencc_trad_ver: 1,
            view: "grid".into(),
            ribbon: String::new(),
            lut_roots: Vec::new(),
            custom_tabs: Vec::new(),
            doc_main_tabs: Vec::new(),
            fav_main: Vec::new(),
            fav2: Vec::new(),
            cols: Vec::new(),
            cols_next: 1,
            cols_rev: 0,
            cols_inited: false,
            doc_groups: Vec::new(),
            doc_next: 1,
            doc_home_favs: Vec::new(),
            doc_home_next: 1,
            doc_addr_favs: Vec::new(),
            doc_addr_next: 1,
            doc_home_pos: Vec::new(),
            doc_home_boxes: Vec::new(),
            doc_home_box_collapsed: Vec::new(),
            doc_home_box_locked: Vec::new(),
            doc_home_box_members: Vec::new(),
            doc_home_box_size: Vec::new(),
            doc_home_box_pos: Vec::new(),
            doc_home_box_page: Vec::new(),
            doc_zip: Default::default(),
            doc_hot_dirs: Vec::new(),
            doc_session_auto: None,
            doc_sessions: Vec::new(),
            doc_session_trash: Vec::new(),
            doc_boxes: Vec::new(),
            doc_pb_lenses: Vec::new(),
            doc_box_copy: false,
            home_sort: String::new(),
            view_state: HashMap::new(),
            fav2_next: 1,
            schema: 148,
            fav_merge_v147: false,
            col_mig_v1: false,
            restored_from_bak: false,
            fav2_fold: false,
            fav2_tile: "m".into(),
            custom_favs: Vec::new(),
            custom_sub: Vec::new(),
            custom_scope: Vec::new(),
            fav_tab_name: None,
            pin_home: Vec::new(),
            pin_ribbon: Vec::new(),
            pin_bm: Vec::new(),
            pnl_drawer_collapsed: Vec::new(),
            wall_by_page: std::collections::BTreeMap::new(),
            page_fx: "slide".to_string(),
            rib_collapsed: false,
            home_page: 0,
            home_scroll: std::collections::HashMap::new(),
            home_pages_min: 5,
            home_per_page: 0,
            home_box_collapsed: Vec::new(),
            home_box_locked: Vec::new(),
            home_boxes: Vec::new(),
            home_box_size: Vec::new(),
            home_box_pos: Vec::new(),
            home_box_page: Vec::new(),
            home_dots: true,
            tags: vec![],
            aliases: HashMap::new(),
            author: String::new(),
            copyright: String::new(),
            history: vec![],
            thumb_size: 168.0,
            vid_thumb_cells: 4,
            hover_prev: 440.0,
            hover_prev_on: true,
            thumb_radius: 8.0,
            thumb_gap: 12.0,
            fit_gap: 12.0,
            grid_size: 200.0,
            grid_gap: 16.0,
            kw_grid: true,
            kw_fit: true,
            kw_mason: true,
            kw_other: true,
            untagged_cur_dir: false,
            plain_shadow: 18.0,
            plain_kw_track: true,
            plain_names: true,
            plain_badges: "auto".into(),
            thumb_shadow: "heavy".into(),
            thumb_glow: true,
            color_ref: d_color_ref(),
            mason_cols: 4,
            wall_ratio: d_wall_ratio(),
            anim_on: true,
            anim_in: d_anim_in(),
            anim_up: d_anim_up(),
            anim_back: d_anim_back(),
            anim_fwd: d_anim_fwd(),
            anim_other: d_anim_other(),
            anim_speed: d_anim_speed(),
            expand_folders: true,
            expand_auto: false,
            expand_alt_deep: true,
            expand_clear_sel: false,
            expand_fold_kids: true,
            expand_tint: true,
            viewer_h: 360.0,
            recursive: false,
            roots_cleaned: true,
            roots_seen: false,
            group: "month".into(),
            desc: true,
            sort: d_sort_key(),
            dir_visits: HashMap::new(),
            manual_order: HashMap::new(),
            overlay: true,
            set_anim: d_set_anim(),
            auto_trad_filename: true,
            bookmarks: Vec::new(),
            pin_tree: Vec::new(),
            bm_two_click: false,
            bm_sort_menu: false,
            fav_wall: default_wall(),
            fav_wall_path: String::new(),
            bing_wall_on: true,
            bing_wall_paths: Vec::new(),
            bing_wall_active: 0,
            bing_wall_updated: 0.0,
            home_bg_dir: String::new(),
            fav_wall_blur: 0.0,
            fav_wall_dim: d_dim(),
            fav_tile: d_tile(),
            home_tile: d_home_tile(),
            wall_fx: d_wfx(),
            home_wall_slots: Vec::new(),
            home_wall_active: 0,
            overlay_set: 0,
            overlay_fx_level: d_ovl(),
            overlay_strength: d_ovs(),
            glass_on: false,
            glass_radius: d_glass_r(),
            glass_tint: d_glass_tint(),
            overlay_scope: d_ovscope(),
            overlay_dots: false,
            ov_geom: 0,
            wall_slide: true,
            wall_slide_secs: 20,
            bing_wall_kept: Vec::new(),
            // v20.1：不再有「一整塊左側欄／右側面板」，一律各自獨立的卡片
            left_dock: false,
            right_dock: false,
            pnl_tags: pnl_side_default(),
            kw_subs: Vec::new(),
            kw_subs_active: 0,
            kw_tiles: Vec::new(),
            home_pos: Vec::new(),
            pnl_info: pnl_info_default(),

            kw_search: String::new(),
            kw_mode: 0,
            scan_scope: 1,
            watch_all: false,
            accent: String::new(),
            thumbs_disk: true,
            thumbs_sidecar: true,
            ui_alpha: 1.0,
            bg_image: String::new(),
            bg_blur: 0.0,
            menu_glass: true,
            autohide_w: 262.0,
            glass_mode: 0,
            tag_icons: Default::default(),
            tag_keys: Default::default(),
            tag_default_parent: None,
            tag_synonyms: Default::default(),
            tag_person: Default::default(),
            collections_local: Vec::new(),
            collections_removable: Vec::new(),
            collections_network: Vec::new(),
            ignore_dirs: Vec::new(),
            collections_migrated: false,
            tag_shortcut: Vec::new(),
            remember_dir: true,
            start_dir: String::new(),
            warn_missing_start: false,
            clear_hist_exit: false,
            tree_plus: false,
            toolbar_items: default_toolbar_items(),
            detail_cols: default_detail_cols(),
            overwrite_mode: "ask".into(),
            overwrite_sep: "_".into(),
            use_recycle_bin: true,
            tree_collapse_unsel: false,
            tree_collapse_unsel_other: false,
            tree_dbl_expand_all: false,
            tree_no_scroll: false,
            tree_drag_expand: true,
            tree_drag_collapse: false,
            ctx_kw_fly_auto: false,
            tree_expand_delay: 1000,
            tree_check_kids: true,
            tree_remember_state: true,
            tree_local_names: false,
            tree_scroll_top: false,
            list_sel_first: false,
            list_sel_next: true,
            list_show_count: true,
            tree_open_saved: Vec::new(),
            collect_dir: String::new(),
            gallery_dl_path: String::new(),
            typeswap_path: String::new(),
            glyph_sel: Vec::new(),
            glyph_custom: String::new(),
            glyph_hidden: Vec::new(),
            collect_limit: 2,
            collect_all_migrated: false,
            collect_min_side: 1,
            collect_keep_long: true,
            collect_keep_retweets: false,
            collect_include_replies: true,
            collect_include_communities: true,
            collect_include_conversations: true,
            collect_last_col: 0,
            collect_source: 0,
            collect_sleep: 4,
            collect_pages: 0,
            collect_allow_gif: false,
            collect_write_meta: true,
            collect_rename: true,
            doc_collect_dir: String::new(),
            doc_collect_source: 0,
            doc_collect_limit: 2,
            doc_collect_min_side: 1,
            doc_collect_keep_long: true,
            doc_collect_keep_retweets: false,
            doc_collect_include_replies: true,
            doc_collect_include_communities: true,
            doc_collect_include_conversations: true,
            doc_collect_allow_gif: false,
            doc_collect_write_meta: true,
            doc_collect_rename: true,
            doc_collect_sleep: 4,
            doc_collect_pages: 0,
            doc_collect_target_kind: 0,
            doc_collect_target_id: 0,
        }
    }
}

/// 目錄搬家用的小工具：逐檔複製（rename 失敗時才走這條）。
///
/// 安全閘：跟 jhenhuajing-doc 的複製鏈路同一口徑——不跟隨 symlink／junction、
/// 深度與條目數都受 `limits` 約束。舊版用 `is_dir()`（會跟目標）且沒有預算，
/// 舊資料夾只要放一枚指到系統目錄的 junction，啟動遷移就可能無限遞迴／填爆磁碟。
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let mut budget = crate::limits::COPY_MAX_ITEMS;
    copy_tree_walk(from, to, 0, &mut budget)
}

fn copy_tree_walk(
    from: &std::path::Path,
    to: &std::path::Path,
    depth: usize,
    budget: &mut usize,
) -> std::io::Result<()> {
    if depth >= crate::limits::COPY_MAX_DEPTH {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("copy depth limit exceeded: {}", from.display()),
        ));
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        *budget = budget.saturating_sub(1);
        if *budget == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("copy item budget exceeded: {}", from.display()),
            ));
        }
        let f = e.path();
        // symlink／junction 只記路径，不進目標；避免連結環與把外部目錄搬進設定目錄。
        let Some(ft) = std::fs::symlink_metadata(&f).ok().map(|m| m.file_type()) else { continue };
        if ft.is_symlink() { continue; }
        let t = to.join(e.file_name());
        if ft.is_dir() {
            copy_tree_walk(&f, &t, depth + 1, budget)?;
        } else {
            std::fs::copy(&f, &t)?; // 失敗要讓整次遷移退回，不能留半拉設定
        }
    }
    Ok(())
}

fn d_fav2_next() -> u64 { 1 }

impl Config {
    /// 在指定父葉下新增一個子標籤（兩層：主標籤 → 子標籤）。同父兄弟重名（去空白、
    /// 大小寫不敏感）→ 拒絕。成功回新索引；失敗回錯誤訊息。數量不設寫死上限，
    /// 可容納數由 UI 量寬＋面板可用寬決定。
    /// 規劃下一個頂層工作區的預設名稱（同父兄弟重名自動加序號）；純函式，供 UI 先量寬再決定是否拒收。
    pub fn plan_workspace_name(&self) -> String {
        let kids: Vec<usize> = (0..self.custom_tabs.len())
            .filter(|j| self.custom_sub.get(*j).copied() == Some(FAV_PARENT))
            .collect();
        let sibling_dup = |t: &str| kids.iter()
            .any(|&j| self.custom_tabs.get(j).map(|x| x.eq_ignore_ascii_case(t.trim())).unwrap_or(false));
        let mut name = format!("工作區 {}", kids.len() + 1);
        let mut k = kids.len() + 2;
        while sibling_dup(&name) {
            name = format!("工作區 {k}");
            k += 1;
        }
        name
    }

    pub fn add_subtab(&mut self, parent: usize) -> Result<usize, String> {
        let at = self.custom_tabs.len();
        // 父指標正規化：舊哨兵 MAX 與越界索引一律收斂到 FAV_KIDS；FAV_PARENT／FAV_KIDS 保留。
        let par = match parent {
            FAV_PARENT | FAV_KIDS => parent,
            usize::MAX => FAV_KIDS,
            v if v >= at => FAV_KIDS,
            v => v,
        };
        let name = self.plan_subtab_name(par);
        self.custom_tabs.push(name);
        self.custom_favs.push(Vec::new());
        self.custom_sub.push(par);
        self.custom_scope.push(None);
        Ok(at)
    }

    /// 規劃某父層下一個子標籤的預設名稱（同父兄弟重名自動加序號）；純函式，供 UI 先量寬再決定是否拒收。
    pub fn plan_subtab_name(&self, parent: usize) -> String {
        let kids: Vec<usize> = (0..self.custom_tabs.len())
            .filter(|j| self.custom_sub.get(*j).copied() == Some(parent))
            .collect();
        let sibling_dup = |t: &str| kids.iter()
            .any(|&j| self.custom_tabs.get(j).map(|x| x.eq_ignore_ascii_case(t.trim())).unwrap_or(false));
        let mut name = format!("子類 {}", kids.len() + 1);
        let mut k = kids.len() + 2;
        while sibling_dup(&name) {
            name = format!("子類 {k}");
            k += 1;
        }
        name
    }

    /// 新增一個頂層工作區（主標籤頁，第 1 層）。同父（FAV_PARENT）兄弟重名拒絕；成功回新索引。
    /// 數據模型：工作區內容仍走 `cfg.cols`，`custom_favs` 為退役只讀遷移 store，此處只照平行陣列
    /// 既有形態補空向量維持長度對齊，不讀、不顯示。
    pub fn add_workspace_root(&mut self) -> Result<usize, String> {
        let name = self.plan_workspace_name();
        let at = self.custom_tabs.len();
        self.custom_tabs.push(name);
        self.custom_favs.push(Vec::new());
        // 頂部「＋」建的是「主標籤」：parent = FAV_PARENT 這個哨兵＝主層；
        // 舊存檔裡的子標籤群用 usize::MAX，兩者從此分開，子標籤帶才不會被搬空。
        self.custom_sub.push(FAV_PARENT);
        self.custom_scope.push(None);
        Ok(at)
    }

    /// 同父兄弟組內把第 `from` 張移到第 `to` 張所在位置（不跨父、不動結構）。
    /// 平行四組 Vec（tabs／favs／sub／scope）一起重排；父指標隨之平移。
    /// 成功回傳舊索引→新索引對照 `map[舊]=新`；越界／不同父／同張 → `None`，不動資料。
    pub fn reorder_sibling(&mut self, from: usize, to: usize) -> Option<Vec<usize>> {
        let n = self.custom_tabs.len();
        if from >= n || to >= n || from == to { return None; }
        let parent = self.custom_sub.get(from).copied().unwrap_or(usize::MAX);
        if self.custom_sub.get(to).copied() != Some(parent) { return None; }
        let sibling = |j: usize| self.custom_sub.get(j).copied() == Some(parent);
        let sib: Vec<usize> = (0..n).filter(|&j| sibling(j)).collect();
        let fp = sib.iter().position(|&x| x == from)?;
        let tp = sib.iter().position(|&x| x == to)?;
        let mut new_sib = sib.clone();
        new_sib.remove(fp);
        // 放進目標 `to` 目前所在的兄弟位次（去除 from 後在剩餘清單裡對應插入點）。
        let insert_at = tp.min(new_sib.len());
        new_sib.insert(insert_at, from);
        let mut map = vec![0usize; n];
        let (mut nt, mut nf, mut ns, mut nc) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut si = 0usize;
        for old in 0..n {
            if sibling(old) {
                let o = new_sib[si];
                si += 1;
                nt.push(self.custom_tabs[o].clone());
                nf.push(self.custom_favs[o].clone());
                ns.push(self.custom_sub[o]);
                nc.push(self.custom_scope[o].clone());
                map[o] = nt.len() - 1;
            } else {
                nt.push(self.custom_tabs[old].clone());
                nf.push(self.custom_favs[old].clone());
                ns.push(self.custom_sub[old]);
                nc.push(self.custom_scope[old].clone());
                map[old] = nt.len() - 1;
            }
        }
        // 父指標平移：哨兵不動，其餘舊索引經 map 對到新位置。
        for v in ns.iter_mut() {
            if *v == usize::MAX || *v == FAV_PARENT || *v == FAV_KIDS { continue; }
            if let Some(&nv) = map.get(*v) { *v = nv; }
        }
        self.custom_tabs = nt;
        self.custom_favs = nf;
        self.custom_sub = ns;
        self.custom_scope = nc;
        Some(map)
    }

    /// 改名第 i 張子類；同父重名拒絕（去空白、大小寫不敏感）。
    pub fn rename_subtab(&mut self, i: usize, name: &str) -> Result<(), String> {
        if i >= self.custom_tabs.len() { return Err("索引越界".into()); }
        if name.trim().is_empty() { return Err("名稱不能為空白".into()); }
        let parent = self.custom_sub.get(i).copied().unwrap_or(usize::MAX);
        let dup = self.custom_tabs.iter().enumerate().any(|(j, t)| {
            j != i && self.custom_sub.get(j).copied() == Some(parent)
                && t.eq_ignore_ascii_case(name.trim())
        });
        if dup { return Err("同名子類已存在".into()); }
        self.custom_tabs[i] = name.trim().to_string();
        Ok(())
    }

#[cfg(test)]
    /// 由目前 ribbon 解析出 `(一級,二級)` 分組鍵。
    /// `ct{i}` 子類 → 其父葉鍵 + `Some(i)`；頂層工作區葉與內建葉 → `(leaf, None)`。
    pub fn active_group_key(&self) -> RibbonGroupKey {
        if let Some(i) = self.ribbon.strip_prefix("ct").and_then(|n| n.parse::<usize>().ok()) {
            match self.custom_sub.get(i).copied().unwrap_or(FAV_KIDS) {
                FAV_PARENT => RibbonGroupKey::new(TAB_FAV, Some(i)),
                FAV_KIDS | usize::MAX => RibbonGroupKey::new(&self.ribbon, None),
                par => RibbonGroupKey::new(&format!("ct{par}"), Some(i)),
            }
        } else {
            RibbonGroupKey::new(&self.ribbon, None)
        }
    }

    // ── v1.190 一次性遷移（收藏數據模型定稿：一份資料 + 查詢／寫入兩層介面）──

    /// 收集一棵舊收藏子樹裡所有照片路徑（遞迴；末尾分隔符統一抹掉）。
    fn bm_subtree_photos(list: &[LegacyBm]) -> Vec<String> {
        let mut out = Vec::new();
        for n in list {
            if n.kind == "photo" {
                if let Some(p) = &n.path {
                    out.push(p.to_string_lossy().trim_end_matches(['/', '\\'].as_slice()).to_string());
                }
            }
            out.extend(Self::bm_subtree_photos(&n.children));
        }
        out
    }
    fn fav2_subtree_photos(n: &FavNode) -> Vec<String> {
        let mut out = Vec::new();
        if n.kind == "photo" && !n.path.is_empty() {
            out.push(n.path.trim_end_matches(['/', '\\'].as_slice()).to_string());
        }
        for c in &n.children { out.extend(Self::fav2_subtree_photos(c)); }
        out
    }
    /// 找／建預設夾（is_default=true，名「我的收藏」），回傳 id。
    fn ensure_default_col(&mut self) -> u64 {
        if let Some(id) = self.cols.iter().find(|c| c.is_default).map(|c| c.id) { return id; }
        let max_existing = self.cols.iter().map(|c| c.id).max().unwrap_or(0);
        let nid = self.cols_next.max(1).max(max_existing + 1);
        self.cols_next = nid + 1;
        self.cols.push(Col { id: nid, name: "我的收藏".into(), group: String::new(),
            cover_mode: "mosaic".into(), cover_path: String::new(), items: Vec::new(),
            is_default: true, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, });
        nid
    }
    /// 同名 + 同 group 的夾已存在 → 併入（不覆蓋）；否則新建。同夾按 path 去重。
    fn merge_col(&mut self, group: &str, name: &str, photos: Vec<String>) -> u64 {
        if let Some(c) = self.cols.iter_mut().find(|c| c.group == group && c.name == name) {
            let mut seen: HashSet<String> = c.items.iter().map(|i| i.path.clone()).collect();
            for p in photos {
                if p.is_empty() || seen.contains(&p) { continue; }
                seen.insert(p.clone());
                c.items.push(ColItem { path: p, added: 0.0, ..Default::default() });
            }
            return c.id;
        }
        let max_existing = self.cols.iter().map(|c| c.id).max().unwrap_or(0);
        let nid = self.cols_next.max(1).max(max_existing + 1);
        self.cols_next = nid + 1;
        let mut seen = HashSet::new();
        let items: Vec<ColItem> = photos.into_iter().filter_map(|p| {
            if p.is_empty() || seen.contains(&p) { return None; }
            seen.insert(p.clone());
            Some(ColItem { path: p, added: 0.0, ..Default::default() })
        }).collect();
        self.cols.push(Col { id: nid, name: name.into(), group: group.into(),
            cover_mode: "mosaic".into(), cover_path: String::new(), items,
            is_default: false, pinned_rank: 0, last_used: 0.0, order: -1.0, no_container: false,
            parent: None, pos: None, tint: 0, });
        nid
    }

    /// 一次性把舊收藏樹併入 cfg.cols。回傳 (遷移夾數, 照片張數, 跳過空夾數)。
    /// 規則見 refs/spec-收藏数据模型-2026-11-23.md：folder 遞迴拍平成 items；樹根散落照片併預設夾；
    /// custom_favs[i] → group「工作區 {i+1}」、夾名前綴「{工作區名} · {原夾名}」；sep 丟棄；
    /// 空 folder 不建夾；同夾按 path 去重、跨夾允許並存；同名同組併入不覆蓋。
    /// 輸入是從舊設定檔 JSON 反序列化出的 [`LegacyFavSnapshot`]，不再讀 Config 舊欄位。
    pub fn migrate_legacy_favs_v1(&mut self, snap: &LegacyFavSnapshot) -> (usize, usize, usize) {
        if self.col_mig_v1 { return (0, 0, 0); }
        // 舊鍵相容：已跑過上一輪試探遷移 → 直接標記完成，不重跑。
        if self.fav_merge_v147 { self.col_mig_v1 = true; return (0, 0, 0); }

        let mut cols_n = 0usize;
        let mut photos_n = 0usize;
        let mut skipped = 0usize;
        let def_id = self.ensure_default_col();

        // 1) 主樹 fav_main；bookmarks 與 fav_main 可能互為副本，merge_col 同夾按 path 去重，
        //    兩條通路都走，重疊不複寫。
        for node in &snap.fav_main {
            Self::migrate_bm_node(self, node, "", "", def_id, &mut cols_n, &mut photos_n, &mut skipped);
        }
        for node in &snap.bookmarks {
            Self::migrate_bm_node(self, node, "", "", def_id, &mut cols_n, &mut photos_n, &mut skipped);
        }
        // 2) 舊 fav2（FavNode 樹）
        for node in self.fav2.clone() {
            Self::migrate_fav2_node(self, &node, "", "", def_id, &mut cols_n, &mut photos_n, &mut skipped);
        }
        // 3) 各工作區樹 custom_favs[i] → group「工作區 {i+1}」
        for (i, tree) in snap.custom_favs.iter().enumerate() {
            let group = format!("收藏夾 {}", i + 1);
            let tab = snap.custom_tabs.get(i).cloned().unwrap_or_default();
            for node in tree {
                Self::migrate_bm_node(self, node, &group, &tab, def_id, &mut cols_n, &mut photos_n, &mut skipped);
            }
        }
        // 4) pin_tree：命中同名夾寫 pinned_rank（1..n），其餘清 0；釘選板本身退役。
        self.apply_pin_tree_ranks(&snap.pin_tree);

        // v1.197 P0：遷移寫入 cfg.cols 後在 cfg 側 bump 版本號；App::new 啟動時同步到 App.cols_rev，
        // 否則 rebuild_home_projection 因 rev 相等早退，主頁投影停在空快照。
        self.cols_rev = self.cols_rev.wrapping_add(1);
        self.col_mig_v1 = true;
        (cols_n, photos_n, skipped)
    }

    /// v1.200.3：舊 `home_sort` 二次排序固化進 `order` 後退役。
    /// 遷移前顯示序＝`cols_sorted_of` 再疊舊 home_sort 比較鍵（count：張數降序再名；
    /// 其餘：名稱升序）；按該序把 `order` 寫成位置序，之後顯示序唯一真源回到
    /// `cols_sorted_of`。冪等：清空後再跑不動任何值。
    pub fn migrate_home_sort_order(&mut self) {
        if self.home_sort.is_empty() { return; }
        let mut proj: Vec<(u64, String, usize)> = cols_sorted_of(&self)
            .iter().filter_map(|id| self.cols.iter().find(|c| c.id == *id)
                .map(|c| (c.id, c.name.clone(), c.items.len()))).collect();
        match self.home_sort.as_str() {
            "count" => proj.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1))),
            _ => proj.sort_by(|a, b| a.1.cmp(&b.1)),
        }
        for (i, (id, _, _)) in proj.iter().enumerate() {
            if let Some(c) = self.cols.iter_mut().find(|c| c.id == *id) {
                c.order = i as f64;
            }
        }
        self.home_sort.clear();
    }

    fn migrate_bm_node(&mut self, node: &LegacyBm, group: &str, prefix: &str, def_id: u64,
        cols_n: &mut usize, photos_n: &mut usize, skipped: &mut usize) {
        if node.kind == "sep" { return; }
        // virtual 節點是動態篩選收藏（filt），沒有可固化的靜態成員；不為它建空夾。
        if node.kind == "virtual" { return; }
        if node.kind == "photo" {
            if let Some(p) = &node.path {
                let p = p.to_string_lossy().trim_end_matches(['/', '\\'].as_slice()).to_string();
                if !p.is_empty() {
                    if let Some(d) = self.cols.iter_mut().find(|c| c.id == def_id) {
                        if !d.items.iter().any(|i| i.path == p) {
                            d.items.push(ColItem { path: p, added: 0.0, ..Default::default() });
                            *photos_n += 1;
                        }
                    }
                }
            }
            return;
        }
        let photos = Self::bm_subtree_photos(&node.children);
        if photos.is_empty() { *skipped += 1; return; }
        let name = if prefix.is_empty() { node.name.clone() } else { format!("{} · {}", prefix, node.name) };
        self.merge_col(group, &name, photos.clone());
        *cols_n += 1; *photos_n += photos.len();
    }

    fn migrate_fav2_node(&mut self, node: &FavNode, group: &str, prefix: &str, def_id: u64,
        cols_n: &mut usize, photos_n: &mut usize, skipped: &mut usize) {
        if node.kind == "sep" { return; }
        if node.kind == "photo" {
            let p = node.path.trim_end_matches(['/', '\\'].as_slice()).to_string();
            if !p.is_empty() {
                if let Some(d) = self.cols.iter_mut().find(|c| c.id == def_id) {
                    if !d.items.iter().any(|i| i.path == p) {
                        d.items.push(ColItem { path: p, added: 0.0, ..Default::default() });
                        *photos_n += 1;
                    }
                }
            }
            return;
        }
        let photos = Self::fav2_subtree_photos(node);
        if photos.is_empty() { *skipped += 1; return; }
        let name = if prefix.is_empty() { node.name.clone() } else { format!("{} · {}", prefix, node.name) };
        self.merge_col(group, &name, photos.clone());
        *cols_n += 1; *photos_n += photos.len();
    }

    fn apply_pin_tree_ranks(&mut self, pin_tree: &[LegacyBm]) {
        for c in &mut self.cols { c.pinned_rank = 0; }
        let mut rank = 1u8;
        for node in pin_tree {
            if node.kind == "photo" { continue; }
            if let Some(c) = self.cols.iter_mut().find(|c| c.name == node.name) {
                c.pinned_rank = rank;
                rank = rank.saturating_add(1);
            }
        }
    }

    /// V9：fav2_next 若小於實際最大 id → 自動抬到 max+1（防止 id 重用造成誤選）；回傳是否被抬升。
    pub fn fix_fav2_next(&mut self) -> bool {
        fn fav2_max_id(list: &[FavNode]) -> u64 {
            list.iter().map(|n| n.id.max(fav2_max_id(&n.children))).max().unwrap_or(0)
        }
        let want = fav2_max_id(&self.fav2) + 1;
        if self.fav2_next < want { self.fav2_next = want; true } else { false }
    }
    /// V1：舊檔讀不到 schema（=0）視為 146；新寫一律 148（落盤時由 save_cfg 統一設定）。
    pub fn normalize_schema(&mut self) { if self.schema == 0 { self.schema = 146; } }

    /// Bing 壁紙：手改設定檔也不能越界／指向不存在的槽；最多 5 張，active 收斂到 0。
    pub fn normalize_bing_wall(&mut self) {
        self.bing_wall_paths.truncate(crate::bingwall::BING_SLOTS);
        self.bing_wall_paths.retain(|p| !p.trim().is_empty());
        if self.bing_wall_paths.is_empty() {
            self.bing_wall_active = 0;
        } else {
            self.bing_wall_active = (self.bing_wall_active as usize % self.bing_wall_paths.len()) as u8;
        }
        // 六檔＋自訂分鐘；0／未知值回落 20 秒。
        if ![10, 20, 60, 300, 900, 3600].contains(&self.wall_slide_secs) {
            self.wall_slide_secs = 20;
        }
    }

    /// 真·抓屏毛玻璃：手改 config.json 也收斂到設定窗範圍，坏值不讓 shader 溢位。
    pub fn normalize_glass(&mut self) {
        self.glass_radius = self.glass_radius.clamp(1.0, 24.0);
        self.glass_tint = self.glass_tint.clamp(0.0, 0.6);
    }

    /// 標籤樹自愈：長度對齊；parent 指向不存在／自己／成環 → 收回 `FAV_KIDS` 根層；
    /// 舊哨兵 `usize::MAX` → `FAV_KIDS`（留在收藏子標籤群，不搬上頂部）。只清父指標，**不刪標籤**；
    /// 每條違規記一行 log，不 panic。放在既有載入自愈流程，不另開載入階段。
    pub fn normalize_tab_tree(&mut self) {
        let n = self.custom_tabs.len();
        self.custom_sub.resize(n, FAV_KIDS);
        let mut bad: Vec<(usize, String)> = Vec::new();
        for i in 0..n {
            let p = self.custom_sub[i];
            if p == FAV_PARENT || p == FAV_KIDS { continue; }
            if p == usize::MAX { bad.push((i, "舊哨兵 MAX 收斂到 FAV_KIDS".into())); continue; }
            if p >= n { bad.push((i, "parent 指向不存在的標籤".into())); continue; }
            if p == i { bad.push((i, "parent 指向自己".into())); continue; }
            // 成環：沿父鏈走，超過 n 步或繞回自己 → 斷到根。
            let mut cur = p;
            let mut steps = 0usize;
            let mut cyclic = false;
            while !tab_is_root(cur) {
                if cur >= n || steps > n { cyclic = true; break; }
                if cur == i { cyclic = true; break; }
                cur = self.custom_sub[cur];
                steps += 1;
            }
            if cyclic { bad.push((i, "parent 造成循環".into())); continue; }
        }
        for (id, why) in &bad {
            if let Some(v) = self.custom_sub.get_mut(*id) { *v = FAV_KIDS; }
            crate::log_line(&format!("[tab-tree] 標籤 {} 收回根層：{}", id, why));
        }
    }

    /// 哨兵與懸空索引正規化：舊哨兵 `usize::MAX` 與越界索引一律收斂成 `FAV_KIDS`；
    /// `FAV_PARENT`（頂部主標籤）、`FAV_KIDS` 保留，不 panic、不空帶。
    pub fn normalize_subtree(&mut self) {
        // 舊存檔的根哨兵（usize::MAX）＝當年在收藏葉底下那條子標籤帶的成員，
        // 一律收斂成 FAV_KIDS（收藏的子標籤群），不要升級成主標籤；
        // 頂部「＋」新建的主標籤記的是 FAV_PARENT，兩者從此各歸各位。
        let n = self.custom_tabs.len();
        for v in self.custom_sub.iter_mut() {
            if *v == usize::MAX || (*v >= n && *v != FAV_PARENT && *v != FAV_KIDS) { *v = FAV_KIDS; }
        }
    }

    /// 父子層級自癒：`parent` 指向不存在的 id／自己／只讀磚／已在第二層的節點，
    /// 或造成循環 → 一律收回 `None`（頂層）。只清父指標，**永不刪除收藏夾**；
    /// 每條違規記一行 log，不 panic。放在既有載入自癒流程裡，不另開載入階段。
    pub fn normalize_col_parent(&mut self) {
        let n = self.cols.len();
        let mut bad: Vec<(u64, String)> = Vec::new();
        for c in &self.cols {
            let Some(p) = c.parent else { continue };
            let Some(parent) = self.cols.iter().find(|x| x.id == p) else {
                bad.push((c.id, "parent 指向不存在的收藏夾".into())); continue;
            };
            if p == c.id { bad.push((c.id, "parent 指向自己".into())); continue; }
            if parent.no_container { bad.push((c.id, "parent 是只讀磚，不能當父層".into())); continue; }
            if parent.parent.is_some() { bad.push((c.id, "parent 已在第二層，會造成第三層".into())); continue; }
            // 循環：從 parent 沿 parent 鏈往上走，繞回自己或超過 n 步 → 成環。
            let mut cur = Some(p);
            let mut steps = 0usize;
            let mut cyclic = false;
            while let Some(cid) = cur {
                if cid == c.id { cyclic = true; break; }
                let Some(next) = self.cols.iter().find(|x| x.id == cid) else { break };
                cur = next.parent;
                steps += 1;
                if steps > n { cyclic = true; break; }
            }
            if cyclic { bad.push((c.id, "parent 造成循環".into())); }
        }
        for (id, why) in &bad {
            if let Some(c) = self.cols.iter_mut().find(|x| x.id == *id) { c.parent = None; }
            crate::log_line(&format!("[col-parent] 收藏 {} 收回頂層：{}", id, why));
        }
    }

    /// 夾被刪除／合併後，其下子夾提升為頂層（parent=None）；
    /// 否則子夾 parent 指向已不存在的夾，本場景從界面消失，要重啟自癒才收回。
    pub(crate) fn lift_children_to_top(&mut self, parent_id: u64) {
        for c in self.cols.iter_mut() {
            if c.parent == Some(parent_id) { c.parent = None; }
        }
    }
}


/// 解析設定檔路徑。整個進程生命週期只在第一次呼叫時跑這段，結果進 OnceLock 快取；
/// 之後所有呼叫只讀快取，絕不再碰檔案系統做寫入探測。
///
/// v1.181.0：徹底拿掉舊版「寫一枚 `.w` 探針再刪」的可寫性探測——Windows 上 `.w`
/// 被 Defender／搜尋索引短暫佔用時 `remove_file` 會失敗，殘留的探針檔就這麼一枚枚
/// 堆在使用者目錄裡。可寫性只看 `create_dir_all` 的回傳值（搭配 `exists()` 判定），
/// 失敗直接走兜底目錄，不重試、不循環換目錄。`.tsepic`／`ShutterRS` → 新名字的
/// 一次性搬遷也收斂在這個初始化函式裡，整個進程只執行一次。
/// 遷移結果報告：是否做過遷移、失敗檔案清單。
#[derive(Default, Debug, PartialEq, Eq)]
pub struct LegacyMigrateReport {
    pub migrated: bool,
    pub failures: Vec<PathBuf>,
}

/// 逐檔複製後校驗大小：來源/目標位元組數必須一致，否則回傳錯誤。
fn copy_tree_checked(from: &Path, to: &Path) -> std::io::Result<()> {
    copy_tree(from, to)?;
    let mut budget = crate::limits::COPY_MAX_ITEMS;
    verify_copied_tree(from, to, 0, &mut budget)
}

/// 遞迴比對複製結果；深度／條目預算用盡即中止（防失控遞迴掃爆磁碟）。
/// 與 `copy_tree_walk` 同口徑跳過 symlink／junction，否則會拿連結目標比對不存在的副本。
fn verify_copied_tree(from: &Path, to: &Path, depth: usize, budget: &mut usize) -> std::io::Result<()> {
    if depth >= crate::limits::COPY_MAX_DEPTH {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("copy depth limit exceeded: {}", from.display()),
        ));
    }
    for e in std::fs::read_dir(from)? {
        let e = e?;
        *budget = budget.saturating_sub(1);
        if *budget == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("copy item budget exceeded: {}", from.display()),
            ));
        }
        let f = e.path();
        let Some(ft) = std::fs::symlink_metadata(&f).ok().map(|m| m.file_type()) else { continue };
        if ft.is_symlink() { continue; }
        let t = to.join(e.file_name());
        if ft.is_dir() {
            verify_copied_tree(&f, &t, depth + 1, budget)?;
        } else {
            let src_len = std::fs::metadata(&f)?.len();
            let dst_len = std::fs::metadata(&t)?.len();
            if src_len != dst_len {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("size mismatch: {} ({} != {})", f.display(), src_len, dst_len),
                ));
            }
        }
    }
    Ok(())
}

/// 寫一條遷移日誌到應用暫存目錄的 `migrate.log`（失敗也留痕，不阻斷啟動）。
fn append_migrate_log(old: &Path, target: &Path, outcome: &str) {
    let dir = app_temp_dir();
    let line = format!(
        "{} old={} target={} {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        old.display(),
        target.display(),
        outcome
    );
    let log = dir.join("migrate.log");
    // 超過單檔上限先輪轉：舊檔改名 `.1`（覆蓋前一份備份），再開新檔寫入。
    let over = std::fs::metadata(&log).map(|m| m.len() > crate::limits::LOG_MAX_BYTES).unwrap_or(false);
    if over {
        let backup = dir.join("migrate.log.1");
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::rename(&log, &backup);
    }    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

/// 把第一個存在的舊資料樹複製到 `target`（目標已存在則不動）。
///
/// 複製而非搬移：舊目錄保留不刪（deprecated 留底，第二段命名統一批再收斂最終名）。
/// 任一檔案複製或大小校驗失敗 → 中止本次遷移、清掉半拉目標、記日誌，下次啟動再試；
/// 不把半拉目標當成遷移完成。回傳 [`LegacyMigrateReport`]。
fn migrate_legacy_tree(target: &Path, legacy: &[PathBuf]) -> LegacyMigrateReport {
    let mut report = LegacyMigrateReport::default();
    if target.exists() { return report; }
    for old in legacy {
        if !old.is_dir() { continue; }
        if let Err(e) = copy_tree_checked(old, target) {
            let _ = std::fs::remove_dir_all(target);
            eprintln!("[migrate] 舊設定遷移失敗：{e}（{} → {}）", old.display(), target.display());
            append_migrate_log(old, target, &format!("FAILED: {e}"));
            return report;
        }
        append_migrate_log(old, target, "OK");
        report.migrated = true;
        return report;
    }
    report
}

/// 兩個獨立入口各自一份設定；名稱按 EntryMode 後綴，數據不互通。
fn entry_config_dir_name(mode: crate::EntryMode) -> &'static str {
    match mode {
        crate::EntryMode::Image => ".jhenhuajing",
        crate::EntryMode::Doc => ".jhenhuajing-doc",
    }
}

fn entry_data_dir_name(mode: crate::EntryMode) -> &'static str {
    match mode {
        crate::EntryMode::Image => "jhenhuajing",
        crate::EntryMode::Doc => "jhenhuajing-doc",
    }
}

fn resolve_config_path() -> PathBuf {
    let mode = crate::entry_mode();
    // 第一候選：exe 同層，按入口後綴隔離。
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        let dir = d.join(entry_config_dir_name(mode));
        // 舊版 `.tsepic`／`.chengming` 遷移只給圖片主程式，不把舊收藏灌進其他入口。
        if mode == crate::EntryMode::Image {
            let _ = migrate_legacy_tree(&dir, &[d.join(".tsepic"), d.join(".chengming")]);
        }
        if std::fs::create_dir_all(&dir).is_ok() && dir.exists() {
            return dir.join("config.json");
        }
    }
    // 兜底：使用者資料目錄，同样按入口隔離。
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join(entry_data_dir_name(mode));
    if mode == crate::EntryMode::Image {
        let _ = migrate_legacy_tree(&dir, &[base.join("ShutterRS"), base.join("chengming")]);
    }
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.json")
}

pub fn config_path() -> PathBuf {
    static CACHE: OnceLock<PathBuf> = OnceLock::new();
    CACHE.get_or_init(resolve_config_path).clone()
}

/// 設定所在目錄（`config_path()` 的父層）；供內附工具解出落地用。
pub fn config_dir() -> PathBuf {
    config_path()
        .parent()
        .map(|p| p.to_path_buf())
        .or_else(home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 本機臨時目錄下的應用專屬暫存資料夾：日誌／暫存物一律落這裡，
/// 不寫進使用者相簿或設定目錄，避免反覆建立刪除的臨時檔塞爆回收站。
pub fn app_temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(entry_data_dir_name(crate::entry_mode()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// 使用者家目錄
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
}

/// 本機磁碟（Windows：C:..Z:／Linux：根目錄），供「此電腦」節點展開
pub fn drives() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLogicalDrives() -> u32;
            fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
        }
        // 位元遮罩方式：只問系統「有哪些磁碟代號」，不會去摸裝置。
        // 再用 GetDriveTypeW 把「網路磁碟(4)」「光碟機(5)」「未知(0)」「沒有根目錄(1)」剔掉：
        // 這些代號就算存在，一 read_dir 就可能卡上幾十秒，UI 執行緒會直接「未響應」。
        let mask = unsafe { GetLogicalDrives() };
        let mut v = Vec::new();
        for c in b'C'..=b'Z' {
            let bit = (c as u32) - ('A' as u32);
            if mask & (1 << bit) == 0 { continue; }
            let root = format!("{}:\\", c as char);
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
            let ty = unsafe { GetDriveTypeW(wide.as_ptr()) };
            // 2=可移除 3=固定 6=RAM 碟；其餘（0 未知 / 1 無根 / 4 網路 / 5 光碟）一律不列
            if ty == 2 || ty == 3 || ty == 6 { v.push(PathBuf::from(root)); }
        }
        return v;
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}

/// 磁碟顯示名稱：Windows 取磁碟卷標，格式「卷標 (C:)」；取不到就「本機磁碟 (C:)」
/// 跨平台的磁碟卷標查詢：只有 Windows 有卷標，其他回 None
pub fn volume_label_of(root: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        unsafe { volume_label(root) }
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        None
    }
}

#[cfg(windows)]
unsafe fn volume_label(root: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumeInformationW(
            lp_root: *const u16,
            lp_volume_name: *mut u16,
            n_volume_name_size: u32,
            lp_serial: *mut u32,
            lp_max_component: *mut u32,
            lp_fs_flags: *mut u32,
            lp_fs_name: *mut u16,
            n_fs_name_size: u32,
        ) -> i32;
    }
    let mut w: Vec<u16> = root.as_os_str().encode_wide().collect();
    w.push(0);
    let mut buf = [0u16; 261];
    let ok = GetVolumeInformationW(w.as_ptr(), buf.as_mut_ptr(), 261,
        std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(),
        std::ptr::null_mut(), 0);
    if ok == 0 { return None; }
    let s: String = String::from_utf16_lossy(&buf).trim_matches('\0').to_string();
    if s.trim().is_empty() { None } else { Some(s) }
}

/// 檔案總管樹最上面那三列：桌面／圖片／下載（存在才收）
pub fn special_dirs() -> Vec<PathBuf> {
    let home = home_dir();
    let mut out = Vec::new();
    if let Some(h) = home {
        for sub in ["Desktop", "Pictures", "Downloads"] {
            let p = h.join(sub);
            if p.is_dir() { out.push(p); }
        }
    }
    out
}

/// 沒有設定檔時的預設根目錄：圖片／桌面／下載，最後才用家目錄
/// 目前資料夾底下的子資料夾（不遞迴），給中控面板開頭的資料夾磚用。
/// 上限 500 個，避免在系統目錄（C:\Windows 之類）把 UI 卡住。
fn list_sub_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        if out.len() >= 500 { break; }
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') { continue; }
        if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
        out.push(p);
    }
    out.sort_by_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    out
}

fn default_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(h) = home.clone() {
        for sub in ["Pictures", "Desktop", "Downloads"] {
            let p = h.join(sub);
            if p.is_dir() && !out.contains(&p) { out.push(p); }
        }
        if out.is_empty() && h.is_dir() { out.push(h.clone()); }
    }
    if out.is_empty() {
        if let Ok(cwd) = std::env::current_dir() { if cwd.is_dir() { out.push(cwd); } }
    }
    out
}

/// 使用者資料夾下的共用設定：exe 被複製到別的資料夾時，
/// 靠它把資料夾清單／收藏夾／關鍵字帶過去，不必重新設定。
pub fn shared_config_path() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("JhenHuaJing");
    // 舊版共享設定放在 `ShutterRS`，首次啟動整包複製過來；舊目錄留底不刪。
    let _ = migrate_legacy_tree(&dir, &[base.join("ShutterRS")]);
    let _ = std::fs::create_dir_all(&dir);
    dir.join("shared-config.json")
}

/// V2：原子寫入設定檔——先寫 `<名>.tmp` → fsync 檔案 → rename 覆蓋正式檔 → fsync 目錄。
/// 禁止再直接 `fs::write` 正式檔；rename 失敗時保留 tmp 並在日誌提示，不靜默丟資料。
pub fn atomic_write_config(path: &PathBuf, s: &str) -> std::io::Result<()> {
    use std::io::Write;
    let file_name = path
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad cfg path"))?;
    let tmp = path.with_file_name(format!("{}.tmp", file_name.to_string_lossy()));
    {
        let mut f = std::fs::OpenOptions::new()
            .create(true).write(true).truncate(true).open(&tmp)?;
        f.write_all(s.as_bytes())?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        // 暫存檔是rename失敗時唯一還原點，絕對不能刪。固定同名，下次成功會自然覆蓋。
        eprintln!("[cfg] 設定 rename 失敗：{e}（已保留暫存 {}，請勿手動刪除）", tmp.display());
        return Err(e);
    }
    if let Some(dir) = path.parent() {
        if let Ok(d) = std::fs::OpenOptions::new().read(true).open(dir) { let _ = d.sync_all(); }
    }
    Ok(())
}

/// 六塊面板全被收起來（收邊／隱藏）＝畫面上什麼都沒有。這種設定一載入就看不見面板，
/// 使用者只會覺得「面板不見了」，所以啟動時直接恢復預設佈局。
fn panel_none_visible(c: &Config) -> bool {
    // 全部面板都被收起來＝畫面上什麼都沒有，啟動時恢復預設佈局。
    // 資訊面板擱置（預設 dock=0），不算在「畫面上該有卻不見」裡；只看關鍵字。
    c.pnl_tags.dock == 0 || c.pnl_tags.dock == 6
}

fn restore_all_panels(c: &mut Config) {
    c.pnl_tags = { let mut t = pnl_side_default(); t.order = 1; t.h = 420.0; t };
}

/// 已存資料強制繁體遷移（2026-12-02 定案，強制繁體、無開關）：
/// 載入舊設定時把使用者命名文字（name/tags/…）一次性轉繁體，路徑與枚舉鍵不動。
/// 幂等：版本號 opencc_trad_ver≥1 或沒有欄位被改動時原樣回傳。
fn migrate_opencc_traditional(path: &Path, raw: &str) -> String {
    // 已遷移過：只看版本號，零成本跳過。
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) {
        if v.get("opencc_trad_ver").and_then(|x| x.as_u64()).unwrap_or(0) >= 1 {
            return raw.to_string();
        }
    }
    let (converted, changed) = crate::opencc::traditionalize_config_json(raw);
    if !changed {
        // 沒有簡體文字可轉：補版本號寫回（避免每次啟動都掃一遍），寫入失敗也不阻斷。
        if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(raw) {
            if let Some(o) = v.as_object_mut() {
                o.insert("opencc_trad_ver".into(), serde_json::json!(1u8));
            }
            if let Ok(s) = serde_json::to_string_pretty(&v) {
                let _ = atomic_write_config(&path.to_path_buf(), &s);
                return s;
            }
        }
        return raw.to_string();
    }
    // 有改動：先補版本號，再原子寫回；備份交給上層 write_config_once 既有的 config.json.bak。
    if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&converted) {
        if let Some(o) = v.as_object_mut() {
            o.insert("opencc_trad_ver".into(), serde_json::json!(1u8));
        }
        if let Ok(s) = serde_json::to_string_pretty(&v) {
            if let Err(e) = atomic_write_config(&path.to_path_buf(), &s) {
                eprintln!("[opencc] 繁體遷移寫回失敗：{e}（內存仍用已轉換內容）");
            }
            return s;
        }
    }
    converted
}

pub fn load_config() -> Config {
    let mut c = load_config_raw();
    // 就遷移成 Pulse 的預設集（名稱 → 修改日期 → 類型 → 大小），否則使用者看到的是舊欄位。
    // 舊欄位集含「相機／關鍵字／評級」那幾欄、又沒有「修改日期」→ 一律換成 Pulse 的預設集
    let legacy = c.detail_cols.iter().any(|k| k == "camera" || k == "kw" || k == "lens");
    let lacks_pulse = !c.detail_cols.iter().any(|k| k == "mdate");
    if !c.detail_cols.is_empty() && (legacy || lacks_pulse) {
        c.detail_cols = default_detail_cols();
    }
    // v1.176：工作區父子指標自愈（舊設定檔可能越界／成環，會讓頁籤排序 panic → 開機即閃退）；
    // 兩層標籤守衛與斷鏈／成環收斂統一走 normalize_tab_tree。
    let n = c.custom_tabs.len();
    c.normalize_tab_tree();
    // v1.199.0：二級子類內容範圍欄位自愈——長度對齊 custom_tabs，缺項補 None。
    c.custom_scope.resize(n, None);
    // 會話讀入防禦（Pulse session.cpp clamp 語意）：手改 config.json 造成的越界 active／
    // hist_pos／color_rgb／髒落點字串在這裡收斂，避免載入會話時下標 panic。
    for s in &mut c.doc_sessions {
        crate::docbook::normalize_doc_session(s);
    }
    if let Some(s) = c.doc_session_auto.as_mut() {
        crate::docbook::normalize_doc_session(s);
    }
    // 特效形狀 id 非法（≥6 或舊 none/off/空對應的壞值）→ 落回預設 0，永不進入未選特效態。
    if c.ov_geom >= 6 { c.ov_geom = 0; }
    // 影片縮圖拼接檔位：只接受 2／4／6／9，手改坏值回落 4。
    if !crate::vidthumb::CELL_MODES.contains(&(c.vid_thumb_cells as usize)) {
        c.vid_thumb_cells = 4;
    }
    // Bing 壁紙 5 槽／輪播間隔自愈（手改 config.json 不許下標 panic）。
    c.normalize_bing_wall();
    c.normalize_glass();
    // 子標籤索引自愈：active 越界回落末項；kw_tiles 越界子標籤條目剔除（避免排序路徑下標 panic）。
    if c.kw_subs_active >= c.kw_subs.len() { c.kw_subs_active = c.kw_subs.len().saturating_sub(1); }
    c.kw_tiles.retain(|(s, _)| *s < c.kw_subs.len());
    // v-next：採集「該用戶全部」定案。老設定檔磁碟上已存 collect_limit=0(200)、
    // doc_collect_pages=20，光改 serde 預設對它們無效 → 一次性搬成 2(全部)／0(不限)。
    // 標記只寫一次，之後使用者自己在下拉選的 200／500 或翻頁上限不再被覆蓋。
    if !c.collect_all_migrated {
        c.collect_limit = 2;
        c.doc_collect_limit = 2;
        c.doc_collect_pages = 0;
        c.collect_all_migrated = true;
    }
    c
}

fn load_config_raw() -> Config {
    // 玻璃是 Windows 的 DWM 能力：其他平台一律當「無」，免得畫出一張透明怪視窗
    #[cfg(not(windows))]
    {
        let mut c = load_config_inner();
        // 非 Windows 沒有 DWM：材質一律當「無」，玻璃模式也歸 0
        c.glass_mode = 0;
        c.left_dock = false;
        c.right_dock = false;
        return c;
    }
    #[cfg(windows)]
    {
        let mut c = load_config_inner();
        // 舊設定裡可能還留著「左側欄／右側面板」的開關，讀進來就強制關掉
        c.left_dock = false;
        c.right_dock = false;
        c
    }
}

/// 舊設定裡沒有新加的「收藏欄開關」鈕：載入時補進去，不然更新後工具列看不到這顆鈕。
/// 關鍵字路徑比對：`k` 的節段序列裡是否包含完整的 `tag` 節段序列。
/// 「中國|內蒙古|呼倫貝爾|山脈」含「呼倫貝爾」、含「山脈」，也含「內蒙古|呼倫貝爾」。
fn tag_path_contains(k: &str, tag: &str) -> bool {
    let kk: Vec<String> = k.split('|').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    let tt: Vec<String> = tag.split('|').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    if tt.is_empty() || tt.len() > kk.len() { return false; }
    kk.windows(tt.len()).any(|w| w == tt.as_slice())
}

fn ensure_toolbar_items(c: &mut Config) {
    // 新工具列鈕要對舊設定檔補上，否則老使用者升級後看不到
    // 失效的舊工具列鍵一律砍掉（清單／詳細／面板配置／資料夾樹密度／就地展開…都是沒有實作的死鈕）：
    // 清單與詳細的繪製迴圈是空陣列，panel／density／expand 在 tb_item 也沒有分支，留著只會讓設定清單多出沒用的列。
    // p_kwa（關鍵字管理員）功能已砍，連入口都沒有；舊設定檔裡的這個鍵一律剔除，
    // 設定窗與 ribbon 都不再出現。底下測試只留一條防回歸。
    // p_collect 必須在白名單：採集入口靠它進工具列，遺漏會被 retain 剔除、图标成擺設。
    const VALID: [&str; 11] = ["thumb", "p_cull", "p_kwb", "p_kw",
        "p_info", "sliders", "trash", "db", "star", "sep", "p_collect"];
    c.toolbar_items.retain(|k| VALID.contains(&k.as_str()));
    // p_kt／p_ktree 是失效鍵（假選單、無繪製落點），舊設定裡的也一併剔除；
    // 不再自動補回，設定窗與 ribbon 都不再出現。
    // 已移除功能的舊工具列鍵一併清掉：收藏欄開關 bmbar、卡片文字對齊 align、面板配置等。
    c.toolbar_items.retain(|k| k != "bmbar" && k != "p_all" && k != "align" && k != "expand" && k != "lut" && k != "layers");
    // 使用者 11-12 要求整組刪掉「資料夾就地展開」，舊設定一律關閉，不再有展開格
    c.expand_folders = false;
    c.expand_auto = false;
}

/// 讀檔後立刻把字形表灌進全域：OpenCC 的最後一層覆蓋從第一幀就生效。
fn load_config_inner() -> Config {
    let c = load_config_files();
    crate::glyphsub::set_from_cfg(&c.glyph_sel, &c.glyph_custom, &c.glyph_hidden);
    c
}

fn load_config_files() -> Config {
    let primary = config_path();
    if let Ok(s) = std::fs::read_to_string(&primary) {
        let s = migrate_opencc_traditional(&primary, &s);
        if let Ok(mut c) = serde_json::from_str::<Config>(&s) {
            // 舊版預設圓角 10px；PicRand 的 picRadius 是 8px，這裡一次性跟著改過來
            if (c.thumb_radius - 10.0).abs() < 0.01 { c.thumb_radius = 8.0; }
            // v30.171：瀑布池設定照 PicRand —— PicRand 沒有「自動欄數」，只有 2–8 欄（預設 4）。
            // 舊設定停在 0（自動）的一次性改成 4 欄，否則欄寬會隨縮圖大小亂跳，跟 PicRand 的
            // columnWidth = (可用寬 - 12*2 - (cols-1)*gap) / cols 完全對不上。
            if c.mason_cols < 2 || c.mason_cols > 8 { c.mason_cols = 4; }
            // 「圖片牆」整個功能已移除（使用者 11-12 要求）：舊設定停在 wall 的一律退回網格
            if c.view == "wall" { c.view = "grid".into(); }
            if c.view == "content" || c.view == "detail" { c.view = "grid".into(); }
            ensure_toolbar_items(&mut c);
            bm_normalize(&mut c.bookmarks);
            c.normalize_schema();
            c.normalize_subtree();
            c.normalize_col_parent();
            if !c.roots.is_empty() { c.roots_seen = true; }
            return c;
        }
    }
    // V6 二級降級：正式檔截斷／壞掉 → 先讀 config.json.bak 還原（不靜默清空收藏）。
    let bak = primary.with_file_name("config.json.bak");
    if let Ok(s) = std::fs::read_to_string(&bak) {
        let s = migrate_opencc_traditional(&bak, &s);
        if let Ok(mut c) = serde_json::from_str::<Config>(&s) {
            c.restored_from_bak = true;
            c.normalize_schema();
            c.normalize_subtree();
            c.normalize_col_parent();
            ensure_toolbar_items(&mut c);
            bm_normalize(&mut c.bookmarks);
            if !c.roots.is_empty() { c.roots_seen = true; }
            return c;
        }
    }
    let shared = shared_config_path();
    if shared != primary {
        if let Ok(s) = std::fs::read_to_string(&shared) {
            let s = migrate_opencc_traditional(&shared, &s);
            if let Ok(mut c) = serde_json::from_str::<Config>(&s) {
                if panel_none_visible(&c) { restore_all_panels(&mut c); }
                if c.view == "wall" { c.view = "grid".into(); }
                if c.view == "content" || c.view == "detail" { c.view = "grid".into(); }
                ensure_toolbar_items(&mut c);
                bm_normalize(&mut c.bookmarks);
                c.normalize_schema();
                c.normalize_subtree();
                c.normalize_col_parent();
                if !c.roots.is_empty() { c.roots_seen = true; }
                let _ = atomic_write_config(&primary, &s);
                return c;
            }
        }
    }
    Config::default()
}

/// 跨盒快捷搜索命中項（WitchDrawer 快捷面板）：只持路徑／盒名引用，不搬檔、不建私有庫。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickFindHit {
    pub name: String,
    pub path: String,
    pub box_name: String,
    /// true＝圖片主葉收藏；false＝文件主葉收藏。用來決定雙擊後往哪個主葉定位。
    pub is_image: bool,
}

/// 跨盒搜索純函式：掃圖片主葉 `cols` 與文件主葉 `doc_home_favs`，
/// 按 名稱／路徑／盒名 三欄位做不分大小寫包含比對，上限 300 筆。
/// 完全只讀 cfg 內的路徑引用，不碰磁碟、不寫檔案。
pub fn quick_find(cfg: &Config, query: &str, limit: usize) -> Vec<QuickFindHit> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<QuickFindHit> = Vec::new();
    if q.is_empty() { return out; }
    let matches = |name: &str, path: &str, box_name: &str| -> bool {
        name.to_lowercase().contains(&q)
            || path.to_lowercase().contains(&q)
            || box_name.to_lowercase().contains(&q)
    };
    // 圖片主葉：每顆收藏磚的 group 即盒名；名稱取 col.name 或路徑檔名。
    for c in &cfg.cols {
        let box_name = c.group.clone();
        let path = if !c.cover_path.is_empty() {
            c.cover_path.clone()
        } else {
            c.items.first().map(|i| i.path.clone()).unwrap_or_default()
        };
        let name = if c.name.is_empty() {
            std::path::Path::new(&path).file_name()
                .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
        } else { c.name.clone() };
        if matches(&name, &path, &box_name) {
            out.push(QuickFindHit { name, path, box_name, is_image: true });
        }
    }
    // 文件主葉：DocGroup＝盒，DocRef＝磚。
    for g in &cfg.doc_home_favs {
        for r in &g.items {
            let name = if r.name.is_empty() {
                std::path::Path::new(&r.path).file_name()
                    .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
            } else { r.name.clone() };
            if matches(&name, &r.path, &g.name) {
                out.push(QuickFindHit { name, path: r.path.clone(), box_name: g.name.clone(), is_image: false });
            }
        }
    }
    out.truncate(limit);
    out
}

/// 主頁盒子懸停卷起（ZSDesk peek 吸收）：純函式，只回傳「有效展開」，不碰 cfg。
/// `cfg_collapsed` 是真相源；`roll` = (盒名, 進/離時刻, 是否仍懸停)。
/// 展開條件：本身未折疊／正被操作（選單、改名、拖曳）／懸停滿 120ms／離開 300ms 內。
pub fn box_roll_open(
    cfg_collapsed: bool,
    roll: &Option<(String, f64, bool)>,
    name: &str,
    now: f64,
    busy: bool,
) -> bool {
    if !cfg_collapsed || busy { return true; }
    match roll {
        Some((n, since, hovering)) if n == name => {
            if *hovering { now - *since >= 0.12 } else { now - *since < 0.30 }
        }
        _ => false,
    }
}

/// 更新懸停計時；回 true 表示狀態變化（呼叫方 request_repaint）。
pub fn box_roll_tick(roll: &mut Option<(String, f64, bool)>, hover: Option<&str>, now: f64) -> bool {
    match hover {
        Some(n) => match roll.as_ref() {
            Some((cur, _, true)) if cur == n => false,
            _ => { *roll = Some((n.to_string(), now, true)); true }
        },
        None => match roll.as_ref() {
            Some((_, _, true)) => {
                if let Some(s) = roll.as_mut() { s.2 = false; s.1 = now; }
                true
            }
            _ => false,
        },
    }
}

/// 由上一幀盒子命中矩形找懸停盒（後畫的優先，回傳盒名）。純 f32 便於單測。
pub fn box_hit_from_prev(prev: &[(String, f32, f32, f32, f32)], qx: f32, qy: f32) -> Option<String> {
    prev.iter().rev()
        .find(|(_, x0, y0, x1, y1)| qx >= *x0 && qx <= *x1 && qy >= *y0 && qy <= *y1)
        .map(|(n, _, _, _, _)| n.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_drops_dead_keyword_manager_and_keeps_browser() {
        // 關鍵字管理員已移除，按下去只彈「已移除」，不能繼續留在工具列／ribbon 上。
        assert!(!default_toolbar_items().iter().any(|k| k == "p_kwa"));
        let mut c = Config::default();
        c.toolbar_items = vec!["p_kwa".into(), "p_kwb".into(), "thumb".into()];
        ensure_toolbar_items(&mut c);
        assert!(!c.toolbar_items.iter().any(|k| k == "p_kwa"));
        assert!(c.toolbar_items.iter().any(|k| k == "p_kwb"));
        // p_kt（假選單）與 p_ktree（無落點）是失效鍵：預設不給、舊設定也剔除、且不自動補回。
        for dead in ["p_kt", "p_ktree"] {
            assert!(!default_toolbar_items().iter().any(|k| k == dead));
            assert!(!c.toolbar_items.iter().any(|k| k == dead));
        }
    }

    #[test]
    fn collect_entry_survives_default_and_migration() {
        // 採集入口 p_collect 必須進預設工具列，且舊設定裡的這個鍵不能被 retain 剔掉。
        // 曾因白名單與預設列都漏了它，工具列完全沒有採集入口（图标成擺設）。
        assert!(default_toolbar_items().iter().any(|k| k == "p_collect"));
        let mut c = Config::default();
        c.toolbar_items = vec!["p_collect".into(), "thumb".into()];
        ensure_toolbar_items(&mut c);
        assert!(c.toolbar_items.iter().any(|k| k == "p_collect"));
    }

    #[test]
    fn box_roll_peek_open_close_and_busy() {
        let name = "盒A";
        let mut roll: Option<(String, f64, bool)> = None;
        assert!(!box_roll_open(true, &roll, name, 1.0, false)); // 未懸停 → 收起
        assert!(box_roll_tick(&mut roll, Some(name), 1.0));     // 進入
        assert!(!box_roll_open(true, &roll, name, 1.11, false)); // 未滿 120ms
        assert!(box_roll_open(true, &roll, name, 1.12, false));  // 滿 120ms → 展開
        assert!(box_roll_open(true, &roll, name, 9.0, true));    // 操作期間保持
        assert!(box_roll_tick(&mut roll, None, 2.0));            // 離開
        assert!(box_roll_open(true, &roll, name, 2.29, false));  // 300ms 內仍開
        assert!(!box_roll_open(true, &roll, name, 2.5, false));  // 滿 300ms → 收回
        assert!(box_roll_open(false, &roll, name, 9.0, false));  // 未折疊恆開
    }

    #[test]
    fn box_hit_prev_reverse_order_and_outside() {
        let prev = vec![
            ("底".to_string(), 0.0, 0.0, 100.0, 40.0),
            ("上".to_string(), 10.0, 5.0, 90.0, 35.0),
        ];
        assert_eq!(box_hit_from_prev(&prev, 50.0, 20.0).as_deref(), Some("上"));
        assert_eq!(box_hit_from_prev(&prev, 5.0, 20.0).as_deref(), Some("底"));
        assert_eq!(box_hit_from_prev(&prev, 500.0, 20.0), None);
    }

    #[test]
    fn quick_find_matches_name_path_box_and_caps() {
        let mut c = Config::default();
        let mut col: Col = serde_json::from_str("{}").unwrap();
        col.name = "海邊寫真".into();
        col.group = "旅行盒".into();
        col.cover_path = "D:/pics/IMG_0001.jpg".into();
        c.cols.push(col);
        let mut g = crate::docbook::DocGroup::default();
        g.name = "專案盒".into();
        let mut r = crate::docbook::DocRef::default();
        r.name = "合約".into();
        r.path = "E:/docs/合約.pdf".into();
        g.items.push(r);
        c.doc_home_favs.push(g);
        // 名稱（大小寫不分）
        assert_eq!(quick_find(&c, "IMG_0001", 300).len(), 1);
        // 盒名
        assert_eq!(quick_find(&c, "旅行盒", 300).len(), 1);
        assert_eq!(quick_find(&c, "專案", 300).len(), 1);
        // 路徑
        assert_eq!(quick_find(&c, "docs", 300).len(), 1);
        // 空查詢不回東西；上限生效
        assert!(quick_find(&c, "  ", 300).is_empty());
        assert_eq!(quick_find(&c, "", 300).len(), 0);
        assert!(quick_find(&c, "o", 1).len() <= 1);
    }

    #[test]
    fn bing_wall_slots_normalize() {
        let mut c = Config::default();
        assert!(c.bing_wall_on);
        c.bing_wall_paths = (0..9).map(|i| format!("p{i}")).collect();
        c.bing_wall_active = 200;
        c.wall_slide_secs = 0;
        c.normalize_bing_wall();
        assert_eq!(c.bing_wall_paths.len(), 5);
        assert_eq!(c.bing_wall_active, 0);
        assert_eq!(c.wall_slide_secs, 20);
        c.bing_wall_active = 4;
        c.normalize_bing_wall();
        assert_eq!(c.bing_wall_active, 4);
    }

    #[test]
    fn home_shift_range() {
        let order = vec![1u64, 2, 3, 4, 5];
        // 正向區間：錨 2 → 當前 4
        assert_eq!(range_between(&order, 2, 4), vec![2, 3, 4]);
        // 反向區間：錨 4 → 當前 2
        assert_eq!(range_between(&order, 4, 2), vec![2, 3, 4]);
        // 錨不在序內 → 單項
        assert_eq!(range_between(&order, 99, 3), vec![3]);
    }

    #[test]
    fn home_drop_to_end() {
        let order = vec![1u64, 2, 3, 4];
        let next = order_to_end(&order, 2);
        assert_eq!(next, vec![1, 3, 4, 2]);
        // 末尾的 id 再移末尾不變
        assert_eq!(order_to_end(&order, 4), order);
        // 不存在的 id 回原序
        assert_eq!(order_to_end(&order, 99), order);
    }

    /// 膠囊本體設置頁已整段砍除：設置頁控件文案不得再出現「膠囊／胶囊」字樣
    /// （註釋行剔除後計數；縮圖關鍵字標籤不屬膠囊本體，另用「標籤」措辭）。
    #[test]
    fn settings_has_no_capsule_controls() {
        let src = include_str!("../ui/menu.rs");
        let hits: Vec<&str> = src
            .lines()
            .map(|l| l.split("//").next().unwrap_or(l))
            .filter(|l| l.contains("膠囊") || l.contains("胶囊"))
            .collect();
        assert!(hits.is_empty(), "設置頁不得殘留膠囊本體控件: {:?}", hits);
    }

    /// 殘缺／舊版 config：含已移除的 boxes 鍵／collect_*／cols，含未知鍵與舊 panes 鍵，
    /// 反序列化必須成功、回落預設，不 panic、不丟已有欄位。
    #[test]
    fn stale_config_deserializes_safely() {
        let raw = r#"{
            "roots": ["/tmp/x"],
            "unknown_future_key": {"a": 1},
            "panes": {"old_tree": true},
            "boxes": [],
            "collect_dir": "",
            "gallery_dl_path": ""
        }"#;
        let c: Config = serde_json::from_str(raw).expect("殘缺 config 應可反序列化");
        assert!(c.cols.is_empty());
        assert_eq!(c.collect_min_side, 1);
        assert!(c.collect_keep_long);
        assert!(!c.collect_keep_retweets);
        assert!(c.collect_include_replies && c.collect_include_communities && c.collect_include_conversations);
        assert_eq!(c.collect_limit, 2, "新設定預設就是全部");
        assert_eq!(c.collect_source, 0);
        assert_eq!(c.collect_sleep, 4);
        assert_eq!(c.collect_pages, 0, "圖片模式抓取範圍預設全部");
        assert!(!c.collect_allow_gif);
        assert!(c.collect_write_meta && c.collect_rename);
        assert_eq!(c.doc_collect_min_side, 1);
        assert!(c.doc_collect_keep_long);
        assert!(c.doc_collect_write_meta && c.doc_collect_rename);
        assert!(c.doc_collect_include_replies && c.doc_collect_include_communities && c.doc_collect_include_conversations);
        assert_eq!(c.doc_collect_sleep, 4);
        assert_eq!(c.doc_collect_pages, 0, "新設定抓取範圍預設全部");
        assert_eq!(c.doc_collect_target_kind, 0);
    }

    #[test]
    fn collect_defaults_aligned_between_image_and_doc_modes() {
        // 功能統一後，两套模式的采集选项默认值必须一致；落点仍各自隔离。
        let c = Config::default();
        assert_eq!(c.collect_source, c.doc_collect_source);
        assert_eq!(c.collect_limit, c.doc_collect_limit);
        assert_eq!(c.collect_min_side, c.doc_collect_min_side);
        assert_eq!(c.collect_keep_long, c.doc_collect_keep_long);
        assert_eq!(c.collect_keep_retweets, c.doc_collect_keep_retweets);
        assert_eq!(c.collect_include_replies, c.doc_collect_include_replies);
        assert_eq!(c.collect_include_communities, c.doc_collect_include_communities);
        assert_eq!(c.collect_include_conversations, c.doc_collect_include_conversations);
        assert_eq!(c.collect_allow_gif, c.doc_collect_allow_gif);
        assert_eq!(c.collect_write_meta, c.doc_collect_write_meta);
        assert_eq!(c.collect_rename, c.doc_collect_rename);
        assert_eq!(c.collect_sleep, c.doc_collect_sleep);
        assert_eq!(c.collect_pages, c.doc_collect_pages);
    }

    #[test]
    fn col_nest_rejects_container_that_already_has_children() {
        let mut cfg = Config::default();
        let mut push = |id: u64, parent: Option<u64>, no: bool| {
            cfg.cols.push(Col {
                id, name: format!("夾{id}"), group: String::new(), cover_mode: "mosaic".into(),
                cover_path: String::new(), items: Vec::new(), is_default: false, pinned_rank: 0,
                last_used: 0.0, order: -1.0, no_container: no, parent, pos: None, tint: 0, });
        };
        push(1, None, false); // A：底下有子容器
        push(2, Some(1), false); // B：A 的子容器
        push(3, None, false); // P：另一頂層容器
        // A 已有子容器 B → 不可再被收進 P（ChildHasChildren）。
        let e = col_can_nest(&cfg, 1, 3).expect_err("應拒收已有子容器的夾");
        assert_eq!(e, ColNestReject::ChildHasChildren);
        // 候選父層清單裡也不會出現 P 之外的違規情形；B 是已嵌套子夾不可再被收。
        assert!(col_can_nest(&cfg, 2, 3).is_err());
        // 合法：P 收 B 不成立（B 已嵌套）；本測只守衛「已有子容器」不可被收。
        assert!(col_parent_candidates_of(&cfg, 1).is_empty());
    }

    #[test]
    fn home_global_index_cross_page_mappings() {
        const CAP: usize = 6;
        const N: usize = 13;
        // 1→2：第 1 頁（0 基 0）拖到第 2 頁（0 基 1），頁內槽 0 → 全局 6。
        assert_eq!(home_global_index(1, CAP, 0, N), 6);
        // 2→3：第 2 頁（0 基 1）拖到第 3 頁（0 基 2），頁內槽 2 → 14，超過末槽 12 → clamp 12。
        assert_eq!(home_global_index(2, CAP, 2, N), 12);
        // 2→1：第 2 頁（0 基 1）拖回第 1 頁（0 基 0），頁內槽 3 → 3。
        assert_eq!(home_global_index(0, CAP, 3, N), 3);
        // 空庫不 panic，回 0。
        assert_eq!(home_global_index(1, CAP, 2, 0), 0);
    }

    #[test]
    fn row_slot_fits_uses_available_width_no_hard_count() {
        // avail 300、used 200、gap 8、plus 24：新項目 60 寬恰好放得下；61 則放不下。
        assert!(row_slot_fits(300.0, 200.0, 60.0, 8.0, 24.0));
        assert!(!row_slot_fits(300.0, 200.0, 61.0, 8.0, 24.0));
        // 空排一顆新項目：只算新項目＋兩段間距＋plus。
        assert!(row_slot_fits(200.0, 0.0, 120.0, 8.0, 24.0));
        assert!(!row_slot_fits(150.0, 0.0, 120.0, 8.0, 24.0));
    }

    #[test]
    fn col_create_allowed_width_and_guard() {
        let mut cfg = Config::default();
        let pid = 1u64;
        cfg.cols.push(Col {
            id: pid, name: "父".into(), group: String::new(), cover_mode: "mosaic".into(),
            cover_path: String::new(), items: Vec::new(), is_default: false, pinned_rank: 0,
            last_used: 0.0, order: -1.0, no_container: false, parent: None, pos: None, tint: 0, });
        // 頂層：量寬放得下、可見列未塞滿→true；差一點點放不下→false（不靠縮字／橫滾容納）。
        assert!(col_create_allowed(&cfg, None, 300.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
        assert!(!col_create_allowed(&cfg, None, 171.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
        // 可見列已塞滿（count >= capacity）→false，不靠清單滾動容納新增。
        assert!(!col_create_allowed(&cfg, None, 300.0, 0.0, 60.0, 8.0, 104.0, 8, 8));
        // 結構：合法頂層容器可收→true。
        assert!(col_create_allowed(&cfg, Some(pid), 300.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
        // 只讀磚父層→false。
        cfg.cols[0].no_container = true;
        assert!(!col_create_allowed(&cfg, Some(pid), 300.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
        cfg.cols[0].no_container = false;
        // 父層已在子層（會成第三層）→false。
        cfg.cols[0].parent = Some(999);
        assert!(!col_create_allowed(&cfg, Some(pid), 300.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
        // 找不到父層→false。
        assert!(!col_create_allowed(&cfg, Some(404), 300.0, 0.0, 60.0, 8.0, 104.0, 2, 8));
    }

    #[test]
    fn home_page_cap_and_slots() {
        // 寬度 700、磚 104、間距 12：每格 116 → 6.03 → 6 格；窄窗 300 → 2.58 → clamp 3。
        assert_eq!(home_page_cap(700.0, 104.0, 12.0, 0), 6);
        assert_eq!(home_page_cap(300.0, 104.0, 12.0, 0), 3);
        // 指定 per_page 不超過放得下的上限。
        assert_eq!(home_page_cap(300.0, 104.0, 12.0, 6), 3);
        // 當前頁槽位：13 顆、cap 6 → 第 0 頁 6、第 1 頁 6、第 2 頁 1。
        assert_eq!(page_slots_used(13, 0, 6), 6);
        assert_eq!(page_slots_used(13, 1, 6), 6);
        assert_eq!(page_slots_used(13, 2, 6), 1);
        // 滿槽判定：第 1 頁 6 ≥ 6 已滿；第 2 頁 1 < 6 未滿。
        assert!(page_slots_used(13, 1, 6) >= 6);
        assert!(page_slots_used(13, 2, 6) < 6);
    }

    #[test]
    fn ribbon_row_fits_tile_no_scroll_add() {
        // 既有 5 顆 88 磚、gap 8：used = 5*88 + 4*8 = 472；面板可見寬 560 → 加 88＋8 = 568 > 560 拒；576 放得下。
        let used = 5.0 * 88.0 + 4.0 * 8.0;
        assert!(!row_slot_fits(560.0, used, 88.0, 8.0, 0.0));
        assert!(row_slot_fits(576.0, used, 88.0, 8.0, 0.0));
    }

    #[test]
    fn nest_name_fits_target_row() {
        // 目標層列寬 320：名稱量寬 320 恰好放得下；321 放不下（不縮字、不橫滾）。
        assert!(row_slot_fits(320.0, 0.0, 320.0, 0.0, 0.0));
        assert!(!row_slot_fits(320.0, 0.0, 321.0, 0.0, 0.0));
    }


    #[test]
    fn reorder_sibling_moves_first_to_third() {
        let mut c = Config::default();
        for _ in 0..5 { c.add_workspace_root().unwrap(); }
        let before = c.custom_tabs.clone();
        // 第 1 顆（idx 0）拖到第 3 位（目標 idx 2）。
        let map = c.reorder_sibling(0, 2).expect("同父兄弟應可換位");
        assert_eq!(
            c.custom_tabs,
            vec![before[1].clone(), before[2].clone(), before[0].clone(), before[3].clone(), before[4].clone()]
        );
        // 舊 0 → 新 2；平行四組長度仍對齊。
        assert_eq!(map[0], 2);
        assert_eq!(c.custom_tabs.len(), c.custom_favs.len());
        assert_eq!(c.custom_tabs.len(), c.custom_sub.len());
        assert_eq!(c.custom_tabs.len(), c.custom_scope.len());
        // 主層父指標全保留 FAV_PARENT，未被改寫。
        assert!(c.custom_sub.iter().all(|p| *p == FAV_PARENT));
    }

    #[test]
    fn reorder_sibling_rejects_cross_parent_and_same() {
        let mut c = Config::default();
        c.add_workspace_root().unwrap();      // idx 0 主層
        c.add_subtab(0).unwrap();             // idx 1 子層（父 0）
        // 跨父（主層 ↔ 子層）拒絕，資料不動。
        assert!(c.reorder_sibling(0, 1).is_none());
        assert_eq!(c.custom_tabs.len(), 2);
        // 同張拒絕。
        assert!(c.reorder_sibling(0, 0).is_none());
        // 越界拒絕。
        assert!(c.reorder_sibling(0, 99).is_none());
    }

    #[test]
    fn copy_tree_checked_stops_at_depth_limit() {
        let base = std::env::temp_dir().join(format!("jhen_cfg_copy_depth_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let mut deep = base.join("src");
        std::fs::create_dir_all(&deep).unwrap();
        for i in 0..=crate::limits::COPY_MAX_DEPTH {
            deep = deep.join(format!("d{i}"));
            std::fs::create_dir_all(&deep).unwrap();
        }
        let out = base.join("out");
        assert!(copy_tree_checked(&base.join("src"), &out).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn atomic_write_keeps_tmp_when_rename_fails() {
        let base = std::env::temp_dir().join(format!("jhen_cfg_atomic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // 故意讓正式路徑是目錄：rename 檔案覆蓋目錄必失敗，tmp 必須留給使用者復原。
        let path = base.join("config.json");
        std::fs::create_dir(&path).unwrap();
        assert!(atomic_write_config(&path, "{}").is_err());
        assert!(base.join("config.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}

