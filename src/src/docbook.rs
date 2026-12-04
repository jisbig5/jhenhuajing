// 文件模式：本機文件／程式碼／壓縮包隔離管理（獨立模式）。
//
// 定案口徑（2026-11-30 使用者拍板）：
// - 隔離模式：獨立狀態結構、獨立存檔欄位（doc_ 前綴）、獨立背景通道預留。
// - 不回寫圖片 Col／fav2／關鍵字／標記表，也不與影片簿 vd_ 混用。
// - 開啟交系統預設程式；程式內不預覽正文、不解壓縮包、不轉換格式、不聯網。
// - 收藏是虛擬參照：只記檔案路徑＋時間，不搬檔、不複製、不動原檔。
// - 本批範圍：隔離骨架＋雙欄狀態模型（吸收 dc-rs pane 歷史棧、Rove 分屏標籤語意）；
//   縮圖預覽、批次改名、撤銷重做、檔案操作工作系統留待後續批次。

use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

// ---------------------------------------------------------------------------
// 格式分類
// ---------------------------------------------------------------------------

/// PDF。
pub const EXT_PDF: &[&str] = &["pdf"];
/// Office 文件。
pub const EXT_OFFICE: &[&str] = &[
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "csv",
];
/// 純文字。
pub const EXT_TEXT: &[&str] = &[
    "txt", "md", "markdown", "json", "xml", "yaml", "yml", "toml", "ini", "log",
];
/// 程式碼。
pub const EXT_CODE: &[&str] = &[
    "rs", "c", "h", "cpp", "hpp", "js", "ts", "py", "java", "go", "html", "css", "sh",
    "bat", "ps1",
];
/// 壓縮包（僅列表與開啟，不解壓預覽）。
pub const EXT_ARCHIVE: &[&str] = &["zip", "7z", "rar", "tar", "gz", "bz2", "xz", "iso"];

/// 文件分類（用於圖示佔位與篩選；本批不做正文預覽）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocKind {
    Pdf,
    Office,
    Text,
    Code,
    Archive,
    Other,
}

impl DocKind {
    pub fn from_ext(ext: &str) -> Self {
        let e = ext.to_ascii_lowercase();
        if EXT_PDF.contains(&e.as_str()) {
            DocKind::Pdf
        } else if EXT_OFFICE.contains(&e.as_str()) {
            DocKind::Office
        } else if EXT_TEXT.contains(&e.as_str()) {
            DocKind::Text
        } else if EXT_CODE.contains(&e.as_str()) {
            DocKind::Code
        } else if EXT_ARCHIVE.contains(&e.as_str()) {
            DocKind::Archive
        } else {
            DocKind::Other
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDF",
            DocKind::Office => "Office",
            DocKind::Text => "文字",
            DocKind::Code => "程式碼",
            DocKind::Archive => "壓縮包",
            DocKind::Other => "其他",
        }
    }

    /// 小圖示／圖示磚上的簡稱。
    pub fn short(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDF",
            DocKind::Office => "DOC",
            DocKind::Text => "TXT",
            DocKind::Code => "CODE",
            DocKind::Archive => "ZIP",
            DocKind::Other => "FILE",
        }
    }
}

/// 全部納管副檔名（四類＋未知後綴不進清單）。
pub const DOC_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "csv",
    "txt", "md", "markdown", "json", "xml", "yaml", "yml", "toml", "ini", "log", "rs", "c",
    "h", "cpp", "hpp", "js", "ts", "py", "java", "go", "html", "css", "sh", "bat", "ps1",
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "iso",
];

// ---------------------------------------------------------------------------
// 資料模型
// ---------------------------------------------------------------------------

/// 單一文件條目。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocEntry {
    /// 絕對路徑（參照鍵）。
    pub path: String,
    /// 檔名（不含副檔名）。
    pub name: String,
    pub ext: String,
    pub size_bytes: u64,
    /// 修改時間（Unix 秒；0＝無法取得）。
    pub modified: u64,
    pub kind: DocKind,
    pub added: f64,
    /// 本條目是否為資料夾（雙欄瀏覽用；收藏／全域清單的檔案為 false）。
    #[serde(default)]
    pub is_dir: bool,
}

/// 常用書籤目錄（融合 Double Commander 的 Hot Directories；只記參照，不搬檔）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DocHotDir {
    pub name: String,
    pub path: String,
}

/// 分裝箱（FileOrganizer BoxItem）：一個有名字、顏色與實體路徑的歸檔目標。
/// 只存目標資料夾位置，不搬檔；真正移動／複製在使用者拖放時才發生。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DocBox {
    pub id: u64,
    pub name: String,
    pub path: String,
    pub remark: String,
    pub visible: bool,
    /// 與收藏夾磚同款的底色（RGB 三通道）。
    pub color: [u8; 3],
}

impl Default for DocBox {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            path: String::new(),
            remark: String::new(),
            visible: true,
            color: [120, 150, 180],
        }
    }
}

/// 多欄瀏覽器的「濾鏡」：只篩顯示，不改資料源／nav_mode／cfg 其它欄位。
/// kind：1 資料夾 2 圖片 4 影片 8 文件 16 壓縮 32 其它；0＝不限。
/// size：1 空 2 <1MB 4 <100MB 8 ≥100MB；0＝不限。
/// date：1 今天 2 7 天內 4 30 天內 8 更早；0＝不限。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PbLens {
    #[serde(default)] pub name: String,
    #[serde(default)] pub text: String,
    #[serde(default)] pub kind: u8,
    #[serde(default)] pub size: u8,
    #[serde(default)] pub date: u8,
}

/// Details 表頭多列排序的一條規則（Shift+點逐列追加；首條為主鍵）。
/// 空規則集＝沿用舊的 sort_key／sort_desc 單鍵，舊設定與舊會話不受影響。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSortRule {
    #[serde(default)] pub key: String,
    #[serde(default)] pub desc: bool,
}

/// 文件模式專用拖曳狀態：只存在 DocUi，不碰圖片模式的 col_drag／drag_files。
#[derive(Clone, Debug, Default)]
pub struct DocBoxDrag {
    /// 這場拖曳要處理的路徑（目前選取的多筆，或單擊的那一筆）。
    pub paths: Vec<String>,
    /// 起拖的欄索引；用來避免把檔案拖回自己那一欄。
    pub from_pane: usize,
    /// true＝右拖／Alt+拖：放手時先彈「移動／複製／捷徑」動作選單，不直接落地。
    pub ask: bool,
}

/// 單一標籤的可序列化快照（DC SaveConfiguration：存路徑＋歷史＋游標）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocTabSnap {
    pub path: String,
    pub cursor: String,
    pub hist: Vec<String>,
    pub hist_pos: usize,
    /// 鎖定狀態隨會話存檔（TC 存在 ini 的 options 位元，重開 locks 仍在）。
    #[serde(default)]
    pub locked: bool,
}

/// 單一欄的可序列化快照。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocPaneSnap {
    pub tabs: Vec<DocTabSnap>,
    pub active: usize,
    pub filter: String,
}

/// 雙視窗工作階段快照。
/// - Double Commander cm_SaveTabs／session.ini：存左右欄標籤、路徑、歷史、作用欄。
/// - Pulse Workspace：存每欄視圖（pane_views）、根路徑（root）、造訪次數（frequent）、
///   顏色標籤（color_rgb）、配置（layout）與側欄快捷入口（pinned）。
/// 只記路徑與參照，不搬動任何檔案。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocSession {
    pub name: String,
    pub left: DocPaneSnap,
    pub right: DocPaneSnap,
    /// 作用欄索引（DC active_pane／Pulse layout 的一部份）。
    pub active_pane: usize,
    /// 全域視圖（舊欄位，保留相容；新資料以 pane_views 為準）。
    pub view: String,
    pub sort_key: String,
    pub sort_desc: bool,
    pub saved_at: String,
    // ── Pulse Workspace 增強 ──────────────────────────────────────────
    /// 每欄視圖模式（Pulse pane_views；空則用全域 view）。
    #[serde(default)]
    pub pane_views: Vec<String>,
    /// 工作區根路徑（Pulse root；用來唯一辨識與側欄分組）。
    #[serde(default)]
    pub root: String,
    /// 造訪次數（Pulse frequent 的 visit count；每次載入 +1，供排序常用工作區）。
    #[serde(default)]
    pub visits: u64,
    /// 顏色標籤 RGB（Pulse color_rgb）。
    #[serde(default)]
    pub color_rgb: u32,
    /// 是否固定在側欄快捷入口（Pulse workspace sidebar pin）。
    #[serde(default)]
    pub pinned: bool,
    // ── 會話層級（管理樹拖拽）───────────────────────────────────────
    /// 穩定 id（舊檔為 0，載入時按索引補）。父子引用用，不用名字。
    #[serde(default)]
    pub id: u64,
    /// 父群組 id；None＝頂層。只認一層，不准孫容器。
    #[serde(default)]
    pub parent: Option<u64>,
    /// true＝群組資料夾（容器，不存雙欄快照，只收子會話）；false＝一般會話。
    #[serde(default)]
    pub is_group: bool,
    // ── 恢復落點策略（Double Commander DestLeft/DestRight/ExistingKeep/SaveDirHistory）──
    /// 快照左欄灌入哪一欄：left／right／active／inactive／both／none；空白＝left（舊行為）。
    #[serde(default)]
    pub dest_left: String,
    /// 快照右欄灌入哪一欄：同上；空白＝right（舊行為）。
    #[serde(default)]
    pub dest_right: String,
    /// 載入時保留哪些現有標籤：none（全替換，舊行為）／left／right／both／all。
    #[serde(default)]
    pub existing_keep: String,
    /// 是否把每張標籤的瀏覽歷史一併存入快照（DC SaveDirHistory）。舊檔視為 true。
    #[serde(default = "d_true")]
    pub save_hist: bool,
    /// 被刪除進入回收站的時間（Pulse closedWindows 的 closedName 語意；空＝未在回收站）。
    #[serde(default)]
    pub deleted_at: String,
}

/// 從目前執行期雙欄狀態取出快照。
pub fn snapshot_session(ui: &DocUi, name: &str, saved_at: String) -> DocSession {
    fn snap_pane(pane: &DocPane) -> DocPaneSnap {
        DocPaneSnap {
            tabs: pane.tabs.iter().map(|t| DocTabSnap {
                path: t.path.clone(), cursor: t.cursor.clone(),
                hist: t.hist.clone(), hist_pos: t.hist_pos, locked: t.locked,
            }).collect(),
            active: pane.active,
            filter: pane.filter.clone(),
        }
    }
    // Pulse pane_views：每欄目前視圖（本模式共用 view，仍分欄存以便還原語意一致）。
    let pane_views = vec![ui.view.clone(), ui.view.clone()];
    let root = ui.panes[ui.active_pane.min(1)].cur_path();
    DocSession {
        name: name.to_string(),
        left: snap_pane(&ui.panes[0]),
        right: snap_pane(&ui.panes[1]),
        active_pane: ui.active_pane,
        view: ui.view.clone(),
        sort_key: ui.sort_key.clone(),
        sort_desc: ui.sort_desc,
        saved_at,
        pane_views,
        root,
        // visits/color_rgb/pinned 由管理面板設定，快照時保留傳入值的語意（新儲存的給預設）。
        visits: 0,
        color_rgb: 0,
        pinned: false,
        id: 0,
        parent: None,
        is_group: false,
        dest_left: String::new(),
        dest_right: String::new(),
        existing_keep: String::new(),
        save_hist: true,
        deleted_at: String::new(),
    }
}

/// 快照的一欄轉成執行期標籤（舊 restore_pane 的資料部分，抽出來供落點策略共用）。
fn snap_tabs(snap: &DocPaneSnap, home: &str) -> Vec<DocTab> {
    let mut tabs: Vec<DocTab> = snap.tabs.iter().filter(|t| !t.path.is_empty()).map(|t| {
        let mut tab = DocTab::new(&t.path);
        tab.cursor = t.cursor.clone();
        // 只保留仍有效的歷史路徑。
        tab.hist = t.hist.iter().filter(|p| Path::new(p.as_str()).is_dir()).cloned().collect();
        if tab.hist.is_empty() { tab.hist = vec![t.path.clone()]; }
        tab.hist_pos = t.hist_pos.min(tab.hist.len().saturating_sub(1));
        tab.path = tab.hist[tab.hist_pos].clone();
        tab.locked = t.locked;
        tab
    }).collect();
    if tabs.is_empty() { tabs.push(DocTab::new(home)); }
    tabs
}

/// 解析 dest_left/dest_right：快照該灌到哪一欄。
/// default_slot＝left 快照 0／right 快照 1；空白與非法值一律回落預設＝舊行為。
/// none＝不灌；both＝兩欄都灌（後灌的覆蓋先灌的）。
pub fn session_dest_slots(dest: &str, active_pane: usize, default_slot: usize) -> Vec<usize> {
    match dest.trim().to_ascii_lowercase().as_str() {
        "left" => vec![0],
        "right" => vec![1],
        "active" => vec![active_pane.min(1)],
        "inactive" => vec![1 - active_pane.min(1)],
        "both" => vec![0, 1],
        "none" => vec![],
        _ => vec![default_slot], // 空白／非法＝舊行為
    }
}

/// 解析 existing_keep：載入時保留哪些欄的現有標籤（追加在快照標籤之前）。
/// none／空白／非法＝不保留（舊行為：全替換）。
pub fn session_keep_slots(keep: &str, active_pane: usize) -> Vec<usize> {
    match keep.trim().to_ascii_lowercase().as_str() {
        "left" => vec![0],
        "right" => vec![1],
        "active" => vec![active_pane.min(1)],
        "inactive" => vec![1 - active_pane.min(1)],
        "both" | "all" => vec![0, 1],
        _ => vec![],
    }
}

/// 把快照標籤灌進一欄：保留的舊標籤在前，快照標籤在後，active 落在快照原本那一張。
fn apply_snap_to_pane(pane: &mut DocPane, keep: Vec<DocTab>, incoming: Vec<DocTab>, snap: &DocPaneSnap, home: &str) {
    let mut tabs = keep;
    let base = tabs.len();
    tabs.extend(incoming);
    if tabs.is_empty() { tabs.push(DocTab::new(home)); }
    pane.active = (base + snap.active.min(snap.tabs.len().saturating_sub(1))).min(tabs.len().saturating_sub(1));
    pane.tabs = tabs;
    pane.filter = snap.filter.clone();
}

/// 把快照還原到執行期雙欄狀態；無效路徑退回傳入的 home。
/// 落點由 dest_left/dest_right/existing_keep 決定（DC 策略）；舊檔三欄皆空＝左灌左、右灌右、
/// 全替換，與原行為完全一致。None 的欄保持原樣不動。
pub fn restore_session(ui: &mut DocUi, s: &DocSession, home: &str) {
    let active = s.active_pane.min(1);
    let left_slots = session_dest_slots(&s.dest_left, active, 0);
    let right_slots = session_dest_slots(&s.dest_right, active, 1);
    let keep_slots = session_keep_slots(&s.existing_keep, active);
    // 先留底要保留的現有標籤，避免被第一個 dest 覆蓋後就讀不到。
    let mut keep_tabs: [Vec<DocTab>; 2] = [Vec::new(), Vec::new()];
    for &k in &keep_slots {
        keep_tabs[k] = ui.panes[k].tabs.clone();
    }
    let left_in = snap_tabs(&s.left, home);
    let right_in = snap_tabs(&s.right, home);
    for &slot in &left_slots {
        apply_snap_to_pane(&mut ui.panes[slot], std::mem::take(&mut keep_tabs[slot]), left_in.clone(), &s.left, home);
    }
    for &slot in &right_slots {
        apply_snap_to_pane(&mut ui.panes[slot], std::mem::take(&mut keep_tabs[slot]), right_in.clone(), &s.right, home);
    }
    // keep 命中但沒有任何快照灌入的欄：原標籤本來就還在，只把已留底的游標 clamp 回去。
    for slot in 0..2 {
        if !keep_tabs[slot].is_empty() {
            ui.panes[slot].active = ui.panes[slot].active.min(ui.panes[slot].tabs.len().saturating_sub(1));
        }
    }
    ui.active_pane = active;
    // Pulse pane_views：優先用作用欄的視圖，退回全域 view。
    let pv = s.pane_views.get(ui.active_pane).cloned().unwrap_or_default();
    let view = if !pv.is_empty() { pv } else { s.view.clone() };
    if !view.is_empty() { ui.view = view; }
    if !s.sort_key.is_empty() { ui.sort_key = s.sort_key.clone(); }
    ui.sort_desc = s.sort_desc;
}

/// 讀入防禦（Pulse session.cpp 的 clamp 語意）：把可能被手改壞的會話欄位收斂到合法範圍。
/// 非法列索引、越界 hist_pos、超大 visits、壞 parent 都在這裡自愈，避免還原時 panic。
pub fn normalize_doc_session(s: &mut DocSession) {
    s.active_pane = s.active_pane.min(1);
    for pane in [&mut s.left, &mut s.right] {
        pane.active = pane.active.min(pane.tabs.len().saturating_sub(1));
        for t in &mut pane.tabs {
            t.hist_pos = t.hist_pos.min(t.hist.len().saturating_sub(1));
        }
    }
    s.color_rgb &= 0x00FF_FFFF;
    if s.pane_views.len() > 2 { s.pane_views.truncate(2); }
    // 落點策略非法值收斂為空（＝舊行為），不等髒字串進 match。
    for d in [&mut s.dest_left, &mut s.dest_right] {
        let ok = matches!(d.trim().to_ascii_lowercase().as_str(),
            "" | "left" | "right" | "active" | "inactive" | "both" | "none");
        if !ok { d.clear(); }
    }
    let keep_ok = matches!(s.existing_keep.trim().to_ascii_lowercase().as_str(),
        "" | "none" | "left" | "right" | "active" | "inactive" | "both" | "all");
    if !keep_ok { s.existing_keep.clear(); }
}

