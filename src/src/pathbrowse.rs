//! 三／四欄級聯瀏覽器（圖片／文件模式共用的 UI 骨架，落點由各模式自己接）。
//!
//! 入口職責二分（作者定案）：
//!   - 地址欄導航型（`open_nav`）：只有這一類會把點中路徑寫進 `nav_target`，
//!     由外部轉成跳轉，改變縮圖瀏覽區。
//!   - 入口投餵型（`open_path` / `open_keyword` / `open_from_home`）：收藏帶、
//!     關鍵字 ribbon、分裝箱、主頁疊印旁都屬此類；點欄內項目只下鑽選目標，
//!     只有拖出才生效，絶不跳轉縮圖瀏覽區、不改當前地址。
//!
//! 圖片模式收藏、文件模式收藏、文件分裝箱、主頁各持一個 `PathBrowse` 狀態，
//! 共用本模組的級聯欄繪製；「拖出」只把資料放進 `drag_*`，絶不在此寫收藏／關鍵字，
//! 落點隔離在各模式原有的 drop 邏輯（doc_fav_add_paths / col_add / kw_add_tile / doc_home_fav_add_paths）。
//!
//! 兩套資料源：
//!   - 路徑模式（PathBrowseKind::Path）：欄＝磁碟機／逐層資料夾，拖出檔案路徑。
//!     點欄內資料夾逐欄下鑽；末欄再點則整條鏈左移，深目錄可一直走下去。
//!     拖曳時「有子級的資料夾行」是精確落點（高亮＋放入提示），整欄目前目錄為兜底落點。
//!   - 關鍵字模式（PathBrowseKind::Keyword）：欄＝關鍵字樹的層級，拖出關鍵字字串。

use std::path::{Path, PathBuf};

/// 開窗保護用的單調秒（不依賴 egui Context，open_* 在繪製外也能呼叫）。
fn now_secs() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// 開窗保護期（秒）：這段時間內的 pointer released 不算「點外面」，
/// 避免從工具列／主葉點入口那一下的放開把剛開的瀏覽器關掉。
const OPEN_GRACE_SECS: f64 = 0.35;

/// 右鍵選單的落點：某欄的某一項，或該欄空白處。
#[derive(Clone, Debug)]
struct CtxMenu {
    at: egui::Pos2,
    col: usize,
    /// None＝欄空白處；Some＝被右鍵的項目 key（路徑模式是完整路徑，關鍵字模式是關鍵字 path）。
    key: Option<String>,
    /// 路徑模式＝資料夾；關鍵字模式＝有子級。
    has_child: bool,
}

/// 需要二次確認／輸入的操作（不在右鍵當帧直接做完）。
#[derive(Clone, Debug)]
enum BrowsePending {
    Rename {
        from: String,
        text: String,
    },
    NewFolder {
        parent: String,
        text: String,
    },
    ConfirmDelete {
        paths: Vec<String>,
    },
}

/// 瀏覽器資料源種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PathBrowseKind {
    #[default]
    Path,
    Keyword,
}

/// 拖出事件：路徑模式帶檔案路徑；關鍵字模式帶關鍵字字串。
#[derive(Clone, Debug, Default)]
pub struct BrowseDrag {
    /// 路徑模式：被拖出的檔案／資料夾完整路徑。
    pub paths: Vec<String>,
    /// 關鍵字模式：被拖出的關鍵字（可含 a/b 層級）。
    pub keywords: Vec<String>,
    /// true＝右拖／Alt+拖：放手時先問移動／複製／捷徑，與文件主視窗同一口徑。
    pub ask: bool,
}

/// 一個欄的滾動／選中狀態。
#[derive(Clone, Debug, Default)]
struct Col {
    scroll: f32,
    /// 該欄選中項目的 key（路徑模式＝完整路徑；關鍵字模式＝關鍵字 path）。
    sel: String,
    /// Ctrl/Shift 多選；拖出時一次帶走全部。
    sel_multi: Vec<String>,
}

/// 三／四欄瀏覽器的全部執行期狀態（不進 cfg、不存檔）。
#[derive(Clone, Debug, Default)]
pub struct PathBrowse {
    pub open: bool,
    /// 本次開啟的時刻（egui 秒）。開窗後短時間內不把 pointer released 當成「點外面」，
    /// 否則從工具列／主葉點入口那一下的放開會立刻把剛開的瀏覽器關掉（老 bug：點一次開了就消失）。
    /// 用實例欄位而不是 ctx 全域 temp：全域 temp 永久為 true，關掉再開必然誤關。
    pub opened_at: Option<f64>,
    pub kind: PathBrowseKind,
    /// 三欄或四欄（使用者可切）。
    pub cols4: bool,
    /// 路徑模式各欄的目前目錄（空＝顯示磁碟機根）。
    pub dirs: Vec<String>,
    /// 每一欄的滾動與選中。
    col: Vec<Col>,
    /// 最後一次點／右鍵的欄，快捷鍵作用在這一欄。
    focus_col: usize,
    /// 本幀拖出事件（外部消費後 clear）。
    pub drag: BrowseDrag,
    /// 導航模式：點路徑項＝跳轉（由地址欄按鈕喚出），不做拖入。
    pub nav_mode: bool,
    /// 導航模式點中的目標路徑（外部消費後 clear）。
    pub nav_target: Option<String>,
    /// 本幀落點矩形：① 有子級的資料夾「行」＝拖到該行就放進那層資料夾；
    /// ② 整欄目前目錄＝兜底落點。外部按「面積最小者命中」挑，故行優先於欄。
    pub drop_dirs: Vec<(std::path::PathBuf, egui::Rect)>,
    /// 拖曳中：(來源欄, 被拖項 key 清單)（egui drag 追蹤；多選時一次帶走）。
    dragging: Option<(usize, Vec<String>)>,
    /// 本場拖曳是否為右拖／Alt+拖（放手先問動作）。
    drag_ask: bool,
    /// 彈簧資料夾：(key, 開始停留時間, 已觸發)；拖過資料夾行 0.5 秒自動下鑽。
    spring: Option<(String, f64, bool)>,
    /// 右鍵選單（ZSDesk 常用命令結構），所有多欄瀏覽實例共用這套繪製。
    ctx_menu: Option<CtxMenu>,
    /// 改名／新建資料夾／刪除確認。
    pending: Option<BrowsePending>,
    /// 右鍵操作的結果提示，顯示在視窗底部。
    notice: String,
    /// 右鍵「加入關鍵字磚」走既有 drag 通道，這裡標記本幀有外部事件。
    kw_action: bool,
    /// 本次開啟是否由「主頁疊印旁的多欄瀏覽器」按鈕喚出。
    /// true＝拖出走主頁收藏建立（圖片 pin／文件 doc_home_favs）；false＝照舊加到當前收藏夾／分裝箱。
    /// 主頁入口與 ribbon／地址欄入口刻意分開：兩者拖出語義不同，見 flush_drop 與各 *_browse_window。
    /// 注意：主頁入口是入口投餵型，`nav_mode=false`；點欄內項目只下鑽，絶不跳轉縮圖瀏覽區。
    pub from_home: bool,
    /// 第一欄「根目錄／頂層關鍵字」內搜尋欄的即時關鍵字；只篩選目前各欄顯示，
    /// 不進 cfg、不改 nav_mode、不改落點。放在根欄是因為根欄通常只有磁碟機，空間最省。
    pub search: String,
    /// 只有文件模式的 browse 實例開漏斗／濾鏡；圖片模式行為完全不變。
    pub file_mode: bool,
    /// 目前套用的濾鏡（0 mask＝該維不過濾），以及從 cfg 載入的已存濾鏡。
    pub lens: crate::docbook::PbLens,
    pub lenses: Vec<crate::docbook::PbLens>,
    pub lens_active: bool,
    /// 漏斗浮層開關與草稿（存檔時另填 name）。
    pub lens_open: bool,
    pub lens_anchor: egui::Pos2,
    pub lens_name: String,

    // ── 懸停預覽＋兩字符瞬跳（從導覽移植；純運行期，不進 cfg、不碰磁碟）──
    /// 懸停行：本幀游標所在的 (欄, key, 行矩形)；只活一幀。
    hover_row: Option<(usize, String, egui::Rect)>,
    /// 懸停計時：(key, 進入時刻)，約 350ms 才出預覽。
    hover_since: Option<(String, f64)>,
    /// 預覽：(key, 是否釘住)；空白鍵輕按釘住，移開不收。
    peek: Option<(String, bool)>,
    /// 預覽內容快取：(key, 行數上限內的文字)，切行才重讀。
    peek_cache: Option<(String, Vec<String>)>,
    /// 兩字符瞬跳狀態（None＝未啟用）。0=等首字 1=等末字 2=等候選字母。
    jump_phase: u8,
    jump_ch1: char,
    jump_ch2: char,
    jump_marks: Vec<crate::docbook::NavLabelMark>,
    jump_idx: usize,
    /// 瞬跳用：本幀可見行 (欄號, key, 第一字, 末字, 行矩形)，每幀重算。
    /// 欄號必須跟行一起存：只拿行序當欄號會讓瞬跳定位選到錯誤的欄。
    jump_rows: Vec<(usize, String, char, char, egui::Rect)>,
}

impl PathBrowse {
    /// 導覽對外讀取欄數／作用欄（只讀；導覽點磚定位用，不改導航模式）。
    pub fn ncols_public(&self) -> usize { self.ncols() }
    pub fn focus_col_public(&self) -> usize { self.focus_col.min(self.ncols().saturating_sub(1)) }

    /// 撤銷／重做後定位：設作用欄選中項（路徑模式＝完整路徑），不改 nav_mode。
    pub fn set_focus_sel_public(&mut self, key: String) {
        self.ensure_cols();
        let fc = self.focus_col.min(self.col.len().saturating_sub(1));
        if let Some(c) = self.col.get_mut(fc) {
            c.sel = key;
            c.sel_multi.clear();
        }
    }

    /// 是否有正在進行的資料拖曳（供全局動作標籤讀取）。
    pub fn is_dragging(&self) -> bool { self.dragging.is_some() }

    /// 目前瀏覽的資料源（路徑／關鍵字），供全局動作標籤決定顯示文字。
    pub fn kind(&self) -> PathBrowseKind { self.kind }

