//! 把縮圖拖到外部程式（Photoshop / Affinity / Illustrator / Explorer…）＝Windows 原生 OLE 拖放。
//!
//! eframe/egui 本身只會拖「視窗」，不提供檔案拖出去。這裡的做法是：
//! 1) 把要拖的檔案清單放進剪貼簿（CF_HDROP，DROPFILES）；
//! 2) 用 `OleGetClipboard()` 取得 shell 現成的 `IDataObject`；
//! 3) 自製一個最小的 `IDropSource`，交給 `DoDragDrop()` 進行真正的檔案拖放。
//!
//! 這樣不必自己實作 `IDataObject`/`IEnumFORMATETC`（那才是真的難寫），
//! 外部程式（Adobe 系、Affinity 系、檔案總管）拿到的就是標準 CF_HDROP。


/// 把檔案放進系統剪貼簿（CF_HDROP + Preferred DropEffect），讓檔案總管 Ctrl+V 能貼上。
/// cut=true 標成「剪下／移動」（DROPEFFECT_MOVE），false 標成「複製」（DROPEFFECT_COPY）。
/// 這裡只寫剪貼簿，不進行拖放，也不清掉剪貼簿（貼上之前要一直留著）。
#[cfg(windows)]
pub fn put_files(hwnd: isize, paths: &[std::path::PathBuf], cut: bool) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{HWND, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_MOVE};
    use windows_sys::Win32::UI::Shell::DROPFILES;

    if paths.is_empty() { return false; }

    // ---- CF_HDROP：UTF-16 路徑清單，最後補一個額外的 \0 結束整張表 ----
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        if let Some(s) = p.to_str() {
            wide.extend(std::ffi::OsStr::new(s).encode_wide());
            wide.push(0);
        }
    }
    if wide.is_empty() { return false; }
    wide.push(0);

    let head = std::mem::size_of::<DROPFILES>();
    let total = head + wide.len() * 2;
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, total) as HGLOBAL;
        if h.is_null() { return false; }
        let mem = GlobalLock(h) as *mut u8;
        if mem.is_null() { return false; }
        let df = mem as *mut DROPFILES;
        (*df).pFiles = head as u32;
        (*df).pt.x = 0; (*df).pt.y = 0;
        (*df).fNC = 0;
        (*df).fWide = 1;
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, mem.add(head), wide.len() * 2);
        let _ = GlobalUnlock(h);

        // ---- Preferred DropEffect：告诉贴上的一方这是「剪下」还是「复制」----
        let fmt_name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
        let effect_fmt = RegisterClipboardFormatW(fmt_name.as_ptr());
        let effect: u32 = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
        let eh = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<u32>()) as HGLOBAL;
        if !eh.is_null() {
            let em = GlobalLock(eh) as *mut u32;
            if !em.is_null() {
                *em = effect;
                let _ = GlobalUnlock(eh);
            }
        }

        if OpenClipboard(hwnd as HWND) == 0 { return false; }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(CF_HDROP as u32, h as isize) != 0;
        if effect_fmt != 0 && !eh.is_null() {
            let _ = SetClipboardData(effect_fmt, eh as isize);
        }
        let _ = CloseClipboard();
        ok
    }
}

/// 讀回系統剪貼簿的檔案清單（CF_HDROP），給「貼上」用。
/// 跟 put_files 配對：檔案總管或本程式自己寫進去的檔案／資料夾路徑都能讀到。
#[cfg(windows)]
pub fn get_files(hwnd: isize) -> Vec<std::path::PathBuf> {
    use windows_sys::Win32::Foundation::{HANDLE, HWND};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows_sys::Win32::System::Ole::CF_HDROP;
    use windows_sys::Win32::UI::Shell::DragQueryFileW;

    let mut out = Vec::new();
    unsafe {
        if OpenClipboard(hwnd as HWND) == 0 { return out; }
        let h = GetClipboardData(CF_HDROP as u32) as HANDLE;
        if h == 0 { let _ = CloseClipboard(); return out; }
        // DragQueryFileW 第一個呼叫（iFile = 0xFFFFFFFF）回傳檔案數；
        // 它自己會處理 HGLOBAL 的内容，不需要（也不可以）我們 GlobalLock/釋放。
        let count = DragQueryFileW(h, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
        for i in 0..count {
            let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0) as usize;
            if len == 0 { continue; }
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(h, i, buf.as_mut_ptr(), (len + 1) as u32);
            let s = String::from_utf16_lossy(&buf[..len]);
            if !s.is_empty() { out.push(std::path::PathBuf::from(s)); }
        }
        let _ = CloseClipboard();
    }
    out
}

#[cfg(not(windows))]
pub fn put_files(_hwnd: isize, _paths: &[std::path::PathBuf], _cut: bool) -> bool { false }

/// 讀取剪貼簿的 Preferred DropEffect，判斷这次是「剪下」（移動）還是「複製」。
/// 跟 put_files 寫進去的格式對應；讀不到就當複製。
#[cfg(windows)]
pub fn clipboard_is_cut(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::{HANDLE, HWND};
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::System::Ole::DROPEFFECT_MOVE;

    unsafe {
        if OpenClipboard(hwnd as HWND) == 0 { return false; }
        let name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
        let fmt = RegisterClipboardFormatW(name.as_ptr());
        if fmt == 0 { let _ = CloseClipboard(); return false; }
        let h = GetClipboardData(fmt) as HANDLE;
        if h == 0 { let _ = CloseClipboard(); return false; }
        let ptr = GlobalLock(h as *mut std::ffi::c_void) as *const u32;
        let effect = if ptr.is_null() { 0 } else { *ptr };
        let _ = GlobalUnlock(h as *mut std::ffi::c_void);
        let _ = CloseClipboard();
        effect & DROPEFFECT_MOVE != 0
    }
}

#[cfg(not(windows))]
pub fn clipboard_is_cut(_hwnd: isize) -> bool { false }

#[cfg(not(windows))]
pub fn get_files(_hwnd: isize) -> Vec<std::path::PathBuf> { Vec::new() }

/// 剪貼簿裡現在有沒有「檔案」（CF_HDROP）：給右鍵「貼上」決定要不要變灰。
/// 只查格式有沒有登記，不開剪貼簿、拿不到資料也不算失敗。
#[cfg(windows)]
pub fn has_files(_hwnd: isize) -> bool {
    use windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable;
    use windows_sys::Win32::System::Ole::CF_HDROP;
    unsafe { IsClipboardFormatAvailable(CF_HDROP as u32) != 0 }
}

#[cfg(not(windows))]
pub fn has_files(_hwnd: isize) -> bool { false }
