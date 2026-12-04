//! 危險路徑／reparse 守護（B3 P0）。
//!
//! 職責：集中判定哪些路徑禁止進入刪除／覆蓋／入根流程；識別 reparse／symlink 並安全移除。
//! 自身數據目錄（config 父目錄、app 暫存、各 root 的 `.shutter`）由調用方按 `starts_with`
//! 單獨放行，本模塊不判斷、也不預設放行任何使用者路徑。

use std::path::Path;

/// 危險路徑黑名單判定。
///
/// 回傳 `Some(原因)`＝拒絕；`None`＝放行。規則：
/// - 空路徑、磁碟機根（父層為空）；
/// - 根級 `Windows`、`Program Files`／`Program Files (x86)`、`system32`；
/// - 根級 `Users`（僅 `C:\Users` 本身，其下使用者目錄不擋）；
/// - 任意層 `AppData`；
/// - `$Recycle.Bin`、`System Volume Information`。
pub(crate) fn danger_path_rejected(p: &Path) -> Option<&'static str> {
    let s = p.to_string_lossy().trim().to_string();
    if s.is_empty() {
        return Some("空路徑");
    }
    let low = s.to_lowercase();
    let segs: Vec<&str> = low.split(['\\', '/']).filter(|x| !x.is_empty()).collect();

    // 磁碟機根（如 C:\、D:\）或 POSIX 根 /：只保留磁碟代號一段，或切分後無段且以 / 開頭
    if segs.len() == 1 && segs[0].ends_with(':') {
        return Some("磁碟機根目錄");
    }
    if segs.is_empty() && low.starts_with('/') {
        return Some("磁碟機根目錄");
    }

    // 剝離開頭磁碟代號段（C:、D: …），根級規則看其餘段
    let mut rest = segs;
    if let Some(first) = rest.first() {
        if first.ends_with(':') {
            rest.remove(0);
        }
    }

    // 任意層 AppData
    if rest.iter().any(|x| *x == "appdata") {
        return Some("AppData 目錄");
    }
    // 根級系統安裝目錄
    if let Some(first) = rest.first() {
        if *first == "windows" || first.starts_with("program files") || *first == "system32" {
            return Some("系統安裝目錄");
        }
    }
    // 根級 Users（僅本體）
    if rest.len() == 1 && rest[0] == "users" {
        return Some("Users 根級");
    }
    if rest.iter().any(|x| *x == "$recycle.bin" || *x == "system volume information") {
        return Some("系統回收／隱藏目錄");
    }
    None
}