    /// 路徑模式開啟（收藏帶／分裝箱／主頁等入口投餵型）：dirs 從根開始。
    /// `nav_mode=false`：點欄內項目只下鑽，不跳轉縮圖瀏覽區。
    pub fn open_path(&mut self) {
        self.open = true;
        self.opened_at = Some(now_secs());
        self.kind = PathBrowseKind::Path;
        self.nav_mode = false;
        self.search.clear();
        if self.dirs.is_empty() { self.dirs.push(String::new()); }
    }
    /// 關鍵字模式開啟（ribbon 關鍵字入口投餵型）：只下鑽與拖出關鍵字字串，不跳轉縮圖瀏覽區。
    pub fn open_keyword(&mut self) {
        self.open = true;
        self.opened_at = Some(now_secs());
        self.kind = PathBrowseKind::Keyword;
        self.nav_mode = false;
        self.search.clear();
    }
    /// 導航模式開啟（地址欄按鈕）：點路徑項＝跳轉到該處；這是唯一具備縮圖瀏覽區跳轉的多欄入口。
    pub fn open_nav(&mut self) {
        self.open = true;
        self.opened_at = Some(now_secs());
        self.kind = PathBrowseKind::Path;
        self.nav_mode = true;
        self.nav_target = None;
        self.search.clear();
        if self.dirs.is_empty() { self.dirs.push(String::new()); }
    }
    pub fn close(&mut self) {
        self.open = false;
        self.opened_at = None;
        self.dragging = None;
        self.drag_ask = false;
        self.spring = None;
        for c in &mut self.col { c.sel_multi.clear(); }
        self.drag = BrowseDrag::default();
        self.nav_mode = false;
        self.ctx_menu = None;
        self.pending = None;
        self.kw_action = false;
        self.from_home = false;
        self.search.clear();
        // 懸停／瞬跳／濾鏡浮層都是一次性狀態：關掉瀏覽器要清乾淨，
        // 否則下次打開會帶著上一回釘住的預覽、半截瞬跳或自動彈出的漏斗。
        self.hover_row = None;
        self.hover_since = None;
        self.peek = None;
        self.peek_cache = None;
        self.jump_phase = 0;
        self.jump_ch1 = '\0';
        self.jump_ch2 = '\0';
        self.jump_marks.clear();
        self.jump_rows.clear();
        self.lens_open = false;
        self.focus_col = 0;
    }
    /// 由主頁「多欄瀏覽器」按鈕喚出：拖出即建立主頁收藏，不走 ribbon 的就地加收藏。
    /// 仍屬入口投餵型：只下鑽與拖出，不跳轉縮圖瀏覽區。
    pub fn open_from_home(&mut self) {
        self.open_path();
        self.from_home = true;
    }
    fn ncols(&self) -> usize { if self.cols4 { 4 } else { 3 } }
    fn ensure_cols(&mut self) {
        let n = self.ncols();
        while self.col.len() < n { self.col.push(Col::default()); }
        while self.dirs.len() < n { self.dirs.push(String::new()); }
    }
}

/// 點擊／右鍵「打開」一個有子級的項目：把這條鏈往下推一層。
/// 中間欄：只改這欄之後，前面不動。末欄：整條鏈左移一格，騰出末欄繼續下鑽
/// （深目錄可以一直點下去，不會卡在最後一欄）。關鍵字模式同理，欄狀態跟著搬。
fn drill_into(browse: &mut PathBrowse, col: usize, key: &str) {
    let n = browse.ncols();
    let col = col.min(n.saturating_sub(1));
    if col + 1 < n {
        for d in browse.dirs.iter_mut().skip(col + 1) { d.clear(); }
        browse.dirs[col + 1] = key.to_string();
        for c in browse.col.iter_mut().skip(col + 1) {
            c.sel.clear();
            c.sel_multi.clear();
            c.scroll = 0.0;
        }
        browse.focus_col = col + 1;
    } else {
        for i in 0..n.saturating_sub(1) {
            browse.dirs[i] = browse.dirs.get(i + 1).cloned().unwrap_or_default();
            browse.col[i] = browse.col.get(i + 1).cloned().unwrap_or_default();
        }
        browse.dirs[n - 1] = key.to_string();
        let mut c = Col::default();
        c.sel = key.to_string();
        browse.col[n - 1] = c;
        browse.focus_col = n - 1;
    }
}

/// 依「字元數」截斷（中文按字算，避免egui沒有Truncate時的溢位）。
fn trunc(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars { return s.to_string(); }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// 瀏覽器視窗標題。
fn title(kind: PathBrowseKind) -> &'static str {
    match kind {
        PathBrowseKind::Path => "路徑瀏覽｜拖到收藏夾／分裝箱",
        PathBrowseKind::Keyword => "關鍵字瀏覽｜拖到關鍵字磚",
    }
}

/// 欄內顯示名稱；搜尋與繪製共用，避免兩邊判定不一致。
fn row_label(kind: PathBrowseKind, key: &str) -> String {
    match kind {
        PathBrowseKind::Path => Path::new(key).file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| key.to_string()),
        PathBrowseKind::Keyword => key.rsplit('/').next().unwrap_or(key).to_string(),
    }
}

/// 列出一個目錄的直接子項；只回資料夾（呵呵也回檔案，交給上層過濾）。
fn list_dir(path: &Path) -> Vec<(String, bool)> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let full = e.path().to_string_lossy().into_owned();
            if is_dir { dirs.push((full, true)); } else { files.push((full, false)); }
            let _ = name;
        }
    }
    // 檔名自然排序：數字按數值、中文按拼音，分段 數字→英文→中文。
    let nat = |a: &(String, bool), b: &(String, bool)| -> std::cmp::Ordering {
        let an = Path::new(&a.0).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| a.0.clone());
        let bn = Path::new(&b.0).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| b.0.clone());
        crate::docbook::nat_cmp(&an, &bn)
    };
    dirs.sort_by(nat);
    files.sort_by(nat);
    dirs.extend(files);
    dirs
}

/// 濾鏡命中：名稱文字＋類型／大小／日期三種位元篩選，只作用於顯示列。
/// Everything 風格純檔名搜尋語法（只做字串判斷，不索引、不碰磁碟內容）。
/// 支援 `ext:jpg`、`type:dir/file`、`folder:名`、`file:名`、其餘當普通片段；
/// 片段用「順序模糊匹配」（`rprt` 命中 `report`），保留「只篩顯示不改資料源」口徑。
#[derive(Clone, Debug, Default)]
struct SearchQuery {
    ext: Option<String>,
    kind: Option<bool>, // Some(true)=只要資料夾，Some(false)=只要檔案
    folder: Option<String>,
    file: Option<String>,
    terms: Vec<String>,
}

fn parse_search(input: &str) -> SearchQuery {
    let mut q = SearchQuery::default();
    for tok in input.trim().split_whitespace() {
        let (head, val) = match tok.split_once(':') {
            Some((h, v)) if !v.is_empty() => (h.to_ascii_lowercase(), v.to_string()),
            _ => (String::new(), tok.to_string()),
        };
        let v = val.trim_matches('"').to_lowercase();
        match head.as_str() {
            "ext" => q.ext = Some(v.trim_start_matches('.').to_string()),
            "type" => {
                q.kind = if v.starts_with("d") { Some(true) }
                    else if v.starts_with("f") { Some(false) } else { None };
            }
            "folder" => q.folder = Some(v),
            "file" => q.file = Some(v),
            _ => q.terms.push(v),
        }
    }
    q
}

/// 順序模糊匹配：片段裡的字元依序出現在 text 裡即命中（rprt → report）。
fn fuzzy_subseq(text: &str, needle: &str) -> bool {
    if needle.is_empty() { return true; }
    let mut it = text.chars();
    for c in needle.chars() {
        if !it.any(|x| x == c) { return false; }
    }
    true
}

fn search_query_match(q: &SearchQuery, key: &str, has_child: bool, label: &str) -> bool {
    if let Some(k) = q.kind {
        if k != has_child { return false; }
    }
    let p = Path::new(key);
    let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| key.to_string());
    let name_l = name.to_lowercase();
    let label_l = label.to_lowercase();
    if let Some(ext) = &q.ext {
        let got = p.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if got != *ext { return false; }
    }
    let key_l = key.to_lowercase();
    if let Some(f) = &q.folder {
        // folder: 是「所在路徑含這段」，不是「只列資料夾行」：
        // C:\照片\a.jpg 這種檔案行也該被篩中，否則永遠找不到照片資料夾裡的檔案。
        if !(fuzzy_subseq(&name_l, f) || key_l.contains(f)) { return false; }
    }
    if let Some(f) = &q.file {
        if has_child || !(fuzzy_subseq(&name_l, f) || key_l.contains(f)) { return false; }
    }
    q.terms.iter().all(|t| fuzzy_subseq(&name_l, t) || fuzzy_subseq(&label_l, t))
}

fn lens_match(lens: &crate::docbook::PbLens, key: &str, has_child: bool) -> bool {
    use std::time::{SystemTime, UNIX_EPOCH};
    let p = Path::new(key);
    let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| key.to_string());
    let q = lens.text.trim().to_lowercase();
    if !q.is_empty() && !name.to_lowercase().contains(&q) { return false; }
    let meta = std::fs::metadata(p).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let days = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(d.as_secs())) / 86400)
        .unwrap_or(u64::MAX);

    if lens.kind != 0 {
        let bit = if has_child { 1u8 } else {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if crate::model::is_img_ext(&ext) { 2 }
            else if crate::vidthumb::is_video_ext(&ext) { 4 }
            else {
                match crate::docbook::DocKind::from_ext(&ext) {
                    crate::docbook::DocKind::Archive => 16,
                    crate::docbook::DocKind::Other => 32,
                    _ => 8,
                }
            }
        };
        if lens.kind & bit == 0 { return false; }
    }
    if lens.size != 0 {
        let bit = if size == 0 { 1 } else if size < 1024 * 1024 { 2 }
            else if size < 100 * 1024 * 1024 { 4 } else { 8 };
        if lens.size & bit == 0 { return false; }
    }
    if lens.date != 0 {
        let bit = if days == 0 { 1 } else if days < 7 { 2 }
            else if days < 30 { 4 } else { 8 };
        if lens.date & bit == 0 { return false; }
    }
    true
}

fn bit_pick(v: &mut u8, bit: u8) {
    if *v & bit != 0 { *v &= !bit; } else { *v |= bit; }
}