// ── 會話導入／導出（Double Commander ImportFromLegacyTabsFile／ExportToLegacyTabsFile）──
/// 導出格式標記＋版本（日後改結構可遷移）；本體是 sessions 集中每一筆自帶 id/parent，
/// 等於 DC 的 UniqueID 關聯：名稱／策略／快照同一筆，不拆兩份資料。
pub const SESSION_IO_FORMAT: &str = "jhenhuajing-doc-sessions";
pub const SESSION_IO_VERSION: u32 = 1;

/// 導出會話為 JSON 字串。匯出前先把 id 補齊（舊檔 id=0 會被還原時按順序補，這裡固化下來）。
pub fn export_sessions_json(sessions: &[DocSession]) -> Result<String, String> {
    #[derive(serde::Serialize)]
    struct Envelope<'a> {
        format: &'static str,
        version: u32,
        sessions: &'a [DocSession],
    }
    let mut owned: Vec<DocSession> = sessions.to_vec();
    let mut used: std::collections::HashSet<u64> = owned.iter().map(|s| s.id).filter(|&i| i != 0).collect();
    let mut next = 1u64;
    for s in &mut owned {
        if s.id == 0 {
            while used.contains(&next) { next = next.wrapping_add(1).max(1); }
            s.id = next; used.insert(next);
            next = next.wrapping_add(1).max(1);
        }
    }
    let env = Envelope { format: SESSION_IO_FORMAT, version: SESSION_IO_VERSION, sessions: &owned };
    serde_json::to_string_pretty(&env).map_err(|e| e.to_string())
}

/// 導入會話：解析 JSON → 逐筆 normalize → 重名自動 Name(1)/Name(2)（DC 行為）
/// → id 衝突重新分配 → parent 指向不存在 id 的清理為頂層（DC 清理孤立節點）。
/// 回傳 (成功匯入的會話, 跳過筆數)。
pub fn import_sessions_json(json: &str, existing: &[DocSession]) -> Result<(Vec<DocSession>, usize), String> {
    #[derive(serde::Deserialize)]
    struct Envelope {
        format: String,
        #[serde(default)]
        version: u32,
        sessions: Vec<DocSession>,
    }
    let mut env: Envelope = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if env.format != SESSION_IO_FORMAT || env.version > SESSION_IO_VERSION {
        return Err("不是眞畵境會話檔，或版本過新".into());
    }
    let mut used: std::collections::HashSet<u64> = existing.iter().map(|s| s.id).filter(|&i| i != 0).collect();
    let mut next = used.iter().copied().max().unwrap_or(0) + 1;
    let mut taken_names: std::collections::HashSet<String> =
        existing.iter().map(|s| s.name.to_ascii_lowercase()).collect();
    let mut out = Vec::new();
    for s in &mut env.sessions {
        normalize_doc_session(s);
        if s.is_group { s.parent = None; } // 群組永遠頂層（兩層鎖死）
        // id：0 或與現有衝突都要重新分配。
        if s.id == 0 || used.contains(&s.id) {
            while used.contains(&next) { next = next.wrapping_add(1).max(1); }
            s.id = next; used.insert(next);
            next = next.wrapping_add(1).max(1);
        } else { used.insert(s.id); }
        // 重名自動編號。
        let base = if s.name.trim().is_empty() { "會話".to_string() } else { s.name.trim().to_string() };
        let mut candidate = base.clone();
        let mut n = 1;
        while taken_names.contains(&candidate.to_ascii_lowercase()) {
            candidate = format!("{}({})", base, n);
            n += 1;
        }
        s.name = candidate.clone();
        taken_names.insert(candidate.to_ascii_lowercase());
        s.deleted_at.clear(); // 導入的會話一律是活的，不帶回收桶狀態
        out.push(s.clone());
    }
    // 清理孤立 parent：指向不存在 id 的一律回頂層。既有群組也是合法落點，不能誤清。
    let ids: std::collections::HashSet<u64> = existing.iter().chain(out.iter())
        .map(|s| s.id).collect();
    for s in &mut out {
        if let Some(pid) = s.parent {
            if !ids.contains(&pid) { s.parent = None; }
        }
    }
    Ok((out, 0))
}

/// 舊檔沒有 no_container 欄位時一律當「只讀磚」（符合既有行為：舊收藏項都是路徑引用），
/// 只有新拖進來的空資料夾才显式寫 no_container=false 長成容器磚。
pub fn d_true() -> bool { true }

/// 虛擬群組參照（只記引用，不搬檔）。
///
/// 照圖片模式 Col 的容器語義：一顆收藏磚要么是「容器」（no_container=false，
/// 雙擊原地展開、可以再拖東西進去收著），要么是「只讀磚」（no_container=true，
/// 只指向 path，雙擊直接開）。舊檔沒有這些欄位，serde(default) 補：no_container
/// 走 d_true()＝只讀、其餘補空，完全不改變舊收藏的列行為。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DocRef {
    pub path: String,
    pub added: f64,
    /// true＝只讀磚（不收東西，雙擊開路徑）；false＝容器（可展開、可收子項）。
    #[serde(default = "d_true")]
    pub no_container: bool,
    /// 容器顯示名（空白＝用 path 的 basename）。只讀磚忽略。
    pub name: String,
    /// 容器自訂色（0＝自動，1–6＝和色色板）。
    pub tint: u8,
    /// 父容器 id（指向同群組內另一筆 DocRef 的 id）；None＝頂層。預留兩層。
    pub parent: Option<u64>,
    /// 穩定 id（容器展開／父子引用用；舊檔為 0）。
    pub id: u64,
    /// 容器內收的引用路徑（對應圖片模式 Col.items）。只讀磚此項為空。
    pub items: Vec<String>,
    /// 網圖採集來源網址（版權可追溯）；本機加入的引用為空。與圖片模式 ColItem 對齊。
    #[serde(default)]
    pub source_url: String,
}

/// 虛擬群組（與影片簿同一套內核；文件模式獨立 doc_groups，不併圖片樹）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DocGroup {
    pub id: u64,
    pub name: String,
    pub parent: Option<u64>,
    pub order: f64,
    pub items: Vec<DocRef>,
    /// 這組掛在哪張收藏主標籤下。「」＝內建「收藏」頁（舊档全部落這裡，完全相容）；
    /// `dfavN`＝使用者新建的收藏頁。各頁只讀寫自己 owner 的組，互不串頁。
    #[serde(default)]
    pub owner: String,
    /// 主葉收藏磚自訂色（0＝自動取和色，1–6＝和色色板；與圖片模式磁貼同義）。
    #[serde(default)]
    pub tint: u8,
    /// 釘選順序（0＝未釘；>0＝釘選並排在前面）。只寫主葉資料，不進 ribbon。
    #[serde(default)]
    pub pinned_rank: u8,
}

/// 目前收藏主標籤對應的歸屬鍵：內建「收藏」頁＝空字串，新建收藏頁＝`dfavN`。
/// 內建頁用空字串是為了舊档相容——舊設定沒有 owner 欄位，反序列化後就是空字串。
pub fn doc_fav_owner(tab: &str) -> String {
    if tab.starts_with("dfav") { tab.to_string() } else { String::new() }
}

/// 只取某張收藏主標籤名下的群組（投影，不改資料）。
pub fn groups_of_owner<'a>(cfg: &'a crate::app::Config, owner: &str) -> Vec<&'a DocGroup> {
    cfg.doc_groups.iter().filter(|g| g.owner == owner).collect()
}

/// 設定窗「菜單收藏 · 管理」樹拖拽落點（只改引用，不搬檔）。
/// Group／Top 都把項目移到該群組頂層；Container 把項目收進該容器項。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrFavDrop {
    /// 落到群組列：移入該群組並回到頂層。
    Group(u64),
    /// 落到容器收藏項：(群組 id, 容器項 id)，只收頂層容器。
    Container(u64, u64),
    /// 落到清單空白：移回目前群組的頂層。
    Top(u64),
}

// ---------------------------------------------------------------------------
// 欄／標籤狀態模型（吸收 dc-rs pane.rs 歷史棧；Rove 分屏標籤語意）
// ---------------------------------------------------------------------------

/// 單一標籤：目前路徑＋選取游標＋後退／前進歷史棧。
///
/// 歷史棧語意：導覽到新路徑時截斷目前位置之後的前進歷史，再壓入；
/// 後退／前進只移動指標，不重壓棧。
#[derive(Clone, Debug, Default)]
pub struct DocTab {
    pub path: String,
    pub cursor: String,
    pub hist: Vec<String>,
    pub hist_pos: usize,
    /// 鎖定標籤（TC/DC/DOpus 共通語意）：鎖定後不可關閉、批量關閉跳過，重啟仍在。
    /// 鎖定只管「不被關」，導覽到別的資料夾仍照常（DOpus 的「鎖定目錄」是可選子模式，不在此列）。
    pub locked: bool,
}

impl DocTab {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            cursor: String::new(),
            hist: vec![path.to_string()],
            hist_pos: 0,
            locked: false,
        }
    }

    /// 導覽到新路徑：截斷前進歷史後壓入。
    pub fn push_hist(&mut self, path: &str) {
        if self.hist.get(self.hist_pos).map(|p| p == path).unwrap_or(false) {
            self.path = path.to_string();
            return;
        }
        if self.hist_pos + 1 < self.hist.len() {
            self.hist.truncate(self.hist_pos + 1);
        }
        self.hist.push(path.to_string());
        self.hist_pos = self.hist.len() - 1;
        self.path = path.to_string();
    }

    pub fn can_back(&self) -> bool {
        self.hist_pos > 0
    }

    pub fn can_forward(&self) -> bool {
        self.hist_pos + 1 < self.hist.len()
    }

    pub fn back(&mut self) -> bool {
        if !self.can_back() {
            return false;
        }
        self.hist_pos -= 1;
        self.path = self.hist[self.hist_pos].clone();
        true
    }

    pub fn forward(&mut self) -> bool {
        if !self.can_forward() {
            return false;
        }
        self.hist_pos += 1;
        self.path = self.hist[self.hist_pos].clone();
        true
    }
}

/// 一個欄：標籤列＋目前標籤＋欄內過濾字。
#[derive(Clone, Debug, Default)]
pub struct DocPane {
    pub tabs: Vec<DocTab>,
    pub active: usize,
    pub filter: String,
    /// 本欄單選；None＝沒選。
    pub sel: Option<String>,
    /// 本欄多選；單擊仍寫 sel，Ctrl／Shift 點選寫這裡。
    pub sel_multi: Vec<String>,
}

impl DocPane {
    pub fn new(path: &str) -> Self {
        Self {
            tabs: vec![DocTab::new(path)],
            active: 0,
            filter: String::new(),
            sel: None,
            sel_multi: Vec::new(),
        }
    }

    pub fn cur(&self) -> &DocTab {
        let i = self.active.min(self.tabs.len().saturating_sub(1));
        &self.tabs[i]
    }

    pub fn cur_mut(&mut self) -> &mut DocTab {
        let i = self.active.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[i]
    }

    pub fn cur_path(&self) -> String {
        self.cur().path.clone()
    }

    /// 本欄有效選取：多選優先，其次單選。
    pub fn selected(&self) -> Vec<String> {
        if !self.sel_multi.is_empty() {
            self.sel_multi.clone()
        } else {
            self.sel.clone().into_iter().collect()
        }
    }

    /// 單擊選一個（清掉本欄多選）。
    pub fn select_one(&mut self, path: String) {
        self.sel = Some(path);
        self.sel_multi.clear();
    }

    /// Ctrl／Shift 點選：切換本欄多選。
    pub fn select_toggle(&mut self, path: String) {
        if self.sel_multi.is_empty() {
            if let Some(p) = self.sel.take() {
                self.sel_multi.push(p);
            }
        }
        if let Some(i) = self.sel_multi.iter().position(|p| p == &path) {
            self.sel_multi.remove(i);
            if self.sel_multi.len() == 1 {
                self.sel = self.sel_multi.first().cloned();
                self.sel_multi.clear();
            }
        } else {
            self.sel_multi.push(path);
        }
    }

    /// 清掉本欄選取。
    pub fn clear_sel(&mut self) {
        self.sel = None;
        self.sel_multi.clear();
    }

    /// 開新分頁帶入指定路徑，作用頁切到新分頁。
    pub fn add_tab(&mut self, path: &str) {
        self.tabs.push(DocTab::new(path));
        self.active = self.tabs.len() - 1;
    }

    /// 關閉指定分頁；至少保留一條、鎖定的不可關。回傳是否執行。
    pub fn close_tab(&mut self, idx: usize) -> bool {
        if self.tabs.len() <= 1 { return false; }
        if self.tabs.get(idx).map(|t| t.locked).unwrap_or(false) { return false; }
        self.tabs.remove(idx);
        if self.active >= self.tabs.len() { self.active = self.tabs.len() - 1; }
        // 作用頁被關掉時跳到相鄰仍可選的一页（DOpus：下一页若鎖定且路徑失效才另開）。
        true
    }

    /// 關閉作用頁左側所有分頁（DC close left tabs）；鎖定的保留並移到前面。
    pub fn close_left(&mut self) {
        if self.active == 0 { return; }
        let old_active = self.active;
        let active_path = self.tabs[old_active].path.clone();
        let mut kept: Vec<DocTab> = self.tabs.drain(..old_active).filter(|t| t.locked).collect();
        kept.append(&mut self.tabs);
        self.tabs = kept;
        self.active = self.tabs.iter().position(|t| t.path == active_path)
            .unwrap_or_else(|| self.tabs.len().saturating_sub(1));
    }

    /// 只留作用頁（DC close other tabs）；鎖定的一律保留。
    pub fn close_other(&mut self) {
        if self.tabs.len() <= 1 { return; }
        let active_locked = self.tabs.get(self.active).map(|t| t.locked).unwrap_or(false);
        let keep: Vec<DocTab> = self.tabs.iter().enumerate()
            .filter(|(i, t)| *i == self.active || t.locked)
            .map(|(_, t)| t.clone()).collect();
        self.tabs = keep;
        self.active = if active_locked { 0 } else { self.tabs.len().saturating_sub(1) };
    }

    /// 關閉作用頁右側所有分頁（DC close right tabs）；鎖定的保留。
    pub fn close_right(&mut self) {
        let keep: Vec<DocTab> = self.tabs.drain(self.active.saturating_add(1)..)
            .filter(|t| t.locked).collect();
        self.tabs.extend(keep);
    }
}




/// 導覽：按索引取和色表 6 色 RGB（與主頁磁貼同源，不另配色）。
pub fn wairo_tile_rgb(idx: u8) -> [u8; 3] {
    let n = crate::wairo::TILE_TINT_N.max(1);
    crate::wairo::TILE_TINT_RGB[(idx as usize) % n]
}

/// 導覽：按路徑 FNV hash 穩定取和色（同一路徑永遠同色）。
pub fn wairo_path_tint(path: &str) -> [u8; 3] {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in path.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100_0000_01b3); }
    wairo_tile_rgb((h % crate::wairo::TILE_TINT_N.max(1) as u64) as u8)
}

/// 分裝箱健康自檢（FileOrganizer `ValidateBoxesHealth`）：路徑不存在＝失效，
/// 供面板畫紅標＋拖放前拒絕；不修改箱子資料，只回報。
pub fn box_path_missing(box_path: &str) -> bool {
    !std::path::Path::new(box_path).is_dir()
}

/// 分裝箱路徑標準化：去尾斜線，用於同路徑去重／覆蓋（FileOrganizer AddBox/UpdateBox）。
pub fn box_path_normalized(path: &str) -> String {
    path.trim().trim_end_matches(|c| c == '\\' || c == '/').to_string()
}

/// 導覽：截短字串（避免磚名溢出）。
pub fn nav_trunc(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars { return s.to_string(); }
    let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
    out.push('…');
    out
}

/// 從交互 key 取回真實磁碟路徑（副本 key 帶 \u{1}uid 後綴）。

/// 依交互 key 找磚（原件／副本都精確命中）。

/// 安全標籤：目標少時用這組，足以直接跳第一顆；刻意避開空白／Enter／Backspace／方向鍵。
pub const NAV_LABEL_SAFE: &str = "sfnuthrodwemv/SFNUTHRODWEMV?";
/// 完整標籤：目標多時分組輪替，Tab／Shift+Tab 換組。
pub const NAV_LABELS: &str = "sfnjklhodweimbuyvrgtaqpcxz/SFNJKLHODWEIMBUYVRGTAQPCXZ?";
/// 遍歷時只高亮往後若干顆，避免整片磚框都在閃（leap.nvim `max_highlighted_traversal_targets`）。
pub const NAV_LABEL_TRAIL: usize = 10;

/// 單顆可見磚的兩鍵索引：中文取拼音首字母，英文取小寫首字母；第二鍵取末字（或末字拼音首字母）。
/// 只做搜尋用字，不改檔名、不進 cfg。
pub fn nav_label_chars(name: &str) -> Option<(char, char)> {
    let mut toks: Vec<char> = Vec::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            toks.push(ch.to_ascii_lowercase());
        } else if let Some(py) = ch.to_pinyin() {
            let s = py.plain().to_ascii_lowercase();
            if let Some(c) = s.chars().next() { toks.push(c); }
        }
    }
    let first = *toks.first()?;
    let second = if toks.len() > 1 { *toks.last().unwrap_or(&first) } else { first };
    Some((first, second))
}

/// 一顆可見磚的候選索引（rank 越小越近）。pos 是螢幕座標，只用於排序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavLabelHit {
    pub key: String,
    pub ch1: char,
    pub ch2: char,
    pub rank: i64,
}

