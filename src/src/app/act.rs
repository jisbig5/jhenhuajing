// 動作／訊息枚舉與排序分組結構（由 app.rs 機械搬入，include! 嵌入同一模塊，零語義改動）

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Source {
    Folder(PathBuf),
    Marked,
    History,
    Trash,
    Keyword(String),
    /// 資料庫搜尋：跨所有瀏覽過的資料夾（依既有設計 的資料庫搜尋）
    DbSearch(String),
    /// v30.18：LightCraft / digiKam 風格的結構化搜尋結果（字串是條件摘要）
    DbQuery(String),
    /// v30.230：待分類（一張關鍵字都沒有的照片）
    Untagged,
    /// v30.230：隨機瀏覽（每次重新整理重洗）
    Random,
}

impl Source {
    pub fn title(&self) -> String {
        match self {
            Source::Folder(p) => p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string()),
            Source::Marked => "標記照片".into(),
            Source::History => "最近開啟".into(),
            Source::Trash => "資源回收筒".into(),
            Source::Keyword(k) => format!("關鍵字：{}", k.rsplit('|').next().unwrap_or(k)),
            Source::DbSearch(t) => format!("資料庫搜尋：{}", t),
            Source::DbQuery(t) => format!("進階搜尋：{}", t),
            Source::Untagged => "待分類".into(),
            Source::Random => "隨機瀏覽".into(),
        }
    }
}

/// v1.200.1：帶期限的可撤銷提示條。點「撤銷」執行對應撤銷動作；
/// 到期自動清掃。空頁刪除／後續 3b-4/3b-5/3b-2 共用同一套撤銷棧（`col_undo`）。
#[derive(Clone, Debug)]
pub struct ToastUndo {
    pub label: String,
    pub deadline: f64,
}

/// v30.245：檔案總管的「復原」(Ctrl+Z)。只記最近 20 筆檔案操作，
/// 復原＝把動作倒著做回去；文字框有焦點時不攔（留給 egui 自己的文字復原）。
#[derive(Clone, Debug)]
pub enum UndoOp {
    /// 重新命名：復原＝改回舊名
    Rename { from: std::path::PathBuf, to: std::path::PathBuf },
    /// 搬移（剪下貼上／拖放）：復原＝搬回原位置
    Move { from: std::path::PathBuf, to: std::path::PathBuf },
    /// 複製貼上：復原＝刪掉複製出來的那一份
    Copy { dst: std::path::PathBuf },
    /// 進資源回收筒：復原＝從回收筒搬回原路徑（(原路徑, 回收筒路徑)）
    Trash { items: Vec<(std::path::PathBuf, std::path::PathBuf)> },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Name, Date, Size, Rating, Type, Mtime, Manual, Title, Keyword, Flagged, Content }

impl Sort {
    /// 排序完整清單；排序主區只放常用項目，其餘由更多彈窗列出。
    pub fn list() -> &'static [(&'static str, Sort)] {
        &[("檔名", Sort::Name), ("拍攝日期", Sort::Date), ("檔案大小", Sort::Size),
          ("評分", Sort::Rating), ("類型", Sort::Type), ("修改日期", Sort::Mtime),
          ("標題", Sort::Title), ("關鍵字", Sort::Keyword), ("已標記", Sort::Flagged),
          ("影像內容", Sort::Content), ("手動排序", Sort::Manual)]
    }
#[cfg(test)]
    pub fn label(self) -> &'static str {
        match self {
            Sort::Name => "檔名", Sort::Date => "拍攝日期", Sort::Size => "檔案大小",
            Sort::Rating => "評分", Sort::Type => "類型", Sort::Mtime => "修改日期",
            Sort::Manual => "手動排序", Sort::Title => "標題", Sort::Keyword => "關鍵字",
            Sort::Flagged => "已標記", Sort::Content => "影像內容",
        }
    }
    pub fn key_str(self) -> &'static str {
        match self {
            Sort::Name => "name", Sort::Date => "date", Sort::Size => "size",
            Sort::Rating => "rating", Sort::Type => "type", Sort::Mtime => "mtime",
            Sort::Manual => "manual", Sort::Title => "title", Sort::Keyword => "keyword",
            Sort::Flagged => "flagged", Sort::Content => "content",
        }
    }
    pub fn from_key(s: &str) -> Sort {
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Sort::Name, "size" => Sort::Size, "rating" => Sort::Rating,
            "type" => Sort::Type, "mtime" => Sort::Mtime, "manual" => Sort::Manual,
            "title" => Sort::Title, "keyword" => Sort::Keyword,
            "flagged" => Sort::Flagged, "content" => Sort::Content,
            _ => Sort::Date,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Day, Mtime, Week, Month, Quarter, Year, None,
    /// 群組列（依既有設計「群組」選單）：相機／檔名／檔案大小／檔案類型／資料夾／影像大小／關鍵字／評級
    Camera, Name, SizeBucket, Type, Folder, DimBucket, Keyword, Rating,
    Author, Label, Flagged,
    EditState, Country, Region, City,
}