/// 欄頭漏斗：名稱／類型／大小／日期即時篩「顯示」；常用條件可存成濾鏡。
/// 與根欄搜尋同屬顯示層，絶不改 dirs／sel／nav_mode／cfg 其它欄位。
fn draw_lens_popup(ctx: &egui::Context, browse: &mut PathBrowse, p: &crate::theme::Pal) {
    if !browse.file_mode || !browse.lens_open { return; }
    let mut close = false;
    let anchor = browse.lens_anchor;
    let resp = egui::Window::new("欄內濾鏡")
        .id(egui::Id::new("pb_lens_pop"))
        .order(egui::Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .fixed_pos(anchor)
        .min_size(egui::Vec2::new(320.0, 160.0))
        .frame(egui::Frame::none()
            .fill(crate::theme::popup_fill(p.panel))
            .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
            .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
            .shadow(crate::theme::pulse_frame_shadow()))
        .show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(egui::RichText::new("名稱").size(10.5).color(p.weak));
            // 漏斗是「即時篩顯示」：改了條件就生效，不必先按保存。
            // 之前只有按保存／載入已存濾鏡才會把 lens_active 打開，
            // 結果使用者改完名稱以為在篩，實際什麼都沒篩。
            if ui.add(egui::TextEdit::singleline(&mut browse.lens.text)
                .hint_text("含這段字").desired_width(300.0)).changed() {
                browse.lens_active = true;
            }
            let pick = |ui: &mut egui::Ui, label: &str, mask: &mut u8, bit: u8, active: &mut bool| {
                let on = *mask & bit != 0;
                let btn = egui::Button::new(egui::RichText::new(label).size(10.5))
                    .fill(if on { p.accent_soft } else { p.card });
                if ui.add(btn).clicked() { bit_pick(mask, bit); *active = true; }
            };
            ui.label(egui::RichText::new("類型").size(10.5).color(p.weak));
            ui.horizontal_wrapped(|ui| {
                pick(ui, "資料夾", &mut browse.lens.kind, 1, &mut browse.lens_active);
                pick(ui, "圖片", &mut browse.lens.kind, 2, &mut browse.lens_active);
                pick(ui, "影片", &mut browse.lens.kind, 4, &mut browse.lens_active);
                pick(ui, "文件", &mut browse.lens.kind, 8, &mut browse.lens_active);
                pick(ui, "壓縮", &mut browse.lens.kind, 16, &mut browse.lens_active);
                pick(ui, "其它", &mut browse.lens.kind, 32, &mut browse.lens_active);
            });
            ui.label(egui::RichText::new("大小").size(10.5).color(p.weak));
            ui.horizontal_wrapped(|ui| {
                pick(ui, "空", &mut browse.lens.size, 1, &mut browse.lens_active);
                pick(ui, "<1MB", &mut browse.lens.size, 2, &mut browse.lens_active);
                pick(ui, "<100MB", &mut browse.lens.size, 4, &mut browse.lens_active);
                pick(ui, "≥100MB", &mut browse.lens.size, 8, &mut browse.lens_active);
            });
            ui.label(egui::RichText::new("日期").size(10.5).color(p.weak));
            ui.horizontal_wrapped(|ui| {
                pick(ui, "今天", &mut browse.lens.date, 1, &mut browse.lens_active);
                pick(ui, "7天內", &mut browse.lens.date, 2, &mut browse.lens_active);
                pick(ui, "30天內", &mut browse.lens.date, 4, &mut browse.lens_active);
                pick(ui, "更早", &mut browse.lens.date, 8, &mut browse.lens_active);
            });
            ui.add_space(4.0);
            ui.label(egui::RichText::new("存為濾鏡").size(10.5).color(p.weak));
            ui.add(egui::TextEdit::singleline(&mut browse.lens_name).desired_width(200.0));
            if ui.button("保存").clicked() {
                let mut lens = browse.lens.clone();
                lens.name = if browse.lens_name.trim().is_empty() {
                    format!("濾鏡 {}", browse.lenses.len() + 1)
                } else { browse.lens_name.trim().to_string() };
                browse.lenses.push(lens.clone());
                browse.lens = lens;
                browse.lens_active = true;
            }
            if ui.button("清除").clicked() {
                browse.lens = Default::default();
                browse.lens_active = false;
            }
            let mut del_lens: Option<usize> = None;
            for i in 0..browse.lenses.len() {
                let saved = browse.lenses[i].clone();
                ui.horizontal(|ui| {
                    if ui.button(format!("▶ {}", saved.name)).clicked() {
                        browse.lens = saved.clone();
                        browse.lens_name = saved.name.clone();
                        browse.lens_active = true;
                    }
                    if ui.button("×").on_hover_text("刪除此濾鏡").clicked() {
                        del_lens = Some(i);
                    }
                });
            }
            // 不能在循環裡直接 remove：range 已經固定，後面再用舊索引取會越界 panic。
            if let Some(i) = del_lens { browse.lenses.remove(i); }
            if ui.button("關閉").clicked() { close = true; }
        });
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { browse.lens_open = false; }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if let Some(r) = resp { ctx.move_to_top(r.response.layer_id); }
    }
}

/// 磁碟機根清單（從外部傳入，避免在這裡掃磁碟）。
fn drive_rows(drive_list: &[PathBuf]) -> Vec<(String, bool)> {
    drive_list.iter().map(|d| (d.to_string_lossy().into_owned(), true)).collect()
}

/// 系統常用目錄（只收實際存在的），回 (完整路徑, 顯示名)。
/// 放在所有多欄瀏覽器第一欄，先常見資料夾後磁碟機；關鍵字模式不混入。
fn common_dirs() -> Vec<(String, String)> {
    let candidates = [
        ("桌面", dirs::desktop_dir()),
        ("下載", dirs::download_dir()),
        ("文件", dirs::document_dir()),
        ("圖片", dirs::picture_dir()),
        ("音樂", dirs::audio_dir()),
        ("視頻", dirs::video_dir()),
        ("主文件夾", dirs::home_dir()),
    ];
    let mut out: Vec<(String, String)> = Vec::new();
    for (label, p) in candidates {
        let Some(p) = p else { continue; };
        if !p.is_dir() { continue; }
        let key = p.to_string_lossy().into_owned();
        if out.iter().any(|(k, _)| k == &key) { continue; }
        out.push((key, label.to_string()));
    }
    out
}

/// 把關鍵字樹攤平成「依層級分组」的相鄰兩欄：第 0 欄頂層、第 i 欄＝上一欄選中的子級。
fn keyword_rows(nodes: &[crate::app::TagNode], parent: &str) -> Vec<(String, bool)> {
    fn collect<'a>(nodes: &'a [crate::app::TagNode], parent: &str, out: &mut Vec<(&'a crate::app::TagNode, String)>) {
        for n in nodes {
            let p = if parent.is_empty() { n.name.clone() } else { format!("{}/{}", parent, n.name) };
            out.push((n, p));
        }
    }
    let mut flat = Vec::new();
    collect(nodes, parent, &mut flat);
    flat.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    flat.into_iter().map(|(n, p)| (p, !n.children.is_empty())).collect()
}

#[cfg(test)]
/// 由關鍵字 path 找回 TagNode（遞迴）。
fn find_tag_node<'a>(nodes: &'a [crate::app::TagNode], path: &str) -> Option<&'a crate::app::TagNode> {
    let first = path.split('/').next().unwrap_or("");
    let n = nodes.iter().find(|n| n.name == first)?;
    if path == first { return Some(n); }
    let rest = &path[first.len() + 1..];
    find_tag_node(&n.children, rest)
}

// ---------------------------------------------------------------------------
// 右鍵選單（ZSDesk QuickMenu 的常用命令結構）
//   項目：打開／剪切／複製／複製路徑／重命名／刪除／屬性
//   空白：粘貼／新建資料夾／刷新
// 剪貼簿直接走 dragout.rs 的 CF_HDROP，與檔案總管互通；關鍵字模式則只提供
// 「加入關鍵字磚／複製關鍵字／複製完整路徑」，不碰磁力磁碟。
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum CtxAction {
    Open,
    Cut,
    Copy,
    CopyPath,
    Rename,
    Delete,
    Properties,
    Reveal,
    Paste,
    NewFolder,
    Refresh,
    CopyCurrent,
    KwAdd,
    KwCopy,
    KwCopyPath,
}

/// 剪貼簿取質：右鍵／快捷鍵那項若在多選裡就整組帶走，與拖出的多選語意一致。
/// 關鍵字模式沒有磁碟路徑，只回單項由呼叫端拒絕。
fn clipboard_paths(browse: &PathBrowse, col: usize, key: &str) -> Vec<PathBuf> {
    let m = browse.col.get(col).map(|c| c.sel_multi.as_slice()).unwrap_or(&[]);
    if m.len() > 1 && m.iter().any(|x| x == key) {
        m.iter().map(PathBuf::from).collect()
    } else {
        vec![PathBuf::from(key)]
    }
}

fn set_text_clipboard(s: &str, notice: &mut String) {
    match arboard::Clipboard::new().and_then(|mut c| c.set_text(s.to_string())) {
        Ok(()) => *notice = "已複製到剪貼簿".into(),
        Err(e) => *notice = format!("複製失敗：{e}"),
    }
}

fn native_open(path: &str) {
    crate::vidthumb::open_video(path);
}

fn native_reveal(path: &str, notice: &mut String) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
        let exe = wide("explorer.exe");
        let args = wide(&format!("/select,\"{path}\""));
        let rc = unsafe {
            ShellExecuteW(0, std::ptr::null(), exe.as_ptr(), args.as_ptr(), std::ptr::null(), SW_SHOWNORMAL)
        } as isize;
        if rc <= 32 { *notice = "在檔案總管中顯示失敗".into(); }
    }
    #[cfg(not(windows))]
    {
        let p = Path::new(path);
        let dir = if p.is_dir() { p } else { p.parent().unwrap_or(p) };
        native_open(&dir.to_string_lossy());
        let _ = notice;
    }
}

fn unique_dest(dir: &Path, src: &Path) -> PathBuf {
    let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let target = dir.join(&name);
    if !target.exists() { return target; }
    let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.clone());
    let ext = Path::new(&name).extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for i in 2..10_000 {
        let cand = dir.join(format!("{stem} ({i}){ext}"));
        if !cand.exists() { return cand; }
    }
    dir.join(format!("{stem} ({}){ext}", std::process::id()))
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mut budget = crate::limits::COPY_MAX_ITEMS;
    copy_tree_walk(src, dst, 0, &mut budget)
}

fn copy_tree_walk(src: &Path, dst: &Path, depth: usize, budget: &mut usize) -> std::io::Result<()> {
    if depth >= crate::limits::COPY_MAX_DEPTH {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("copy depth limit exceeded: {}", src.display()),
        ));
    }
    let meta = std::fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    // 頂層連結也不跟：剪貼簿可能帶進 junction，照目標複製等於把外部整棵樹搬過來。
    if ft.is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("已略過連結：{}", src.display()),
        ));
    }
    if ft.is_dir() {
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            *budget = budget.saturating_sub(1);
            if *budget == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("copy item budget exceeded: {}", src.display()),
                ));
            }
            let child = e.path();
            let Ok(cm) = std::fs::symlink_metadata(&child) else { continue };
            if cm.file_type().is_symlink() { continue; }
            copy_tree_walk(&child, &dst.join(e.file_name()), depth + 1, budget)?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() { std::fs::create_dir_all(parent)?; }
        std::fs::copy(src, dst).map(|_| ())
    }
}

fn remove_tree(src: &Path) -> std::io::Result<()> {
    crate::danger::safe_remove(src)
}

/// 貼上前的來源守衛：系統目錄／磁碟機根直接拒；資料夾不能貼進它自己。
fn paste_source_rejected(src: &Path, dir: &Path) -> Option<String> {
    if let Some(reason) = crate::danger::danger_path_rejected(src) {
        return Some(format!("{reason}：{}", src.display()));
    }
    if src.is_dir() && crate::danger::path_contains(src, dir) {
        return Some(format!("目的地位於來源目錄內：{}", src.display()));
    }
    None
}

fn paste_files(dir: &str, notice: &mut String) {
    let dir = Path::new(dir);
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        *notice = "請先進入一個資料夾再貼上".into();
        return;
    }
    if let Some(reason) = crate::danger::danger_path_rejected(dir) {
        *notice = format!("系統目錄不可作為貼上落點（{reason}）");
        return;
    }
    let files = crate::dragout::get_files(0);
    if files.is_empty() { *notice = "剪貼簿沒有檔案".into(); return; }
    let cut = crate::dragout::clipboard_is_cut(0);
    let mut ok = 0usize;
    let mut fail = 0usize;
    for src in files {
        if let Some(reason) = paste_source_rejected(&src, dir) {
            fail += 1;
            continue;
        }
        let dst = unique_dest(dir, &src);
        let result = if cut {
            match std::fs::rename(&src, &dst) {
                Ok(()) => Ok(()),
                Err(_) => copy_tree(&src, &dst).and_then(|_| remove_tree(&src)),
            }
        } else {
            copy_tree(&src, &dst)
        };
        match result { Ok(()) => ok += 1, Err(_) => fail += 1 }
    }
    *notice = if fail == 0 {
        format!("已{} {ok} 項", if cut { "移動" } else { "複製" })
    } else {
        format!("{} {ok} 項，失敗 {fail} 項", if cut { "移動" } else { "複製" })
    };
}

