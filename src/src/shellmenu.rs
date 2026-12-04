//! 系統級檔案操作（Windows 回收筒、內容／系統屬性、建立捷徑）。
//!
//! v30.234：原本的「Windows 系統功能表…」原生彈出選單（user32 CreatePopupMenu +
//! TrackPopupMenu）整個拆掉，改成主選單裡的獨立列（在檔案總管顯示／以預設程式開啟／
//! 複製完整路徑／內容／系統屬性…）。這裡只留單一動作的實作：
//! `show_properties`（shell 的 properties 動詞）、`trash_os`（真正的資源回收筒，
//! SHFileOperationW + FOF_ALLOWUNDO）、`make_shortcut`（.lnk）。
//!
//! 非 Windows 平台全部退化成 no-op，不影響編譯。

use std::path::{Path, PathBuf};

/// 開啟 Windows 的「內容／系統屬性」視窗（shell 的 properties 動詞）。
/// 回傳是否成功叫起系統對話框。
#[cfg(windows)]
pub fn show_properties(path: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
    let p = wide(&path.to_string_lossy());
    let verb = wide("properties");
    unsafe {
        ShellExecuteW(0, verb.as_ptr(), p.as_ptr(), std::ptr::null(),
                      std::ptr::null(), SW_SHOWNORMAL) as isize > 32
    }
}

#[cfg(not(windows))]
pub fn show_properties(_path: &Path) -> bool { false }


/// 所有回收站入口共用的一道守衛：即使呼叫端忘了先擋，也絕不把系統目錄送進 Shell。
fn validate_trash_paths(paths: &[PathBuf]) -> Result<(), String> {
    if paths.is_empty() { return Ok(()); }
    for p in paths {
        if let Some(reason) = crate::danger::danger_path_rejected(p) {
            return Err(format!("危險路徑已拒絕（{}）：{}", reason, p.display()));
        }
    }
    Ok(())
}

/// 把選取項目送進系統資源回收筒（`FOF_ALLOWUNDO`，桌面可還原）。
///
/// 回傳語義：
/// - `Ok(true)`：已進系統回收筒；
/// - `Ok(false)`：本平台不支援（呼叫端退回本機側車回收匣）；
/// - `Err`：作業失敗／被中止。呼叫端必須保留原位，**禁止**靜默降級成
///   側車回收或永久刪。
#[cfg(windows)]
pub fn trash_os(paths: &[PathBuf]) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE,
        FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    };
    if paths.is_empty() { return Ok(false); }
    validate_trash_paths(paths)?;
    // pFrom：每個路徑 wide + NUL，末尾再補一個 NUL（雙 \0 結尾）。
    let mut from: Vec<u16> = Vec::new();
    for p in paths {
        from.extend(p.as_os_str().encode_wide());
        from.push(0);
    }
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: 0,
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    // SAFETY：from 向量在 op 呼叫期間存活；pFrom 指向其內部 buffer，雙 NUL 結尾。
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 { return Err(format!("SHFileOperationW 失敗（碼 {rc}）")); }
    if op.fAnyOperationsAborted != 0 { return Err("資源回收作業被中止".into()); }
    Ok(true)
}

#[cfg(not(windows))]
pub fn trash_os(paths: &[PathBuf]) -> Result<bool, String> {
    validate_trash_paths(paths)?;
    Ok(false)
}

/// COM 初始化（apartment-threaded）。回傳 HRESULT；呼叫端據此決定要不要配對釋放。
/// 回 `RPC_E_CHANGED_MODE` 代表執行緒已經在別的模式初始化過，**不補** `com_uninit`。
#[cfg(windows)]
pub fn com_init() -> i32 {
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    // SAFETY：pvreserved 保留參數必須為 null。
    unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) }
}

/// 與 [`com_init`] 成對的釋放；只有初始化成功（未變更模式）時才呼叫。
#[cfg(windows)]
pub fn com_uninit() {
    use windows_sys::Win32::System::Com::CoUninitialize;
    unsafe { CoUninitialize(); }
}

/// 釋放 COM 工作階段配置的記憶體（如 SHBrowseForFolderW 回傳的 PIDL）。
#[cfg(windows)]
pub fn com_free(pv: *mut std::ffi::c_void) {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    // SAFETY：指標由 COM 配置取得；null 呼叫 CoTaskMemFree 本身安全。
    unsafe { CoTaskMemFree(pv) }
}

/// COM 工作階段 RAII 守衛：建構時 [`com_init`]，`Drop` 時配對 [`com_uninit`]。
///
/// 語義：
/// - 初始化成功（`S_OK`／`S_FALSE`）才記 `need_uninit`，離開作用域一律配對釋放，
///   包含提前 `return` 與恐慌展開路徑（取到即 release，各退出路徑都 release）；
/// - `RPC_E_CHANGED_MODE`（執行緒已在別的模式初始化）不補釋放，避免誤釋既有工作階段；
/// - 其他初始化錯誤（未遞增參考計數）不呼叫 `CoUninitialize`，避免參考計數錯配。
///
/// 只在 Windows 編譯（唯一呼叫點 `pick_folder` 本身即 `#[cfg(windows)]`），
/// 非 Windows 建置中此符號根本不存在，不留下 no-op 死碼。
#[cfg(windows)]
pub struct ComGuard {
    need_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    /// 開啟 COM 工作階段；回傳守衛，離開作用域時自動配對釋放。
    pub fn new() -> Self {
        let hr = com_init();
        // SUCCEEDED：HRESULT >= 0。RPC_E_CHANGED_MODE 與其他負數錯誤都不補釋放。
        Self { need_uninit: hr >= 0 }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.need_uninit { com_uninit(); }
    }
}

/// 在 dir 裡建立指向 target 的 Windows 捷徑（.lnk）。
/// 用 WScript.Shell 的 CreateShortcut，穩定且不必手刻 COM vtable；
/// 隱藏視窗執行（CREATE_NO_WINDOW = 0x08000000），不會閃出主控台。
#[cfg(windows)]
pub fn make_shortcut(target: &Path, dir: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    let name = target.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "shortcut".into());
    // 同名就補 -1、-2…，避免直接蓋掉既有捷徑
    let mut lnk = dir.join(format!("{}.lnk", name));
    let mut k = 1;
    while lnk.exists() {
        lnk = dir.join(format!("{} - {}.lnk", name, k));
        k += 1;
    }
    // PowerShell 單引號字串裡的 ' 要用 '' 跳脫
    let esc = |s: &str| s.replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.Save()",
        esc(&lnk.to_string_lossy()),
        esc(&target.to_string_lossy()),
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(0x0800_0000)
        .status()?;
    if status.success() { Ok(()) } else { Err(std::io::Error::new(std::io::ErrorKind::Other, "powershell shortcut failed")) }
}

#[cfg(not(windows))]
pub fn make_shortcut(_target: &Path, _dir: &Path) -> std::io::Result<()> { Ok(()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_validator_rejects_system_paths() {
        assert!(validate_trash_paths(&[PathBuf::from("C:\\Windows")]).is_err());
        assert!(validate_trash_paths(&[PathBuf::from("D:\\$Recycle.Bin")]).is_err());
        assert!(validate_trash_paths(&[PathBuf::from("C:\\Users\\me\\Pictures")]).is_ok());
    }
}
