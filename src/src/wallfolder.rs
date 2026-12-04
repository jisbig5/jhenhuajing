//! 段3：資料夾動態壁紙純層——目錄列舉、避重抽取、範圍與優先級解析。
//!
//! 不碰 ctx／不寫盤；寫入只走 `save_cfg` 同輪（後端提交分支）。
//! 動態壁紙是獨立一套欄位，不寫 `wall_by_page`。

/// 列舉資料夾內可用圖片（縮圖管線口徑用 `is_img_ext`）。`recursive` 決定是否含子層。
pub fn list_images(dir: &str, recursive: bool) -> Vec<String> {
    let mut out = Vec::new();
    let root = std::path::Path::new(dir);
    if !root.is_dir() { return out; }

    let entries: Vec<std::path::PathBuf> = if recursive {
        walkdir::WalkDir::new(root)
            .into_iter()
            .filter_map(|e| e.ok())
            .map(|e| e.path().to_path_buf())
            .collect()
    } else {
        match std::fs::read_dir(root) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).collect(),
            Err(_) => Vec::new(),
        }
    };

    for p in entries {
        if !p.is_file() { continue; }
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if crate::model::is_img_ext(&ext) {
            out.push(p.to_string_lossy().to_string());
        }
    }
    out
}

/// 範圍是否「全部頁」（`all`）；其餘視為「僅這一頁」。
pub fn scope_all(scope: &str) -> bool {
    scope == "all"
}

/// 抽取下一張索引。
/// - `reroll` 關：沿用 `last`（仍有效則固定，直到手動換）。
/// - `reroll` 開：隨機一張；至少兩張時避開 `last`（來回切不重複同一張）。
/// - `rand` 注入隨機源，方便單測確定性驗證。
pub fn pick_index(
    len: usize,
    last: Option<u32>,
    reroll: bool,
    rand: impl Fn() -> u32,
) -> Option<u32> {
    if len == 0 { return None; }
    if !reroll {
        return last.filter(|&i| (i as usize) < len);
    }
    if len == 1 { return Some(0); }
    let mut idx = rand() % len as u32;
    if let Some(l) = last {
        if idx == l { idx = (idx + 1) % len as u32; }
    }
    Some(idx)
}

/// 動態壁紙是否啟用（來源路徑非空）。
pub fn dynamic_active(folder: &Option<String>) -> bool {
    folder.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false)
}

/// 優先級解析（驗存在）：動態路徑檔案已失效（刪／移）→ 回落靜態預設。
pub fn resolve_existing<'a>(dynamic: Option<&'a str>, static_path: &'a str) -> &'a str {
    match dynamic {
        Some(d) if !d.trim().is_empty() && std::path::Path::new(d).exists() => d,
        _ => static_path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_folder_scope_all_pages() {
        assert!(scope_all("all"));
        assert!(!scope_all("page"));
    }

    #[test]
    fn wall_folder_reroll_no_repeat() {
        // reroll 開、兩張：隨機源給 last 同一張時，必須避到另一張。
        let last = Some(0u32);
        let idx = pick_index(2, last, true, || 0);
        assert_eq!(idx, Some(1));
        // 三張：隨機源 0 且 last 1 → 不衝突，留 0。
        let idx2 = pick_index(3, Some(1), true, || 0);
        assert_eq!(idx2, Some(0));
        // reroll 關：沿用 last，不隨機。
        let idx3 = pick_index(3, Some(2), false, || 0);
        assert_eq!(idx3, Some(2));
    }

    #[test]
    fn wall_folder_empty_disabled() {
        // 不存在目錄 → 空清單，套用應禁用。
        let list = list_images("/no/such/folder/wallfolder-xyz", false);
        assert!(list.is_empty());
        assert!(pick_index(list.len(), None, true, || 0).is_none());
    }

    #[test]
    fn wall_folder_fallback_on_missing() {
        // 動態來源失效（不存在）→ 回落靜態路徑。
        let static_path = "/static/wall.png";
        let got = resolve_existing(Some("/no/such/missing.png"), static_path);
        assert_eq!(got, static_path);
        // 動態為空 → 回落靜態。
        let got2 = resolve_existing(Some(""), static_path);
        assert_eq!(got2, static_path);
    }

    #[test]
    fn wall_folder_priority_over_static() {
        // 動態未啟用 → 用靜態。
        assert!(dynamic_active(&Some("/dyn/folder".into())));
        assert!(!dynamic_active(&None));
        assert!(!dynamic_active(&Some("  ".into())));
    }
}