/// 畫在磚右上角的標籤。concealed＝與別的標籤／磚標題打架，改畫圓點避免誤按。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavLabelMark {
    pub key: String,
    pub ch2: char,
    pub label: char,
    pub group: usize,
    pub concealed: bool,
}

/// 第二鍵之後的標籤方案：autojump＝目標夠少，直接跳第一顆不必按標籤。
#[derive(Clone, Debug)]
pub struct NavLabelPlan {
    pub marks: Vec<NavLabelMark>,
    pub autojump: bool,
    pub groups: usize,
}

/// visible: (交互 key, 顯示名, 螢幕座標)。只收進使用者當下看得到的磚。
pub fn nav_label_hits_from_visible(
    visible: &[(String, String, egui::Vec2)],
    focus: Option<egui::Vec2>,
) -> Vec<NavLabelHit> {
    let anchor = focus.unwrap_or(egui::Vec2::ZERO);
    let mut out: Vec<NavLabelHit> = Vec::new();
    for (key, name, pos) in visible {
        if let Some((ch1, ch2)) = nav_label_chars(name) {
            let dx = pos.x - anchor.x;
            let dy = pos.y - anchor.y;
            out.push(NavLabelHit {
                key: key.clone(), ch1, ch2,
                rank: (dx * dx + dy * dy) as i64,
            });
        }
    }
    out.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.key.cmp(&b.key)));
    out
}

/// 第一鍵後：按第二鍵分支各自編號，先把「將來要按哪顆」預覽出來。
pub fn nav_label_preview_marks(hits: &[NavLabelHit], labels: &str) -> Vec<NavLabelMark> {
    let set: Vec<char> = labels.chars().collect();
    if set.is_empty() { return Vec::new(); }
    let mut subs: BTreeMap<char, Vec<&NavLabelHit>> = BTreeMap::new();
    for h in hits { subs.entry(h.ch2).or_default().push(h); }
    let mut out = Vec::new();
    for sub in subs.values() {
        for (i, h) in sub.iter().enumerate() {
            out.push(NavLabelMark {
                key: h.key.clone(), ch2: h.ch2,
                label: set[i % set.len()], group: i / set.len(), concealed: false,
            });
        }
    }
    out
}

/// 第二鍵後：配置正式標籤。Leap 口徑——剩余目標數 ≤ 安全標籤數就直接跳第一顆。
pub fn nav_label_plan(
    hits: &[NavLabelHit],
    ch2: char,
    labels: &str,
    safe: &str,
    allow_autojump: bool,
) -> NavLabelPlan {
    let filtered: Vec<&NavLabelHit> = hits.iter().filter(|h| h.ch2 == ch2).collect();
    let safe_len = safe.chars().count();
    let mut autojump = allow_autojump && !filtered.is_empty()
        && safe_len > 0 && filtered.len().saturating_sub(1) <= safe_len;
    let src = if labels.is_empty() { safe } else if autojump { safe } else { labels };
    let set: Vec<char> = src.chars().collect();
    if set.is_empty() { autojump = true; }
    let mut marks = Vec::new();
    for (i, h) in filtered.iter().enumerate() {
        let idx = if autojump { i.saturating_sub(1) } else { i };
        marks.push(NavLabelMark {
            key: h.key.clone(), ch2: h.ch2,
            // 自動跳的那顆不需要按鍵，留空由繪製端畫成實心選中框。
            label: if autojump && i == 0 { '\0' } else { set[idx % set.len()] },
            group: idx / set.len(), concealed: false,
        });
    }
    let groups = marks.iter().map(|m| m.group + 1).max().unwrap_or(1);
    NavLabelPlan { marks, autojump, groups }
}

/// rects: (key, 標籤 chip 矩形, 磚標題帶矩形)。衝突一律收成圓點，不做錯位顯示。
pub fn nav_label_resolve_conflicts(marks: &mut [NavLabelMark], rects: &[(String, egui::Rect, egui::Rect)]) {
    // 必須是冪等的「依當前幾何重算」：呼叫端每幀從上一幀 marks 克隆再解一次，
    // 若只設 true 不復位，標籤一旦被遮蔽就永遠是圓點，視角移開也不會恢復。
    for m in marks.iter_mut() { m.concealed = false; }
    let at: Vec<Option<(egui::Rect, egui::Rect)>> = marks.iter()
        .map(|m| rects.iter().find(|(k, _, _)| k == &m.key).map(|(_, c, t)| (*c, *t)))
        .collect();
    for i in 0..marks.len() {
        if marks[i].label == '\0' { continue; }
        let Some((ci, ti)) = at[i] else { continue; };
        for j in 0..i {
            let Some((cj, tj)) = at[j] else { continue; };
            if marks[j].label == '\0' || marks[j].concealed { continue; }
            if ci.intersects(cj) || ci.intersects(tj) {
                marks[i].concealed = true;
                break;
            }
            if cj.intersects(ti) { marks[j].concealed = true; }
        }
    }
}

/// 遍歷步進：到頭回繞（leap.nvim `traversal_get_new_idx` 的 wrap 語意）。
pub fn nav_traverse_step(idx: usize, delta: i32, len: usize) -> usize {
    if len == 0 { return 0; }
    (idx as i64 + delta as i64).rem_euclid(len as i64) as usize
}

/// 導覽標籤瞬跳的執行期狀態。只放螢幕層候選與遍歷位置，一律不進 cfg。
#[derive(Clone, Debug)]
pub struct NavLabelJump {
    /// 0＝等第一鍵；1＝已看見預覽、等第二鍵；2＝已選目標／遍歷中。
    pub phase: u8,
    pub ch1: char,
    pub hits: Vec<NavLabelHit>,
    pub marks: Vec<NavLabelMark>,
    /// 上一幀的 chip／標題帶矩形，供按鍵前先解衝突。
    pub rects: Vec<(String, egui::Rect, egui::Rect)>,
    pub idx: usize,
    pub group: usize,
    pub groups: usize,
    pub traverse: bool,
    /// true＝visit 模式：記住原視角，操作後 Esc 回原位。
    pub visit: bool,
}

impl NavLabelJump {
    pub fn new(visit: bool) -> Self {
        Self {
            phase: 0, ch1: '\0', hits: Vec::new(), marks: Vec::new(), rects: Vec::new(),
            idx: 0, group: 0, groups: 1, traverse: false, visit,
        }
    }
}

/// 運行時文件模式狀態（隔離模式，不污染圖片 cfg.view／filter／sel）。
#[derive(Debug, Default)]
pub struct DocUi {
    /// 是否處於文件模式。
    pub open: bool,
    /// 文件模式主頁：true＝顯示文件專屬落地主頁（收藏夾磚／磁碟根目錄／常用資料夾），
    /// false＝進入雙視窗瀏覽。主頁收藏走 cfg.doc_home_favs，與瀏覽頁 cfg.doc_groups 完全隔離。
    /// 與圖片模式的 app.home 是兩個不同欄位，互不影響。
    pub home: bool,
    /// 從主頁收藏磚點進去時，正在看的主頁收藏夾 id（查 cfg.doc_home_favs）。
    /// None＝一般瀏覽；瀏覽頁「收藏」tab 仍走 cfg.doc_groups，兩者互不干擾。
    pub home_fav_open: Option<u64>,
    /// 主頁「磁碟／根目錄」區的本機磁碟快取（進入主頁時枚舉一次，不每幀探測）。
    pub home_drives: Vec<String>,
    /// 主頁收藏磚右鍵選單錨點：(group id, x, y)。
    pub home_fav_ctx: Option<(u64, f32, f32)>,
    /// 主頁收藏磚就地改名：(group id, 草稿)。
    pub home_fav_ren: Option<(u64, String)>,
    // ── 完整主頁系統（與圖片主頁 app.home_* 完全隔離）──────────────────
    /// 文件主頁目前頁（手勢／滾輪／頁碼點翻頁）。
    pub home_page: usize,
    /// 本幀每頁可容納的磚數（由可用寬度現算）。
    pub home_cap: usize,
    /// 拖曳期的即時水平位移（正＝向右拖＝上一頁）。
    pub home_swipe: Option<f32>,
    pub home_flip_dir: f32,
    pub home_fx_t: f32,
    pub home_fx_dir: f32,
    /// 滾輪翻頁的節流時間戳。
    pub home_t: f64,
    pub home_sel: Option<u64>,
    pub home_multi: Vec<u64>,
    /// 主頁內部拖曳：(磚 id, 抓取偏移 x, 抓取偏移 y)。與系統檔案拖放無關。
    /// 拖起的主頁磚（可多選）：(磚 id 清單, 指標在磚內偏移)。
    pub home_drag: Option<(Vec<u64>, f32, f32)>,
    // ── 文件主頁：盒子運行時狀態（與圖片 app.home_box_* / box_* 完全隔離）──
    /// 整盒拖曳：(盒名, 抓取偏移 x, 抓取偏移 y)。
    pub doc_home_box_drag: Option<(String, f32, f32)>,
    /// 盒子面板縮放：(盒名, 邊角碼, 起始指針 x, y, 起始寬, 高)。
    pub doc_home_box_resize: Option<(String, u8, f32, f32, f32, f32)>,
    /// 盒子標題右鍵選單：(盒名, 螢幕座標)。
    pub doc_box_menu: Option<(String, egui::Pos2)>,
    /// 盒子改名的輸入框：(舊名, 草稿)。
    pub doc_box_ren: Option<(String, String)>,
    /// 新建盒子的命名輸入框草稿（取消命名限制：新建時就能自己命名，不再只用「新盒子 N」）。
    pub doc_box_new_edit: Option<String>,
    /// 盒子拖到邊緣翻頁計時：(頁號或 usize::MAX 表鎖定, 進入時間, 方向 −1/1)。
    pub doc_box_edge_hold: Option<(usize, f64, i8)>,
    /// 主頁空白右鍵選單錨點。
    pub home_bg_menu: Option<egui::Pos2>,
    /// 唯讀磚右鍵選單記下的路徑（磁碟／根目錄／常用資料夾）。
    pub home_ctx_path: Option<String>,
    /// 主頁收藏 ViewGroup 展開（完整容器特效）；key＝cfg.doc_home_favs 的 group id。
    pub home_exp: Option<u64>,
    pub home_exp_t: f64,
    pub home_exp_a: Option<egui::Rect>,
    pub home_exp_close: Option<(u64, f64)>,
    pub home_exp_pg: usize,
    /// 專用分頁：all＝全部文件，fav＝收藏群組。
    pub tab: String,
    /// 檢視：icons_large／icons_small／list／details（檔案管理器通用四種；
    /// 不套用圖片模式的普通／網格／自適應／瀑布流）。
    pub view: String,
    /// 縮圖懸停：(路徑, 進入時刻, 貼合的格子矩形)；350ms 後預覽（影片平鋪全部關鍵幀）。
    /// 純執行期，不進 cfg、不寫任何 sidecar。
    pub thumb_hover: Option<(PathBuf, f64, egui::Rect)>,
    pub thumb_hover_seen: bool,
    /// 關鍵字搜尋草稿（由 Ctrl+F 喚起的浮層輸入，非常駐功能區；地址欄放大鏡按鈕已移除）。
    pub search: String,
    /// 搜尋框是否需要抓焦點（Ctrl+F）。
    pub search_focus: bool,
    /// 搜尋浮層是否展開；anchor 存彈出位置（文件模式專用）。
    pub search_open: bool,
    pub search_anchor: Option<(f32, f32)>,
    /// 排序鍵：name／type／size／modified。單鍵舊口徑，仍在會話快照與非 Details 視圖生效。
    pub sort_key: String,
    pub sort_desc: bool,
    /// 多列排序規則（空＝沿用 sort_key／sort_desc 單鍵）。Details 表頭 Shift+點追加。
    pub sort_rules: Vec<DocSortRule>,
    /// Details 視圖列寬：依序＝類型／大小／修改日期；名稱吃掉剩餘寬度。
    /// 空＝用內建預設，拖過分隔線後寫入並隨資料夾視圖記憶持久化。
    pub col_widths: Vec<f32>,
    /// 分組欄位：空／type／date／ext／name；只有清單與詳細視圖分組。
    pub group_by: String,
    /// 已折疊的組名；隨資料夾視圖一起存，進出資料夾不失憶。
    pub collapsed_groups: Vec<String>,
    /// 分組選單錨點（表頭「分組」鈕）。
    pub group_menu: Option<(f32, f32)>,
    /// 目前選中的群組 id；None＝全部。
    pub active_group: Option<u64>,
    pub docs: Vec<DocEntry>,
    pub scanned: bool,
    /// 背景掃描：進入模式不阻塞 UI 執行緒；結果由 doc_poll_scan 收取。
    pub scan_rx: Option<std::sync::mpsc::Receiver<Vec<DocEntry>>>,
    pub scan_busy: bool,
    /// 文件模式專用收藏落點（與圖片模式的 col_rects／col_blank 完全隔離）。
    pub fav_rects: Vec<(u64, egui::Rect)>,
    pub fav_blank: Vec<egui::Rect>,
    /// 收藏帶捲動與選中的群組（只屬文件模式）。
    pub fav_scroll: f32,
    pub fav_sel: Option<u64>,
    /// 收藏項（磚）右鍵選單：(收藏路徑, 是否容器, 螢幕座標)。
    /// 群組級右鍵走 group_ctx（子標籤帶），這裡不再留永不打開的 fav_ctx/fav_ren 空殼。
    pub fav_item_ctx: Option<(String, bool, f32, f32)>,
    /// 收藏磚的單擊選中態（全軟件統一：單擊只選中、雙擊才開啟）。
    /// key 帶前綴區分來源：路徑＝收藏帶／展開卡，grp:{id}＝主頁收藏群組，home:{path}＝主頁展開卡。
    pub fav_item_sel: Option<String>,
    /// 容器磚就地改名：(收藏路徑, 草稿)。
    pub fav_item_ren: Option<(String, String)>,
    /// 「移到收藏夾」待放來源收藏路徑；點目標容器後寫 parent。
    pub fav_move: Option<String>,
    // ── 容器磚展開特效（照圖片模式 draw_col_expand，數據走 doc_groups）─────
    /// 正在展開的容器：（群組 id, 收藏項 id）。None＝收合。
    pub fav_exp: Option<(u64, u64)>,
    /// 展開動畫起始時間（0.30s 開合）。
    pub fav_exp_t: f64,
    /// 展開時該磚在螢幕上的矩形（面板由此「漲」出）；None＝用螢幕中心。
    pub fav_exp_a: Option<egui::Rect>,
    /// 反向收合中：（原展開項, 起始時間）。
    pub fav_exp_close: Option<((u64, u64), f64)>,
    /// 展開面板的頁碼（每頁 12 項）。
    pub fav_exp_pg: usize,
    pub msg: Option<(String, f64)>,
    /// 雙欄狀態：左／右各一份獨立標籤與過濾；作用欄索引。
    pub panes: [DocPane; 2],
    pub active_pane: usize,
    /// 設定框開關、右鍵選單暫存狀態與錨點座標。
    pub doc_set_open: bool,
    pub doc_ctx_open: bool,
    pub doc_ctx_pos: Option<(f32, f32)>,
    /// 這次右鍵點在檔案清单空白處（沒選任何項目）：菜單改畫 Windows 資源管理器
    /// 空白處同款（貼上／查看▸／排序方式▸／分組依據▸／新建▸／內容／顯示更多選項）。
    pub doc_ctx_blank: bool,
    /// 右鍵選單當下所點的欄（貼上／落地落到該欄，而非作用欄）。
    pub doc_ctx_pane: usize,
    /// 瀏覽標籤右鍵選單（標籤上／標籤旁空白兩處共用）：開關、貼附點、所屬欄、
    /// 所點標籤（None＝點在標籤旁空白）、以及原地命名暫存。
    /// tab_ctx_rename_pin：false＝保存會話（只寫會話管理）；true＝訂選會話（同份資料＋pinned 投影到 ribbon）。
    pub tab_ctx_open: bool,
    pub tab_ctx_pos: Option<(f32, f32)>,
    pub tab_ctx_pane: usize,
    pub tab_ctx_tab: Option<usize>,
    pub tab_ctx_rename: Option<String>,
    pub tab_ctx_rename_pin: bool,
    /// 瀏覽標籤右鍵選單的滾輪偏移（選單項超螢幕時滾動到達，每次開選單重設）。
    pub tab_ctx_scroll: f32,
    /// 設定窗「會話 · 管理」葉裡原地改名中的會話索引與暫存文字。
    pub session_ren_idx: Option<usize>,
    pub session_ren_text: String,
    /// 會話管理樹拖拽：起手 id、目前落在哪個 id（None＝頂層空白）、起手螢幕位置。
    pub session_drag_id: Option<u64>,
    pub session_drop_id: Option<Option<u64>>,
    pub session_drag_origin: Option<(f32, f32)>,
    /// 展開中的群組 id 集合（收合只影響顯示，不改資料）。
    pub session_open_groups: Vec<u64>,
    // ── 會話回收桶／導入導出／恢復策略（DC + Pulse 借鑑）────────────────
    /// 管理頁目前選中的會話索引（恢復策略編輯面板跟著它走）。
    pub session_focus_idx: Option<usize>,
    /// 是否展開回收桶區。
    pub session_trash_open: bool,
    /// 導入對話框展開／草稿文字（貼上 JSON 檔的路徑，避免引入 rfd 依賴）。
    pub session_import_open: bool,
    pub session_import_path: String,
    /// 導入結果提示（成功／失敗筆數）。
    pub session_io_msg: String,
    // ── 壓縮：設定值落在 cfg.doc_zip（會存檔），這裡只放執行期狀態 ──────────
    pub zip_busy: bool,
    pub zip_rx: Option<std::sync::mpsc::Receiver<crate::doczip::ZipMsg>>,
    /// 設定框左側分類（檢視／開啟方式／收藏／自動判定／雙欄／壓縮）。
    pub doc_set_tab: String,
    /// 功能區「壓縮選項」浮層面板開關（不佔功能區版面）。
    pub zip_panel_open: bool,
    /// 壓縮設定浮層內的分類頁簽（照 PeaZip：加入／輸出／加密／方案／工具；工具含內核＋記錄）。
    pub zip_set_tab: String,
    /// 獨立「新增／編輯壓縮方案」對話框自己的分類頁簽：與設定窗的 zip_set_tab 分離，
    /// 兩邊各記各的目前頁，切換互不干擾。
    pub zip_dialog_tab: String,
    /// 文件模式功能區目前選項卡：常用／壓縮。
    pub doc_ribbon_tab: String,
    /// 功能區展開／收合（照 deckcraft ribbon.rs 的 ui.ribbon_collapsed）。
    /// 收合時整條白卡不畫，只留頁籤條＋4px，騰出的高度全讓給雙視窗。
    /// 與圖片模式的 cfg.rib_collapsed 完全獨立，互不影響。
    pub rib_collapsed: bool,
    /// 融合 Rove / Pulse / ZSDesk 常用功能後的狀態 ────────────────────
    /// 撤銷／重做堆疊（最近 20 筆檔案操作）。
    pub undo: Vec<crate::docops::DocUndoOp>,
    pub redo: Vec<crate::docops::DocUndoOp>,
    /// 暫存盤：跨目錄／跨分頁收集的路徑（只記參照，不搬檔）。
    pub stage: Vec<String>,
    pub stage_cut: bool,
    /// 功能區「暫存盤」主標籤下的子標籤：收集／清單／落地。
    pub stage_ribbon_sub: String,
    /// 單／雙欄排版（預設雙欄；執行期狀態，不存檔）。
    pub dual: bool,
    /// 分頁拖曳：(來源欄, 來源分頁索引)；None＝沒在拖。可跨欄搬移。
    pub tab_drag: Option<(usize, usize)>,
    /// 多欄瀏覽器拖出資料夾時，指針停在哪一欄的「分頁旁空白／＋」上（開新分頁落點）。
    pub tab_new_drop: Option<usize>,
    /// 兩欄清單的捲動偏移（供拖到邊緣自動捲動；每幀與 ScrollArea 雙向同步）。
    pub list_scroll: [f32; 2],
    /// 本幀指標下的分頁 (目標欄, 目標索引)；跨欄命中＝搬移。
    pub tab_drop_hit: Option<(usize, usize)>,
    /// 批次重新命名面板草稿。
    pub ren_open: bool,
    pub ren_find: String,
    pub ren_repl: String,
    pub ren_ignore_case: bool,
    pub ren_tpl: String,
    pub ren_start: u64,
    pub ren_width: usize,
    pub ren_scope_name: bool,
    pub ren_scope_ext: bool,
    pub ren_plans: Vec<crate::docops::RenamePlan>,
    /// 網址列（目前路徑）就地編輯草稿：(欄號, 草稿)；None＝沒在編輯。
    pub addr_edit: Option<(usize, String)>,
    /// 地址欄層級／磁碟彈窗：(欄號, 基底路徑, 錨點 x, y)。
    pub addr_pop: Option<(usize, String, f32, f32)>,
    /// 進入就地編輯時是否要抓焦點並全選。
    pub addr_focus: bool,
    /// 地址欄右鍵選單錨點（照圖片模式 dialog.rs::addr_ctx_menu）。
    /// (欄號, 螢幕座標)；None＝沒開選單。
    pub addr_menu: Option<(usize, egui::Pos2)>,
    /// 開選單當下是否處於就地編輯態（決定了功能表是「路徑選單」還是「編輯選單」）。
    pub addr_menu_edit: bool,
    /// 右鍵按下那一刻文字框的選取範圍（char 索引）；開單會掉焦點，先快取。
    pub addr_sel: Option<(usize, usize)>,
    /// 選取範圍的上一幀快取（右鍵當幀 egui 會清掉反白，靠它保住複製內容）。
    pub addr_sel_cache: Option<(usize, usize)>,
    /// 地址欄編輯態的剪貼板草稿（貼上／開啟剪貼簿中的路徑用）。
    pub addr_clip: Option<String>,
    /// 地址欄「▼」常用位置下拉：(欄號, 錨點 x, y)；None＝沒開。
    /// 導航型：點路徑項跳本欄，绝不碰縮圖瀏覽區。
    pub addr_dd: Option<(usize, f32, f32)>,
    /// 下拉中「收藏欄 ▶」是否飛出子層；同時只飛一層。
    pub addr_dd_fav_open: bool,
    /// 下拉菜單溢出捲動偏移（每幀 clamp 到面板邊緣）。
    pub addr_dd_scroll: f32,
    /// 右鍵「收藏 ▶」原地命名是否為收藏（false＝會話命名）；分流提交目標。
    pub tab_ctx_fav_rename: bool,
    /// 設定窗「菜單收藏 · 管理」：選中的 (群組索引, 項目索引)；項目 None＝選群組。
    pub addr_fav_sel: Option<(usize, Option<usize>)>,
    /// 原地改名：(群組索引, 項目索引 None＝改群組名)＋草稿。
    pub addr_fav_ren: Option<(usize, Option<usize>, String)>,
    /// 收藏樹拖拽：(群組索引, 項目索引, 項目 id)／目前落點／起手座標。
    pub addr_fav_drag: Option<(usize, usize, u64)>,
    pub addr_fav_drop: Option<AddrFavDrop>,
    pub addr_fav_drag_origin: Option<(f32, f32)>,
    /// 自動對新增收藏項目排序（右鍵加入時用）。
    pub addr_fav_auto_sort: bool,
    /// 設定窗「菜單收藏」樹的就近右鍵選單：(群組索引, 項目索引 None＝群組, x, y)。
    pub addr_fav_ctx: Option<(usize, Option<usize>, f32, f32)>,
    /// 收藏群組葉籤：正在改名的群組 id＋草稿；None＝沒在改名。
    pub group_ren: Option<(u64, String)>,
    /// 群組葉籤右鍵選單錨點：(group id, x, y)；None＝選單關閉。
    pub group_ctx: Option<(u64, f32, f32)>,

