//! debugflags：除錯／截圖驗收開關的統一讀取入口（命名債凍結期先建空殼）。
//!
//! 現階段開關值仍讀舊環境變數（映射見 [`Flag`] 各變體註釋）；第二段命名統一時
//! 只改本層的變數名字串，調用點不動。新代碼不許再直接 `std::env::var` 讀除錯
//! 開關，一律走這裡。
//!
//! **release 閘**：`debug_assertions` 關閉（release 構型）時四個讀口恆回
//! `false` / `None`，環境變數不再能改動發布行為；debug 構型照舊可讀，供截幀／
//! 除錯使用。改名批只換 `env_key` 表裡的字串，閘不動。
#![deny(warnings)]

/// 除錯／驗收開關。枚舉鍵是內部新名，舊變數名由 [`env_key`] 映射。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    /// `JHENHUAJING_ACD_MENU`：值為 u8 選單序（取值型）。
    AcdMenu,
    /// `JHENHUAJING_VIEWPOP`：在場即開。
    ViewPop,
    /// `JHENHUAJING_OPEN_SETTINGS`：在場即開。
    OpenSettings,
    /// `JHENHUAJING_SET_PAGE`：值為 u8 葉號（取值型）。
    SetPage,
    /// `JHENHUAJING_OPEN_DIALOG`：值為 `batch`（取值型）。
    OpenDialog,
    /// `JHENHUAJING_VIEW`：值為起始視圖名（取值型）。
    StartView,
    /// `JHENHUAJING_BENCH`：實測測試專用，值為待測圖檔路徑（取值型）。
    /// 僅 test 構型存在（`#[ignore]` 實測用例使用）；產物碼不構造本變體，故不進 release 枚舉。
    #[cfg(test)]
    Bench,
    /// `JHENHUAJING_MENU_HIT=1`。
    MenuHit,
    /// `JHENHUAJING_KWDBG`：在場即開。
    KwDbg,
    /// `JHENHUAJING_HUD_SLOW=1`。
    HudSlow,
    /// `JHENHUAJING_WALL_SLOW=1`。
    WallSlow,
    /// `JHENHUAJING_FRAME_LOG`：在場即開。
    FrameLog,
    /// `JHENHUAJING_DBG`：在場即開。
    PanelDbg,
    /// `PNL_DEBUG`：在場即開。面板拖拽除錯已在重做，產物構型暫不構造本變體。
    #[cfg(test)]
    PnlDebug,
    /// `DROP_DBG`：在場即開。
    DropDbg,
    /// `ADDR_DRAG_DBG`：在場即開。
    AddrDragDbg,
    /// `JHENHUAJING_LOC`：值為側欄層級序（取值型）。
    /// 生產讀口（loc_view 欄位）已隨舊定位視圖剝離，現僅 test 鍵表列舉；不進產物枚舉。
    #[cfg(test)]
    Loc,
    /// `JHENHUAJING_LOC_DIR`：值為鑽取目錄（取值型）。
    /// 生產讀口（loc_drill 欄位）已隨舊定位視圖剝離，現僅 test 鍵表列舉；不進產物枚舉。
    #[cfg(test)]
    LocDir,
    /// `JHENHUAJING_FONT`：值為字體檔路徑（取值型）。
    Font,
    /// `JHENHUAJING_FONT_INDEX`：值為字體索引（取值型）。
    FontIndex,
    /// `JHENHUAJING_CACHE_DBG=1`：貼圖快取命中／未命中寫進 FrameLog，供幀時間與快取收口量測。
    CacheDbg,
}

/// 枚舉鍵 → 舊環境變數名字串（改名批只改這一張表）。
fn env_key(f: Flag) -> &'static str {
    match f {
        Flag::AcdMenu => "JHENHUAJING_ACD_MENU",
        Flag::ViewPop => "JHENHUAJING_VIEWPOP",
        Flag::OpenSettings => "JHENHUAJING_OPEN_SETTINGS",
        Flag::SetPage => "JHENHUAJING_SET_PAGE",
        Flag::OpenDialog => "JHENHUAJING_OPEN_DIALOG",
        Flag::StartView => "JHENHUAJING_VIEW",
        #[cfg(test)]
        Flag::Bench => "JHENHUAJING_BENCH",
        Flag::MenuHit => "JHENHUAJING_MENU_HIT",
        Flag::KwDbg => "JHENHUAJING_KWDBG",
        Flag::HudSlow => "JHENHUAJING_HUD_SLOW",
        Flag::WallSlow => "JHENHUAJING_WALL_SLOW",
        Flag::FrameLog => "JHENHUAJING_FRAME_LOG",
        Flag::PanelDbg => "JHENHUAJING_DBG",
        #[cfg(test)]
        Flag::PnlDebug => "PNL_DEBUG",
        Flag::DropDbg => "DROP_DBG",
        Flag::AddrDragDbg => "ADDR_DRAG_DBG",
        #[cfg(test)]
        Flag::Loc => "JHENHUAJING_LOC",
        #[cfg(test)]
        Flag::LocDir => "JHENHUAJING_LOC_DIR",
        Flag::Font => "JHENHUAJING_FONT",
        Flag::FontIndex => "JHENHUAJING_FONT_INDEX",
        Flag::CacheDbg => "JHENHUAJING_CACHE_DBG",
    }
}