impl Group {
    /// 群組選單的完整清單（功能區下拉與「群組」選單共用）
    pub fn list() -> &'static [(&'static str, Group)] {
        &[("無", Group::None), ("作者", Group::Author), ("相機", Group::Camera),
          ("拍攝日期", Group::Day), ("修改日期", Group::Mtime), ("拍攝月份", Group::Month), ("拍攝年份", Group::Year),
          ("檔名", Group::Name), ("檔案大小", Group::SizeBucket), ("檔案類型", Group::Type),
          ("資料夾", Group::Folder), ("影像大小", Group::DimBucket), ("關鍵字", Group::Keyword),
          ("已處理狀態", Group::EditState), ("評級", Group::Rating), ("關鍵字", Group::Label),
          ("已標記", Group::Flagged), ("國家", Group::Country), ("地區", Group::Region),
          ("城市", Group::City)]
    }
    pub fn key(&self, it: &Item) -> String {
        use chrono::Datelike;
        let d = it.when();
        match self {
            Group::Day => format!("{:04}年{:02}月{:02}日", d.year(), d.month(), d.day()),
            Group::Mtime => format!("{:04}年{:02}月{:02}日", it.mtime.year(), it.mtime.month(), it.mtime.day()),
            Group::Week => format!("{:04}年第{}週", d.year(), d.iso_week().week()),
            Group::Month => format!("{:04}年{:02}月", d.year(), d.month()),
            Group::Quarter => format!("{:04}年第{}季", d.year(), (d.month() - 1) / 3 + 1),
            Group::Year => format!("{:04}年", d.year()),
            Group::None => String::new(),
            Group::Camera => {
                let c = it.meta.as_ref().map(|m| m.camera.clone()).unwrap_or_default();
                if c.trim().is_empty() { "未指定相機".into() } else { c }
            }
            Group::Name => {
                let c = it.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                if c.is_empty() { "其他".into() } else { c }
            }
            Group::SizeBucket => {
                let mb = it.size as f64 / 1_048_576.0;
                if mb >= 10.0 { "10 MB 以上".into() } else if mb >= 1.0 { "1–10 MB".into() } else { "1 MB 以下".into() }
            }
            Group::Type => {
                let e = it.ext.to_uppercase();
                if e.is_empty() { "其他".into() } else { e }
            }
            Group::Folder => {
                it.path.parent().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "（未知）".into())
            }
            Group::DimBucket => {
                let long = it.width().max(it.height());
                if long == 0 { "大小未知".into() } else if long >= 3000 { "大（3000 以上）".into() }
                else if long >= 1500 { "中（1500–2999）".into() } else { "小（1500 以下）".into() }
            }
            Group::Keyword => {
                let k = it.meta.as_ref().and_then(|m| m.keywords.first().cloned()).unwrap_or_default();
                if k.is_empty() { "沒有關鍵字".into() } else { k }
            }
            Group::Rating => {
                let r = it.meta.as_ref().map(|m| m.rating).unwrap_or(0);
                if r <= 0 { "未評級".into() } else { format!("{} 星", r) }
            }
            Group::Author => {
                let a = it.meta.as_ref().map(|m| m.author.clone()).unwrap_or_default();
                if a.trim().is_empty() { "未指定作者".into() } else { a }
            }
            Group::Label => {
                let c = it.meta.as_ref().map(|m| m.label).unwrap_or(crate::model::ColorLabel::None);
                if c == crate::model::ColorLabel::None { "未指定關鍵字".into() } else { c.name_tw().to_string() }
            }
            Group::Flagged => {
                let f = it.meta.as_ref().map(|m| m.flag).unwrap_or(crate::model::Flag::None);
                match f {
                    crate::model::Flag::Pick => "已標記".into(),
                    crate::model::Flag::Reject => "已標記（排除）".into(),
                    _ => "未標記".into(),
                }
            }
            Group::EditState => {
                let s = it.meta.as_ref().map(|m| m.software.clone()).unwrap_or_default();
                if s.trim().is_empty() { "未處理".into() } else { format!("已處理（{}）", s.trim()) }
            }
            Group::Country => {
                let v = it.meta.as_ref().map(|m| m.country.clone()).unwrap_or_default();
                if v.trim().is_empty() { "未指定國家".into() } else { v }
            }
            Group::Region => {
                let v = it.meta.as_ref().map(|m| m.region.clone()).unwrap_or_default();
                if v.trim().is_empty() { "未指定地區".into() } else { v }
            }
            Group::City => {
                let v = it.meta.as_ref().map(|m| m.city.clone()).unwrap_or_default();
                if v.trim().is_empty() { "未指定城市".into() } else { v }
            }
        }
    }
    pub fn from_key(k: &str) -> Group {
        match k {
            "day" => Group::Day, "mtime" => Group::Mtime, "week" => Group::Week, "quarter" => Group::Quarter,
            "year" => Group::Year, "none" => Group::None, "camera" => Group::Camera,
            "name" => Group::Name, "size" => Group::SizeBucket, "type" => Group::Type,
            "folder" => Group::Folder, "dim" => Group::DimBucket, "keyword" => Group::Keyword,
            "rating" => Group::Rating, "author" => Group::Author,
            "label" => Group::Label, "flagged" => Group::Flagged,
            "edit" => Group::EditState, "country" => Group::Country,
            "region" => Group::Region, "city" => Group::City, _ => Group::Month,
        }
    }
}

pub struct Tab {
    pub source: Source,
    pub items: Vec<Item>,
    pub filtered: Vec<usize>,
    /// 目前資料夾底下的子資料夾（中控面板最前面那排資料夾磚）
    pub dirs: Vec<PathBuf>,
    /// 被點選的子資料夾
    pub dir_sel: Option<PathBuf>,
}

impl Tab {
    pub fn new(source: Source) -> Self {
        Self { source, items: vec![], filtered: vec![], dirs: vec![], dir_sel: None }
    }
}

pub struct Thumb {
    pub tex: TextureHandle,
    /// 主色色卡（照 Eagle 資訊面板：取縮圖上最常出現的幾種顏色，依面積排序）
    pub pal: Vec<[u8; 4]>,
    /// 影片關鍵幀（逐張已去黑邊剔黑屏），供懸停浮層逐幀預覽；圖片為空。
    pub keyframes: Vec<TextureHandle>,
    pub last_used: u64,
}

pub struct ThumbJob {
    pub path: PathBuf, pub ext: String, pub size: u32, pub orientation: u32,
    /// 影片縮圖拼接檔位（2／4／6／9），圖片忽略。
    pub cells: usize,
}
pub struct ThumbRes {
    pub path: PathBuf, pub img: Option<ColorImage>, pub pal: Vec<[u8; 4]>,
    pub keyframes: Vec<ColorImage>,
    /// 取出這批結果時用的影片拼接檔位；切檔位後在途的舊結果要丟掉，
    /// 不然會把舊拼接圖寫回快取，讓新檔位一直不生效。
    pub cells: usize,
}
/// 大圖（檢視器／全視窗）解碼工作：解碼很慢（一張 20MP JPEG 要 100–300ms），
/// 放在 UI 執行緒上做會讓整支程式「點一下卡一下」，連帶把雙擊的第二下吃掉。

/// Shutter（ExifPro）自帶的滑鼠指標：直接把它的 .cur 轉成 PNG 內嵌，
/// 依 CUR 標頭裡的 hot spot 對齊熱點，跟原程式一模一樣（手形捲動、十字、移動、禁止放置）。
pub struct ViewJob { pub path: PathBuf, pub ext: String, pub orientation: u32, pub max: u32 }
pub struct ViewRes { pub path: PathBuf, pub max: u32, pub img: Option<ColorImage> }

pub struct Viewer {
    pub open: bool,
    pub zoom: f32,
    pub target: f32,
    pub pan: Vec2,
    pub target_pan: Vec2,
    pub tex: Option<TextureHandle>,
    pub tex_path: Option<PathBuf>,
    pub overlay: bool,
}

impl Default for Viewer {
    fn default() -> Self {
        Self { open: false, zoom: 1.0, target: 1.0, pan: Vec2::ZERO, target_pan: Vec2::ZERO,
               tex: None, tex_path: None, overlay: true }
    }
}

/// 獨立瀏覽視窗（Picasa 式半透明全視窗）：雙擊縮圖進入，Esc／右鍵返回縮圖牆。
pub struct FullView {
    pub open: bool,
    /// 整體淡入淡出（0..1）
    pub alpha: f32,
    /// 換張時的圖面淡入（0..1）
    pub img_alpha: f32,
    /// 工具列透明度（滑鼠不動會自動淡出）
    pub chrome: f32,
    /// 距離上次滑鼠移動的秒數
    pub idle: f64,
    /// 0 表示「適應視窗」
    pub zoom: f32,
    pub target: f32,
    pub pan: Vec2,
    pub target_pan: Vec2,
    pub tex: Option<TextureHandle>,
    pub tex_path: Option<PathBuf>,
    /// 投影片播放中
    pub play: bool,
    /// 上次自動翻葉時間
    pub play_t: f64,
}

impl Default for FullView {
    fn default() -> Self {
        Self { open: false, alpha: 0.0, img_alpha: 0.0, chrome: 0.0, idle: 0.0,
               zoom: 0.0, target: 0.0, pan: Vec2::ZERO, target_pan: Vec2::ZERO,
               tex: None, tex_path: None, play: false, play_t: 0.0 }
    }
}