    // ── 融合 Double Commander 常用功能後的狀態 ──────────────────────────
    /// 常用目錄面板開關（DC Hot Directories）：一鍵跳到常去資料夾，存 cfg.doc_hot_dirs。
    pub hotdir_open: bool,
    /// 校驗和面板開關（DC checksum：SHA-256／SHA-512）。
    pub hash_open: bool,
    /// 校驗和演算法索引（0＝SHA-256，1＝SHA-512）。
    pub hash_algo: usize,
    /// 校驗和計算結果。
    pub hash_results: Vec<crate::docops::HashResult>,
    /// 目錄比較面板開關（DC Synced dirs）：比較左右兩欄目前資料夾。
    pub diff_open: bool,
    /// 目錄比較結果。
    pub diff_rows: Vec<crate::docops::DiffRow>,
    /// 目錄比較只顯示某一類（""＝全部／left／right／differ）。
    pub diff_filter: String,
    /// 批次改名要套用的大小寫轉換（DC fMultiRename 的大小寫功能）。
    pub ren_case: crate::docops::CaseMode,
    /// 狀態∶最近一次目錄統計的文字（DC「計算佔用空間」）。
    pub dir_stat_text: String,
    /// 工作階段相容殼開關（管理已整合進設定窗；保存只走右鍵選單）。
    pub session_open: bool,
    /// 「會話」主標籤目前的白板子頁（按卡片高度裝滿自動換頁）。
    pub session_sub: usize,
    /// 會話「色塊子標籤帶」的橫向滾動偏移；色塊再多也靠滾輪到達，不丟棄。
    pub session_tab_off: f32,
    /// 色塊帶目前橫向鋪開的會話索引；None＝全部收合。同時只允許一個展開。
    pub session_hover: Option<usize>,
    /// ribbon 會話色塊右鍵選單：(真實會話下標, 右鍵座標)。就近載入／訂選／改名／刪除。
    pub session_tile_menu: Option<(usize, egui::Pos2)>,
    /// 會話色塊右鍵觸發的原地改名：(真實下標, 草稿)。與設定窗那份改名框各自獨立。
    pub session_tile_ren: Option<(usize, String)>,
    /// 會話色塊帶目前面板可用寬度；由 ribbon 每幀寫入，保存新會話跳頁時按同一寬度分頁。
    pub session_page_w: f32,
    /// 「方案速選」子標籤色塊帶的橫向滾動偏移（與會話帶各自獨立，不互相干擾）。
    pub zip_preset_tab_off: f32,
    /// 「密碼方案」子標籤色塊帶的橫向滾動偏移（與方案速選各自獨立）。
    pub zip_pw_tab_off: f32,
    /// 「方案速選」色塊帶空白處右鍵選單錨點：就近新增壓縮方案。
    pub zip_preset_blank_menu: Option<egui::Pos2>,
    /// 「密碼方案」色塊帶空白處右鍵選單錨點：就近新增密碼。
    pub zip_pw_blank_menu: Option<egui::Pos2>,
    /// 「方案速選」色塊磚右鍵選單：(真實方案下標, 錨點)。就近編輯／刪除該方案。
    pub zip_preset_tile_menu: Option<(usize, egui::Pos2)>,
    /// 「密碼方案」色塊磚右鍵選單：(真實密碼下標, 錨點)。就近編輯／刪除該密碼。
    pub zip_pw_tile_menu: Option<(usize, egui::Pos2)>,
    /// 方案速選磚「重命名」就地命名框：(真實方案下標, 草稿)。只改名稱、不碰方案內容。
    pub zip_preset_ren: Option<(usize, String)>,
    /// 密碼方案磚「重命名」就地命名框：(真實密碼下標, 草稿)。只改名稱、不碰密碼值。
    pub zip_pw_ren: Option<(usize, String)>,
    /// 壓縮設定對話框「密碼池」就地編輯：(真實池下標, 名稱草稿, 密碼草稿)。名稱與密碼都能改。
    pub zip_pw_edit: Option<(usize, String, String)>,

    // ── 操作特效（移植 Pulse ui_motion / item_check_motion / pane_header_animation）──
    /// 執行期動畫狀態：選取／hover 滑動、打勾 pop、複製確認、作用欄淡入、
    /// 搜尋列展開、新列 accent flash。不進 cfg、不存檔，僅文件模式使用。
    pub fx: crate::doceffects::DocFx,

    // ── 融合 asset-console 常用功能：重複檔偵測＋操作歷史 ────────────────────
    /// 重複檔案面板開關（依取樣指紋分組；保留一檔、其餘進回收桶）。
    pub dup_open: bool,
    /// 重複檔案掃描結果。
    pub dup_groups: Vec<crate::docops::DupGroup>,
    /// 重複檔案面板目前展開的群組索引。
    pub dup_expanded: Option<usize>,
    /// 操作歷史面板開關（唯讀顯示 undo/redo 堆疊＋最近操作）。
    pub hist_open: bool,

    // ── 融合 FileOrganizer 分裝箱（僅文件模式；與收藏夾拖曳完全隔離）────────
    /// 「分裝箱」主標籤下的子標籤：箱子／管理／回收桶。
    pub box_ribbon_sub: String,
    /// 目前拖曳中的箱子 task（None＝沒在拖）。只由文件模式讀寫。
    pub box_drag: Option<DocBoxDrag>,
    /// 右拖／Alt+拖放手後的動作選擇浮層：(落點 id, 來源路徑, 來源欄, 錨點 x, 錨點 y)。
    /// 只存執行期資料；選了哪一項才寫 cfg／搬檔。
    pub box_drop_menu: Option<(String, Vec<String>, usize, f32, f32)>,
    /// 本幀是否由右鍵起拖；用來抑制同一次右鍵的普通選單。
    pub box_right_drag: bool,
    /// 彈簧資料夾：(路徑, 開始停留時間, 已展開過)。拖過資料夾 0.5 秒自動進那一層。
    pub spring_hover: Option<(String, f64, bool)>,
    /// 本幀註冊的資料夾行：(路徑, 矩形, 欄號)；同時供行級落點與彈簧展開使用。
    pub doc_row_targets: Vec<(String, egui::Rect, usize)>,
    /// 目前指標下的箱子 id（"__recycle__"＝系統回收桶）。
    pub box_drop_hit: Option<String>,
    /// 放開幀指標被清掉時的上一幀命中（同收藏夾的 col_last_hit 兜底）。
    pub box_last_hit: Option<String>,
    /// 本幀箱子磚的命中矩形（id, [x, y, w, h]），只供拖放幾何判定。
    pub box_targets: Vec<(String, [f32; 4])>,
    /// 三／四欄路徑瀏覽器（收藏／分裝箱拖入用；與圖片模式各自獨立）。
    pub browse: crate::pathbrowse::PathBrowse,
    /// 新增／編輯箱子表單開關與草稿。
    pub box_edit_open: bool,
    pub box_edit_id: Option<u64>,
    pub box_edit_name: String,
    pub box_edit_path: String,
    pub box_edit_remark: String,
    pub box_edit_color: usize,
    /// 刪除確認：(路徑清單, 風險提示)。提示由 danger.rs 統一算出（含被篩選隱藏的勾選）。
    pub delete_confirm: Option<(Vec<PathBuf>, String)>,
    /// 每欄上一次所在的資料夾；換資料夾時先存舊視圖再還原新視圖。
    pub doc_view_dir: Vec<String>,
    /// 功能主標籤拖到瀏覽標籤區：拖曳中的功能 key 與落點（複製成瀏覽葉）。
    pub ribbon_tab_drag: Option<String>,
    pub ribbon_tab_drop: Option<(usize, usize)>,
    /// 雙欄分割條比例（0.2–0.8）；雙擊對調兩欄，拖動調寬。
    pub pane_split: f32,

    /// 文件主頁盒子懸停卷起（ZSDesk peek）：(盒名, 進/離時刻, 是否仍懸停)。純運行期。
    pub doc_home_box_roll: Option<(String, f64, bool)>,
    /// 文件主頁盒子最近一次折疊切換時刻：(盒名, 時刻)；抑制雙擊第一下展開被第二下收起。
    pub doc_home_toggle_at: Option<(String, f64)>,
    /// 上一幀文件盒子命中矩形 (盒名, x0, y0, x1, y1)；供 peek 懸停判定。
    pub doc_home_box_hit_prev: Vec<(String, f32, f32, f32, f32)>,

    // ── 多欄瀏覽器：懸停預覽＋兩字符瞬跳（從導覽移植；純運行期，不進 cfg、不碰磁碟）──
    /// 懸停預覽：(完整路徑, 是否釘住)；約 350ms 後才出，釘住後不隨滑鼠移開收起。
    pub nav_preview: Option<(String, bool)>,
    /// 懸停計時：(完整路徑, 進入時刻)。
    pub nav_hover_since: Option<(String, f64)>,
    /// 預覽內容快取：(路徑, 內容行)；同一項目不重複讀檔。
    pub nav_preview_cache: Option<(String, Vec<String>)>,
    /// leap 式兩字符標籤瞬跳；(None＝未啟用)。只活在本工作階段。
    pub nav_label_jump: Option<NavLabelJump>,
}

impl DocUi {
    /// 作用欄的有效選取（多選優先，其次單選）。
    pub fn selected(&self) -> Vec<String> {
        self.panes[self.active_pane].selected()
    }

    /// 清掉作用欄選取。
    pub fn clear_sel(&mut self) {
        let p = self.active_pane;
        self.panes[p].clear_sel();
    }

    /// 兩欄選取全部清掉（退出模式／需要乾淨狀態時用）。
    pub fn clear_all_sel(&mut self) {
        for p in self.panes.iter_mut() {
            p.clear_sel();
        }
    }
}

/// 單一壓縮方案的參數（對應 BKPK 壓縮面板那一排欄位）。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ZipCfg {
    /// 格式：zip／7z。
    pub format: String,
    /// 級別 0–9。
    pub level: u32,
    /// ZIP：store／deflate；7Z：lzma2／lzma／copy／bzip2／deflate／ppmd／zstd。
    pub method: String,
    /// 固實（僅 7z）。
    pub solid: bool,
    /// 額外參數（原樣追加到 7z 命令列；內建引擎忽略）。
    pub extra: String,
    pub password: String,
    /// 隱藏壓縮檔內容（7z -mhe=on）。
    pub hide_names: bool,
    /// 自訂檔名開關＋模板。
    pub use_template: bool,
    pub template: String,
    /// 輸出目錄；空＝與來源同層。
    pub out_dir: String,
    /// 過濾（萬用字元，逗號分隔）。
    pub include: String,
    pub exclude: String,
    /// 子夾各包。
    pub sub_each: bool,
    /// 壓縮後刪除來源。
    pub del_src: bool,
    /// 密碼來源：none／manual／pool／random。
    #[serde(default = "d_pw_mode")]
    pub pw_mode: String,
    /// 密碼池第幾條（pw_mode=pool 時用）。
    #[serde(default)]
    pub pw_idx: usize,
    /// 隨機密碼長度（8／16／32）。
    #[serde(default = "d_pw_len")]
    pub pw_len: u32,
    /// 把密碼寫進成品檔名。
    #[serde(default)]
    pub pw_to_name: bool,
    /// 檔名密碼左右符號。
    #[serde(default = "d_pw_open")]
    pub pw_open: String,
    #[serde(default = "d_pw_close")]
    pub pw_close: String,
    /// 壓縮時若來源名帶「符號＋密碼」就抽出來當密碼（並從成品名去掉）。
    #[serde(default)]
    pub pw_strip: bool,
}