/// release 構型關閉除錯開關讀取；debug 構型保持原行為。
fn gate_open() -> bool {
    cfg!(debug_assertions)
}

/// 在場即開型：變數存在（含空串）視為 true。release 恆 false。
pub fn present(f: Flag) -> bool {
    gate_open() && std::env::var_os(env_key(f)).is_some()
}

/// `=1` 型：值恰為 `"1"` 視為 true。release 恆 false。
pub fn on(f: Flag) -> bool {
    gate_open() && std::env::var(env_key(f)).map(|v| v == "1").unwrap_or(false)
}

/// 取值型：回原始字串；未設為 `None`。release 恆 None。
pub fn var(f: Flag) -> Option<String> {
    if !gate_open() { return None; }
    std::env::var(env_key(f)).ok()
}

/// 取值型：解析成整數；未設或解析失敗回 `None`。release 恆 None。
pub fn var_u8(f: Flag) -> Option<u8> {
    var(f).and_then(|v| v.parse::<u8>().ok())
}

// ── CLI 顯式開關（release 也生效；僅顯式傳參才開，不走環境變數、不受 debug_assertions 閘影響）──

static CLI_CAPTURE: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
static CLI_UISCRIPT: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();

/// 啟動時由 main 解析 `--capture[=path]` 填入；`None`＝未開。
pub fn set_cli_capture(p: Option<std::path::PathBuf>) {
    let _ = CLI_CAPTURE.set(p);
}
/// `--capture` 傳入的日誌路徑；未開回 `None`。release 構型同樣可讀。
pub fn cli_capture_log() -> Option<std::path::PathBuf> {
    CLI_CAPTURE.get().and_then(|o| o.clone())
}

/// 啟動時由 main 解析 `--ui-script=<file>` 填入；`None`＝未開。
pub fn set_cli_uascript(p: Option<std::path::PathBuf>) {
    let _ = CLI_UISCRIPT.set(p);
}
/// `--ui-script` 腳本檔路徑；未開回 `None`。release 構型同樣可讀。
pub fn cli_uascript() -> Option<std::path::PathBuf> {
    CLI_UISCRIPT.get().and_then(|o| o.clone())
}

static CLI_DEBUG_FLAG: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// 啟動時由 main 解析 `--debug-flag=<name,...>` 填入；空＝未開。
pub fn set_cli_debug_flag(names: Vec<String>) {
    let _ = CLI_DEBUG_FLAG.set(names);
}
/// 名稱是否在 `--debug-flag` 顯式清單中；release 構型同樣可讀。
pub fn cli_debug_flag_on(name: &str) -> bool {
    CLI_DEBUG_FLAG
        .get()
        .map(|v| v.iter().any(|n| n == name))
        .unwrap_or(false)
}

/// 快取 hit/miss 觀察出口：debug 構型走環境變數 `CacheDbg`；release 構型僅在
/// `--debug-flag=cache` 顯式傳入時放行，未傳則不可觀察（不假綠）。
pub fn cache_dbg_on() -> bool {
    present(Flag::CacheDbg) || cli_debug_flag_on("cache")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Flag; 20] = [
        Flag::AcdMenu,
        Flag::ViewPop,
        Flag::OpenSettings,
        Flag::SetPage,
        Flag::OpenDialog,
        Flag::StartView,
        Flag::Bench,
        Flag::MenuHit,
        Flag::KwDbg,
        Flag::HudSlow,
        Flag::WallSlow,
        Flag::FrameLog,
        Flag::PanelDbg,
        Flag::PnlDebug,
        Flag::DropDbg,
        Flag::AddrDragDbg,
        Flag::Loc,
        Flag::LocDir,
        Flag::Font,
        Flag::FontIndex,
    ];

    #[test]
    fn keys_are_distinct() {
        for i in 0..ALL.len() {
            for j in (i + 1)..ALL.len() {
                assert_ne!(env_key(ALL[i]), env_key(ALL[j]), "兩個開關共用了同一個變數名");
            }
        }
    }

    #[test]
    fn unset_flag_is_false_and_none() {
        // 不設環境變數：present/on 皆 false，var/var_u8 為 None。
        assert!(!present(Flag::MenuHit));
        assert!(!on(Flag::MenuHit));
        assert!(var(Flag::StartView).is_none());
        assert!(var_u8(Flag::SetPage).is_none());
    }

    #[test]
    fn release_gate_blocks_all_readouts() {
        // release 構型（debug_assertions 關）：任何讀口都不得回出開關值。
        if !cfg!(debug_assertions) {
            for f in ALL {
                assert!(!present(f), "release 下 present 不得為真");
                assert!(!on(f), "release 下 on 不得為真");
                assert!(var(f).is_none(), "release 下 var 不得有值");
                assert!(var_u8(f).is_none(), "release 下 var_u8 不得有值");
            }
        }
    }
}