#[derive(Clone, Debug)]
pub enum Dialog {
    None,
    /// 批次重新命名（規則堆疊；狀態存在 App::rn_rules）
    BatchRename,
    /// v30.16：digiKam「New Tag...」——只建立標籤定義，不套用到選取的相片
    NewTagDef { path: String },
    /// v30.35：digiKam「Properties…」的改名——關鍵字樹右鍵直接改整支路徑
    RenameTagDef { from: String, text: String },
    /// LightCraft 關鍵字屬性卡：同義詞（逗號分隔）／快捷鍵／人物詞。只寫 cfg，不碰照片。
    TagProps { path: String, synonyms: String, shortcut: String, person: bool },
    /// v30.17：digiKam 相簿右鍵「重新命名…」（Shift+F2）
    AlbumRename { path: PathBuf, text: String },
    /// v30.17：LightCraft 關鍵字工具（建議／捷徑）
    Settings,
    /// 字形替換表（2026-12-02 從 TypeSwap 搬進主程序；最後套用，優先於 OpenCC）。
    GlyphSub,
    /// v30.247：選片（Cullumi 式品質評分＋相似連拍分組＋一鍵採納）
    Cull,
    /// 功能批 C：網圖採集器（外部進程 gallery-dl）。
    Collect,
    /// 文件模式採集器：與圖片模式分開的狀態、落點與選項。
    DocCollect,
    /// v30.240：失聯條目（庫裡有、磁碟上找不到）——每列是「原路徑 + 猜回來的新路徑」
    Confirm { msg: String, action: ConfirmAct },
}

/// Ctrl+P 落點決策（純函式，便於單測）：主頁進主頁設置專用視窗；其餘進程式設定窗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlP { HomeSet, Settings }

pub fn ctrlp_decision(home: bool) -> CtrlP {
    if home { CtrlP::HomeSet } else { CtrlP::Settings }
}

/// 收藏磚「雙擊開啟」的目標決策（純函式，便於單測）。
/// 新口徑：所有磚（容器／只讀）單擊只選中，雙擊才動作；本函式只在雙擊分支呼叫。
/// 只讀磚雙擊直接進入目標，永不 `ColNav`／永不開 `col_overlay`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrickClick {
    /// 容器：雙擊張開（draw_col_expand）。
    Expand,
    /// 只讀磚：雙擊開真實資料夾。
    OpenFolder(PathBuf),
    /// 只讀磚（只有檔案）：雙擊直接進入第一個檔案（照片走既有照片視圖）。
    OpenFile(PathBuf),
    /// 單擊／編輯模式／拖曳中／改名焦點：只停留選中，不開不張。
    SelectOnly,
}

/// 雙擊目標決策：`edit_block`＝編輯模式或 `col_drag` 非空或改名框有焦點；
/// `ro_dir`＝磚內第一個真實資料夾；`ro_file`＝磚內第一個檔案（無資料夾時用）。
/// 只讀磚永不展開：有資料夾開資料夾，只有檔案進檔案，兩者皆無只選中。
/// 註：生產路徑已全數改走 `ro_brick_decision`（構造語義判定）；此函式保留給單測回歸。
#[cfg(test)]
pub fn brick_click_decision(
    is_container: bool,
    edit_block: bool,
    ro_dir: Option<PathBuf>,
    ro_file: Option<PathBuf>,
    _empty_ro: bool,
) -> BrickClick {
    if edit_block {
        BrickClick::SelectOnly
    } else if is_container {
        BrickClick::Expand
    } else if let Some(d) = ro_dir {
        BrickClick::OpenFolder(d)
    } else if let Some(f) = ro_file {
        BrickClick::OpenFile(f)
    } else {
        BrickClick::SelectOnly
    }
}