fn d_pw_mode() -> String { "none".into() }
fn d_pw_len() -> u32 { 16 }
fn d_pw_open() -> String { "【".into() }
fn d_pw_close() -> String { "】".into() }

/// 切換壓縮格式時的算法校正：功能區與設定框共用，避免兩邊選出不同組合。
/// ZIP 只認 store／deflate；7Z 遇到這兩個 ZIP 專用值就退回 lzma2。
pub fn zip_normalize_method(format: &str, method: &str) -> String {
    if format.eq_ignore_ascii_case("7z") {
        if matches!(method, "deflate" | "store") { "lzma2".into() } else { method.to_string() }
    } else if matches!(method, "deflate" | "store") {
        method.to_string()
    } else {
        "deflate".into()
    }
}

/// 密碼池增刪後校正選中序號；池空一律歸零，避免 job() 取到越界或不存在的條目。
pub fn zip_pool_clamp(idx: usize, len: usize) -> usize {
    if len == 0 { 0 } else { idx.min(len - 1) }
}

/// 色塊子標籤自動分頁（會話與壓縮方案共用）：不限制條數，一頁上限就是「標題佔滿右側面板」。
/// 全收合狀態下按標題實際寬度裝箱；放多少完全取決於標題長短，裝不下才多開「N 2／3…」。
pub fn doc_title_pages(titles: &[String], avail_w: f32) -> Vec<Vec<usize>> {
    let limit = avail_w.max(120.0);
    let mut pages: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0_f32;
    for (i, title) in titles.iter().enumerate() {
        let bw: f32 = title.chars()
            .map(|c| if c.is_ascii() { 6.5 } else { 11.5 }).sum::<f32>() + 20.0;
        let cur = pages.last_mut().unwrap();
        if !cur.is_empty() && used + bw > limit {
            pages.push(Vec::new());
            used = 0.0;
        }
        pages.last_mut().unwrap().push(i);
        used += bw;
    }
    pages
}

/// 投影分頁映射：會話 ribbon 只畫 pinned 投影，但色塊 id／雙擊載入／跳頁都要用
/// `cfg.doc_sessions` 的**真實下標**。`doc_title_pages` 對投影標題回傳的是投影內序號，
/// 必須映射回真實下標，否則會畫到別條會話、跳到不存在的頁。純函式便於單測。
pub fn doc_project_pages(seq_pages: &[Vec<usize>], real_idx: &[usize]) -> Vec<Vec<usize>> {
    seq_pages.iter()
        .map(|page| page.iter().filter_map(|&seq| real_idx.get(seq).copied()).collect())
        .collect()
}

/// 「方案速選」色塊展開時的四欄參數摘要；與 UI 分離，Pure 函式便於單測。
/// 每欄一條直排分類名＋最多三行，值保持完整，顯示時才截斷並由 hover 補全。
pub fn zip_preset_summary(cfg: &ZipCfg, pool_len: usize) -> Vec<(&'static str, Vec<String>)> {
    let yn = |b: bool| if b { "開".to_string() } else { "關".to_string() };
    let pw = match cfg.pw_mode.as_str() {
        "manual" => "手填".to_string(),
        "pool" if pool_len == 0 => "池空".to_string(),
        "pool" => format!("池 {}", zip_pool_clamp(cfg.pw_idx, pool_len) + 1),
        "random" => format!("隨機 {}", cfg.pw_len),
        _ => "無".to_string(),
    };
    let flt = match (cfg.include.trim().is_empty(), cfg.exclude.trim().is_empty()) {
        (true, true) => "無".to_string(),
        (true, false) => format!("排除 {}", cfg.exclude),
        (false, true) => format!("只收 {}", cfg.include),
        (false, false) => format!("收 {}／排 {}", cfg.include, cfg.exclude),
    };
    vec![
        ("概覽", vec![
            format!("格式 {}", cfg.format.to_uppercase()),
            format!("級別 {}", cfg.level),
            format!("算法 {}", cfg.method),
        ]),
        ("打包", vec![
            format!("固實 {}", yn(cfg.solid)),
            format!("子夾各包 {}", yn(cfg.sub_each)),
            format!("刪來源 {}", yn(cfg.del_src)),
        ]),
        ("輸出", vec![
            format!("目錄 {}", if cfg.out_dir.trim().is_empty() { "同層".into() } else { cfg.out_dir.clone() }),
            format!("模板 {}", if cfg.use_template { cfg.template.clone() } else { "關".into() }),
            format!("過濾 {}", flt),
        ]),
        ("保密", vec![
            format!("密碼 {}", pw),
            format!("隱藏檔名 {}", yn(cfg.hide_names)),
            format!("寫入檔名 {}", yn(cfg.pw_to_name)),
        ]),
    ]
}

/// 壓縮方案鈕的拖放落點 id → 方案序號；只認完整 `__zip_preset|N`，其他 id 一律不觸發壓縮。
pub fn zip_preset_drop_index(id: &str) -> Option<usize> {
    id.strip_prefix("__zip_preset|")?.parse::<usize>().ok()
}

/// 密碼方案色塊的拖放落點 id → 密碼池序號；只認完整 `__pw_preset|N`。
/// 與壓縮方案分開，拖到密碼磚是「用這條密碼＋目前方案壓縮」，不是「用第 N 份方案」。
pub fn pw_preset_drop_index(id: &str) -> Option<usize> {
    id.strip_prefix("__pw_preset|")?.parse::<usize>().ok()
}

/// 7z 內核是否存在（路徑統一去空白，避免手貼路徑帶空格被誤判為未設）。
pub fn zip_sevenz_exists(path: &str) -> bool {
    let t = path.trim();
    !t.is_empty() && std::path::Path::new(t).is_file()
}

impl Default for ZipCfg {
    fn default() -> Self {
        Self {
            format: "zip".into(),
            level: 6,
            method: "deflate".into(),
            solid: false,
            extra: String::new(),
            password: String::new(),
            hide_names: false,
            use_template: false,
            template: "${NAME}.zip".into(),
            out_dir: String::new(),
            include: String::new(),
            exclude: String::new(),
            sub_each: false,
            del_src: false,
            pw_mode: "none".into(),
            pw_idx: 0,
            pw_len: 16,
            pw_to_name: false,
            pw_open: "【".into(),
            pw_close: "】".into(),
            pw_strip: false,
        }
    }
}

/// 密碼池裡的一條（名稱＋密碼）。
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct PwEntry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pw: String,
}

/// 壓縮記錄一條：時間、成品路徑、當時用的密碼（隨機密碼靠這找回）。
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ZipRec {
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub out: String,
    #[serde(default)]
    pub pw: String,
}

/// 一個「方案」＝命名好的壓縮設定；右鍵菜單的壓縮選項就是這些名字。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ZipPreset {
    pub name: String,
    #[serde(default)]
    pub cfg: ZipCfg,
}

/// 文件模式壓縮設定總成（存檔）。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DocZip {
    /// 7z.exe 路徑；空＝只用內建 ZIP 引擎。
    #[serde(default)]
    pub sevenz: String,
    /// 目前正在編輯／使用的方案索引。
    #[serde(default)]
    pub active: usize,
    /// 方案清單；至少一個（舊設定檔補「預設」）。
    #[serde(default)]
    pub presets: Vec<ZipPreset>,
    /// 密碼池（可增減，不限條數）。
    #[serde(default)]
    pub pool: Vec<PwEntry>,
    /// 最近壓縮記錄（含密碼，最多留 100 條）。
    #[serde(default)]
    pub log: Vec<ZipRec>,
}

impl Default for DocZip {
    fn default() -> Self {
        Self {
            sevenz: String::new(),
            active: 0,
            presets: vec![ZipPreset { name: "預設".into(), cfg: ZipCfg::default() }],
            pool: Vec::new(),
            log: Vec::new(),
        }
    }
}

impl DocZip {
    /// 目前方案的顯示名（給功能區按鈕用）。
    pub fn cur_name(&self) -> String {
        self.presets.get(self.active).map(|x| x.name.clone()).unwrap_or_else(|| "未命名".into())
    }

    /// 舊檔／空清單自動補一個「預設」方案。
    pub fn ensure(&mut self) {
        if self.presets.is_empty() {
            self.presets.push(ZipPreset { name: "預設".into(), cfg: ZipCfg::default() });
        }
        if self.active >= self.presets.len() { self.active = 0; }
    }

    /// 新增一份壓縮方案（空白右鍵「新建壓縮方案」與「方案」子標籤共用同一口徑）。
    /// 名字走 unique_zip_preset_name，刪過方案後不撞名；新增即刻切為目前方案。
    pub fn add_preset(&mut self) -> usize {
        let name = Self::unique_zip_preset_name(&self.presets, "方案 1");
        self.presets.push(ZipPreset { name, cfg: ZipCfg::default() });
        self.active = self.presets.len() - 1;
        self.active
    }

    /// 新增一條密碼（空白右鍵「新增密碼」與設定窗「＋ 加一條密碼」共用）。
    /// 名字避開已有條目（刪中間再新增不撞名），但不自動帶值——空密碼等於不加密，由使用者填。
    pub fn add_pw(&mut self) -> usize {
        let base = self.pool.len() + 1;
        let mut n = base;
        loop {
            let name = format!("密碼 {}", n);
            if !self.pool.iter().any(|e| e.name == name) {
                self.pool.push(PwEntry { name, pw: String::new() });
                return self.pool.len() - 1;
            }
            n += 1;
        }
    }

    /// 刪除一份壓縮方案（右鍵「刪除壓縮方案」與設定窗共用）。
    /// 至少留一份；active 越界或指向被刪項時夾回合法範圍。
    pub fn remove_preset(&mut self, idx: usize) -> bool {
        if self.presets.len() <= 1 || idx >= self.presets.len() { return false; }
        self.presets.remove(idx);
        // 被刪項之前的 active 不變；之後的 -1；正好指向被刪項的夾到新的末項。
        self.active = if self.active > idx {
            self.active - 1
        } else if self.active == idx {
            self.active.min(self.presets.len() - 1)
        } else {
            self.active
        };
        true
    }

    /// 刪除一條密碼（右鍵「刪除密碼」與設定窗共用）。
    /// 關鍵：所有用密碼池的方案其 pw_idx 都指向 pool 下標，刪中間一條會讓後面的方案全指錯。
    /// 被刪索引之前的保持不變，之後的統一 -1，正好指向被刪那條的夾到最後一條。
    pub fn remove_pw(&mut self, idx: usize) -> bool {
        if idx >= self.pool.len() { return false; }
        self.pool.remove(idx);
        let n = self.pool.len();
        for p in self.presets.iter_mut() {
            if p.cfg.pw_mode == "pool" {
                p.cfg.pw_idx = if p.cfg.pw_idx == idx {
                    n.saturating_sub(1)
                } else if p.cfg.pw_idx > idx {
                    p.cfg.pw_idx - 1
                } else {
                    p.cfg.pw_idx.min(n.saturating_sub(1))
                };
                // 池刪空後 pool 模式取不到任何密碼，job() 只會拿到空字串＝靜默不加密。
                // 明確退回 none，與「池子是空的：等於不加密」提示一致。
                if n == 0 { p.cfg.pw_mode = "none".into(); }
            }
        }
        true
    }

    /// 新增／複製方案時找不重名的名字：刪除中間方案後照樣從小號往上補空位。
    /// 原本用 `presets.len()+1` 命名，刪過方案後會長出兩張同名方案，拖放／切換都分不清。
    pub fn unique_zip_preset_name(presets: &[ZipPreset], stem: &str) -> String {
        if !presets.iter().any(|p| p.name == stem) { return stem.to_string(); }
        // 「方案 1」被佔就遞增尾號成「方案 2」，不是「方案 1 2」；
        // 非數值尾綴（「… 副本」）才整段當字首往後補號。
        let prefix = stem.rsplit_once(' ')
            .and_then(|(p, n)| n.parse::<usize>().ok().map(|_| p))
            .unwrap_or(stem);
        for n in 1usize.. {
            let name = format!("{} {}", prefix, n + 1);
            if !presets.iter().any(|p| p.name == name) { return name; }
        }
        stem.to_string()
    }

    pub fn cur(&self) -> &ZipCfg {
        static FALLBACK: std::sync::OnceLock<ZipCfg> = std::sync::OnceLock::new();
        self.presets.get(self.active).map(|p| &p.cfg)
            .unwrap_or_else(|| FALLBACK.get_or_init(ZipCfg::default))
    }

    pub fn cur_mut(&mut self) -> &mut ZipCfg {
        self.ensure();
        let i = self.active.min(self.presets.len() - 1);
        &mut self.presets[i].cfg
    }

    /// 用指定方案組出背景任務參數。
    pub fn job(&self, idx: usize, srcs: Vec<std::path::PathBuf>) -> crate::doczip::ZipJob {
        let mut cfg = self.presets.get(idx).map(|p| &p.cfg).cloned().unwrap_or_default();
        // 密碼來源：無／手填／密碼池第 N 條／隨機（8、16、32 位）
        let pw = match cfg.pw_mode.as_str() {
            "pool" => self.pool.get(zip_pool_clamp(cfg.pw_idx, self.pool.len())).map(|e| e.pw.clone()).unwrap_or_default(),
            "random" => crate::doczip::gen_password(cfg.pw_len),
            "none" => String::new(),
            _ => cfg.password.clone(),
        };
        cfg.password = pw;
        crate::doczip::ZipJob {
            srcs,
            out_dir: { let t = cfg.out_dir.trim(); if t.is_empty() { None } else { Some(std::path::PathBuf::from(t)) } },
            use_template: cfg.use_template,
            template: if cfg.template.trim().is_empty() { "${NAME}.zip".into() } else { cfg.template.clone() },
            format: crate::doczip::Format::parse(&cfg.format),
            level: cfg.level,
            method: cfg.method.clone(),
            solid: cfg.solid,
            extra: cfg.extra.clone(),
            password: cfg.password.clone(),
            hide_names: cfg.hide_names,
            sub_each: cfg.sub_each,
            del_src: cfg.del_src,
            include: cfg.include.clone(),
            exclude: cfg.exclude.clone(),
            pw_to_name: cfg.pw_to_name || cfg.pw_mode == "random",
            pw_open: cfg.pw_open.clone(),
            pw_close: cfg.pw_close.clone(),
            pw_strip: cfg.pw_strip,
            sevenz: { let t = self.sevenz.trim(); if t.is_empty() { None } else { Some(std::path::PathBuf::from(t)) } },
        }
    }
}

// ---------------------------------------------------------------------------
// 掃描
// ---------------------------------------------------------------------------

/// 掃描範圍內的文件檔。壞檔／無權限略過，不回傳錯誤。
pub fn scan_docs(roots: &[PathBuf], ignore_dirs: &[String], now: f64) -> Vec<DocEntry> {
    let mut map: BTreeMap<String, DocEntry> = BTreeMap::new();
    let skip_dirs = [
        ".jhenhuajing", ".shutter", ".tsepic", ".chengming", ".git", ".svn",
        "node_modules",
    ];
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let walk = walkdir::WalkDir::new(root).max_depth(8);
        for e in walk.into_iter().filter_map(|e| e.ok()) {
            let p = e.path();
            if p.components().any(|c| {
                let s = c.as_os_str().to_string_lossy();
                skip_dirs.contains(&s.as_ref()) || s.starts_with('.')
            }) {
                continue;
            }
            if let Some(parent) = p.parent() {
                let parent_name = parent.file_name().map(|s| s.to_string_lossy().into_owned());
                if let Some(pn) = parent_name {
                    if ignore_dirs.iter().any(|d| d == &pn) {
                        continue;
                    }
                }
            }
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !DOC_EXTS.contains(&ext.as_str()) {
                continue;
            }
            let path = p.to_string_lossy().into_owned();
            if map.contains_key(&path) {
                continue;
            }
            let name = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            let meta = std::fs::metadata(p);
            let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = meta
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let kind = DocKind::from_ext(ext.as_str());
            map.insert(
                path.clone(),
                DocEntry {
                    path,
                    name,
                    ext,
                    size_bytes,
                    modified,
                    kind,
                    added: now,
                    is_dir: false,
                },
            );
        }
    }
    let mut out: Vec<DocEntry> = map.into_values().collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// 自然排序的一片：數字按數值，其餘按小寫文字／拼音。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NatPiece {
    Num(u64),
    Word(String),
}

/// 自然排序鍵：分段【數字→英文→中文／其他】，中文取拼音全拼。
/// 「第2章」落在「第10章」前面；中文不再按 Unicode 碼位亂排。
pub fn nat_sort_key(s: &str) -> (u8, Vec<NatPiece>) {
    let mut class = 3u8;
    for ch in s.chars() {
        if ch.is_ascii_digit() { class = 0; break; }
        if ch.is_ascii_alphabetic() { class = 1; break; }
        if ch.to_pinyin().is_some() { class = 2; break; }
    }
    let mut pieces: Vec<NatPiece> = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            let mut v = (ch as u8 - b'0') as u64;
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    v = v.saturating_mul(10).saturating_add(c as u64 - '0' as u64);
                    chars.next();
                } else { break; }
            }
            pieces.push(NatPiece::Num(v));
        } else {
            let word = if let Some(py) = ch.to_pinyin() {
                py.plain().to_ascii_lowercase()
            } else {
                ch.to_ascii_lowercase().to_string()
            };
            // 連續同類文字合併，避免「第2章」被拆成三個獨立比較段。
            if let Some(NatPiece::Word(last)) = pieces.last_mut() {
                if !word.is_empty() && last.chars().all(|c| c.is_ascii_alphabetic()) == word.chars().all(|c| c.is_ascii_alphabetic()) {
                    last.push_str(&word);
                    continue;
                }
            }
            pieces.push(NatPiece::Word(word));
        }
    }
    (class, pieces)
}

