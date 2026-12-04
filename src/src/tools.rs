//! 文件模式「工具」頁：啟動內附／外部獨立程式。
//!
//! 設計邊界（照用戶定案）：
//! - 工具頁只做到達——點圖標即啟動，不改任何資料、不碰收藏／會話／主頁。
//! - TypeSwap 是 eframe 0.37 獨立程式，界面庫版本與本程式（0.29）不同，
//!   不能當普通控制項嵌進同一視窗，只能以獨立進程啟動（與 gallery-dl 同一套）。
//! - 解析順序：設定覆寫 → 內附 exe（解到設定目錄 runtime/）→ exe 同層兜底。
//! - 啟動一律 `Command::new(path)`，不經 shell、不等待、不吃掉標準輸出，
//!   避免命令注入與阻塞 UI。

use std::path::{Path, PathBuf};

/// 內附 TypeSwap（Windows）。長度比對用來判斷版本更新後重解。
#[cfg(windows)]
const BUNDLED_TYPESWAP: &[u8] = include_bytes!("../assets/runtime/typeswap.exe");

/// 工具種類：決定內附檔名與同層兜底檔名。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    /// 字形簿（繁簡轉換／批量替換／字形替換）。
    Hanzi,
}

impl ToolKind {
    /// 內附檔名（解到設定目錄 runtime/）。
    pub fn bundled_name(self) -> &'static str {
        match self { ToolKind::Hanzi => "typeswap.exe" }
    }
    /// 除錯部署時 exe 同層兜底檔名。
    pub fn side_name(self) -> &'static str {
        match self { ToolKind::Hanzi => "typeswap.exe" }
    }
    /// 設定覆寫欄位Key（供呼叫端取 cfg 字串）。
    pub fn cfg_key(self) -> &'static str {
        match self { ToolKind::Hanzi => "typeswap_path" }
    }
}

/// 內附位元組：目前只有 TypeSwap 內附。
#[cfg(windows)]
fn bundled_bytes(kind: ToolKind) -> Option<&'static [u8]> {
    match kind { ToolKind::Hanzi => Some(BUNDLED_TYPESWAP) }
}
#[cfg(not(windows))]
fn bundled_bytes(_kind: ToolKind) -> Option<&'static [u8]> { None }

/// 解析工具可執行檔：設定覆寫 → 內附解包 → exe 同層兜底。
/// 回傳 `(路徑, 是否就緒)`；就緒＝档案存在可啟動。
pub fn resolve_tool(kind: ToolKind, cfg_override: &str) -> (String, bool) {
    let ov = cfg_override.trim();
    if !ov.is_empty() && Path::new(ov).is_file() {
        return (ov.to_string(), true);
    }
    // 內附檔第一次用到時解到設定目錄 `runtime/`；長度不符代表版本更新，重解。
    #[cfg(windows)]
    {
        if let Some(bytes) = bundled_bytes(kind) {
            let dir = crate::app::config_dir().join("runtime");
            let _ = std::fs::create_dir_all(&dir);
            let target = dir.join(kind.bundled_name());
            let stale = !target.is_file()
                || target.metadata().map(|m| m.len() as usize != bytes.len()).unwrap_or(true);
            if stale {
                // 解包失敗不假裝就緒；保留舊檔讓下次可重試。
                if std::fs::write(&target, bytes).is_err() {
                    return (String::new(), false);
                }
            }
            if target.is_file() {
                return (target.to_string_lossy().into_owned(), true);
            }
        }
    }
    // 同層兜底：exe 旁邊放一份（部署走這條）。
    if let Some(side) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join(kind.side_name())))
    {
        if side.is_file() {
            return (side.to_string_lossy().into_owned(), true);
        }
    }
    (String::new(), false)
}

/// 啟動工具：`Command::new(path)` 直接啟動，不經 shell、不等待。
/// 路徑不存在回 Err("notfound")；spawn 失敗回錯誤訊息給 UI 顯示。
pub fn launch_tool(exe: &str) -> Result<(), String> {
    if exe.trim().is_empty() || !Path::new(exe).is_file() {
        return Err("notfound".into());
    }
    std::process::Command::new(exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 把設定覆寫路徑標準化成可用字串： trim 後回傳，空白＋前後括號一律去掉。
pub fn normalize_override(s: &str) -> String {
    s.trim().trim_matches('"').trim().to_string()
}

/// 路徑看起來是有效可執行檔（存在且為檔案；Windows 認 .exe）。
pub fn looks_like_exe(s: &str) -> bool {
    let p = PathBuf::from(s.trim());
    if !p.is_file() { return false; }
    #[cfg(windows)]
    {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    { true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_names_are_distinct() {
        assert_eq!(ToolKind::Hanzi.bundled_name(), "typeswap.exe");
        assert_eq!(ToolKind::Hanzi.cfg_key(), "typeswap_path");
    }

    #[test]
    fn normalize_override_strips_quotes() {
        assert_eq!(normalize_override("  \"C:\\tools\\a.exe\"  "), "C:\\tools\\a.exe");
        assert_eq!(normalize_override("   "), "");
    }

    #[test]
    fn launch_tool_rejects_missing_path() {
        assert!(launch_tool("").is_err());
        assert!(launch_tool("__definitely_missing_tool__.exe").is_err());
    }

    #[test]
    fn looks_like_exe_requires_existing_file() {
        assert!(!looks_like_exe(""));
        assert!(!looks_like_exe("__missing__.exe"));
    }
}