/// 只讀磚（no_container）專用「雙擊開啟」決策：按「構造語義」而非即時 `is_dir()` 判定類型。
/// 單擊只選中，不進目標；本函式只在雙擊分支呼叫。
///
/// 只讀磚的 `items` 存的是引用路徑（釘選／拖進來的資料夾）。舊流程先用 `is_dir()`
/// 把 items 分成 `ro_dir` / `ro_file`，但資料夾被改名／移動／磁碟離線後 `is_dir()`
/// 回 false，於是「資料夾引用」被誤判成「檔案」，`OpenFile` 分支打開
/// `file.parent()`——正好是使用者看到的「平級目錄」。
///
/// 這裡改為：只有明確檔案（圖片副檔名或 `is_file()` 成立）才算檔案；其餘（含路徑
/// 暫時失效、但語義上仍是資料夾引用的項目）一律 `OpenFolder(它自己)`，
/// 保證縮圖區直接進入資料夾內部，永遠不掉到 parent。
pub fn ro_brick_decision(
    is_container: bool,
    edit_block: bool,
    items: &[String],
) -> BrickClick {
    if edit_block {
        return BrickClick::SelectOnly;
    }
    if is_container {
        return BrickClick::Expand;
    }
    // 資料夾優先：第一個「不像檔案」的引用就是資料夾目標。
    for s in items {
        let p = PathBuf::from(s);
        if p.as_os_str().is_empty() { continue; }
        let file_ext = p.extension().and_then(|e| e.to_str())
            .map(|e| crate::model::is_img_ext(e)).unwrap_or(false);
        let looks_file = file_ext || p.is_file();
        if !looks_file {
            return BrickClick::OpenFolder(p);
        }
    }
    // 全部都是檔案 → 進第一個檔案（既有照片預覽流程）。

    for s in items {
        let p = PathBuf::from(s);
        if !p.as_os_str().is_empty() { return BrickClick::OpenFile(p); }
    }
    BrickClick::SelectOnly
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfirmAct {
    Trash,
    /// v30.237：清空資源回收筒也要像檔案總管一樣先問一次
    EmptyTrash,
    /// v30.232：Shift+Delete 的永久刪除
    TrashPermanent,
    DeleteTag(String),
    /// 清理未使用關鍵字：確認後只從 cfg 詞表移除，不碰照片。
    PurgeUnusedTags(Vec<String>),
    /// v30.32：digiKam moveTAlbum 的同名合併詢問。from＝被移動的標籤，
    /// to＝目標底下已存在的同名標籤（完整路徑）。確定＝併進 to，取消＝來源保留原地。
    MoveMergeAsk { from: String, to: String },
}

/// v30.229：選片分析在背景跑，UI 只收進度與結果
pub enum CullMsg {
    Progress(usize, usize),
    Done(Box<Vec<crate::cull::Shot>>),
    Fail(String),
}

/// v1.194（H3）：圖書館概況背景掃描訊息。計數結果走同一條背景線程回寫快取。
pub enum LibScanMsg {
    Progress(usize, usize),
    Done(usize, usize), // (張數, 資料夾數)
}

/// v1.194（H3）：背景掃描指令（ roots／忽略規則／深度在下指令時快照，線程不碰 UI 狀態）。
pub struct LibScanCmd {
    pub roots: Vec<PathBuf>,
    pub ignore: Vec<String>,
    pub depth: usize,
}



/// v29.30（Lightroom 語意）：關鍵字是純層級路徑，父級不是獨立記錄。
/// 「取消某個關鍵字」＝把它自己＋底下所有子孫一起從照片拔掉；
/// 反過來「加上」只加完整鏈（葉子），不會單獨寫一條父級。
pub(crate) fn tag_family_hit(k: &str, tag: &str) -> bool {
    // v30.35：大小寫不同也算同一支；舊版用位元組前綴，大小寫不同時拔不乾淨。
    // 斜線寫法由各入口先過 tag_path_norm 正規化，這裡只管節段比對。
    tag_is_under(k, tag)
}

#[cfg(test)]
/// v30.34：目錄樹節點實際是否展開。
/// manual＝手動展開紀錄；auto＝目前路徑強制展開；closed＝使用者明確折疊。
/// 明確折疊永遠優先，否則「目前選中的資料夾」永遠折不起來。
pub fn tree_node_open(manual: bool, auto: bool, closed: bool) -> bool {
    (manual || auto) && !closed
}

#[cfg(test)]
/// 三角／雙擊／右鍵折疊共用的切換：以「現在實際是否展開」為準，
/// 不是以 tree_open 裡有沒有紀錄為準（自動展開的節點不在 tree_open 裡）。
pub fn tree_toggle_node(open_now: bool, manual: &mut HashSet<PathBuf>,
                        closed: &mut HashSet<PathBuf>, path: &Path) {
    let pb = path.to_path_buf();
    if open_now {
        manual.remove(&pb);
        closed.insert(pb);
    } else {
        closed.remove(&pb);
        manual.insert(pb);
    }
}

/// LightCraft `same`：大小寫無關的關鍵字相等（不只 ASCII 字母）。
pub(crate) fn tag_same(a: &str, b: &str) -> bool {
    a == b || a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

/// LightCraft `is_under`：`k` 是 `parent` 或它的子孫（`parent|…`），大小寫無關。
pub(crate) fn tag_is_under(k: &str, parent: &str) -> bool {
    let (k, p) = (k.to_lowercase(), parent.to_lowercase());
    k == p || k.strip_prefix(&p).is_some_and(|r| r.starts_with('|'))
}

/// 「清理未使用關鍵字」的純判定：`all` 是詞表，`used` 是全域照片已寫的關鍵字（已展開祖先）。
/// 回傳沒被任何照片直接寫、也沒有子孫在用的詞。父級只分組不寫盤，但有子孫在用時要保留。
pub(crate) fn unused_tags(all: &[String], used: &std::collections::HashSet<String>) -> Vec<String> {
    all.iter().filter(|t| {
        !used.iter().any(|u| tag_is_under(u, t))
    }).cloned().collect()
}

/// 展開一條關鍵字路徑為「自己＋所有祖先」（全域掃描時把照片已 write 的葉路徑補上父級）。
pub(crate) fn tag_with_ancestors(k: &str) -> Vec<String> {
    let mut out = Vec::new();
    out.push(k.to_string());
    let segs: Vec<&str> = k.split('|').filter(|s| !s.is_empty()).collect();
    let mut acc = String::new();
    for n in 0..segs.len().saturating_sub(1) {
        if n > 0 { acc.push('|'); }
        acc.push_str(segs[n]);
        out.push(acc.clone());
    }
    out
}

/// 打標建議詞（LightCraft）：共現優先、前綴優先、排除已打上的詞。
/// `prefix`＝使用者正在輸入的字（前綴命中排最前）；`all`＝詞表；
/// `cooccur`＝目前資料夾照片已打的關鍵字（每張一組，用來算共現次數）；
/// `already`＝選中照片已打的詞（要排除）。回傳最多 `limit` 個。
pub(crate) fn suggest_keywords(
    prefix: &str,
    all: &[String],
    cooccur: &[Vec<String>],
    already: &[String],
    limit: usize,
) -> Vec<String> {
    let p = prefix.trim().to_lowercase();
    let already_set: std::collections::HashSet<&str> = already.iter().map(|s| s.as_str()).collect();
    // 共現次數：某詞與「已打在某些照片上的詞」一起出現過幾次（同張照片內共現）。
    let mut score: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for photo in cooccur {
        for a in photo {
            for b in photo {
                if a != b { *score.entry(b.as_str()).or_insert(0) += 1; }
            }
        }
    }
    let mut cand: Vec<(String, bool, usize)> = all.iter()
        .filter(|t| !already_set.contains(t.as_str()))
        .map(|t| {
            let leaf = t.rsplit('|').next().unwrap_or(t).to_lowercase();
            let pref = !p.is_empty() && (leaf.starts_with(&p) || t.to_lowercase().starts_with(&p));
            (t.clone(), pref, *score.get(t.as_str()).unwrap_or(&0))
        })
        .filter(|(_, pref, sc)| *pref || *sc > 0 || p.is_empty())
        .collect();
    // 前綴優先 → 共現多優先 → 字串穩定排序
    cand.sort_by(|a, b| {
        b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)).then_with(|| a.0.cmp(&b.0))
    });
    cand.into_iter().take(limit).map(|(t, _, _)| t).collect()
}

/// 關鍵字層級段數：1＝頂層，2＝二級，≥3＝孫級。ribbon 口徑只准兩級，孫級由守衛攔下。
pub(crate) fn tag_depth(path: &str) -> usize {
    path.split('|').filter(|s| !s.trim().is_empty()).count()
}

/// LightCraft `reparent`：按節段把 `from` 前綴換成 `to`（大小寫不同也能正確跳節段）。
/// 移動／改名關鍵字整支子樹都走這裡，不用位元組切片（那樣大小寫或分隔符不同會剪壞）。
pub(crate) fn tag_repath(k: &str, from: &str, to: &str) -> String {
    let skip = from.split('|').filter(|s| !s.trim().is_empty()).count();
    let rest: Vec<&str> = k.split('|').filter(|s| !s.trim().is_empty()).skip(skip).collect();
    std::iter::once(to).filter(|t| !t.is_empty()).chain(rest).collect::<Vec<_>>().join("|")
}

/// v30.232：Windows 檔案總管式的「就地重新命名」——
/// F2 之後在縮圖的檔名位置直接開一個編輯框，只改主檔名、副檔名固定不變，
/// Enter 確認、Esc 取消、點到別處也確認（跟 Explorer 一樣不會跳對話框）。
#[derive(Clone, Debug)]
pub struct RenameEdit {
    pub path: PathBuf,
    pub stem: String,
    pub ext: String,
    /// 剛開起來的第一帧：要求焦點並全選主檔名
    pub fresh: bool,
}