pub fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    nat_sort_key(a).cmp(&nat_sort_key(b))
}

/// 雙欄目錄瀏覽：列出某資料夾的「直接內容」（子資料夾在前、檔案在後）。
/// 與 `scan_docs` 的差別：這裡不遞迴、不挑副檔名，資料夾與所有檔案都列出；
/// 跳過隱藏項目（名稱以 `.` 開頭）與設定裡的忽略目錄。
pub fn list_dir(path: &str, ignore_dirs: &[String], now: f64) -> Vec<DocEntry> {
    let mut dirs: Vec<DocEntry> = Vec::new();
    let mut files: Vec<DocEntry> = Vec::new();
    let Ok(rd) = std::fs::read_dir(path) else { return Vec::new(); };
    let skip_dirs = [
        ".jhenhuajing", ".shutter", ".tsepic", ".chengming", ".git", ".svn",
        "node_modules",
    ];
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else { continue };
        if name.starts_with('.') { continue; }
        if skip_dirs.contains(&name) || ignore_dirs.iter().any(|d| d == name) { continue; }
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let ext = p
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name)
            .to_string();
        let entry = DocEntry {
            path: p.to_string_lossy().into_owned(),
            name: if is_dir { name.to_string() } else { stem },
            ext: ext.clone(),
            size_bytes,
            modified,
            kind: if is_dir { DocKind::Other } else { DocKind::from_ext(&ext) },
            added: now,
            is_dir,
        };
        if is_dir { dirs.push(entry); } else { files.push(entry); }
    }
    let cmp_name = |a: &DocEntry, b: &DocEntry| nat_cmp(&a.name, &b.name);
    dirs.sort_by(cmp_name);
    files.sort_by(cmp_name);
    dirs.append(&mut files);
    dirs
}

/// 把單一路徑轉成文件模式條目：收藏的資料夾／檔案可能落在掃描根目錄之外，
/// 不能因為不在 doc.docs 裡就讓它「消失」。只做一次 metadata，不遞迴。
pub fn entry_for_path(path: &str, now: f64) -> Option<DocEntry> {
    let p = std::path::Path::new(path);
    let meta = std::fs::metadata(p).ok()?;
    let is_dir = meta.is_dir();
    let ext = if is_dir {
        String::new()
    } else {
        p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase()
    };
    let name = if is_dir {
        p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
    } else {
        p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
    };
    let size_bytes = if is_dir { 0 } else { meta.len() };
    let modified = meta.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    let kind = if is_dir { DocKind::Other } else { DocKind::from_ext(&ext) };
    Some(DocEntry {
        path: path.to_string(),
        name,
        ext,
        size_bytes,
        modified,
        kind,
        added: now,
        is_dir,
    })
}

// ---------------------------------------------------------------------------
// 虛擬群組收藏（存檔在 Config：doc_groups / doc_next）
// ---------------------------------------------------------------------------

/// 預設收藏群組：不存在就建一個「我的文件收藏」。
pub fn ensure_default_group(cfg: &mut crate::app::Config) -> u64 {
    ensure_default_group_in(cfg, "")
}

/// 取（沒有就建）某張收藏主標籤的預設群組。新建頁第一次拖入時才會建，
/// 光開頁不會建——所以新建頁是一張真正等待添加的空白頁。
pub fn ensure_default_group_in(cfg: &mut crate::app::Config, owner: &str) -> u64 {
    if let Some(g) = cfg.doc_groups.iter().find(|g| g.owner == owner) {
        return g.id;
    }
    let id = cfg.doc_next.max(1);
    cfg.doc_next = id + 1;
    let order = cfg.doc_groups.len() as f64;
    cfg.doc_groups.push(DocGroup {
        id,
        name: "我的文件收藏".into(),
        parent: None,
        order,
        items: Vec::new(),
        owner: owner.to_string(),
        tint: 0,
        pinned_rank: 0,
    });
    id
}

/// 某文件是否已在任一收藏群組。
pub fn is_favorited(cfg: &crate::app::Config, path: &str) -> bool {
    cfg.doc_groups
        .iter()
        .any(|g| g.items.iter().any(|r| r.path == path))
}

/// 把文件加進指定群組；已存在則不重複加。回傳是否新增。
/// 空資料夾＝容器磚（no_container=false、可展開、可再收），其餘＝只讀磚。
pub fn add_ref(cfg: &mut crate::app::Config, group_id: u64, path: &str, added: f64) -> bool {
    let is_empty_dir = std::path::Path::new(path).is_dir()
        && crate::app::dir_content_count(std::path::Path::new(path)) == 0;
    add_ref_kind(cfg, group_id, path, added, is_empty_dir)
}

/// Container 語義落地：no_container = !is_container。空資料夾才 is_container=true。
pub fn add_ref_kind(cfg: &mut crate::app::Config, group_id: u64, path: &str,
    added: f64, is_container: bool) -> bool {
    let Some(g) = cfg.doc_groups.iter_mut().find(|g| g.id == group_id) else {
        return false;
    };
    if g.items.iter().any(|r| r.path == path) {
        return false;
    }
    let id = cfg.doc_next.max(1);
    cfg.doc_next = id + 1;
    let name = if is_container {
        std::path::Path::new(path).file_name()
            .map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    } else { String::new() };
    g.items.push(DocRef {
        path: path.to_string(),
        added,
        no_container: !is_container,
        name,
        tint: 0,
        parent: None,
        id,
        items: Vec::new(),
        source_url: String::new(),
    });
    true
}

/// 容器磚的顯示名（容器用 name，空白退回 path 的 basename）。
pub fn ref_display_name(r: &DocRef) -> String {
    if !r.no_container && !r.name.trim().is_empty() {
        crate::opencc::to_traditional(r.name.trim())
    } else {
        std::path::Path::new(&r.path).file_name()
            .map(|s| crate::opencc::to_traditional(&s.to_string_lossy()))
            .unwrap_or_else(|| crate::opencc::to_traditional(&r.path))
    }
}

/// 容器是否可收東西：no_container=false 且 parent=None（只兩層：子容器是中轉，不放照片）。
/// 容器落點守衛與右鍵「可收」判定共用這一口徑——原先誤標 `#[cfg(test)]` 令正式版不可用。
pub fn ref_can_receive(r: &DocRef) -> bool {
    !r.no_container && r.parent.is_none()
}

/// 收藏拖入後的回饋文案（純函式，便於單測）：added＝真正新增數、total＝拖入總數、
/// cross_page＝落點組屬於別的收藏葉。重複項與跨頁改寫都要明說，避免「拖了沒反應」的錯覺。
pub fn fav_drop_feedback(added: usize, total: usize, name: &str, cross_page: bool) -> String {
    let dup = total.saturating_sub(added);
    let mut msg = if added > 0 {
        format!("已收藏 {} 項到「{}」（檔案留在原處）{}", added, name,
            if dup > 0 { format!("，{} 項重複略過", dup) } else { String::new() })
    } else {
        format!("「{}」已有這些收藏（未重複加入）", name)
    };
    if cross_page {
        msg.push_str("；原本的組屬於別的收藏葉，已改收到本葉");
    }
    msg
}

/// 把一張只讀收藏項吸收進「同一群組」的頂層容器項：只改 cfg.doc_groups 的引用，
/// 不搬檔、不建目錄、不碰圖片 cfg.cols。對應圖片模式 ribbon 收藏磚的拖曳合併手勢。
/// 兩層為限：來源必須頂層只讀，目標必須頂層容器且不是自己。回傳是否成功。
pub fn fav_absorb_readonly(cfg: &mut crate::app::Config, group_id: u64, src: &str, dst: &str) -> bool {
    let Some(g) = cfg.doc_groups.iter_mut().find(|g| g.id == group_id) else { return false };
    let Some(si) = g.items.iter().position(|r| {
        r.path == src && r.parent.is_none() && r.no_container
    }) else { return false };
    let Some(di) = g.items.iter().position(|r| {
        r.path == dst && r.parent.is_none() && ref_can_receive(r)
    }) else { return false };
    // 先記目標 id 再移除來源：remove 會讓 di 之後的下標位移。
    let dst_id = g.items[di].id;
    // 與圖片模式 col_absorb_readonly 同一口徑：同名引用只收一次。
    // .container 已有同名子項時仍要把來源頂層磚吸收掉，但不能再造一筆重複子項。
    let already_inside = g.items.iter()
        .any(|r| r.parent == Some(dst_id) && r.path == src);
    let mut child = g.items.remove(si);
    if !already_inside {
        child.parent = Some(dst_id);
        g.items.push(child);
    }
    true
}

/// 從指定群組移除文件參照（不動原檔）。回傳是否移除。
pub fn remove_ref(cfg: &mut crate::app::Config, group_id: u64, path: &str) -> bool {
    let Some(g) = cfg.doc_groups.iter_mut().find(|g| g.id == group_id) else {
        return false;
    };
    let before = g.items.len();
    g.items.retain(|r| r.path != path);
    g.items.len() != before
}

/// 切換收藏：預設群組內有就移出，沒有就加入。回傳切換後是否已收藏。
pub fn toggle_favorite(cfg: &mut crate::app::Config, path: &str, now: f64) -> bool {
    let gid = ensure_default_group(cfg);
    if remove_ref(cfg, gid, path) {
        return false;
    }
    add_ref(cfg, gid, path, now);
    true
}

/// 只跟同一張收藏主標籤內的組比對重名；不同頁同名互不影響。
pub fn unique_group_name_in(cfg: &crate::app::Config, owner: &str, base: &str) -> String {
    let exists = |n: &str| cfg.doc_groups.iter().any(|g| g.owner == owner && g.name == n);
    if !exists(base) { return base.to_string(); }
    for i in 2..=9999u32 {
        let n = format!("{} {}", base, i);
        if !exists(&n) { return n; }
    }
    format!("{} {}", base, cfg.doc_next)
}

/// 新建群組（parent＝None 為根群組）。回傳新 id。預設掛內建收藏頁。
pub fn group_add(cfg: &mut crate::app::Config, parent: Option<u64>, name: &str) -> u64 {
    group_add_in(cfg, "", parent, name)
}

/// 把新群組掛到指定收藏主標籤（owner＝"" 內建收藏頁，dfavN＝新建頁）。
pub fn group_add_in(cfg: &mut crate::app::Config, owner: &str, parent: Option<u64>, name: &str) -> u64 {
    let id = cfg.doc_next;
    cfg.doc_next += 1;
    cfg.doc_groups.push(DocGroup {
        id,
        name: name.to_string(),
        parent,
        order: cfg.doc_groups.len() as f64,
        items: Vec::new(),
        owner: owner.to_string(),
        tint: 0,
        pinned_rank: 0,
    });
    id
}

/// 改群組名。
pub fn group_rename(cfg: &mut crate::app::Config, id: u64, name: &str) {
    if let Some(g) = cfg.doc_groups.iter_mut().find(|g| g.id == id) {
        g.name = name.to_string();
    }
}

/// 刪群組：連同其子群組一起清掉參照；不刪文件檔。
pub fn group_delete(cfg: &mut crate::app::Config, id: u64) {
    let mut drop: Vec<u64> = vec![id];
    loop {
        let kids: Vec<u64> = cfg
            .doc_groups
            .iter()
            .filter(|g| !drop.contains(&g.id))
            .filter(|g| g.parent.map(|p| drop.contains(&p)).unwrap_or(false))
            .map(|g| g.id)
            .collect();
        if kids.is_empty() {
            break;
        }
        drop.extend(kids);
    }
    cfg.doc_groups.retain(|g| !drop.contains(&g.id));
}

/// 上移／下移兄弟順序。
pub fn group_move(cfg: &mut crate::app::Config, id: u64, up: bool) {
    let parent = cfg
        .doc_groups
        .iter()
        .find(|g| g.id == id)
        .and_then(|g| g.parent);
    let siblings: Vec<usize> = cfg
        .doc_groups
        .iter()
        .enumerate()
        .filter(|(_, g)| g.parent == parent)
        .map(|(i, _)| i)
        .collect();
    let Some(pos) = siblings.iter().position(|&i| cfg.doc_groups[i].id == id) else {
        return;
    };
    let target = if up { pos.checked_sub(1) } else { pos.checked_add(1) };
    let Some(t) = target.filter(|t| *t < siblings.len()) else {
        return;
    };
    cfg.doc_groups.swap(siblings[pos], siblings[t]);
}

/// 子標籤帶拖曳調序：把 from 換到 to 的位置（與圖片 Ribbon 收藏磚同款）。
/// 只調同父兄弟的顯示順序，不改 parent、不進關鍵字樹／主頁投影。
pub fn group_reorder(cfg: &mut crate::app::Config, from: u64, to: u64) {
    if from == to { return; }
    let a = cfg.doc_groups.iter().position(|g| g.id == from);
    let b = cfg.doc_groups.iter().position(|g| g.id == to);
    if let (Some(a), Some(b)) = (a, b) {
        if cfg.doc_groups[a].parent == cfg.doc_groups[b].parent {
            cfg.doc_groups.swap(a, b);
        }
    }
}

/// 找回菜單收藏項的穩定位置（群組索引, 項目索引）。id=0 視為無效。
pub fn addr_fav_find_item(groups: &[DocGroup], id: u64) -> Option<(usize, usize)> {
    if id == 0 { return None; }
    groups.iter().enumerate().find_map(|(gi, g)| {
        g.items.iter().position(|r| r.id == id).map(|ii| (gi, ii))
    })
}

/// 舊檔補穩定 id：群組與收藏項共用 doc_addr_next，避免拖拽落點失效。
pub fn addr_fav_ensure_ids(groups: &mut [DocGroup], next: &mut u64) -> bool {
    use std::collections::HashSet;
    let mut used: HashSet<u64> = groups.iter().map(|g| g.id)
        .chain(groups.iter().flat_map(|g| g.items.iter().map(|r| r.id)))
        .filter(|&id| id != 0).collect();
    let mut n = (*next).max(1);
    let mut changed = false;
    for g in groups.iter_mut() {
        if g.id == 0 {
            while used.contains(&n) { n = n.wrapping_add(1).max(1); }
            g.id = n; used.insert(n); changed = true;
            n = n.wrapping_add(1).max(1);
        }
        for r in g.items.iter_mut() {
            if r.id == 0 {
                while used.contains(&n) { n = n.wrapping_add(1).max(1); }
                r.id = n; used.insert(n); changed = true;
                n = n.wrapping_add(1).max(1);
            }
        }
    }
    while used.contains(&n) { n = n.wrapping_add(1).max(1); }
    *next = n;
    changed
}

/// 菜單收藏是否已有子項（有子項的容器不准再被收進別人，兩層鎖死）。
pub fn addr_fav_has_children(groups: &[DocGroup], id: u64) -> bool {
    groups.iter().any(|g| g.items.iter().any(|r| r.parent == Some(id)))
}

/// 設定窗收藏樹拖拽改層級（純函式，便於單測）。
/// 只改引用不改檔：Group／Top 移回目標群組頂層；Container 收進頂層容器。
/// 不準孫容器、不準自己收自己。
pub fn addr_fav_reparent(groups: &mut [DocGroup], from_id: u64, to: AddrFavDrop) -> bool {
    let Some((si, sii)) = addr_fav_find_item(groups, from_id) else { return false; };
    match to {
        AddrFavDrop::Group(gid) | AddrFavDrop::Top(gid) => {
            let Some(ti) = groups.iter().position(|g| g.id == gid) else { return false; };
            let mut item = groups[si].items.remove(sii);
            item.parent = None;
            groups[ti].items.push(item);
            true
        }
        AddrFavDrop::Container(tgid, tid) => {
            if tid == from_id { return false; }
            let Some(ti) = groups.iter().position(|g| g.id == tgid) else { return false; };
            let Some(tii) = groups[ti].items.iter().position(|r| r.id == tid) else { return false; };
            // 只有頂層容器能當落點；已有子項的容器不准再往下掛（不准孫容器）。
            if groups[ti].items[tii].no_container || groups[ti].items[tii].parent.is_some() { return false; }
            if addr_fav_has_children(groups, from_id) { return false; }
            let mut item = groups[si].items.remove(sii);
            item.parent = Some(tid);
            let ti = groups.iter().position(|g| g.id == tgid).unwrap_or(ti);
            let at = groups[ti].items.iter().position(|r| r.id == tid)
                .map(|p| p + 1).unwrap_or(groups[ti].items.len());
            groups[ti].items.insert(at, item);
            true
        }
    }
}

/// 群組成員對應到的參照（遞歸＝連子群組成員一起列）。
pub fn refs_in_group<'a>(
    cfg: &'a crate::app::Config,
    group_id: u64,
    recursive: bool,
    out: &mut Vec<&'a DocRef>,
) {
    let mut visit: Vec<u64> = vec![group_id];
    while let Some(gid) = visit.pop() {
        let Some(g) = cfg.doc_groups.iter().find(|g| g.id == gid) else {
            continue;
        };
        out.extend(g.items.iter());
        if recursive {
            let kids: Vec<u64> = cfg
                .doc_groups
                .iter()
                .filter(|k| k.parent == Some(gid))
                .map(|k| k.id)
                .collect();
            visit.extend(kids);
        }
    }
}

// ---------------------------------------------------------------------------
// 查詢／排序
// ---------------------------------------------------------------------------

/// 單一欄位的比較（多列排序每條規則共用同一口徑）。
#[inline]
fn doc_field_cmp(a: &DocEntry, b: &DocEntry, key: &str) -> std::cmp::Ordering {
    match key {
        "type" => a.kind.label().cmp(b.kind.label()),
        "size" => a.size_bytes.cmp(&b.size_bytes),
        "modified" => a.modified.cmp(&b.modified),
        _ => nat_cmp(&a.name, &b.name),
    }
}