fn rename_path(from: &str, new_name: &str, notice: &mut String) {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.contains(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        *notice = "名稱無效".into();
        return;
    }
    let from = Path::new(from);
    let Some(parent) = from.parent() else { *notice = "無法重新命名此項".into(); return; };
    let to = parent.join(new_name);
    if to.exists() && to != from { *notice = "同名項目已存在".into(); return; }
    match std::fs::rename(from, &to) {
        Ok(()) => *notice = format!("已重新命名為 {new_name}"),
        Err(e) => *notice = format!("重新命名失敗：{e}"),
    }
}

fn new_folder(parent: &str, name: &str, notice: &mut String) {
    let name = name.trim();
    if name.is_empty() || name.contains(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        *notice = "資料夾名稱無效".into();
        return;
    }
    let parent = Path::new(parent);
    if parent.as_os_str().is_empty() { *notice = "請先進入一個資料夾".into(); return; }
    let dir = parent.join(name);
    if dir.exists() { *notice = "同名資料夾已存在".into(); return; }
    match std::fs::create_dir(&dir) {
        Ok(()) => *notice = format!("已建立資料夾 {name}"),
        Err(e) => *notice = format!("建立失敗：{e}"),
    }
}

fn delete_paths(paths: &[String], notice: &mut String) {
    let list: Vec<PathBuf> = paths.iter().filter(|s| {
        let p = Path::new(s);
        p.exists() && p.parent().is_some()
    }).map(PathBuf::from).collect();
    if list.is_empty() { *notice = "沒有可刪除的項目".into(); return; }
    match crate::shellmenu::trash_os(&list) {
        Ok(true) => *notice = format!("已移到資源回收筒 {} 項", list.len()),
        Ok(false) => *notice = "系統回收筒不可用，未刪除任何項目".into(),
        Err(e) => *notice = format!("刪除失敗：{e}"),
    }
}

/// 右鍵選單本身。回傳 true 表示 Esc 已被選單 consumed（主視窗不要跟著關）。
fn draw_ctx_menu(ctx: &egui::Context, browse: &mut PathBrowse, p: &crate::theme::Pal) -> bool {
    if browse.pending.is_some() { return false; }
    let Some(menu) = browse.ctx_menu.clone() else { return false; };
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        browse.ctx_menu = None;
        return true;
    }
    let mut action: Option<CtxAction> = None;
    let screen = ctx.screen_rect();
    let at = egui::Pos2::new(
        menu.at.x.min(screen.max.x - 190.0).max(screen.min.x + 4.0),
        menu.at.y.min(screen.max.y - 300.0).max(screen.min.y + 4.0),
    );
    let frame = egui::Frame::none()
        .fill(crate::theme::popup_fill(p.panel))
        .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
        .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin::symmetric(6.0, 5.0))
        .shadow(crate::theme::pulse_frame_shadow());
    let item = |ui: &mut egui::Ui, label: &str, enabled: bool| -> bool {
        ui.add_enabled(enabled, egui::Button::new(label).frame(false)).clicked()
    };
    let resp = egui::Window::new("pb_ctx_menu")
        .id(egui::Id::new("pb_ctx_menu"))
        .order(egui::Order::Tooltip)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .movable(false)
        .fixed_pos(at)
        .min_size(egui::Vec2::new(176.0, 120.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_min_width(176.0);
            ui.spacing_mut().button_padding = egui::vec2(6.0, 3.0);
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 1.0);
            match browse.kind {
                PathBrowseKind::Path if menu.key.is_some() => {
                    // ZSDesk QuickMenu：打開 / 剪切 / 複製 / 複製路徑 / 重命名 / 刪除 / 屬性。
                    if item(ui, "打開", true) { action = Some(CtxAction::Open); }
                    ui.separator();
                    if item(ui, "剪切\tCtrl+X", true) { action = Some(CtxAction::Cut); }
                    if item(ui, "複製\tCtrl+C", true) { action = Some(CtxAction::Copy); }
                    if item(ui, "複製路徑", true) { action = Some(CtxAction::CopyPath); }
                    if item(ui, "重命名\tF2", true) { action = Some(CtxAction::Rename); }
                    if item(ui, "刪除\tDel", true) { action = Some(CtxAction::Delete); }
                    ui.separator();
                    if item(ui, "屬性\tAlt+Enter", true) { action = Some(CtxAction::Properties); }
                    if item(ui, "在檔案總管中顯示", true) { action = Some(CtxAction::Reveal); }
                }
                PathBrowseKind::Path => {
                    let cur = browse.dirs.get(menu.col).cloned().unwrap_or_default();
                    let has_clip = crate::dragout::has_files(0);
                    if item(ui, "粘貼\tCtrl+V", has_clip && menu.col > 0) { action = Some(CtxAction::Paste); }
                    if item(ui, "新建資料夾\tCtrl+Shift+N", !cur.is_empty() && menu.col > 0) { action = Some(CtxAction::NewFolder); }
                    ui.separator();
                    if item(ui, "複製目前資料夾路徑", !cur.is_empty()) { action = Some(CtxAction::CopyCurrent); }
                    if item(ui, "刷新\tF5", true) { action = Some(CtxAction::Refresh); }
                }
                PathBrowseKind::Keyword if menu.key.is_some() => {
                    if item(ui, "加入關鍵字磚", true) { action = Some(CtxAction::KwAdd); }
                    if item(ui, "複製關鍵字", true) { action = Some(CtxAction::KwCopy); }
                    if item(ui, "複製完整路徑", true) { action = Some(CtxAction::KwCopyPath); }
                    if menu.has_child && item(ui, "展開子級", true) { action = Some(CtxAction::Open); }
                }
                PathBrowseKind::Keyword => {
                    if item(ui, "刷新\tF5", true) { action = Some(CtxAction::Refresh); }
                }
            }
        });
    // 選單是持久態：不能在這裡無條件清，否則只畫一幀就消失＝「右鍵彈一次就沒了」。
    // 關閉點：Esc（函式開頭）、選到命令（下方 had_action）、點外面（下方 resp）。
    let had_action = action.is_some();
    if let Some(r) = resp {
        let pos = ctx.pointer_latest_pos();
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            && pos.map_or(false, |q| !r.response.rect.contains(q))
        {
            browse.ctx_menu = None;
        }
    }

    let key = menu.key.clone().unwrap_or_default();
    let mut drag_out = false;
    match action {
        Some(CtxAction::Open) => {
            if (browse.kind == PathBrowseKind::Keyword && menu.has_child)
                || (browse.kind == PathBrowseKind::Path && menu.has_child)
            {
                // 末欄也能繼續下鑽：drill_into 會在必要時把整條鏈左移。
                drill_into(browse, menu.col, &key);
                browse.notice = format!("已展開 {}", trunc(&key, 32));
            } else {
                native_open(&key);
                browse.notice = format!("已打開 {}", trunc(&key, 32));
            }
        }
        Some(CtxAction::Cut) | Some(CtxAction::Copy) => {
            let cut = action.as_ref().map_or(false, |a| matches!(a, CtxAction::Cut));
            let paths: Vec<PathBuf> = clipboard_paths(browse, menu.col, &key);
            let n = paths.len();
            if crate::dragout::put_files(0, &paths, cut) {
                browse.notice = format!("已{} {} 項到剪貼簿", if cut { "剪切" } else { "複製" }, n);
            } else {
                browse.notice = "寫入剪貼簿失敗".into();
            }
        }
        Some(CtxAction::CopyPath) => set_text_clipboard(&key, &mut browse.notice),
        Some(CtxAction::Rename) => {
            let name = Path::new(&key).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            browse.pending = Some(BrowsePending::Rename { from: key.clone(), text: name });
        }
        Some(CtxAction::Delete) => {
            browse.pending = Some(BrowsePending::ConfirmDelete { paths: vec![key.clone()] });
        }
        Some(CtxAction::Properties) => {
            if !crate::shellmenu::show_properties(Path::new(&key)) {
                browse.notice = "無法開啟內容視窗".into();
            }
        }
        Some(CtxAction::Reveal) => native_reveal(&key, &mut browse.notice),
        Some(CtxAction::Paste) => {
            let cur = browse.dirs.get(menu.col).cloned().unwrap_or_default();
            paste_files(&cur, &mut browse.notice);
        }
        Some(CtxAction::NewFolder) => {
            browse.pending = Some(BrowsePending::NewFolder {
                parent: browse.dirs.get(menu.col).cloned().unwrap_or_default(),
                text: "新建資料夾".into(),
            });
        }
        Some(CtxAction::Refresh) => browse.notice = "已刷新".into(),
        Some(CtxAction::CopyCurrent) => {
            let cur = browse.dirs.get(menu.col).cloned().unwrap_or_default();
            set_text_clipboard(&cur, &mut browse.notice);
        }
        Some(CtxAction::KwAdd) => {
            browse.drag.keywords = vec![key.clone()];
            browse.kw_action = true;
            drag_out = true;
        }
        Some(CtxAction::KwCopy) => {
            let leaf = key.rsplit('/').next().unwrap_or(&key).to_string();
            set_text_clipboard(&leaf, &mut browse.notice);
        }
        Some(CtxAction::KwCopyPath) => set_text_clipboard(&key, &mut browse.notice),
        None => {}
    }
    if had_action { browse.ctx_menu = None; }
    let _ = drag_out; // 外部只認 browse.drag，show() 末尾統一回傳。
    false
}