pub enum Act {
    Open(Source),
    /// v30.232：開始就地改名（檔案總管 F2）
    BeginRename(PathBuf),
    /// 對「有焦點／第一個選取」的那張就地改名（右鍵操作磚用，不必先算路徑）
    RenameSelected,
    RenameCommit,
    RenameCancel,
    /// v30.232：Shift+Delete＝永久刪除（Windows 檔案總管）
    TrashPermanent,
    /// 方向鍵在清單裡移一格（Windows：←／→ 換選取，Alt+←／→ 才是上一葉／下一葉）
    StepFocus(i32),
    Select(PathBuf, bool),
    SelectRange(PathBuf),
    SetFocus(PathBuf),
    /// 資料夾列右鍵 → 開收藏夾小選單
    /// 縮圖區空白處右鍵（螢幕座標）→「檢視／排序／分組／貼上／新增／過渡動畫」空白處選單
    OpenBlankCtx(egui::Pos2),
    CloseDirMenu,
    /// v30.21：「資料夾」「目錄樹」面板與地址列的資料夾右鍵——直接開 Win11 膠囊資料夾選單。
    /// 目標顯式指定成這顆資料夾（不靠 selected_paths 猜），膠囊開向沿用 draw_ctx_menu 的 flip_up。
    OpenDirCtx(std::path::PathBuf, egui::Pos2),
    /// v30.17：digiKam 相簿面板右鍵選單（album tree context menu）
    AlbumOpenInManager(PathBuf),
    AlbumRename(PathBuf),
    AlbumIconReset(PathBuf),
    AlbumExpandSel(PathBuf),
    AlbumCollapseSel(PathBuf),
    AlbumExpandAll,
    AlbumCollapseAll,
    AlbumFindDuplicates(PathBuf),
    AlbumRepairHidden(PathBuf),
    /// 收藏子菜單只讀導航：跳轉瀏覽該收藏夾；零 cfg 寫（不 touch／不寫 last_used／不 dirty／不 bump rev）。
    ColNav(u64),
    /// v30.15：Windows 原生（系統級）右鍵選單；多選時一次帶整組路徑
    /// v30.15：把選取項目搬進 Windows 系統回收筒（桌面可還原），不改原本的 Act::Trash
    /// v30.19：右鍵操作磚「剪下」「複製」——把選取檔案寫入系統剪貼簿（CF_HDROP）
    FileCut,
    FileCopy,
    /// v30.20：資料夾右鍵選單——貼上（讀 CF_HDROP）、內容（系統屬性）、建立捷徑
    FilePaste,
    /// v30.243：複製選取項目的完整路徑（檔案總管 Win11 的 Ctrl+Shift+C）
    CopySelPaths,
    /// v30.245：復原上一個檔案操作（Ctrl+Z）
    Undo,
    /// v30.247 選片：分析目前資料夾／一鍵採納／只留每組最佳／清除標記／單列切換
    CullScan,
    CullAdopt,
    CullOnlyBest,
    CullClear,
    CullToggle(usize),
    /// 功能批 C：開始採集（粘貼並開始）／把已採批次搬到指定收藏夾。
    CollectStart,
    CollectMoveTo(u64),
    /// 文件模式採集：用 cfg.doc_collect_* 的來源與選項跑 gallery-dl。
    DocCollectStart,
    /// 把目前這批文件採集結果改投到另一份文件收藏（只改引用）。
    DocCollectMoveTo(u8, u64),
    /// v30.21：貼到「被右鍵的那一顆資料夾」而不是目前瀏覽的資料夾
    FileProps,
    NewShortcut,
    /// 右側面板切分葉（desc / tags / info）
    /// 左側關鍵字面板搜尋字
    /// 管理員：新增／刪除／改名關鍵字定義
    TagCreate(String),
    TagDelete(String),
    TagRename(String, String),
    /// 清理未使用關鍵字：全域掃描照片後彈確認，只改 cfg 詞表。
    TagPurgeUnused,
    /// 反轉選取（digiKam Invert Selection）
    InvertSel,
    /// 重設關鍵字圖示（digiKam Reset Tag Icon）
    TagIconReset(String),
    /// 指定關鍵字圖示：(標籤路徑, 圖標 key)，寫入 cfg.tag_icons
    TagIconSet(String, String),
    /// 管理員：展開／收合某節點
    /// 把目前選取照片的中繼資料同步寫進同名其他版本（RAW/JPEG）
    /// 左側「更多」小選單開關
    TagMore(bool),
    /// 左側關鍵字編輯面板：選取某個關鍵字（供「刪除關鍵字」用）
    TagSelect(String),
    /// digiKam 拖曳：把某個關鍵字搬到另一個關鍵字底下（None＝搬到最上層）
    TagReparent(String, Option<String>),
    /// v30.16：digiKam TagFolderView 右鍵「展開選取的節點」（slotExpandNode，遞迴展開子孫）
    TagExpandRecursive(String),
    /// v30.16：digiKam TagFolderView 右鍵「遞迴折疊選取的項目」（slotCollapseNode）
    TagCollapseRecursive(String),
    /// v30.16：digiKam「尋找重複項目…」：在這個標籤範圍找檔案大小＋尺寸相同的候選重複
    TagFindDuplicates(String),
    /// v30.16：digiKam TagDragDropHandler::dropEvent 的 Merge Here（AlbumManager::mergeTAlbum）：
    /// 來源標籤連子孫消失，照片改掛目標標籤
    TagMergeInto(String, String),
    /// v30.16：TagCheckView 的 Select／Deselect ▸ Children／Parents／Both：
    /// (標籤, 1=自身+子孫 2=自身+父鏈 3=兩者, true=套用 false=移除)
    TagFamilySet(String, u8, bool),
    /// LightCraft KeywordInfo：人名開關
    TagPersonToggle(String),
    /// 關鍵字樹「展開全部／收合全部」（digiKam：Expand Tag Tree）
    TagCollapseAll(bool),
    /// 選取的照片全部加上／移除某個關鍵字（digiKam TagCheckView 右鍵 Check／Uncheck）
    /// 把某個關鍵字貼到某張照片上（digiKam：把關鍵字拖到縮圖）
    TagApply(String, PathBuf),
    /// 再點一次同一個關鍵字＝把它從這張圖上拿掉（既有設計的切換行為）
    TagRemove(String, PathBuf),
    /// 批次貼／拔關鍵字（(關鍵字, 照片, true=貼 false=拔)）：一次寫完再一次重算，
    /// 「全部加上」「勾選父＋子」「從圖片移除」以前是逐張 TagApply／TagRemove，
    /// 每一筆都跑一次 recompute（還會觸發合併寫檔），幾十張就卡住。
    TagBatch(Vec<(String, PathBuf, bool)>),
    /// 工具列「縮圖」設定小選單開關
    ThumbMenu(bool),
    /// 工具列「格比例」彈出選單（YiziView 式切換器）
    RatioMenu(bool),
    FxMenu(bool),
    /// 移除目前選取照片的所有關鍵字
    ClearTags,
    DbPrune,
    DbOpenDbFolder,
    DbVacuum,
    /// v1.78.0：清空目前資料夾的縮圖庫（照片不動）
    DbClear,
    /// v1.78.0：把全部相簿的縮圖庫都清理／壓縮一次（背景跑）
    DbOptAll,
    /// v1.78.1：退出篩選模式（關鍵字／珍藏／待分類／隨機／搜尋…）
    /// 回到最後待過的那個資料夾，並清掉搜尋字與篩選條件。
    ExitFilter,
    NewTagChild(String),
    SetRating(i32),
    SetLabel(ColorLabel),
    SetFlag(Flag),
    CommitTagInput,
    Filter(Filter),
    Reload,
    /// 工具列面板鈕：顯隱／展開三面板之一（保留的唯一面板動作）。
    PanelToggle(String),
    /// v30.26：digiKam Tools → Scan for New Items（背景增量掃描相簿集合）
    Dialog(Dialog),
    DoDialog,
    Back,
    Forward,
    SetZoom(f32),
    Fit,
    ToggleViewer,
    /// v30.242：檔案總管的「空格＝預覽」語意——只開不關（再按空格不會把預覽收掉）
    PeekOpen,
    /// 雙擊縮圖：進入獨立瀏覽視窗
    OpenFull(PathBuf),
    CloseFull,
    FullNext,
    FullPrev,
    FullZoomToggle,
    /// 播放／暫停投影片（3 秒一張、循環）
    FullPlayToggle,
    /// 播放到結尾時回到第一張
    FullLoop,
    /// 全視窗內快速加關鍵字
    ToggleFullTag,
    /// 對單一影像設定星等（縮圖上直接點星）
    /// 切到資源回收筒檢視（工具列的回收筒圖示）
    TrashView,
    /// 篩選列「選擇」：全選／全不選／反選
    SelAll,
    SelNone,
    SelInvert,
    /// 篩選列「選擇」：選取評分 ≥ N 的、未評分的、有加關鍵字的
    SelRated(u8),
    SelUnrated,
    /// 依既有設計「選擇 → 選擇已標記項」：選出有 pick／reject 標記的
    SelFlagged,
    /// 篩選列「篩選」：一次清掉所有篩選條件
    ClearFilter,
    Trash,
    Restore,
    EmptyTrash,
    /// v30.240：快欄剛剛吃掉 Enter 的時間點（避免同一個 Enter 又去開全視窗）
    /// v30.240：Ctrl+T 標籤快欄送出（搜尋／新建／套用同一個輸入框）
    TagBarApply(String),
    /// v30.240：掃描失聯條目（庫裡有、磁碟上找不到）
    /// v30.240：把猜到的失聯條目重新接回索引
    /// v30.240：把找不到的失聯條目從索引移除
    Sort(Sort),
    /// v30.4：清掉「這個資料夾」的手動順序紀錄（拖錯或改完檔名想重來）
    ClearManualOrder,
    Group(Group),
    /// 向前／向後組合：在 Group::list 的順序上跳一格（-1 向前、+1 向後）
    GroupCycle(i8),
    Refresh,
    /// 回主葉（房子鍵／ribbon 主葉鈕共用同一動作）
    Home,
    BatchRenameApply,
    CloseDialog,
    ToggleCollapse(String),
    /// 位址列根目錄選單（桌面／主文件夾／磁碟／收藏欄）
    RootMenu(bool),
    /// 開啟右鍵選單（座標）
    OpenCtx(egui::Pos2),
    CloseCtx,
    /// 網址列輸入後跳轉
    AddressGo(String),
    /// v22.2：位址列的 ← → 歷史（-1 後退、+1 前進）
    NavHist(i32),
    /// 空白處選單膠囊／工具列的「向上」：回到目前資料夾的上一層
    NavBack,
    NavUp,
    NavForward,
    /// v1.191.0：手勢「向下＝關閉」：浮層 → 預覽/大圖 → 第二個頁籤關當前頁籤；絕不退出程式
    GestClose,
    /// 在系統檔案管理器裡定位這個檔案（Windows 走 explorer /select）
    RevealInManager(PathBuf),
    /// 用系統預設程式開啟這個檔案（TagSpaces／geeGie 的 Open with default app）
    OpenDefault(PathBuf),
    /// v29.43：在目前資料夾新增一個子資料夾
    NewFolder,
    NewFolderAt(PathBuf),
}