/// 多列排序比較：依規則順序逐條比，全等時資料夾在前、再按自然名收尾，
/// 保證同批資料每次排出的順序一致（Details 表頭單擊／Shift+點都走這裡）。
pub fn doc_cmp_entries(
    a: &DocEntry,
    b: &DocEntry,
    rules: &[DocSortRule],
    fallback_key: &str,
    fallback_desc: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    for r in rules {
        if r.key.is_empty() { continue; }
        let mut cmp = doc_field_cmp(a, b, &r.key);
        if r.desc { cmp = cmp.reverse(); }
        if cmp != Ordering::Equal { return cmp; }
    }
    if !fallback_key.is_empty() {
        let mut cmp = doc_field_cmp(a, b, fallback_key);
        if fallback_desc { cmp = cmp.reverse(); }
        if cmp != Ordering::Equal { return cmp; }
    }
    let cmp = b.is_dir.cmp(&a.is_dir);
    if cmp != Ordering::Equal { return cmp; }
    nat_cmp(&a.name, &b.name)
}

/// 套用關鍵字與排序後的文件清單（雙欄共用）。
/// 關鍵字由 Ctrl+F 喚起的搜尋浮層輸入；同時比對檔名／副檔名／拼音全拼／首字母。
pub fn query_docs(ui: &DocUi, docs: &[DocEntry]) -> Vec<DocEntry> {
    let q = ui.search.trim().to_lowercase();
    let mut list: Vec<DocEntry> = docs
        .iter()
        .filter(|d| {
            if q.is_empty() { return true; }
            if d.name.to_lowercase().contains(&q) || d.ext.to_lowercase().contains(&q) {
                return true;
            }
            crate::docops::fuzzy_hit(&d.name, &q)
        })
        .cloned()
        .collect();
    let rules = if ui.sort_rules.is_empty() {
        Vec::new()
    } else {
        ui.sort_rules.clone()
    };
    list.sort_by(|a, b| doc_cmp_entries(a, b, &rules,
        if rules.is_empty() { &ui.sort_key } else { "" },
        ui.sort_desc));
    list
}

