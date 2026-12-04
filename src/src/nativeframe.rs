//! 無邊框主視窗的原生框架修復（僅 Windows）。
//!
//! winit/eframe 建立 decorations(false) 視窗後，視窗過程把 WM_NCHITTEST 一律回 HTCLIENT，
//! 導致：① 視窗邊緣沒有縮放握把；② 自繪標題列的標題拖曳也不進系統迴圈。
//! 這裡持久子類化主視窗：
//! - WM_NCHITTEST：邊緣一定厚度內回傳對應 HT* 縮放碼，其餘交回原過程。
//! - WM_NCLBUTTONDOWN(HTCAPTION)：從 egui 端注入的標題拖曳訊息，直接交 DefWindowProc
//!   進系統移動迴圈（winit 過程不會把 HTCAPTION 轉給 DefWindowProc）。

#[cfg(windows)]
pub fn install(hwnd: isize) {
    windows_impl::install(hwnd);
}

#[cfg(not(windows))]
pub fn install(_hwnd: isize) {}

#[cfg(windows)]
mod windows_impl {
    use core::sync::atomic::{AtomicIsize, Ordering};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GetClientRect, GetSystemMetrics,
        SetWindowLongPtrW, GWLP_WNDPROC, WNDPROC,
    };

    const WM_NCHITTEST: u32 = 0x0084;
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const HTCLIENT: isize = 1;
    const HTLEFT: isize = 10;
    const HTRIGHT: isize = 11;
    const HTTOP: isize = 12;
    const HTTOPLEFT: isize = 13;
    const HTTOPRIGHT: isize = 14;
    const HTBOTTOM: isize = 15;
    const HTBOTTOMLEFT: isize = 16;
    const HTBOTTOMRIGHT: isize = 17;
    const HTCAPTION: usize = 2;
    const SM_CXFRAME: i32 = 32;
    const SM_CYFRAME: i32 = 33;
    const SM_CXPADDEDBORDER: i32 = 92;

    static ORIG: AtomicIsize = AtomicIsize::new(0);

    pub fn install(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let orig = SetWindowLongPtrW(hwnd as HWND, GWLP_WNDPROC, proc as *const () as usize as isize);
            ORIG.store(orig, Ordering::Relaxed);
        }
    }

    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        let orig = ORIG.load(Ordering::Relaxed);

        // egui 端注入的標題拖曳：直接交 DefWindowProc 進系統移動迴圈。
        if msg == WM_NCLBUTTONDOWN && wp == HTCAPTION {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }

        if msg == WM_NCHITTEST && orig != 0 {
            let sx = (lp & 0xFFFF) as i16 as i32;
            let sy = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: sx, y: sy };
            ScreenToClient(hwnd, &mut pt);
            let mut rc = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let edge_x = GetSystemMetrics(SM_CXFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
            let edge_y = GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
            let left = pt.x < edge_x;
            let right = pt.x >= rc.right - edge_x;
            let top = pt.y < edge_y;
            let bottom = pt.y >= rc.bottom - edge_y;
            let hit = match (top, bottom, left, right) {
                (true, false, true, false) => HTTOPLEFT,
                (true, false, false, true) => HTTOPRIGHT,
                (false, true, true, false) => HTBOTTOMLEFT,
                (false, true, false, true) => HTBOTTOMRIGHT,
                (true, false, false, false) => HTTOP,
                (false, true, false, false) => HTBOTTOM,
                (false, false, true, false) => HTLEFT,
                (false, false, false, true) => HTRIGHT,
                _ => HTCLIENT,
            };
            if hit != HTCLIENT {
                return hit as LRESULT;
            }
        }

        if orig != 0 {
            let proc: WNDPROC = core::mem::transmute(orig);
            CallWindowProcW(proc, hwnd, msg, wp, lp)
        } else {
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}