/// 把單一檔案貼到目標資料夾（剪下時優先用 rename，跨磁碟再退回複製＋刪除），
/// 同名自動補「 (1)」序號，並一併搬移同名 .xmp sidecar。
///
/// 找出跟這張照片同一群組的夥伴檔——同主檔名的其它影像格式（RAW/JPEG/HEIC…）與 .aae。
fn group_mates(src: &std::path::Path) -> Vec<PathBuf> {
    const MATE_EXT: [&str; 17] = [
        "jpg","jpeg","png","heic","heif","tif","tiff","webp","avif",
        "dng","cr2","cr3","nef","arw","raf","rw2","orf",
    ];
    let mut out: Vec<PathBuf> = vec![];
    let (Some(parent), Some(stem)) = (src.parent(), src.file_stem()) else { return out };
    let stem_s = stem.to_string_lossy().to_string();
    let Ok(rd) = std::fs::read_dir(parent) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p == *src || !p.is_file() { continue; }
        let Some(ps) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
        let ext = p.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ps == stem_s && (MATE_EXT.contains(&ext.as_str()) || ext == "aae") {
            out.push(p);
        }
    }
    out
}



/// v30.24：照 digiKam「Ignore Directories from your Collections」的語意——
/// 只比對**目錄名稱**（大小寫敏感、不支援路徑），並內建略過以 . 開頭的隱藏目錄。
/// 舊設定檔裡存的是完整路徑，為了升級後舊規則不會失效，仍保留路徑前綴比對。
fn path_ignored(p: &Path, ignored: &[String]) -> bool {
    // digiKam 內建忽略：任何一層目錄名以 . 開頭就不進掃描
    if p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false) {
        return true;
    }
    if ignored.is_empty() { return false; }
    // 名稱規則：不含分隔符／冒號的項目視為「目錄名」，大小寫敏感
    let names: Vec<&str> = ignored.iter()
        .map(|s| s.trim().trim_matches('"'))
        .filter(|s| !s.is_empty() && !s.contains('\\') && !s.contains('/') && !s.contains(':'))
        .collect();
    if names.iter().any(|n| p.components().any(|c| c.as_os_str().to_string_lossy() == *n)) {
        return true;
    }
    // 舊設定相容：完整路徑前綴（不分大小寫、分隔符正規化）
    let s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    ignored.iter().any(|d| {
        let q = d.trim().trim_matches('"').trim_end_matches(['\\', '/']).to_lowercase().replace('/', "\\");
        !q.is_empty() && (s == q || s.starts_with(&(q.clone() + "\\")))
    })
}

/// v30.17：相簿樹「展開選取的節點／展開所有相簿」用：遞迴收集子目錄（上限 6 層，
/// 避免一次掃完整顆磁碟把 UI 卡住）。
fn album_collect_dirs(base: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth >= crate::limits::COPY_MAX_DEPTH { return; }
    let Ok(rd) = std::fs::read_dir(base) else { return };
    let mut kids: Vec<PathBuf> = rd.filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path()).collect();
    kids.sort();
    for k in &kids {
        out.push(k.clone());
        album_collect_dirs(k, depth + 1, out);
    }
}

/// [A1-項1] 確認旗標收尾：apply 回來後無論成功失敗一律清除。旗標若殘留 true，
/// 下一幀會跳過確認；若未清除又在未確認路徑 return，則會讓確認框無限重彈。
fn finish_delete_confirm(flag: &mut bool) { *flag = false; }

/// 遞迴複製整個資料夾（剪貼簿貼上／複製到 用）。
/// 遇到子資料夾就再遞迴，檔案用 std::fs::copy。回傳是否全部成功。
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mut budget = crate::limits::COPY_MAX_ITEMS;
    copy_dir_walk(src, dst, 0, &mut budget)
}