/// 檔案大小格式化（B／KB／MB／GB）。
pub fn fmt_size(bytes: u64) -> String {
    if bytes == 0 {
        return "—".into();
    }
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{} B", bytes)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

/// 修改時間格式化：YYYY-MM-DD；0＝—。
pub fn fmt_date(secs: u64) -> String {
    if secs == 0 {
        return "—".into();
    }
    let d = chrono::NaiveDateTime::from_timestamp_opt(secs as i64, 0);
    match d {
        Some(d) => d.format("%Y-%m-%d").to_string(),
        None => "—".into(),
    }
}

/// 交系統預設程式開啟（不程式內預覽、不解壓）。
pub fn open_path(path: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            ShellExecuteW(0, verb.as_ptr(), wide.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
        }
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(path).spawn();
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg() -> crate::app::Config {
        crate::app::Config::default()
    }

    #[test]
    fn fav_drop_feedback_reports_new_dup_and_cross_page() {
        // 全部新增：明確說「已收藏」，不提重複。
        let s = fav_drop_feedback(2, 2, "資料夾A", false);
        assert!(s.contains("已收藏 2 項"), "{}", s);
        assert!(!s.contains("重複"), "{}", s);
        // 部分重複：新增數與略過數都要報，避免「拖了沒反應」的錯覺。
        let s = fav_drop_feedback(1, 3, "資料夾A", false);
        assert!(s.contains("已收藏 1 項"), "{}", s);
        assert!(s.contains("2 項重複略過"), "{}", s);
        // 全部重複 added=0：仍要有回饋，不能靜默。
        let s = fav_drop_feedback(0, 2, "資料夾A", false);
        assert!(s.contains("已有這些收藏"), "{}", s);
        // 跨頁改寫：明確提示改收到本葉。
        let s = fav_drop_feedback(1, 1, "資料夾A", true);
        assert!(s.contains("別的收藏葉"), "{}", s);
    }

    #[test]
    fn ref_can_receive_only_top_container() {
        let mut r = DocRef { path: "x".into(), ..Default::default() };
        // 空資料夾引用＝容器（no_container=false），頂層可收。
        assert!(super::ref_can_receive(&r));
        // 只讀引用不可收。
        r.no_container = true;
        assert!(!super::ref_can_receive(&r));
        // 子容器只是中轉，不可收。
        r.no_container = false;
        r.parent = Some(7);
        assert!(!super::ref_can_receive(&r));
    }

    #[test]
    fn fav_absorb_readonly_moves_ref_only_and_keeps_two_levels() {
        let mut c = test_cfg();
        let gid = group_add_in(&mut c, "", None, "收納組");
        assert!(add_ref_kind(&mut c, gid, "D:\\ro", 1.0, false)); // 只讀項
        assert!(add_ref_kind(&mut c, gid, "D:\\box", 2.0, true)); // 容器項
        let dst_id = c.doc_groups.iter().find(|g| g.id == gid).unwrap()
            .items.iter().find(|r| r.path == "D:\\box").unwrap().id;
        assert!(fav_absorb_readonly(&mut c, gid, "D:\\ro", "D:\\box"));
        let g = c.doc_groups.iter().find(|g| g.id == gid).unwrap();
        let ro = g.items.iter().find(|r| r.path == "D:\\ro").unwrap();
        assert_eq!(ro.parent, Some(dst_id), "只讀項要變成容器子項");
        assert!(g.items.iter().any(|r| r.path == "D:\\box"), "容器本身不能被搬走");
        assert_eq!(g.items.iter().filter(|r| r.parent.is_some()).count(), 1, "只能兩層");
        // 已收進去的項不再是頂層，重拖要拒絕；容器也不能反過來被收。
        assert!(!fav_absorb_readonly(&mut c, gid, "D:\\ro", "D:\\box"));
        assert!(!fav_absorb_readonly(&mut c, gid, "D:\\box", "D:\\ro"));
    }

    #[test]
    fn fav_absorb_readonly_dedups_existing_child() {
        let mut c = test_cfg();
        let gid = group_add_in(&mut c, "", None, "收納組");
        assert!(add_ref_kind(&mut c, gid, "D:\\ro", 1.0, false)); // 只讀項
        assert!(add_ref_kind(&mut c, gid, "D:\\box", 2.0, true)); // 容器項
        let dst_id = c.doc_groups.iter().find(|g| g.id == gid).unwrap()
            .items.iter().find(|r| r.path == "D:\\box").unwrap().id;
        let child_id = c.doc_next + 1;
        c.doc_next += 1;
        c.doc_groups.iter_mut().find(|g| g.id == gid).unwrap().items.push(DocRef {
            path: "D:\\ro".into(),
            added: 0.0,
            no_container: true,
            name: String::new(),
            tint: 0,
            parent: Some(dst_id),
            id: child_id,
            items: Vec::new(),
            source_url: String::new(),
        });

        assert!(fav_absorb_readonly(&mut c, gid, "D:\\ro", "D:\\box"));
        let g = c.doc_groups.iter().find(|g| g.id == gid).unwrap();
        assert_eq!(g.items.iter().filter(|r| r.path == "D:\\ro").count(), 1, "同名子項只留一份");
        assert!(!g.items.iter().any(|r| r.parent.is_none() && r.path == "D:\\ro"), "來源頂層磚要消失");
        assert!(g.items.iter().any(|r| r.path == "D:\\ro" && r.parent == Some(dst_id)));
    }

    #[test]
    fn kind_classifies_extensions() {
        assert_eq!(DocKind::from_ext("pdf"), DocKind::Pdf);
        assert_eq!(DocKind::from_ext("DOCX"), DocKind::Office);
        assert_eq!(DocKind::from_ext("rs"), DocKind::Code);
        assert_eq!(DocKind::from_ext("zip"), DocKind::Archive);
        assert_eq!(DocKind::from_ext("txt"), DocKind::Text);
        assert_eq!(DocKind::from_ext("xyz"), DocKind::Other);
    }

    #[test]
    fn favorite_toggle_roundtrip() {
        let mut cfg = test_cfg();
        let p = "/x/備忘錄.pdf";
        assert!(!is_favorited(&cfg, p));
        assert!(toggle_favorite(&mut cfg, p, 1.0));
        assert!(is_favorited(&cfg, p));
        assert!(!toggle_favorite(&mut cfg, p, 1.0));
        assert!(!is_favorited(&cfg, p));
    }

    #[test]
    fn fav_pages_are_isolated_by_owner() {
        let mut cfg = test_cfg();
        // 內建收藏頁寫一筆。
        let builtin = ensure_default_group_in(&mut cfg, "");
        add_ref(&mut cfg, builtin, "/x/內建.pdf", 1.0);
        // 新建收藏頁 dfav0 沒有任何組 → 投影為空頁。
        assert!(groups_of_owner(&cfg, "dfav0").is_empty());
        assert_eq!(doc_fav_owner("收藏"), "");
        assert_eq!(doc_fav_owner("dfav0"), "dfav0");
        // 第一次拖入才長出該頁自己的組，不碰內建頁。
        let page = ensure_default_group_in(&mut cfg, "dfav0");
        add_ref(&mut cfg, page, "/x/新頁.pdf", 2.0);
        assert_eq!(groups_of_owner(&cfg, "dfav0").len(), 1);
        assert_eq!(groups_of_owner(&cfg, "").len(), 1);
        assert_eq!(cfg.doc_groups.iter().find(|g| g.id == builtin).unwrap().items.len(), 1);
        // 各頁可同名，不互相污染。
        let n2 = unique_group_name_in(&cfg, "dfav0", "新收藏組");
        let nb = unique_group_name_in(&cfg, "", "新收藏組");
        assert_eq!(n2, "新收藏組");
        assert_eq!(nb, "新收藏組");
        let g2 = group_add_in(&mut cfg, "dfav0", None, &n2);
        assert_eq!(cfg.doc_groups.iter().find(|g| g.id == g2).unwrap().owner, "dfav0");
    }

    #[test]
    fn group_add_rename_delete_recursive() {
        let mut cfg = test_cfg();
        let root = group_add(&mut cfg, None, "工作文件");
        let sub = group_add(&mut cfg, Some(root), "合約");
        add_ref(&mut cfg, sub, "/x/a.pdf", 2.0);
        assert_eq!(cfg.doc_groups.len(), 2);
        group_rename(&mut cfg, root, "文件組");
        assert_eq!(cfg.doc_groups[0].name, "文件組");
        group_delete(&mut cfg, root);
        assert!(cfg.doc_groups.is_empty());
    }

    #[test]
    fn history_push_truncates_forward() {
        let mut tab = DocTab::new("/a");
        tab.push_hist("/b");
        tab.push_hist("/c");
        assert!(tab.can_back());
        assert!(!tab.can_forward());
        assert!(tab.back());
        assert_eq!(tab.path, "/b");
        assert!(tab.can_forward());
        tab.push_hist("/d");
        assert!(!tab.can_forward());
        assert_eq!(tab.path, "/d");
    }

    #[test]
    fn query_sorts_and_filters() {
        let mut ui = DocUi::default();
        ui.sort_key = "size".into();
        let docs = vec![
            DocEntry {
                path: "/a.pdf".into(), name: "a".into(), ext: "pdf".into(), size_bytes: 100,
                modified: 1, kind: DocKind::Pdf, added: 0.0, is_dir: false,
            },
            DocEntry {
                path: "/b.zip".into(), name: "b".into(), ext: "zip".into(), size_bytes: 300,
                modified: 2, kind: DocKind::Archive, added: 0.0, is_dir: false,
            },
        ];
        let list = query_docs(&ui, &docs);
        assert_eq!(list[0].path, "/a.pdf");
        ui.sort_desc = true;
        let list = query_docs(&ui, &docs);
        assert_eq!(list[0].path, "/b.zip");
        ui.search = "zip".into();
        let list = query_docs(&ui, &docs);
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn multi_column_sort_uses_priority_then_secondary() {
        let e = |name: &str, size: u64, modified: u64| DocEntry {
            path: format!("/{}", name), name: name.to_string(), ext: "txt".into(),
            size_bytes: size, modified, kind: DocKind::Text, added: 0.0, is_dir: false,
        };
        let docs = vec![e("b", 10, 3), e("a", 20, 1), e("c", 20, 2), e("d", 10, 9)];
        let mut ui = DocUi::default();
        ui.sort_rules = vec![
            DocSortRule { key: "size".into(), desc: false },
            DocSortRule { key: "modified".into(), desc: false },
        ];
        let names: Vec<String> = query_docs(&ui, &docs).iter().map(|d| d.name.clone()).collect();
        assert_eq!(names, vec!["b", "d", "a", "c"]);
        ui.sort_rules[0].desc = true;
        let names: Vec<String> = query_docs(&ui, &docs).iter().map(|d| d.name.clone()).collect();
        assert_eq!(names, vec!["a", "c", "b", "d"]);
        // 空規則集照舊走 sort_key 單鍵，舊會話不受影響。
        ui.sort_rules.clear();
        ui.sort_key = "size".into();
        assert_eq!(query_docs(&ui, &docs)[0].name, "b");
    }

    #[test]
    fn folder_view_roundtrip_keeps_sort_rules_and_widths() {
        let dv = crate::app::DocFolderView {
            view: "details".into(), sort_key: "size".into(), sort_desc: true,
            sort_rules: vec![DocSortRule { key: "type".into(), desc: false }],
            col_widths: vec![120.0, 80.0, 110.0],
            group_by: "date".into(), collapsed: vec!["今天".into()],
        };
        let json = serde_json::to_string(&dv).unwrap();
        let back: crate::app::DocFolderView = serde_json::from_str(&json).unwrap();
        assert_eq!(back.sort_rules.len(), 1);
        assert_eq!(back.col_widths[1], 80.0);
        assert_eq!(back.group_by, "date");
        assert!(back.collapsed.iter().any(|x| x == "今天"));
    }

    #[test]
    fn size_and_date_format() {
        assert_eq!(fmt_size(0), "—");
        assert_eq!(fmt_size(1536), "1.5 KB");
        assert_eq!(fmt_date(0), "—");
    }

    #[test]
    fn list_dir_lists_folders_and_all_files() {
        let root = std::env::temp_dir().join(format!("jhj_doc_list_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("子資料夾")).unwrap();
        std::fs::write(root.join("b.txt"), "x").unwrap();
        std::fs::write(root.join("a.bin"), "y").unwrap(); // 未知後綴也要列出
        std::fs::write(root.join(".hidden"), "z").unwrap();
        let list = list_dir(&root.to_string_lossy(), &[], 0.0);
        // 資料夾＋兩個檔案；隱藏檔跳過。
        assert_eq!(list.len(), 3);
        assert!(list[0].is_dir);
        assert_eq!(list[0].name, "子資料夾");
        assert!(list.iter().any(|d| d.ext == "bin" && !d.is_dir));
        assert!(list.iter().any(|d| d.ext == "txt" && !d.is_dir));
        assert!(list.iter().all(|d| !d.name.starts_with('.')));
        let _ = std::fs::remove_dir_all(&root);
    }

    // ── 會話四條借鑑（DC 落點／Pulse clamp／回收桶／導入導出）────────────
    #[test]
    fn session_dest_and_keep_slots() {
        // 空白＝舊行為：left 快照灌欄 0、right 快照灌欄 1。
        assert_eq!(session_dest_slots("", 0, 0), vec![0]);
        assert_eq!(session_dest_slots("", 0, 1), vec![1]);
        assert_eq!(session_dest_slots("right", 1, 0), vec![1]);
        assert_eq!(session_dest_slots("active", 1, 0), vec![1]);
        assert_eq!(session_dest_slots("inactive", 1, 0), vec![0]);
        assert_eq!(session_dest_slots("both", 0, 0), vec![0, 1]);
        assert_eq!(session_dest_slots("none", 0, 0), Vec::<usize>::new());
        assert_eq!(session_dest_slots("garbage", 0, 0), vec![0]); // 非法回落
        assert_eq!(session_keep_slots("", 0), Vec::<usize>::new());
        assert_eq!(session_keep_slots("all", 0), vec![0, 1]);
        assert_eq!(session_keep_slots("active", 1), vec![1]);
    }

    #[test]
    fn normalize_doc_session_clamps_bad_fields() {
        let mut s = DocSession::default();
        s.active_pane = 99;
        s.color_rgb = 0xFF12_34FF;
        s.dest_left = "GARBAGE".into();
        s.existing_keep = "bad".into();
        s.left.active = 50;
        s.left.tabs.push(DocTabSnap { path: "X".into(), hist_pos: 30, ..Default::default() });
        normalize_doc_session(&mut s);
        assert_eq!(s.active_pane, 1);
        assert_eq!(s.color_rgb, 0x12_34FF);
        assert!(s.dest_left.is_empty());
        assert!(s.existing_keep.is_empty());
        assert_eq!(s.left.active, 0);
        assert_eq!(s.left.tabs[0].hist_pos, 0); // hist 空 → min(0)
    }

    #[test]
    fn session_export_import_roundtrip_and_rename() {
        let mut a = DocSession::default();
        a.name = "工作".into();
        a.id = 1;
        let json = export_sessions_json(&[a.clone()]).unwrap();
        let (out, _) = import_sessions_json(&json, &[a.clone()]).unwrap();
        assert_eq!(out.len(), 1);
        // 與現有重名 → 自動 Name(1)（DC 行為）。
        assert_eq!(out[0].name, "工作(1)");
        // id 衝突 → 重新分配，不撞原有 id。
        assert_ne!(out[0].id, 1);
    }

    #[test]
    fn session_import_rejects_foreign_format() {
        let bad = r#"{"format":"other","version":1,"sessions":[]}"#;
        assert!(import_sessions_json(bad, &[]).is_err());
    }

    #[test]
    fn locked_tab_survives_close_and_batch() {
        let mut pane = DocPane::default();
        for i in 0..5 {
            let mut t = DocTab::new(&format!("p{}", i));
            t.locked = i == 1 || i == 4; // 兩條鎖定：一條在左、一條在右
            pane.tabs.push(t);
        }
        pane.active = 2;
        // 單條關閉：鎖定的關不掉。
        assert!(!pane.close_tab(1));
        assert!(pane.close_tab(0));
        assert!(pane.tabs.iter().any(|t| t.path == "p1"));
        // 批量關閉：close_left 保留左側鎖定 p1。
        pane.active = 3; // p4
        pane.close_left();
        let paths: Vec<_> = pane.tabs.iter().map(|t| t.path.clone()).collect();
        assert!(paths.contains(&"p1".to_string()), "close_left 應保留鎖定頁");
        assert!(paths.contains(&"p4".to_string()));
        // close_right 保留右側鎖定 p4（active=0 → 右側全清）。
        pane.close_right();
        assert!(pane.tabs.iter().any(|t| t.path == "p4"));
        // close_other 保留鎖定頁。
        pane.close_other();
        assert!(pane.tabs.iter().any(|t| t.locked));
    }

    #[test]
    fn locked_flag_roundtrips_through_session_snapshot() {
        let mut ui = DocUi::default();
        let mut t = DocTab::new("X");
        t.locked = true;
        ui.panes[0].tabs = vec![t];
        let snap = snapshot_session(&ui, "鎖定測試", "now".into());
        assert!(snap.left.tabs[0].locked);
        let mut ui2 = DocUi::default();
        restore_session(&mut ui2, &snap, "home");
        assert!(ui2.panes[0].tabs[0].locked, "還原後鎖定狀態須保留");
    }

    fn fav_ref(id: u64, name: &str, no_container: bool, parent: Option<u64>) -> DocRef {
        DocRef {
            path: format!("C:\\{}", name), added: 0.0, no_container,
            name: name.into(), tint: 0, parent, id, items: Vec::new(), source_url: String::new(),
        }
    }

    fn fav_group(id: u64, name: &str, items: Vec<DocRef>) -> DocGroup {
        DocGroup { id, name: name.into(), parent: None, order: id as f64, items, owner: String::new(), tint: 0, pinned_rank: 0 }
    }

    #[test]
    fn addr_fav_reparent_between_groups_and_top() {
        let mut groups = vec![
            fav_group(10, "甲", vec![
                fav_ref(1, "容器", false, None),
                fav_ref(2, "子項", true, Some(1)),
            ]),
            fav_group(20, "乙", vec![]),
        ];
        assert!(addr_fav_reparent(&mut groups, 2, AddrFavDrop::Group(20)));
        assert_eq!(addr_fav_find_item(&groups, 2), Some((1, 0)));
        assert_eq!(groups[1].items[0].parent, None);
        assert!(addr_fav_reparent(&mut groups, 2, AddrFavDrop::Top(10)));
        assert_eq!(addr_fav_find_item(&groups, 2), Some((0, 1)));
        assert_eq!(groups[0].items[1].parent, None);
    }

    #[test]
    fn addr_fav_reparent_keeps_two_level_lock() {
        let mut groups = vec![fav_group(10, "甲", vec![
            fav_ref(1, "容器A", false, None),
            fav_ref(2, "子項", true, Some(1)),
            fav_ref(3, "容器B", false, None),
            fav_ref(4, "單項", true, None),
        ])];
        assert!(addr_fav_reparent(&mut groups, 4, AddrFavDrop::Container(10, 1)));
        assert_eq!(groups[0].items.iter().find(|r| r.id == 4).unwrap().parent, Some(1));
        // 有子項的容器不能再被收進另一個容器；自己也不能收自己。
        assert!(!addr_fav_reparent(&mut groups, 1, AddrFavDrop::Container(10, 3)));
        assert!(!addr_fav_reparent(&mut groups, 1, AddrFavDrop::Container(10, 1)));
        // 只读項不能當落點。
        assert!(!addr_fav_reparent(&mut groups, 3, AddrFavDrop::Container(10, 2)));
    }

    #[test]
    fn addr_fav_ensure_ids_fills_legacy_zero() {
        let mut groups = vec![fav_group(0, "甲", vec![fav_ref(0, "項目", true, None)])];
        let mut next = 1u64;
        assert!(addr_fav_ensure_ids(&mut groups, &mut next));
        assert_ne!(groups[0].id, 0);
        assert_ne!(groups[0].items[0].id, 0);
        assert_ne!(groups[0].id, groups[0].items[0].id);
        assert!(next > groups[0].items[0].id);
    }

    #[test]
    fn nat_sort_numbers_and_pinyin() {
        let mut v = vec!["第10章", "第2章", "chap10", "chap2", "中文", "alpha", "11", "2"];
        v.sort_by(|a, b| nat_cmp(a, b));
        assert_eq!(v, vec!["2", "11", "alpha", "chap2", "chap10", "第2章", "第10章", "中文"]);
    }

    #[test]
    fn nat_sort_leading_zero_equal() {
        assert_eq!(nat_cmp("第02章", "第2章"), std::cmp::Ordering::Equal);
    }


    #[test]
    fn box_path_normalization_and_health() {
        assert_eq!(box_path_normalized(r"C:\dest\\"), r"C:\dest");
        assert_eq!(box_path_normalized("/tmp/dest/"), "/tmp/dest");
        assert_eq!(box_path_normalized("  C:\\dest  "), r"C:\dest");
        assert!(box_path_missing(&std::env::temp_dir().join("jh_no_such_box_dir_20261203").to_string_lossy()));
        assert!(!box_path_missing(&std::env::temp_dir().to_string_lossy()));
    }

    #[test]
    fn zip_normalize_method_keeps_two_ui_in_sync() {
        // 設定頁與功能區共用：ZIP 只認 store／deflate；7Z 遇到 ZIP 專用值退回 lzma2。
        assert_eq!(zip_normalize_method("zip", "lzma2"), "deflate");
        assert_eq!(zip_normalize_method("zip", "store"), "store");
        assert_eq!(zip_normalize_method("7z", "store"), "lzma2");
        assert_eq!(zip_normalize_method("7z", "deflate"), "lzma2");
        assert_eq!(zip_normalize_method("7Z", "zstd"), "zstd");
    }

    #[test]
    fn zip_pool_clamp_handles_empty_and_stale_index() {
        assert_eq!(zip_pool_clamp(3, 0), 0);
        assert_eq!(zip_pool_clamp(5, 2), 1);
        assert_eq!(zip_pool_clamp(0, 4), 0);
    }

    #[test]
    fn zip_preset_name_avoids_collision_after_delete() {
        let mk = |name: &str| ZipPreset { name: name.to_string(), cfg: ZipCfg::default() };
        let presets = vec![mk("預設"), mk("方案 1"), mk("方案 3")];
        assert_eq!(DocZip::unique_zip_preset_name(&presets, "方案 1"), "方案 2");
        assert_eq!(DocZip::unique_zip_preset_name(&presets, "方案 4"), "方案 4");
        let copied = vec![mk("方案 1 副本"), mk("方案 1 副本 2")];
        assert_eq!(DocZip::unique_zip_preset_name(&copied, "方案 1 副本"), "方案 1 副本 3");
    }

    #[test]
    fn add_preset_and_add_pw_from_blank_ctx_are_unique_and_select_new() {
        let mut z = DocZip::default();
        // 空白右鍵新增方案：不撞名、立刻切為目前方案。
        let a = z.add_preset();
        assert_eq!(a, z.active);
        assert_eq!(z.presets[a].name, "方案 1");
        let b = z.add_preset();
        assert_eq!(z.presets[b].name, "方案 2");
        assert_eq!(b, z.active);
        // 空白右鍵新增密碼：條數遞增命名、空值、下標落在最後一條。
        let p0 = z.add_pw();
        assert_eq!(p0, 0);
        assert_eq!(z.pool[p0].name, "密碼 1");
        assert!(z.pool[p0].pw.is_empty());
        let p1 = z.add_pw();
        assert_eq!(z.pool[p1].name, "密碼 2");
        assert_eq!(z.pool.len(), 2);
    }

    #[test]
    fn remove_pw_shifts_every_preset_pool_index() {
        let mut z = DocZip::default();
        for _ in 0..4 { z.add_pw(); }
        // 四份方案分別用第 0/1/2/3 條密碼。
        let mk = |idx: usize| {
            let mut c = ZipCfg::default();
            c.pw_mode = "pool".into();
            c.pw_idx = idx;
            c
        };
        z.presets = vec![
            ZipPreset { name: "a".into(), cfg: mk(0) },
            ZipPreset { name: "b".into(), cfg: mk(1) },
            ZipPreset { name: "c".into(), cfg: mk(2) },
            ZipPreset { name: "d".into(), cfg: mk(3) },
            ZipPreset { name: "manual".into(), cfg: ZipCfg::default() },
        ];
        assert!(z.remove_pw(1)); // 刪第 1 條
        let idxs: Vec<usize> = z.presets.iter().map(|p| p.cfg.pw_idx).collect();
        // 0 不變；指向被刪 1 的夾到末條(2)；2→1、3→2；manual 不動。
        assert_eq!(idxs, vec![0, 2, 1, 2, 0]);
        assert_eq!(z.pool.len(), 3);
    }

    #[test]
    fn remove_last_pw_falls_back_to_none() {
        let mut z = DocZip::default();
        z.add_pw();
        let mut c = ZipCfg::default();
        c.pw_mode = "pool".into();
        c.pw_idx = 0;
        z.presets[0].cfg = c;
        assert!(z.remove_pw(0));
        // 池空＋仍選 pool＝job() 拿到空密碼靜默不加密；必須退回 none。
        assert_eq!(z.presets[0].cfg.pw_mode, "none");
        assert_eq!(z.presets[0].cfg.pw_idx, 0);
    }

    #[test]
    fn add_pw_avoids_collision_after_delete() {
        let mut z = DocZip::default();
        z.add_pw(); // 密碼 1
        z.add_pw(); // 密碼 2
        z.add_pw(); // 密碼 3
        assert!(z.remove_pw(1)); // 刪中間「密碼 2」，剩 密碼 1 / 密碼 3
        let i = z.add_pw();
        // 條數是 2，但 minimal 名稱「密碼 3」已存在，必須跳到「密碼 4」。
        assert_eq!(z.pool[i].name, "密碼 4");
    }

    #[test]
    fn remove_preset_keeps_at_least_one_and_clamps_active() {
        let mut z = DocZip::default();
        for _ in 0..3 { z.add_preset(); }
        z.active = 2; // 4 份：default 1 + add 3
        assert!(z.remove_preset(0));
        assert_eq!(z.active, 1);
        assert!(z.remove_preset(0)); // 3 → 2
        assert!(z.remove_preset(0)); // 2 → 1
        assert!(!z.remove_preset(0)); // 只剩一份，拒絕刪
        assert_eq!(z.presets.len(), 1);
    }

    #[test]
    fn title_pages_packs_by_title_width_and_keeps_one_page_when_empty() {
        let empty: Vec<String> = vec![];
        assert_eq!(doc_title_pages(&empty, 600.0).len(), 1);
        let names: Vec<String> = (0..3).map(|i| format!("方案 {}", i)).collect();
        assert_eq!(doc_title_pages(&names, 800.0).len(), 1);
        let long: Vec<String> = (0..3).map(|i| format!("方案 {} {}", i, "x".repeat(14))).collect();
        let pages = doc_title_pages(&long, 240.0);
        assert!(pages.len() > 1);
        assert_eq!(pages.iter().flatten().copied().collect::<Vec<_>>(), vec![0, 1, 2]);
        // 上限就是標題佔滿面板，不再預留展開寬度：短標題在窄面板也能多塞幾條。
        let short: Vec<String> = (0..5).map(|i| format!("S{}", i)).collect();
        assert_eq!(doc_title_pages(&short, 200.0).len(), 1);
    }

    #[test]
    fn project_pages_maps_projection_seq_to_real_session_index() {
        // ribbon 只投影 pinned 會話：真實下標 3/7/9 在投影裡是序號 0/1/2。
        // 色塊 id、雙擊載入、保存後跳頁都必須拿到真實下標，不能拿投影序號。
        let seq_pages = vec![vec![0, 1], vec![2]];
        let real = vec![3usize, 7, 9];
        assert_eq!(doc_project_pages(&seq_pages, &real), vec![vec![3, 7], vec![9]]);
        // 投影為空／頁內序號越界：不掉項、不 panic，回空頁由呼叫端回退第 0 頁。
        let empty: Vec<usize> = vec![];
        let got = doc_project_pages(&seq_pages, &empty);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|p| p.is_empty()));
        let short = vec![3usize, 7];
        let got = doc_project_pages(&seq_pages, &short);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], vec![3, 7]);
        assert!(got[1].is_empty());
    }

    #[test]
    fn zip_preset_summary_covers_four_param_groups() {
        let mut c = ZipCfg::default();
        c.format = "7z".into();
        c.level = 9;
        c.method = "lzma2".into();
        c.solid = true;
        c.del_src = true;
        c.pw_mode = "random".into();
        c.pw_len = 16;
        let groups = zip_preset_summary(&c, 0);
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].0, "概覽");
        assert_eq!(groups[0].1[0], "格式 7Z");
        assert_eq!(groups[0].1[1], "級別 9");
        assert_eq!(groups[1].1[0], "固實 開");
        assert_eq!(groups[1].1[2], "刪來源 開");
        assert_eq!(groups[3].1[0], "密碼 隨機 16");
        assert_eq!(groups[2].1[0], "目錄 同層");
    }

    #[test]
    fn zip_preset_drop_index_parses_only_preset_ids() {
        assert_eq!(zip_preset_drop_index("__zip_preset|0"), Some(0));
        assert_eq!(zip_preset_drop_index("__zip_preset|12"), Some(12));
        assert_eq!(zip_preset_drop_index("__zip_preset|x"), None);
        assert_eq!(zip_preset_drop_index("__zip_preset|-1"), None);
        assert_eq!(zip_preset_drop_index("__recycle__"), None);
        assert_eq!(zip_preset_drop_index("__zip_preset|"), None);
        // 密碼方案落點與方案落點分開，不能互相誤認。
        assert_eq!(pw_preset_drop_index("__pw_preset|0"), Some(0));
        assert_eq!(pw_preset_drop_index("__pw_preset|12"), Some(12));
        assert_eq!(pw_preset_drop_index("__pw_preset|x"), None);
        assert_eq!(pw_preset_drop_index("__zip_preset|0"), None);
    }

    #[test]
    fn zip_sevenz_exists_rejects_blank_and_missing() {
        assert!(!zip_sevenz_exists("   "));
        assert!(!zip_sevenz_exists("C:\\__no_such_7z__.exe"));
    }






    #[test]
    fn nav_label_chars_uses_pinyin_initials_and_last() {
        assert_eq!(nav_label_chars("剪切板"), Some(('j', 'b')));
        assert_eq!(nav_label_chars("Desktop"), Some(('d', 'p')));
        assert_eq!(nav_label_chars("A"), Some(('a', 'a')));
        assert_eq!(nav_label_chars("!!!"), None);
    }

    #[test]
    fn nav_label_plan_autojump_threshold_and_groups() {
        let hits: Vec<NavLabelHit> = (0..60).map(|i| NavLabelHit {
            key: format!("k{i}"), ch1: 'a', ch2: 'b', rank: i,
        }).collect();
        // 少數候選（<= 安全標籤數+1）才自動跳，多數用分組標籤。
        let few_hits: Vec<NavLabelHit> = hits[..3].to_vec();
        let few = nav_label_plan(&few_hits, 'b', NAV_LABELS, NAV_LABEL_SAFE, true);
        assert!(few.autojump);
        let many = nav_label_plan(&hits, 'b', NAV_LABELS, NAV_LABEL_SAFE, true);
        assert!(!many.autojump);
        let forced = nav_label_plan(&hits, 'b', NAV_LABELS, NAV_LABEL_SAFE, false);
        assert!(!forced.autojump);
    }

    #[test]
    fn nav_label_conflicts_conceal_and_recover() {
        let mut marks = vec![
            NavLabelMark { key: "a".into(), ch2: 'a', label: 's', group: 0, concealed: false },
            NavLabelMark { key: "b".into(), ch2: 'b', label: 'f', group: 0, concealed: false },
        ];
        let c = egui::Rect::from_min_size(egui::Pos2::new(10.0, 10.0), egui::Vec2::new(14.0, 14.0));
        let t = egui::Rect::from_min_size(egui::Pos2::new(0.0, 0.0), egui::Vec2::new(20.0, 20.0));
        nav_label_resolve_conflicts(&mut marks, &[("a".into(), c, t), ("b".into(), c, t)]);
        assert!(marks.iter().any(|m| m.concealed), "重疊時應遮蔽");
        let far = egui::Rect::from_min_size(egui::Pos2::new(500.0, 500.0), egui::Vec2::new(14.0, 14.0));
        let far_title = egui::Rect::from_min_size(egui::Pos2::new(500.0, 500.0), egui::Vec2::new(20.0, 20.0));
        nav_label_resolve_conflicts(&mut marks, &[("a".into(), c, t), ("b".into(), far, far_title)]);
        assert!(marks.iter().all(|m| !m.concealed), "分開後應恢復");
    }

    #[test]
    fn nav_traverse_step_wraps_both_ways() {
        assert_eq!(nav_traverse_step(0, -1, 3), 2);
        assert_eq!(nav_traverse_step(2, 1, 3), 0);
        assert_eq!(nav_traverse_step(1, 1, 0), 0);
    }
}