/// 是否為 reparse point（symlink／junction）。無法取 metadata 時回 `false`（交由後續操作報錯）。
pub(crate) fn is_reparse(p: &Path) -> bool {
    std::fs::symlink_metadata(p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// `child` 是否位於 `parent` 之內（兩邊都先 canonicalize；失敗就退回原路徑作字首比對）。
/// 用來擋「把資料夾貼進它自己／輸出檔寫在待刪來源裡」這類自我包含操作。
pub(crate) fn path_contains(parent: &Path, child: &Path) -> bool {
    let p = parent.canonicalize().unwrap_or_else(|_| parent.to_path_buf());
    let c = child.canonicalize().unwrap_or_else(|_| child.to_path_buf());
    c.starts_with(p)
}

/// 安全移除：reparse／symlink 只刪連結本體，不進入、不遞迴；一般檔案／目錄按型態移除。
///
/// - 連結本體：`remove_file` 失敗再試 `remove_dir`（Unix 上指向目錄的 symlink 兩者皆可）；
/// - 一般目錄：`remove_dir_all`；一般檔案：`remove_file`；
/// - 不存在路徑視為成功（冪等），不 panic。
///
/// 回傳 `Ok(())` 已移除；`Err` 保留原狀，呼叫端不得靜默降級。
pub(crate) fn safe_remove(p: &Path) -> std::io::Result<()> {
    let meta = match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(meta) => meta,
    };
    let ft = meta.file_type();
    if is_reparse(p) {
        return std::fs::remove_file(p).or_else(|_| std::fs::remove_dir(p));
    }
    if ft.is_dir() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
}

/// 被目前篩選隱藏、但仍留在選取集中的項目數。
/// 刪除前用這條統一計算風險提示，避免「勾了卻看不到」的誤刪。
pub fn hidden_selected_count(selected: &[String], visible: &[String]) -> usize {
    selected.iter().filter(|p| !visible.iter().any(|v| v == *p)).count()
}

/// 刪除確認框的統一風險提示；沒有隱藏勾選則回 None。
pub fn hidden_selection_warning(selected: &[String], visible: &[String]) -> Option<String> {
    let n = hidden_selected_count(selected, visible);
    if n == 0 { None } else {
        Some(format!("其中 {n} 項目前被篩選隱藏，仍會一併刪除"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_normal_paths() {
        let ok = [
            "photos/a.jpg",
            "/home/user/photos",
            "C:\\Users\\me\\Pictures\\a.jpg",
            "D:\\Projects\\x\\y.png",
            "relative/subdir",
        ];
        for p in ok {
            assert_eq!(danger_path_rejected(Path::new(p)), None, "應放行：{p}");
        }
    }

    #[test]
    fn reject_system_paths() {
        let cases = [
            ("", "空路徑"),
            ("C:\\", "磁碟機根目錄"),
            ("C:\\Windows", "系統安裝目錄"),
            ("C:\\Program Files", "系統安裝目錄"),
            ("C:\\Program Files (x86)\\app", "系統安裝目錄"),
            ("C:\\Users", "Users 根級"),
            ("D:\\$Recycle.Bin", "系統回收／隱藏目錄"),
            ("C:\\System Volume Information", "系統回收／隱藏目錄"),
            ("C:\\Users\\me\\AppData\\Local", "AppData 目錄"),
            ("C:\\data\\AppData\\roaming", "AppData 目錄"),
        ];
        for (p, reason) in cases {
            let got = danger_path_rejected(Path::new(p));
            assert!(got.is_some(), "應拒絕：{p}");
            assert_eq!(got.unwrap(), reason, "原因不符：{p}");
        }
    }

    #[test]
    fn symlink_only_removes_link_body() {
        let tmp = std::env::temp_dir().join("danger_test_symlink");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let target = tmp.join("target_dir");
        std::fs::create_dir_all(&target).unwrap();
        let marker = target.join("keep.txt");
        std::fs::write(&marker, b"keep").unwrap();
        let link = tmp.join("link_dir");
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&target, &link);
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(&target, &link);
        // 開發者模式未開時 Windows 建 symlink 需要特權；此環境跳過，不當成產品缺陷。
        if made.is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            return;
        }

        assert!(is_reparse(&link));
        safe_remove(&link).unwrap();

        // 連結已刪，目標目錄與標記檔保留
        assert!(!link.exists());
        assert!(target.exists());
        assert!(marker.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn safe_remove_missing_path_is_ok_no_panic() {
        let ghost = std::env::temp_dir().join("danger_test_ghost_nonexistent_12345");
        safe_remove(&ghost).unwrap();
    }

    #[test]
    fn safe_remove_regular_file_and_dir() {
        let tmp = std::env::temp_dir().join("danger_test_regular");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let f = tmp.join("a.txt");
        std::fs::write(&f, b"x").unwrap();
        safe_remove(&f).unwrap();
        assert!(!f.exists());

        let d = tmp.join("sub");
        std::fs::create_dir_all(&d).unwrap();
        safe_remove(&tmp).unwrap();
        assert!(!tmp.exists());
    }

    #[test]
    fn hidden_selection_warning_counts_only_filtered_out() {
        let sel = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let vis = vec!["a".to_string(), "c".to_string()];
        assert_eq!(hidden_selected_count(&sel, &vis), 1);
        assert_eq!(hidden_selection_warning(&sel, &vis),
            Some("其中 1 項目前被篩選隱藏，仍會一併刪除".to_string()));
        assert!(hidden_selection_warning(&sel, &sel).is_none());
    }

    #[test]
    fn path_contains_detects_self_copy() {
        let root = std::env::temp_dir().join(format!("danger_contains_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(path_contains(&root, &root.join("sub")));
        assert!(!path_contains(&root.join("sub"), &root));
        let _ = std::fs::remove_dir_all(&root);
    }
}