/// [A1-項2] 複製遞迴內層：深度／條目雙預算；連結目錄只跳過本體，不進入目標。
fn copy_dir_walk(src: &Path, dst: &Path, depth: usize, budget: &mut usize) -> std::io::Result<()> {
    if depth >= crate::limits::COPY_MAX_DEPTH {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("copy depth limit exceeded: {}", src.display()),
        ));
    }
    std::fs::create_dir_all(dst)?;
    for ent in std::fs::read_dir(src)? {
        let ent = ent?;
        *budget = budget.saturating_sub(1);
        if *budget == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("copy item budget exceeded: {}", src.display()),
            ));
        }
        let from = ent.path();
        let to = dst.join(ent.file_name());
        let ft = ent.file_type()?;
        // 連結本體整棵略過：檔案連結跟過去會把外部內容複製進來，目錄連結更可能成環。
        if ft.is_symlink() { continue; }
        if ft.is_dir() {
            copy_dir_walk(&from, &to, depth + 1, budget)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// 貼上鏈路的來源／落點守衛（純函式，便于單測）：系統目錄不進不落，
/// 資料夾不能貼進它自己（含 junction 等價路徑）。
fn paste_any_paths_rejected(src: &Path, dir: &Path) -> bool {
    if crate::danger::danger_path_rejected(src).is_some() { return true; }
    if crate::danger::danger_path_rejected(dir).is_some() { return true; }
    src.is_dir() && crate::danger::path_contains(src, dir)
}

/// 把來源（檔案或資料夾）貼到 dir。cut=true 為移動。
/// 回傳目的路徑；同名衝突照 cfg 的 overwrite_mode 處理。
fn paste_any(src: &PathBuf, dir: &PathBuf, cut: bool, mode: &str, sep: &str) -> Option<PathBuf> {
    if !src.exists() { return None; }
    if paste_any_paths_rejected(src, dir) { return None; }
    if cut && src.parent() == Some(dir.as_path()) { return None; }
    let name = src.file_name()?.to_string_lossy().to_string();
    let is_dir = src.is_dir();
    let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.clone());
    let ext = Path::new(&name).extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut dst = dir.join(&name);
    // [A1-項2] replace 目錄在臨時交換流程中已把內容拷好；後面的 fall-through 複製要跳過。
    let mut dst_populated = false;
    if dst.exists() {
        match mode {
            "replace" => {
                if is_dir {
                    // [A1-項2] 目錄原子交換：完整拷到同層 .<stem>.replacing.tmp/ →
                    // 舊目錄改名 .<stem>.old.tmp/ → 臨時目錄改名正式名 → 最後刪 old.tmp。
                    // 任何一步失敗：原目錄保持完整、清乾淨臨時物；禁止先 remove_dir_all 再 copy。
                    let tmp = dir.join(format!(".{}.replacing.tmp", stem));
                    let old = dir.join(format!(".{}.old.tmp", stem));
                    let _ = crate::danger::safe_remove(&tmp);
                    let _ = crate::danger::safe_remove(&old);
                    if copy_dir_recursive(src, &tmp).is_err() {
                        let _ = crate::danger::safe_remove(&tmp);
                        return None;
                    }
                    if std::fs::rename(&dst, &old).is_err() {
                        let _ = crate::danger::safe_remove(&tmp);
                        return None;
                    }
                    if std::fs::rename(&tmp, &dst).is_err() {
                        // 臨時目錄改名失敗：把 old 改回正式名，原目錄復原，不留半檔。
                        let _ = std::fs::rename(&old, &dst);
                        let _ = crate::danger::safe_remove(&tmp);
                        return None;
                    }
                    let _ = crate::danger::safe_remove(&old);
                    dst_populated = true;
                } else {
                    // 檔案：先拷臨時名再改名覆蓋，不先刪原件。
                    let tmp = dir.join(format!(".{}.replacing.tmp", stem));
                    if std::fs::copy(src, &tmp).is_err() { return None; }
                    if let Ok(tf) = std::fs::OpenOptions::new().read(true).open(&tmp) { let _ = tf.sync_all(); }
                    if std::fs::rename(&tmp, &dst).is_err() {
                        let _ = std::fs::remove_file(&tmp);
                        return None;
                    }
                    dst_populated = true;
                }
            }
            "ignore" => { return None; }
            _ => {
                let sd = if sep.is_empty() { "_" } else { sep };
                let mut k = 1;
                while dst.exists() {
                    let nm = if ext.is_empty() { format!("{}{}{}", stem, sd, k) } else { format!("{}{}{}.{}", stem, sd, k, ext) };
                    dst = dir.join(nm);
                    k += 1;
                    if k > 999 { return None; }
                }
            }
        }
    }
    if cut {
        if std::fs::rename(src, &dst).is_ok() {
            if !is_dir { move_sidecar(src, &dst); }
            crate::thumbdb::forget(src);
            return Some(dst);
        }
    }
    if !dst_populated {
        let copied = if is_dir { copy_dir_recursive(src, &dst).is_ok() } else { std::fs::copy(src, &dst).is_ok() };
        if !copied { return None; }
    }
    if cut {
        // 刪源走 safe_remove：reparse／junction／symlink 只刪連結本體，不遞迴進目標，
        // 與刪除（回收／永久刪除）鏈路的守衛口徑一致。
        if crate::danger::safe_remove(src).is_err() { return None; }
    }
    if !is_dir { move_sidecar(src, &dst); }
    Some(dst)
}

/// 同名 sidecar：`a.jpg.xmp` 與 `a.xmp` 兩種命名都處理
fn move_sidecar(src: &PathBuf, dst: &PathBuf) {
    let cut = !src.exists();
    let mut cands: Vec<PathBuf> = vec![];
    cands.push(PathBuf::from(format!("{}.xmp", src.display())));
    cands.push(src.with_extension("xmp"));
    for sc in cands {
        if !sc.exists() { continue; }
        let base = dst.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let out = PathBuf::from(format!("{}.xmp", dst.parent().unwrap_or(dst).join(base).display()));
        if out.exists() { continue; }
        let _ = std::fs::copy(&sc, &out);
        if cut { let _ = std::fs::remove_file(&sc); }
    }
}

fn sort_items(items: &mut Vec<Item>, sort: Sort, desc: bool, manual: Option<&Vec<String>>) {
    // 手動排序：使用者拖出來的順序優先。有紀錄的依紀錄排，新放進資料夾的檔案
    // （順序表裡還沒有它的檔名）按檔名接在最後，不會把既有順序打亂。
    if let Some(order) = manual {
        apply_manual_rank(items, order);
        return;
    }
    items.sort_by(|a, b| {
        let o = match sort {
            Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Sort::Date => a.when().cmp(&b.when()),
            Sort::Size => a.size.cmp(&b.size),
            Sort::Rating => a.meta.as_ref().map(|m| m.rating).unwrap_or(0).cmp(&b.meta.as_ref().map(|m| m.rating).unwrap_or(0)),
            Sort::Type => a.ext.cmp(&b.ext),
            Sort::Mtime => a.mtime.cmp(&b.mtime),
            Sort::Title => a.meta.as_ref().map(|m| m.title.to_lowercase()).unwrap_or_default()
                .cmp(&b.meta.as_ref().map(|m| m.title.to_lowercase()).unwrap_or_default()),
            Sort::Keyword => a.meta.as_ref().and_then(|m| m.keywords.first().cloned()).unwrap_or_default()
                .cmp(&b.meta.as_ref().and_then(|m| m.keywords.first().cloned()).unwrap_or_default()),
            Sort::Flagged => a.meta.as_ref().map(|m| format!("{:?}", m.flag)).unwrap_or_default()
                .cmp(&b.meta.as_ref().map(|m| format!("{:?}", m.flag)).unwrap_or_default()),
            // 影像內容：目前用「像素總量」當內容量的代理
            Sort::Content => (a.width() as u64 * a.height() as u64).cmp(&(b.width() as u64 * b.height() as u64)),
            // 手動排序但這個資料夾還沒有順序表：先給一個穩定的檔名序
            Sort::Manual => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if desc { o.reverse() } else { o }
    });
}

/// 依「記住的檔名順序」重排；順序表裡沒有的檔案按檔名排在最後。
fn apply_manual_rank(items: &mut Vec<Item>, order: &[String]) {
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(n, s)| (s.as_str(), n)).collect();
    items.sort_by_key(|i| rank.get(i.name.as_str()).copied().unwrap_or(usize::MAX));
}