/// 改名／新建資料夾／刪除確認。回傳 true 表示 Esc 已被 consumed。
fn draw_pending(ctx: &egui::Context, browse: &mut PathBrowse, p: &crate::theme::Pal) -> bool {
    let Some(pending) = browse.pending.clone() else { return false; };
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        browse.pending = None;
        return true;
    }
    let screen = ctx.screen_rect();
    let mut done: Option<(BrowsePending, bool)> = None;
    let mut text = match &pending {
        BrowsePending::Rename { text, .. } | BrowsePending::NewFolder { text, .. } => text.clone(),
        BrowsePending::ConfirmDelete { .. } => String::new(),
    };
    let title = match &pending {
        BrowsePending::Rename { .. } => "重新命名",
        BrowsePending::NewFolder { .. } => "新建資料夾",
        BrowsePending::ConfirmDelete { .. } => "移到資源回收筒",
    };
    let frame = egui::Frame::none()
        .fill(crate::theme::popup_fill(p.panel))
        .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
        .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .shadow(crate::theme::pulse_frame_shadow());
    let resp = egui::Window::new(title)
        .id(egui::Id::new("pb_pending"))
        .order(egui::Order::Tooltip)
        .title_bar(true)
        .resizable(false)
        .collapsible(false)
        .movable(false)
        .fixed_pos(egui::Pos2::new(
            screen.min.x + (screen.width() - 380.0) * 0.5,
            screen.min.y + (screen.height() - 150.0) * 0.5,
        ))
        .default_size(egui::Vec2::new(380.0, 150.0))
        .min_size(egui::Vec2::new(340.0, 120.0))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(350.0);
            match &pending {
                BrowsePending::ConfirmDelete { paths } => {
                    ui.label(egui::RichText::new("確定把下列項目移到資源回收筒？").color(p.text).size(12.0));
                    ui.add_space(4.0);
                    for s in paths.iter().take(6) {
                        ui.label(egui::RichText::new(trunc(s, 48)).color(p.weak).size(10.5));
                    }
                    if paths.len() > 6 { ui.label(egui::RichText::new(format!("… 共 {} 項", paths.len())).color(p.weak).size(10.5)); }
                }
                _ => {
                    let edit_id = egui::Id::new("pb_pending_text");
                    ctx.request_repaint();
                    ui.ctx().memory_mut(|m| m.request_focus(edit_id));
                    let r = ui.add(egui::TextEdit::singleline(&mut text).id(edit_id).desired_width(330.0));
                    // 文字是局部變數，每幀從 pending 重建；不寫回就像打字被吃掉。
                    if r.changed() {
                        if let Some(p) = browse.pending.as_mut() {
                            match p {
                                BrowsePending::Rename { text: t, .. }
                                | BrowsePending::NewFolder { text: t, .. } => *t = text.clone(),
                                BrowsePending::ConfirmDelete { .. } => {}
                            }
                        }
                    }
                    // Enter 當幀就提交；不必等 TextEdit 失焦（失焦判定在 egui 0.29 很難踩到）。
                    let enter = r.has_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter || (r.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter))) {
                        done = Some((pending.clone(), true));
                    }
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("取消").clicked() { done = Some((pending.clone(), false)); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("確定").clicked() { done = Some((pending.clone(), true)); }
                });
            });
        });
    // 對話框是持久態：不能在這裡無條件清，否則只畫一幀就消失。
    // 關閉點：Esc（函式開頭）、確定／取消（done）、點外面（resp）。
    if let Some(r) = resp {
        let pos = ctx.pointer_latest_pos();
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            && pos.map_or(false, |q| !r.response.rect.contains(q))
        {
            browse.pending = None;
        }
    }
    if let Some((pending, ok)) = done {
        browse.pending = None;
        if ok {
            match pending {
                BrowsePending::Rename { from, .. } => rename_path(&from, &text, &mut browse.notice),
                BrowsePending::NewFolder { parent, .. } => new_folder(&parent, &text, &mut browse.notice),
                BrowsePending::ConfirmDelete { paths } => delete_paths(&paths, &mut browse.notice),
            }
        }
    }
    false
}

/// 懸停預覽：唯讀取內容，絶不寫檔、不改路徑引用。
/// 資料夾列直接子項，檔案取文字首幾行；二進位／讀取失敗給降級提示。
fn peek_lines(path: &str) -> Vec<String> {
    let p = Path::new(path);
    if p.is_dir() {
        let mut names: Vec<String> = match std::fs::read_dir(p) {
            Ok(rd) => rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .take(12).collect(),
            Err(_) => return vec!["（無法讀取此資料夾）".into()],
        };
        names.sort();
        if names.is_empty() { return vec!["（空資料夾）".into()]; }
        if names.len() > 10 { names.truncate(10); names.push("…".into()); }
        return names;
    }
    if !p.is_file() { return vec!["（journey 無此路徑）".replace("journey ", "")]; }
    let data = match std::fs::read(p) {
        Ok(d) => d,
        Err(_) => return vec![format!("（無法讀取：{}）", p.file_name()
            .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())],
    };
    // 二進位（含 NUL）不當文字讀，避免亂碼污染預覽。
    if data.contains(&0) {
        return vec![format!("（二進位檔案 · {} 位元組）", data.len())];
    }
    let text = String::from_utf8_lossy(&data);
    let lines: Vec<String> = text.lines().take(9)
        .map(|s| crate::docbook::nav_trunc(s, 46)).collect();
    if lines.is_empty() { vec!["（空檔案）".into()] } else { lines }
}

/// 懸停預覽浮層：350ms 後才出，空白鍵輕按釘住；視窗內浮層不搶焦點。
fn draw_peek_layer(ctx: &egui::Context, browse: &mut PathBrowse, p: &crate::theme::Pal) {
    let now = ctx.input(|i| i.time);
    // 計時：懸停換行就重置；釘住後不隨移開收起。
    let hover_key = browse.hover_row.as_ref().map(|(_, k, _)| k.clone());
    if !matches!(&browse.peek, Some((k, true)) if Some(k) == hover_key.as_ref()) {
        match &hover_key {
            Some(k) => {
                let changed = browse.hover_since.as_ref().map_or(true, |(pk, _)| pk != k);
                if changed { browse.hover_since = Some((k.clone(), now)); }
            }
            None => browse.hover_since = None,
        }
    }
    // 空白鍵輕按：Arke 式 Quick Look——懸停優先，沒懸停就用作用欄選中項。
    // 已釘住時再按＝解除；有輸入框或瞬跳進行時讓位。
    if !ctx.wants_keyboard_input() && browse.jump_phase == 0
        && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
        if browse.peek.as_ref().map_or(false, |(_, pin)| *pin) {
            browse.peek = None;
            browse.peek_cache = None;
            browse.hover_since = None;
        } else {
            let picked = browse.hover_row.as_ref().map(|(_, k, _)| k.clone())
                .or_else(|| {
                    let ci = browse.focus_col.min(browse.col.len().saturating_sub(1));
                    browse.col.get(ci).map(|c| c.sel.clone()).filter(|s| !s.is_empty())
                });
            if let Some(k) = picked { browse.peek = Some((k, true)); }
        }
    }
    let ready = hover_key.as_ref().and_then(|k| browse.hover_since.as_ref()
        .filter(|(pk, t)| pk == k && now - t >= 0.35).map(|_| k.clone()));
    let shown = if let Some((k, true)) = &browse.peek { Some(k.clone()) } else { ready };
    let Some(key) = shown else { return; };
    // 內容快取：同一路徑不重複讀檔。
    if browse.peek_cache.as_ref().map_or(true, |(k, _)| k != &key) {
        browse.peek_cache = Some((key.clone(), peek_lines(&key)));
    }
    let lines = browse.peek_cache.as_ref().map(|(_, v)| v.clone()).unwrap_or_default();
    let anchor = browse.hover_row.as_ref()
        .filter(|(_, k, _)| k == &key).map(|(_, _, r)| r.max)
        .unwrap_or_else(|| ctx.input(|i| i.pointer.hover_pos().unwrap_or(ctx.screen_rect().center())));
    let width = 320.0_f32;
    let height = (24.0 + lines.len() as f32 * 17.0).min(260.0);
    let scr = ctx.screen_rect();
    let x = anchor.x.min(scr.max.x - width - 8.0).max(scr.min.x + 8.0);
    let y = if anchor.y + height + 8.0 <= scr.max.y { anchor.y + 6.0 }
            else { (anchor.y - height - 6.0).max(scr.min.y + 8.0) };
    let rect = egui::Rect::from_min_size(egui::Pos2::new(x, y), egui::vec2(width, height));
    egui::Area::new(egui::Id::new("pb_peek_layer"))
        .order(egui::Order::Tooltip)
        .fixed_pos(rect.min)
        .interactable(false)
        .show(ctx, |ui| {
            ui.painter().rect_filled(rect, 6.0, crate::theme::popup_fill(p.panel));
            ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0, crate::theme::frame_line(p)));
            let name = Path::new(&key).file_name()
                .map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| key.clone());
            ui.allocate_ui_at_rect(rect.shrink(8.0), |ui| {
                ui.label(egui::RichText::new(crate::docbook::nav_trunc(&name, 34))
                    .size(11.0).color(p.accent).strong());
                ui.separator();
                egui::ScrollArea::vertical().max_height(height - 54.0).show(ui, |ui| {
                    for l in &lines { ui.label(egui::RichText::new(l).size(10.5).color(p.text)); }
                });
            });
        });
}

/// 兩字符瞬跳：Ctrl+K 起跳 → 首字 → 末字 → 按候選字母定位；Enter/Backspace 遍歷。
fn draw_jump_layer(ctx: &egui::Context, browse: &mut PathBrowse, p: &crate::theme::Pal) {
    use crate::docbook::{nav_label_plan, nav_label_resolve_conflicts, nav_label_preview_marks, nav_traverse_step, NavLabelHit};
    let active = browse.jump_phase > 0;
    // Ctrl+K 起跳（沒有選單／對話框、沒在打字時）。
    if !ctx.wants_keyboard_input() && browse.ctx_menu.is_none() && browse.pending.is_none()
        && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
        browse.jump_phase = 1;
        browse.jump_ch1 = '\0';
        browse.jump_ch2 = '\0';
        browse.jump_marks.clear();
        browse.jump_idx = 0;
    }
    if !active { return; }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        browse.jump_phase = 0;
        browse.jump_marks.clear();
        return;
    }
    // 本幀可見行轉成 hits。首字要真的拿來過濾：之前 jump_ch1 存了卻沒用，
    // 輸入首字後候選仍是全部行，等於「兩字符瞬跳」只剩末字一層。
    let hits: Vec<NavLabelHit> = browse.jump_rows.iter()
        .filter(|(_, _, c1, _, _)| browse.jump_ch1 == '\0' || *c1 == browse.jump_ch1)
        .map(|(_, k, c1, c2, _)| {
            NavLabelHit { key: k.clone(), ch1: *c1, ch2: *c2, rank: 0 }
        }).collect();

    if browse.jump_phase == 1 {
        // 第一鍵：預覽所有候選首字母。
        browse.jump_marks = nav_label_preview_marks(&hits, crate::docbook::NAV_LABELS);
        let mut ch: Option<char> = None;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Text(t) = e {
                    if let Some(c) = t.chars().next() {
                        if c.is_ascii_alphanumeric() {
                            ch = Some(c.to_ascii_lowercase());
                            break;
                        }
                    }
                }
            }
        });
        if let Some(c) = ch {
            browse.jump_ch1 = c;
            browse.jump_phase = 2;
        }
    } else {
        // 第二鍵：過濾末字，得候選標籤。
        let plan = nav_label_plan(&hits, browse.jump_ch2, crate::docbook::NAV_LABELS,
            crate::docbook::NAV_LABEL_SAFE, true);
        browse.jump_marks = plan.marks;
        let mut second: Option<char> = None;
        let mut picked: Option<usize> = None;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Text(t) = e {
                    if let Some(c) = t.chars().next() {
                        if c.is_ascii_alphanumeric() {
                            let c = c.to_ascii_lowercase();
                            if browse.jump_ch2 == '\0' { second = Some(c); }
                            else if picked.is_none() {
                                picked = browse.jump_marks.iter().position(|m| m.label == c);
                            }
                            break;
                        }
                    }
                }
            }
            if picked.is_none() && i.key_pressed(egui::Key::Enter) {
                picked = Some(browse.jump_idx.min(browse.jump_marks.len().saturating_sub(1)));
            }
            if picked.is_none() && i.key_pressed(egui::Key::Backspace) && !browse.jump_marks.is_empty() {
                browse.jump_idx = nav_traverse_step(browse.jump_idx, -1, browse.jump_marks.len());
                picked = Some(browse.jump_idx);
            }
        });
        if let Some(c) = second {
            browse.jump_ch2 = c;
            browse.jump_phase = 3;
            // 重算這一批（末字已定）。
            let plan = nav_label_plan(&hits, c, crate::docbook::NAV_LABELS,
                crate::docbook::NAV_LABEL_SAFE, true);
            browse.jump_marks = plan.marks;
            // 只有一個候選直接跳。
            if browse.jump_marks.len() == 1 { picked = Some(0); }
        }
        if let Some(idx) = picked {
            if idx < browse.jump_marks.len() {
                let key = browse.jump_marks[idx].key.clone();
                // jump_rows 現在帶欄號；不能再拿「行在所有欄的序號」當欄號，
                // 那會讓跳到的选中項落在錯誤的欄。
                if let Some((ci, _, _, _, _)) = browse.jump_rows.iter()
                    .find(|(_, k, _, _, _)| k == &key) {
                    browse.focus_col = (*ci).min(browse.ncols().saturating_sub(1));
                    if let Some(c) = browse.col.get_mut(browse.focus_col) { c.sel = key; }
                }
                browse.jump_phase = 0;
                browse.jump_marks.clear();
            }
        }
    }

    // 標籤只畫可見行右上角，純提示不擋滑鼠。
    let rects: Vec<(String, egui::Rect, egui::Rect)> = browse.jump_rows.iter()
        .map(|(_, k, _, _, r)| (k.clone(), egui::Rect::from_min_size(
            egui::Pos2::new(r.max.x - 15.0, r.min.y), egui::vec2(14.0, 14.0)), *r))
        .collect();
    nav_label_resolve_conflicts(&mut browse.jump_marks, &rects);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("pb_jump")));
    for (_, key, _, _, r) in &browse.jump_rows {
        if let Some(m) = browse.jump_marks.iter().find(|m| &m.key == key) {
            if m.concealed { continue; }
            let chip = egui::Rect::from_min_size(
                egui::Pos2::new(r.max.x - 15.0, r.min.y), egui::vec2(14.0, 14.0));
            painter.rect_filled(chip, 3.0, crate::theme::popup_fill(p.panel));
            let lab = if m.label == '\0' { "•".to_string() } else { m.label.to_string() };
            painter.text(chip.center(), egui::Align2::CENTER_CENTER, lab,
                egui::FontId::proportional(10.0), p.accent);
        }
    }
}