#[cfg(test)]
/// 手動排序的搬移：把 `from` 那一筆搬到 `target` 之前（`after`＝之後），
/// 回傳搬完後的位置。索引都對「同一個 items 向量」而言。
pub(crate) fn manual_move(items: &mut Vec<Item>, from: usize, target: usize, after: bool) -> Option<usize> {
    if from >= items.len() || target >= items.len() || from == target { return None; }
    let it = items.remove(from);
    let mut to = if target > from { target - 1 } else { target };
    if after { to += 1; }
    let to = to.min(items.len());
    items.insert(to, it);
    Some(to)
}


#[cfg(test)]
mod ctrlp_tests {
    use super::*;

    #[test]
    fn ctrlp_home_opens_home_set() {
        assert_eq!(ctrlp_decision(true), CtrlP::HomeSet);
    }

    #[test]
    fn ctrlp_nonhome_opens_settings() {
        assert_eq!(ctrlp_decision(false), CtrlP::Settings);
    }

    #[test]
    fn brick_click_container_expands_on_activate() {
        assert_eq!(brick_click_decision(true, false, None, None, false), BrickClick::Expand);
    }

    #[test]
    fn brick_click_readonly_opens_folder_on_activate() {
        let d = PathBuf::from("/some/dir");
        let f = PathBuf::from("/some/file.jpg");
        // 有資料夾 → 雙擊直接開資料夾（資料夾優先）。
        assert_eq!(
            brick_click_decision(false, false, Some(d.clone()), Some(f.clone()), false),
            BrickClick::OpenFolder(d.clone())
        );
        // 只有檔案 → 雙擊直接進入第一個檔案，不彈面板。
        assert_eq!(
            brick_click_decision(false, false, None, Some(f.clone()), false),
            BrickClick::OpenFile(f)
        );
        // 兩者皆無 → 只選中，不開不彈。
        assert_eq!(brick_click_decision(false, false, None, None, false), BrickClick::SelectOnly);
    }

    #[test]
    fn brick_click_empty_readonly_selects_only() {
        // 空文件夾磚（只讀、無成員）：雙擊也不展開面板、無目錄可跳，只選中。
        assert_eq!(brick_click_decision(false, false, None, None, true), BrickClick::SelectOnly);
    }

    #[test]
    fn brick_click_edit_block_selects_only() {
        // 編輯模式：雙擊容器也不張開、只讀磚也不開資料夾、空磚也不開面板。
        assert_eq!(brick_click_decision(true, true, None, None, false), BrickClick::SelectOnly);
        let d = PathBuf::from("/some/dir");
        assert_eq!(brick_click_decision(false, true, Some(d), None, false), BrickClick::SelectOnly);
        assert_eq!(brick_click_decision(false, true, None, None, true), BrickClick::SelectOnly);
    }

    #[test]
    fn brick_click_drag_block_selects_only() {
        // col_drag 非空（edit_block=true 模擬）：雙擊也不觸發打開／張開。
        assert_eq!(brick_click_decision(true, true, None, None, false), BrickClick::SelectOnly);
    }

    #[test]
    fn ro_brick_folder_ref_opens_the_folder_itself() {
        // 只讀磚引用一個資料夾 → 雙擊直接進它自己（不是 parent／平級目錄）。
        let items = vec!["/some/dir/相簿".to_string()];
        // 這條路徑在測試機上 is_dir()==false（不存在），舊 is_dir() 反推會誤判成檔案→parent。
        // 新函式按構造語義：無圖片副檔名 & 非真實檔案 → 一律 OpenFolder。
        assert_eq!(
            ro_brick_decision(false, false, &items),
            BrickClick::OpenFolder(PathBuf::from("/some/dir/相簿"))
        );
    }

    #[test]
    fn ro_brick_image_ref_opens_the_file() {
        // 引用明確照片檔 → 雙擊仍走 OpenFile（既有照片預覽流程），不當資料夾。
        let items = vec!["/some/dir/photo.jpg".to_string()];
        assert_eq!(
            ro_brick_decision(false, false, &items),
            BrickClick::OpenFile(PathBuf::from("/some/dir/photo.jpg"))
        );
    }

    #[test]
    fn ro_brick_folder_wins_over_image_when_mixed() {
        // 混合：資料夾優先，先進資料夾。
        let items = vec![
            "/some/dir/相簿".to_string(),
            "/some/dir/photo.jpg".to_string(),
        ];
        assert_eq!(
            ro_brick_decision(false, false, &items),
            BrickClick::OpenFolder(PathBuf::from("/some/dir/相簿"))
        );
    }

    #[test]
    fn ro_brick_container_and_edit_still_honored() {
        assert_eq!(ro_brick_decision(true, false, &[]), BrickClick::Expand);
        assert_eq!(
            ro_brick_decision(false, true, &["/some/dir".to_string()]),
            BrickClick::SelectOnly
        );
        assert_eq!(ro_brick_decision(false, false, &[]), BrickClick::SelectOnly);
    }

    #[test]
    fn paste_any_guard_rejects_system_and_self_copy() {
        assert!(paste_any_paths_rejected(Path::new("C:\\Windows"), Path::new("D:\\tmp")));
        assert!(paste_any_paths_rejected(Path::new("D:\\src"), Path::new("C:\\Program Files")));
        // 不要用 temp_dir()：Windows 上它落在 AppData，會被安全守衛正當拒絕。
        let root = std::env::current_dir().unwrap().join(format!("jhen_act_paste_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(paste_any_paths_rejected(&root, &root.join("sub")));
        assert!(!paste_any_paths_rejected(&root.join("sub"), &root));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod suggest_tests {
    use super::*;

    #[test]
    fn suggest_prefix_first_then_cooccur_and_exclude_already() {
        let all: Vec<String> = ["街頭", "街拍", "路人", "山", "海"].iter().map(|s| s.to_string()).collect();
        let cooccur = vec![
            vec!["街頭".to_string(), "路人".to_string()],
            vec!["街頭".to_string(), "路人".to_string()],
        ];
        let already = vec!["街頭".to_string()];
        let out = suggest_keywords("街", &all, &cooccur, &already, 5);
        assert_eq!(out[0], "街拍", "前綴命中的要排最前");
        assert!(!out.contains(&"街頭".to_string()), "已打上的詞要排除");
        assert!(out.contains(&"路人".to_string()), "共現詞要入選");
        assert!(!out.contains(&"山".to_string()), "既非前綴也無共現不入選");
    }

}

#[cfg(test)]
mod tag_purge_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn unused_tags_keeps_parents_with_used_children() {
        let all: Vec<String> = ["自然", "自然|季節|冬天", "城市|東京", "從未用"]
            .iter().map(|s| s.to_string()).collect();
        let used: HashSet<String> = ["自然|季節|冬天".to_string()].into_iter().collect();
        let out = unused_tags(&all, &used);
        assert!(out.contains(&"從未用".to_string()), "完全沒用到的詞要清掉");
        assert!(!out.contains(&"自然".to_string()), "父級有子孫在用要保留");
        assert!(!out.contains(&"自然|季節|冬天".to_string()), "在用的葉要保留");
        assert!(out.contains(&"城市|東京".to_string()), "另一分支沒用要清掉");
    }

    #[test]
    fn tag_with_ancestors_expands_full_chain() {
        let v = tag_with_ancestors("自然|季節|冬天");
        assert_eq!(v, vec!["自然|季節|冬天", "自然", "自然|季節"]);
    }
}