/// 繪製瀏覽器。由各模式的 overlay 調度鏈呼叫。
/// `tagtree` 只在關鍵字模式用，其它模式傳空切片。
/// 回傳本幀是否有拖出（外部讀 browse.drag 後消費）。
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &egui::Context,
    browse: &mut PathBrowse,
    p: &crate::theme::Pal,
    drive_list: &[PathBuf],
    tagtree: &[crate::app::TagNode],
) -> bool {
    if !browse.open { return false; }
    browse.ensure_cols();
    browse.drop_dirs.clear();
    // 懸停／瞬跳只記錄本幀可見行，每幀重算，不留上一幀的舊矩形。
    browse.hover_row = None;
    browse.jump_rows.clear();
    // 所有多欄實例共用這份常用目錄：根欄先列常用資料夾，再列磁碟機。
    let common = common_dirs();
    let label_for = |kind: PathBrowseKind, key: &str| -> String {
        if kind == PathBrowseKind::Path {
            if let Some((_, label)) = common.iter().find(|(p, _)| p == key) {
                return label.clone();
            }
        }
        row_label(kind, key)
    };
    let screen = ctx.screen_rect();
    let w = (720.0_f32).min(screen.width() - 40.0).max(520.0);
    let h = (440.0_f32).min(screen.height() - 60.0).max(320.0);
    let pos = egui::Pos2::new((screen.width() - w) * 0.5, (screen.height() - h) * 0.5);

    let mut close = false;
    let mut toggle_cols = false;
    let mut drag_out: Option<BrowseDrag> = None;
    // 拖曳中的來源欄／來源項：來源行本身不當落點，避免拖到自己身上原地落地。
    let drag_src = browse.dragging.as_ref().map(|(c, _)| *c);
    let drag_keys = browse.dragging.clone().map(|(_, k)| k).unwrap_or_default();
    let drop_ptr = ctx.pointer_latest_pos();
    // 內部拖出或從外部（收藏帶／主葉／分裝箱）按住拖進來，都算拖曳中。
    let drag_active = browse.is_dragging() || ctx.input(|i| i.pointer.primary_down());

    let frame = egui::Frame::none()
        .fill(crate::theme::popup_fill(p.panel))
        .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
        .stroke(egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .shadow(crate::theme::pulse_frame_shadow());

    let resp = egui::Window::new(title(browse.kind))
        .id(egui::Id::new("path_browse_win"))
        .order(egui::Order::Tooltip)
        .title_bar(true)
        .resizable(false)
        .collapsible(false)
        .movable(true)
        .frame(frame)
        .default_size(egui::Vec2::new(w, h))
        .min_size(egui::Vec2::new(w, h))
        .fixed_pos(pos)
        .constrain_to(screen.shrink(6.0))
        .show(ctx, |ui| {
            ui.set_width(w - 24.0);
            // 頂部工具列：欄數切換 + 層級面包屑 + 關閉。
            ui.horizontal(|ui| {
                let lab = if browse.cols4 { "四欄" } else { "三欄" };
                if ui.button(lab).on_hover_text("切換三欄／四欄").clicked() { toggle_cols = true; }
                ui.separator();
                ui.label(egui::RichText::new(
                    browse.dirs.iter().filter(|d| !d.is_empty())
                        .map(|d| Path::new(d).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| d.clone()))
                        .collect::<Vec<_>>().join(" › "))
                    .size(10.5).color(p.weak));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✕").clicked() { close = true; }
                });
            });
            ui.add_space(4.0);

            let ncols = browse.ncols();
            let gap = 8.0_f32;
            let colw = (w - 24.0 - gap * (ncols as f32 - 1.0)) / ncols as f32;
            let search_h = 24.0_f32;
            let body_h = h - 78.0 - search_h;

            // 先算每一欄的資料來源（不可變借用），再一次畫，避免借用衝突。
            let mut rows: Vec<Vec<(String, bool)>> = Vec::new();
            match browse.kind {
                PathBrowseKind::Path => {
                    for i in 0..ncols {
                        let dir = browse.dirs.get(i).cloned().unwrap_or_default();
                        let r = if dir.is_empty() {
                            if i == 0 {
                                let mut root = common.iter().map(|(k, _)| (k.clone(), true)).collect::<Vec<_>>();
                                root.extend(drive_rows(drive_list));
                                root
                            } else { Vec::new() }
                        } else { list_dir(Path::new(&dir)) };
                        rows.push(r);
                    }
                }
                PathBrowseKind::Keyword => {
                    for i in 0..ncols {
                        let parent = if i == 0 { String::new() } else { browse.col.get(i - 1).map(|c| c.sel.clone()).unwrap_or_default() };
                        rows.push(keyword_rows(tagtree, &parent));
                    }
                }
            }
            // 根欄搜尋：只篩「顯示」，不改資料源、不寫 cfg、不改 nav_mode／落點。
            // Everything 風格語法（ext:/type:/folder:/file:＋順序模糊），純字串判斷。
            let query = parse_search(&browse.search);
            if !query.terms.is_empty() || query.ext.is_some() || query.kind.is_some()
                || query.folder.is_some() || query.file.is_some() {
                for row in &mut rows {
                    row.retain(|(key, has_child)| {
                        search_query_match(&query, key, *has_child, &label_for(browse.kind, key))
                            || key.to_lowercase().contains(&browse.search.trim().to_lowercase())
                    });
                }
            }
            // 文件模式漏斗：在搜尋之上再篩顯示；只看 local rows，不碰 dirs／cfg 資料源。
            if browse.file_mode && browse.lens_active && browse.kind == PathBrowseKind::Path {
                for row in &mut rows {
                    row.retain(|(key, has_child)| lens_match(&browse.lens, key, *has_child));
                }
            }
            // 斑馬線：和色表低彩度中性灰系，按瀏覽器種類穩定隨機；淡鋪底不碰字色。
            let zebra_rgb = crate::wairo::neutral_browse_color(match browse.kind {
                PathBrowseKind::Path => "pb_path_zebra",
                PathBrowseKind::Keyword => "pb_kw_zebra",
            });
            let zebra = egui::Color32::from_rgba_unmultiplied(zebra_rgb[0], zebra_rgb[1], zebra_rgb[2], 30);

            // 彈簧資料夾用本幀指標命中的資料夾行；先收集，畫完再下鑽，避免改到正在迭代的列。
            let mut spring_key: Option<(usize, String)> = None;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, 0.0);
                for i in 0..ncols {
                    ui.vertical(|ui| {
                        ui.set_width(colw);
                        let head = match browse.kind {
                            PathBrowseKind::Path => if i == 0 { "常用位置" } else { "資料夾內容" },
                            PathBrowseKind::Keyword => if i == 0 { "頂層關鍵字" } else { " subordinate" },
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(head).size(10.5).strong().color(p.accent));
                            if browse.file_mode {
                                let mark = if browse.lens_active { "▼" } else { "▽" };
                                if ui.button(mark).on_hover_text("欄內漏斗：名稱／類型／大小／日期").clicked() {
                                    browse.lens_name = browse.lens.name.clone();
                                    browse.lens_anchor = ctx.pointer_latest_pos().unwrap_or_else(|| screen.center());
                                    browse.lens_open = true;
                                }
                            }
                        });
                        // 搜尋欄放在根欄（磁碟機／頂層關鍵字）而非頂部工具列：
                        // 根欄項目少，剛好吃掉空白；其餘欄留同高空白，保持列頭對齊。
                        let (search_rect, _) = ui.allocate_exact_size(egui::vec2(colw, search_h), egui::Sense::hover());
                        if i == 0 {
                            ui.put(search_rect, egui::TextEdit::singleline(&mut browse.search)
                                .hint_text("搜尋所有欄…")
                                .font(egui::FontId::proportional(11.5)));
                        }
                        let (rect, bg_resp) = ui.allocate_exact_size(egui::vec2(colw, body_h), egui::Sense::click());
                        // 整欄是兜底落點：拖到欄空白＝移動到該欄目前目錄。
                        // 從本欄拖出的東西放回本欄空白視為取消，不登記落點。
                        if browse.kind == PathBrowseKind::Path && drag_src != Some(i) {
                            let dir = browse.dirs.get(i).cloned().unwrap_or_default();
                            if !dir.is_empty() {
                                browse.drop_dirs.push((PathBuf::from(&dir), rect));
                            }
                        }
                        let painter = ui.painter().with_clip_rect(rect);
                        painter.rect_filled(rect, 6.0, p.card);
                        painter.rect_stroke(rect, 6.0, egui::Stroke::new(1.0_f32, crate::theme::frame_line(p)));

                        let row_h = 24.0_f32;
                        let view_rows = (body_h / row_h).floor() as usize;
                        let max_scroll = ((rows[i].len().saturating_sub(view_rows)) as f32 * row_h).max(0.0);
                        let scroll = browse.col[i].scroll.clamp(0.0, max_scroll);
                        browse.col[i].scroll = scroll;
                        let sel = browse.col[i].sel.clone();
                        let multi_mod = ctx.input(|x| x.modifiers.ctrl || x.modifiers.shift);

                        // 滾輪
                        let hover = ui.ctx().input(|x| x.pointer.hover_pos()).map(|q| rect.contains(q)).unwrap_or(false);
                        if hover {
                            let dy = ui.ctx().input(|x| x.raw_scroll_delta.y);
                            if dy.abs() > 0.0 {
                                browse.col[i].scroll = (scroll - dy * 0.7).clamp(0.0, max_scroll);
                            }
                            // 拖到欄上下緣自動捲動：長目錄不用先放開去滾輪。
                            let held_moved = ctx.input(|x| x.pointer.press_origin())
                                .and_then(|o| ctx.pointer_latest_pos().map(|q| (q - o).length() > 6.0))
                                .unwrap_or(false);
                            if browse.is_dragging() || held_moved {
                                if let Some(q) = ctx.pointer_latest_pos() {
                                    let edge = 32.0_f32;
                                    let step = 12.0_f32;
                                    if q.y < rect.min.y + edge {
                                        browse.col[i].scroll = (browse.col[i].scroll - step).max(0.0);
                                    } else if q.y > rect.max.y - edge {
                                        browse.col[i].scroll = (browse.col[i].scroll + step).min(max_scroll);
                                    }
                                }
                            }
                        }

                        // 欄空白處右鍵：命令列只作用於「目前這一欄」，不碰其他欄。
                        // 若指標壓在某一行上，交給下面的項目右鍵處理，不重複彈空白選單。
                        let over_row = ctx.pointer_latest_pos().map(|q| {
                            if !rect.contains(q) { return false; }
                            let idx = ((q.y - rect.min.y - 4.0 + scroll) / row_h).floor();
                            idx >= 0.0 && (idx as usize) < rows[i].len()
                        }).unwrap_or(false);
                        if bg_resp.secondary_clicked() && !over_row {
                            browse.focus_col = i;
                            browse.col[i].sel.clear();
                            browse.col[i].sel_multi.clear();
                            browse.ctx_menu = Some(CtxMenu {
                                at: ctx.pointer_latest_pos().unwrap_or(rect.center()),
                                col: i,
                                key: None,
                                has_child: false,
                            });
                        }

                        for (k, (key, has_child)) in rows[i].iter().enumerate() {
                            let y = rect.min.y + 4.0 + k as f32 * row_h - scroll;
                            if y + row_h < rect.min.y || y > rect.max.y { continue; }
                            let r = egui::Rect::from_min_size(egui::Pos2::new(rect.min.x + 4.0, y), egui::vec2(colw - 8.0, row_h - 2.0));
                            let id = egui::Id::new(("pb", i, key));
                            let resp = ui.interact(r, id, egui::Sense::click_and_drag());
                            let on = sel == *key || browse.col[i].sel_multi.iter().any(|x| x == key);
                            // 拖曳中命中的資料夾行＝精確落點；來源行自己不算落點。
                            let source_row = drag_keys.iter().any(|x| x == key);
                            let drop_hit = browse.kind == PathBrowseKind::Path
                                && *has_child && drag_active && !source_row
                                && drop_ptr.map_or(false, |q| r.contains(q));
                            if drop_hit {
                                browse.drop_dirs.push((PathBuf::from(key), r));
                                spring_key = Some((i, key.clone()));
                            }
                            if k % 2 == 1 {
                                painter.rect_filled(r, 4.0, zebra);
                            }
                            if drop_hit {
                                painter.rect_filled(r, 4.0, p.accent_soft);
                                painter.rect_stroke(r, 4.0, egui::Stroke::new(2.0_f32, p.accent));
                            } else if on {
                                painter.rect_filled(r, 4.0, p.accent_soft);
                            } else if resp.hovered() {
                                painter.rect_filled(r, 4.0, p.hover);
                            }
                            let label = label_for(browse.kind, key);
                            let prefix = if *has_child { "▸ " } else { "  " };
                            painter.text(r.min + egui::vec2(6.0, 2.0), egui::Align2::LEFT_TOP,
                                trunc(&format!("{}{}", prefix, label), (colw / 7.0) as usize),
                                egui::FontId::proportional(11.5),
                                if on || drop_hit { p.accent } else { p.text });

                            // 懸停預覽＋兩字符瞬跳：只記本幀可見行，純運行期不碰磁碟。
                            if resp.hovered() && !drag_active {
                                browse.hover_row = Some((i, key.clone(), r));
                            }
                            if browse.jump_phase > 0 {
                                if let Some((c1, c2)) = crate::docbook::nav_label_chars(&label) {
                                    browse.jump_rows.push((i, key.clone(), c1, c2, r));
                                }
                            }
                            if drop_hit {
                                let springing = browse.spring.as_ref().map(|(k, _, _)| k == key).unwrap_or(false);
                                painter.text(r.max - egui::vec2(7.0, r.height() * 0.5),
                                    egui::Align2::RIGHT_CENTER, if springing { "放入 ▸" } else { "放入" },
                                    egui::FontId::proportional(10.0), p.accent);
                            }

                            if resp.clicked() {
                                browse.focus_col = i;
                                if multi_mod && !browse.nav_mode {
                                    let m = &mut browse.col[i].sel_multi;
                                    if let Some(pos) = m.iter().position(|x| x == key) { m.remove(pos); }
                                    else { m.push(key.clone()); }
                                    browse.col[i].sel = m.last().cloned().unwrap_or_default();
                                } else {
                                    browse.col[i].sel_multi.clear();
                                    browse.col[i].sel = key.clone();
                                }
                                if browse.nav_mode {
                                    // 地址欄導航：點哪一項就跳到那一項（資料夾進去、檔案開其所在資料夾）。
                                    browse.nav_target = Some(key.clone());
                                    close = true;
                                } else if *has_child {
                                    // 逐級下鑽：末欄再點就整條鏈左移，深目錄可一直點下去。
                                    drill_into(browse, i, key);
                                }
                            }
                            // 右鍵：先選中該項，再彈 ZSDesk 式常用命令選單。
                            if resp.secondary_clicked() && browse.dragging.is_none() {
                                browse.focus_col = i;
                                browse.col[i].sel = key.clone();
                                browse.ctx_menu = Some(CtxMenu {
                                    at: ctx.pointer_latest_pos().unwrap_or(r.center()),
                                    col: i,
                                    key: Some(key.clone()),
                                    has_child: *has_child,
                                });
                            }
                            // 拖出：只記資料，不落地。若被拖項在多選裡，一次帶走整組；
                            // 否則只帶被拖的那一項（不是最後選中那項）。
                            // 右鍵按住拖：egui 的 drag 只認左鍵，這裡自行按 button 狀態補上。
                            let right_drag = {
                                let down = ctx.input(|x| x.pointer.button_down(egui::PointerButton::Secondary));
                                let origin = ctx.input(|x| x.pointer.press_origin());
                                down && origin.map_or(false, |o| r.contains(o)
                                    && drop_ptr.map_or(false, |q| (q - o).length() > 6.0))
                            };
                            if resp.drag_started() || (right_drag && browse.dragging.is_none()) {
                                let m = &browse.col[i].sel_multi;
                                let keys = if m.contains(key) && m.len() > 1 {
                                    m.clone()
                                } else {
                                    vec![key.clone()]
                                };
                                browse.dragging = Some((i, keys));
                                browse.drag_ask = right_drag || ctx.input(|x| x.modifiers.alt);
                                browse.spring = None;
                            }
                        }
                    });
                }
            });
            // 彈簧資料夾：停在同一資料夾行 0.5 秒就下鑽一層，接力找更深的落點；
            // 與「放入」高亮互補——高亮說落地點，彈簧只負責展開導航。
            let now = ctx.input(|x| x.time);
            let mut spring_fire: Option<(usize, String)> = None;
            match spring_key {
                Some((col, key)) => {
                    let changed = browse.spring.as_ref().map(|(k, _, _)| k != &key).unwrap_or(true);
                    if changed {
                        browse.spring = Some((key, now, false));
                        ctx.request_repaint();
                    } else if let Some((_, since, fired)) = browse.spring.as_mut() {
                        if !*fired && now - *since >= 0.5 {
                            *fired = true;
                            spring_fire = Some((col, key));
                        } else if !*fired {
                            ctx.request_repaint();
                        }
                    }
                }
                None => {
                    if browse.spring.is_some() {
                        browse.spring = None;
                        ctx.request_repaint();
                    }
                }
            }
            if let Some((col, key)) = spring_fire {
                drill_into(browse, col, &key);
                browse.spring = None;
                ctx.request_repaint();
            }

            // 底部提示：右鍵操作後改顯示結果，其他時間保留拖放提示。
            ui.add_space(4.0);
            let hint = if browse.notice.is_empty() {
                match browse.kind {
                    PathBrowseKind::Path => "根欄輸入即篩所有欄；點資料夾逐欄下鑽；拖到資料夾行＝放進該層；右鍵命令。",
                    PathBrowseKind::Keyword => "根欄輸入即篩所有欄；點關鍵字下鑽；右鍵命令；拖到關鍵字磚。",
                }.to_string()
            } else {
                browse.notice.clone()
            };
            ui.label(egui::RichText::new(trunc(&hint, 78)).size(10.5).color(p.weak));
        });

    // 濾鏡浮層也要吃掉 Esc：按 Esc 只關浮層，不能連瀏覽器一起關。
    // draw_lens_popup 自己會清 lens_open，所以先記下「本幀原本開著」。
    let lens_was_open = browse.lens_open;
    let lens_esc = lens_was_open && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    draw_lens_popup(ctx, browse, p);

    // 懸停預覽＋兩字符瞬跳：只在使用者指標在瀏覽器內、無選單時生效。
    let pb_hover = resp.as_ref().map_or(false, |r| {
        ctx.pointer_latest_pos().map_or(false, |q| r.response.rect.contains(q))
    });
    if pb_hover && browse.ctx_menu.is_none() && browse.pending.is_none() {
        draw_peek_layer(ctx, browse, p);
        draw_jump_layer(ctx, browse, p);
    } else if !pb_hover {
        // 移出瀏覽器：收起未釘住的預覽與瞬跳。
        if !browse.peek.as_ref().map_or(false, |(_, pin)| *pin) { browse.peek = None; }
        browse.jump_phase = 0;
    }

    // 右鍵選單／確認框／濾鏡浮層優先處理 Esc：開著時按 Esc 只關那一層，不關瀏覽器。
    let menu_active = browse.ctx_menu.is_some() || browse.pending.is_some() || lens_was_open;
    let pending_esc = draw_pending(ctx, browse, p) || lens_esc;
    let menu_esc = pending_esc || draw_ctx_menu(ctx, browse, p);

    // 與選單標籤一致的快捷鍵：只在使用者把指標放在瀏覽器內、沒有選單／對話框時生效。
    let kb_inside = resp.as_ref().map_or(false, |r| {
        ctx.pointer_latest_pos().map_or(false, |q| r.response.rect.contains(q))
    });
    // 搜尋框／濾鏡框有焦點時，Ctrl+C/V、F2、Del 要留給文字輸入：
    // 否則打搜尋詞按 Ctrl+V，會把剪貼簿檔案貼進目前資料夾或彈出刪除確認。
    if kb_inside && !ctx.wants_keyboard_input()
        && browse.ctx_menu.is_none() && browse.pending.is_none() && !lens_was_open {
        let col = browse.focus_col.min(browse.col.len().saturating_sub(1));
        let sel = browse.col.get(col).map(|c| c.sel.clone()).unwrap_or_default();
        let dir = browse.dirs.get(col).cloned().unwrap_or_default();
        let mut kb: Option<CtxAction> = None;
        ctx.input(|i| {
            if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::N) {
                kb = Some(CtxAction::NewFolder);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::C) {
                kb = Some(CtxAction::Copy);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::X) {
                kb = Some(CtxAction::Cut);
            } else if i.modifiers.ctrl && i.key_pressed(egui::Key::V) {
                kb = Some(CtxAction::Paste);
            } else if i.key_pressed(egui::Key::F2) {
                kb = Some(CtxAction::Rename);
            } else if i.key_pressed(egui::Key::Delete) {
                kb = Some(CtxAction::Delete);
            } else if i.key_pressed(egui::Key::F5) {
                kb = Some(CtxAction::Refresh);
            }
        });
        if let Some(a) = kb {
            match a {
                CtxAction::Copy | CtxAction::Cut if browse.kind == PathBrowseKind::Path && !sel.is_empty() => {
                    let cut = matches!(a, CtxAction::Cut);
                    let paths = clipboard_paths(browse, col, &sel);
                    let n = paths.len();
                    if crate::dragout::put_files(0, &paths, cut) {
                        browse.notice = format!("已{} {} 項到剪貼簿", if cut { "剪切" } else { "複製" }, n);
                    } else { browse.notice = "寫入剪貼簿失敗".into(); }
                }
                CtxAction::Paste if browse.kind == PathBrowseKind::Path => paste_files(&dir, &mut browse.notice),
                CtxAction::Rename if browse.kind == PathBrowseKind::Path && !sel.is_empty() => {
                    let name = Path::new(&sel).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    browse.pending = Some(BrowsePending::Rename { from: sel.clone(), text: name });
                }
                CtxAction::Delete if browse.kind == PathBrowseKind::Path && !sel.is_empty() => {
                    browse.pending = Some(BrowsePending::ConfirmDelete { paths: vec![sel.clone()] });
                }
                CtxAction::NewFolder if browse.kind == PathBrowseKind::Path => {
                    browse.pending = Some(BrowsePending::NewFolder { parent: dir.clone(), text: "新建資料夾".into() });
                }
                CtxAction::Refresh => browse.notice = "已刷新".into(),
                _ => {}
            }
        }
    }

    // pointer 放開 → 把拖出資料交給外部；點外面／Esc 關閉。
    // Esc 先清根欄搜尋，搜尋為空才關閉瀏覽器，避免打字打到一半整個視窗消失。
    let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !menu_esc;
    let search_esc = esc_pressed && !browse.search.is_empty();
    if search_esc { browse.search.clear(); }
    let escape = esc_pressed && !search_esc;
    let released = ctx.input(|i| i.pointer.any_released()) || escape;
    let was_dragging = browse.dragging.is_some();
    if released && !escape {
        if let Some((_src, keys)) = browse.dragging.take() {
            let keys: Vec<String> = keys.into_iter().filter(|k| !k.is_empty()).collect();
            if !keys.is_empty() {
                let mut d = BrowseDrag::default();
                d.ask = browse.drag_ask;
                match browse.kind {
                    PathBrowseKind::Path => d.paths = keys,
                    PathBrowseKind::Keyword => d.keywords = keys,
                }
                drag_out = Some(d);
            }
        }
        browse.drag_ask = false;
        browse.spring = None;
    }
    if let Some(r) = resp {
        // 開窗保護：開窗那一下的 pointer released（點工具列／主葉入口的放開）不算點外面。
        // 舊碼用 ctx 全域 temp「pb_armed」但永不復位，關掉再開時必為 true，
        // 下一次點入口的放開就被誤判成點外面 → 「點一次開了立刻消失」。
        let fresh = browse.opened_at
            .map_or(false, |t| now_secs() - t < OPEN_GRACE_SECS);
        let q = ctx.pointer_interact_pos();
        let outside = !fresh && released && !was_dragging && !menu_active
            && q.map_or(false, |q| !r.response.rect.contains(q));
        if outside || escape { close = true; }
    }
    if close { browse.close(); }
    if toggle_cols {
        browse.cols4 = !browse.cols4;
        browse.col.clear();
        browse.dirs.clear();
        browse.dirs.push(String::new());
    }
    let kw_action = std::mem::take(&mut browse.kw_action);
    if let Some(d) = drag_out { browse.drag = d; return true; }
    kw_action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_guard_rejects_system_and_self_contained() {
        assert!(paste_source_rejected(Path::new("C:\\"), Path::new("D:\\tmp")).is_some());
        // temp_dir() 在 Windows 落於 AppData，會被守衛正當拒絕；用工作區當測試根。
        let root = std::env::current_dir().unwrap().join(format!("jhen_paste_guard_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(paste_source_rejected(&root, &root.join("sub")).is_some());
        assert!(paste_source_rejected(&root.join("sub"), &root).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lens_match_filters_by_text_and_kind() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("pb_lens_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let f = root.join("照片A.jpg");
        let mut file = std::fs::File::create(&f).unwrap();
        file.write_all(b"x").unwrap();
        let key = f.to_string_lossy().into_owned();
        let mut lens = crate::docbook::PbLens::default();
        assert!(lens_match(&lens, &key, false));
        lens.text = "不存在".into();
        assert!(!lens_match(&lens, &key, false));
        lens.text.clear();
        lens.kind = 1; // 只要資料夾
        assert!(!lens_match(&lens, &key, false));
        assert!(lens_match(&lens, &root.to_string_lossy(), true));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn search_query_parses_everything_syntax() {
        let q = parse_search("ext:jpg type:file rprt");
        assert_eq!(q.ext.as_deref(), Some("jpg"));
        assert_eq!(q.kind, Some(false));
        assert_eq!(q.terms, vec!["rprt"]);
        let q2 = parse_search("folder:照片 type:dir");
        assert_eq!(q2.folder.as_deref(), Some("照片"));
        assert_eq!(q2.kind, Some(true));
    }

    #[test]
    fn search_query_fuzzy_and_kind_filter() {
        let q = parse_search("rprt");
        assert!(search_query_match(&q, r"C://docs//report.txt", false, "report.txt"));
        assert!(!search_query_match(&q, r"C://docs//resume.txt", false, "resume.txt"));
        let q2 = parse_search("ext:jpg");
        assert!(search_query_match(&q2, r"C://img//a.JPG", false, "a.JPG"));
        assert!(!search_query_match(&q2, r"C://img//a.png", false, "a.png"));
        let q3 = parse_search("type:dir");
        assert!(search_query_match(&q3, r"C://img", true, "img"));
        assert!(!search_query_match(&q3, r"C://img//a.jpg", false, "a.jpg"));
    }

    #[test]
    fn drill_middle_column_keeps_leading_dirs() {
        let mut b = PathBrowse::default();
        b.ensure_cols();
        b.dirs = vec!["C:\\".into(), "C:\\a".into(), "C:\\a\\b".into()];
        drill_into(&mut b, 1, "C:\\a\\b2");
        assert_eq!(b.dirs, vec!["C:\\".to_string(), "C:\\a".to_string(), "C:\\a\\b2".to_string()]);
        assert_eq!(b.focus_col, 2);
    }

    #[test]
    fn drill_last_column_shifts_chain_for_deep_dirs() {
        let mut b = PathBrowse::default();
        b.ensure_cols();
        b.dirs = vec!["C:\\".into(), "C:\\a".into(), "C:\\a\\b".into()];
        b.col[2].sel = "C:\\a\\b\\c".into();
        drill_into(&mut b, 2, "C:\\a\\b\\c");
        assert_eq!(b.dirs, vec!["C:\\a", "C:\\a\\b", "C:\\a\\b\\c"]);
        assert_eq!(b.col[2].sel, "C:\\a\\b\\c");
        assert_eq!(b.focus_col, 2);
    }

    #[test]
    fn drill_keyword_last_column_shifts_sel_chain() {
        let mut b = PathBrowse::default();
        b.kind = PathBrowseKind::Keyword;
        b.ensure_cols();
        b.col[0].sel = "天".into();
        b.col[1].sel = "天/雲".into();
        b.col[2].sel = "天/雲/雨".into();
        drill_into(&mut b, 2, "天/雲/雨/雪");
        assert_eq!(b.col[0].sel, "天/雲");
        assert_eq!(b.col[1].sel, "天/雲/雨");
        assert_eq!(b.col[2].sel, "天/雲/雨/雪");
    }

    #[test]
    fn clipboard_paths_takes_whole_multiselect() {
        let mut b = PathBrowse::default();
        b.ensure_cols();
        b.col[0].sel = "c".into();
        b.col[0].sel_multi = vec!["a".into(), "b".into(), "c".into()];
        // 右鍵／快捷鍵點到多選裡的項：整組帶走（與拖出一致）。
        let all = clipboard_paths(&b, 0, "c");
        assert_eq!(all.len(), 3);
        // 點到不在多選裡的項：只帶該項，不误帶整組。
        let one = clipboard_paths(&b, 0, "z");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0], std::path::PathBuf::from("z"));
    }

    #[test]
    fn folder_query_matches_parent_path_not_only_name() {
        let q = parse_search("folder:照片");
        // folder: 是所在路徑：C:\照片\a.jpg 這一行要被篩中，
        // 舊寫法只看檔名 a.jpg，會把整條路徑漏掉。
        assert!(search_query_match(&q, r"C:\照片\a.jpg", false, "a.jpg"));
        assert!(!search_query_match(&q, r"C:\music\a.jpg", false, "a.jpg"));
        assert!(search_query_match(&q, r"C:\照片", true, "照片"));
    }

    #[test]
    fn reopen_stamps_fresh_open_and_close_clears_it() {
        let mut b = PathBrowse::default();
        // 首次開啟：一定要蓋時間戳，否則保護期判不到「剛開」。
        b.open_path();
        assert!(b.opened_at.is_some());
        assert!(b.opened_at.map_or(false, |t| now_secs() - t < OPEN_GRACE_SECS));
        // 關掉再開：時間戳必須重蓋，不能沿用上一次（否則保護期早過，又會秒關）。
        b.close();
        assert!(b.opened_at.is_none());
        b.open_keyword();
        assert!(b.opened_at.map_or(false, |t| now_secs() - t < OPEN_GRACE_SECS));
        b.close();
        b.open_nav();
        assert!(b.opened_at.is_some());
    }

    #[test]
    fn close_clears_hover_peek_jump_and_lens() {
        let mut b = PathBrowse::default();
        b.open_path();
        b.peek = Some((r"C:\x".into(), true));
        b.peek_cache = Some((r"C:\x".into(), vec!["x".into()]));
        b.jump_phase = 3;
        b.jump_ch1 = 'c';
        b.jump_marks.push(crate::docbook::NavLabelMark {
            key: "x".into(), ch2: 'x', label: 'a', group: 0, concealed: false,
        });
        b.lens_open = true;
        b.close();
        assert!(b.peek.is_none());
        assert!(b.peek_cache.is_none());
        assert_eq!(b.jump_phase, 0);
        assert_eq!(b.jump_ch1, '\0');
        assert!(b.jump_marks.is_empty());
        assert!(!b.lens_open);
        assert_eq!(b.focus_col, 0);
    }
}
