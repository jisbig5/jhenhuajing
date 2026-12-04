//! 文件模式專用：Windows 原生 Shell 右鍵選單（IContextMenu3）託管。
//!
//! 只在文件模式（doc）使用。做法：SHGetDesktopFolder 取桌面 IShellFolder →
//! 用 IShellFolder::ParseDisplayName／BindToObject 取得父資料夾與子項 PIDL →
//! GetUIObjectOf 取 IContextMenu3 → QueryContextMenu 填進彈出 HMENU →
//! 在最頂端插入自訂的「壓縮」分級子選單（項目動態來自已存方案）→
//! 子類化主視窗，把選單訊息轉給 HandleMenuMsg2 → TrackPopupMenuEx（TPM_RETURNCMD）
//! → 原生動詞走 InvokeCommand；自訂壓縮項把方案索引回傳給呼叫端執行。
//!
//! 全程不使用 SHParseDisplayName／SHBindToParent（windows-sys 0.52 把它們關在
//! 不存在的 `Win32_UI_Shell_Common` feature 後），改用 IShellFolder 自己的方法。

#[cfg(windows)]
pub use windows_impl::{show, NativeResult};

#[cfg(not(windows))]
pub enum NativeResult {
    Unavailable,
    Dismissed,
    Compress(usize),
}

#[cfg(not(windows))]
pub fn show(
    _hwnd: isize,
    _x: i32,
    _y: i32,
    _paths: &[String],
    _background: bool,
    _preset_names: &[String],
) -> NativeResult {
    NativeResult::Unavailable
}

#[cfg(windows)]
mod windows_impl {
    use core::ffi::c_void;
    use std::path::Path;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::{CMINVOKECOMMANDINFO, CMF_EXPLORE, SHGetDesktopFolder};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, CreatePopupMenu, DefWindowProcW, DestroyMenu, InsertMenuW, AppendMenuW,
        SetWindowLongPtrW, TrackPopupMenuEx, GWLP_WNDPROC, MF_BYPOSITION, MF_ENABLED, MF_GRAYED, MF_POPUP,
        MF_SEPARATOR, MF_STRING, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_DRAWITEM, WM_INITMENUPOPUP,
        WM_MEASUREITEM, WM_MENUCHAR, WM_MENUSELECT, HMENU, WNDPROC,
    };

    /// 原生右鍵選單的結果。
    pub enum NativeResult {
        /// 無法叫起原生選單，呼叫端改走 egui 選單。
        Unavailable,
        /// 選單已彈出：使用者取消，或選了原生動詞（已由 Shell 執行）。
        Dismissed,
        /// 選了自訂「壓縮」子選單的第 N 個方案；呼叫端負責開壓縮任務。
        Compress(usize),
    }

    /// 自訂壓縮項的命令 ID 基點，刻意高過 Shell 可能用到的 1..0x7fff。
    const CUSTOM_BASE: i32 = 40_000;

    // ── 手刻 vtable（windows-sys 把介面型別生成為不透明 *mut c_void）──────────

    #[repr(C)]
    struct Cm3Vtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        query_context_menu:
            unsafe extern "system" fn(*mut c_void, HMENU, u32, u32, u32, u32) -> i32,
        invoke_command: unsafe extern "system" fn(*mut c_void, *mut CMINVOKECOMMANDINFO) -> i32,
        get_command_string:
            unsafe extern "system" fn(*mut c_void, *const u8, u32, *mut u32, *mut u8, u32) -> i32,
        handle_menu_msg: unsafe extern "system" fn(*mut c_void, u32, WPARAM, LPARAM) -> i32,
        handle_menu_msg2:
            unsafe extern "system" fn(*mut c_void, u32, WPARAM, LPARAM, *mut LRESULT) -> i32,
    }

    #[repr(C)]
    struct ShfVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        parse_display_name: unsafe extern "system" fn(
            *mut c_void,
            HWND,
            *mut c_void,
            *mut u16,
            *mut u32,
            *mut *mut c_void,
            *mut u32,
        ) -> i32,
        enum_objects: unsafe extern "system" fn(),
        bind_to_object: unsafe extern "system" fn(
            *mut c_void,
            *const c_void,
            *mut c_void,
            *const GUID,
            *mut *mut c_void,
        ) -> i32,
        bind_to_storage: unsafe extern "system" fn(),
        compare_ids: unsafe extern "system" fn(),
        create_view_object: unsafe extern "system" fn(),
        get_attributes_of: unsafe extern "system" fn(),
        get_ui_object_of: unsafe extern "system" fn(
            *mut c_void,
            HWND,
            u32,
            *const *const c_void,
            *const GUID,
            *mut u32,
            *mut *mut c_void,
        ) -> i32,
        get_display_name_of: unsafe extern "system" fn(),
        set_name_of: unsafe extern "system" fn(),
    }

    unsafe fn cm3(p: *mut c_void) -> &'static Cm3Vtbl {
        &*(*(p as *const *const Cm3Vtbl))
    }

    unsafe fn shf(p: *mut c_void) -> &'static ShfVtbl {
        &*(*(p as *const *const ShfVtbl))
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(core::iter::once(0)).collect()
    }

    // ── IID ────────────────────────────────────────────────────────────────

    const fn iid(data1: u32, data2: u16, data3: u16, tail: [u8; 8]) -> GUID {
        GUID { data1, data2, data3, data4: tail }
    }
    const IID_ISHELLFOLDER: GUID = iid(0x0002_14E6, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    const IID_I_CONTEXTMENU3: GUID =
        iid(0xBCFC_E0A0, 0xEC17, 0x11D0, [0x8D, 0x10, 0x00, 0xA0, 0xC9, 0x0F, 0x27, 0x19]);

    // ── 子類化：選單彈出期間把選單訊息轉給 IContextMenu3 ────────────────────

    struct Active {
        cm: *mut c_void,
        orig: isize,
    }
    thread_local! {
        static ACTIVE: core::cell::RefCell<Option<Active>> =
            const { core::cell::RefCell::new(None) };
    }

    unsafe extern "system" fn hook_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let is_menu_msg = matches!(
            msg,
            WM_INITMENUPOPUP | WM_MENUSELECT | WM_MENUCHAR | WM_DRAWITEM | WM_MEASUREITEM
        );
        if is_menu_msg {
            let mut handled: Option<LRESULT> = None;
            ACTIVE.with(|c| {
                if let Some(a) = c.borrow().as_ref() {
                    let v = cm3(a.cm);
                    let mut res: LRESULT = 0;
                    let hr = (v.handle_menu_msg2)(a.cm, msg, wp, lp, &mut res);
                    if hr >= 0 {
                        handled = Some(res);
                    }
                }
            });
            if let Some(r) = handled {
                return r;
            }
        }
        let orig = ACTIVE.with(|c| c.borrow().as_ref().map(|a| a.orig));
        if let Some(v) = orig {
            let proc: WNDPROC = core::mem::transmute(v);
            return CallWindowProcW(proc, hwnd, msg, wp, lp);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    /// 用 `folder` 解析顯示名稱 → 相對 PIDL；失敗回 None。
    unsafe fn parse(folder: *mut c_void, hwnd: HWND, name: &str) -> Option<*mut c_void> {
        let mut w = wide(name);
        let mut eaten = 0u32;
        let mut pidl: *mut c_void = core::ptr::null_mut();
        let mut attrs = 0u32;
        let hr = (shf(folder).parse_display_name)(
            folder,
            hwnd,
            core::ptr::null_mut(),
            w.as_mut_ptr(),
            &mut eaten,
            &mut pidl,
            &mut attrs,
        );
        if hr >= 0 && !pidl.is_null() {
            Some(pidl)
        } else {
            None
        }
    }

    /// 彈出原生右鍵選單（含頂端自訂壓縮子選單），回傳結果。
    /// 呼叫端負責在之後 release `cm`。
    unsafe fn popup(
        cm: *mut c_void,
        hwnd: HWND,
        x: i32,
        y: i32,
        has_selection: bool,
        preset_names: &[String],
    ) -> NativeResult {
        let hmenu = CreatePopupMenu();
        if hmenu == 0 {
            return NativeResult::Unavailable;
        }
        let qhr = (cm3(cm).query_context_menu)(cm, hmenu, 0, 1, 0x7fff, CMF_EXPLORE);
        if qhr < 0 {
            DestroyMenu(hmenu);
            return NativeResult::Unavailable;
        }

        // ── 頂端插入分級「壓縮」子選單，項目動態來自方案清單 ──
        let sub = CreatePopupMenu();
        if sub == 0 {
            DestroyMenu(hmenu);
            return NativeResult::Unavailable;
        }
        for (i, name) in preset_names.iter().enumerate() {
            let w = wide(name);
            if AppendMenuW(sub, MF_STRING, CUSTOM_BASE as usize + i, w.as_ptr()) == 0 {
                DestroyMenu(hmenu);
                return NativeResult::Unavailable;
            }
        }
        // 沒有選取（背景右鍵）時整個子選單灰色停用。
        let parent_flags = MF_BYPOSITION | MF_POPUP | if has_selection { MF_ENABLED } else { MF_GRAYED };
        let parent_label = wide("壓縮");
        if InsertMenuW(hmenu, 0, parent_flags, sub as usize, parent_label.as_ptr()) == 0 {
            DestroyMenu(hmenu);
            return NativeResult::Unavailable;
        }
        // 子選單下方補一條分隔線，再隔開原生項目。
        InsertMenuW(hmenu, 1, MF_BYPOSITION | MF_SEPARATOR, 0, core::ptr::null());

        // 掛子類，再彈選單（同步模態）。
        let orig = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook_proc as usize as isize);
        ACTIVE.with(|c| {
            *c.borrow_mut() = Some(Active { cm, orig });
        });

        let cmd = TrackPopupMenuEx(
            hmenu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            hwnd,
            core::ptr::null(),
        );

        // 拆子類，恢復原視窗程序。
        ACTIVE.with(|c| *c.borrow_mut() = None);
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);

        let outcome = if cmd >= CUSTOM_BASE {
            NativeResult::Compress((cmd - CUSTOM_BASE) as usize)
        } else if cmd > 0 {
            // 原生動詞：交給 Shell 執行。
            let mut info = CMINVOKECOMMANDINFO {
                cbSize: core::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                fMask: 0,
                hwnd,
                lpVerb: (cmd - 1) as *const u8,
                lpParameters: core::ptr::null(),
                lpDirectory: core::ptr::null(),
                nShow: 1,
                dwHotKey: 0,
                hIcon: 0,
            };
            (cm3(cm).invoke_command)(cm, &mut info);
            NativeResult::Dismissed
        } else {
            NativeResult::Dismissed
        };

        DestroyMenu(hmenu);
        outcome
    }

    /// 彈出原生右鍵選單。
    /// - `background=false`：`paths` 為選中的檔案／資料夾（應同屬一個父資料夾）。
    /// - `background=true`：`paths[0]` 為目前資料夾，彈背景選單，壓縮子選單停用。
    /// - `preset_names`：壓縮方案名稱（動態，跟著方案增刪與重命名）。
    pub fn show(
        hwnd: HWND,
        x: i32,
        y: i32,
        paths: &[String],
        background: bool,
        preset_names: &[String],
    ) -> NativeResult {
        if paths.is_empty() || hwnd == 0 {
            return NativeResult::Unavailable;
        }
        let init_hr = unsafe { CoInitializeEx(core::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        let need_uninit = init_hr >= 0;

        let result = unsafe { run(hwnd, x, y, paths, background, preset_names) };

        if need_uninit {
            unsafe { CoUninitialize() };
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn run(
        hwnd: HWND,
        x: i32,
        y: i32,
        paths: &[String],
        background: bool,
        preset_names: &[String],
    ) -> NativeResult {
        let mut desktop: *mut c_void = core::ptr::null_mut();
        if SHGetDesktopFolder(&mut desktop) < 0 || desktop.is_null() {
            return NativeResult::Unavailable;
        }

        let mut result = NativeResult::Unavailable;

        if background {
            if let Some(folder_pidl) = parse(desktop, hwnd, &paths[0]) {
                let mut folder: *mut c_void = core::ptr::null_mut();
                let hr = (shf(desktop).bind_to_object)(
                    desktop,
                    folder_pidl,
                    core::ptr::null_mut(),
                    &IID_ISHELLFOLDER,
                    &mut folder,
                );
                CoTaskMemFree(folder_pidl as _);
                if hr >= 0 && !folder.is_null() {
                    let mut cm: *mut c_void = core::ptr::null_mut();
                    let chr = (shf(folder).get_ui_object_of)(
                        folder,
                        hwnd,
                        0,
                        core::ptr::null(),
                        &IID_I_CONTEXTMENU3,
                        core::ptr::null_mut(),
                        &mut cm,
                    );
                    if chr >= 0 && !cm.is_null() {
                        result = popup(cm, hwnd, x, y, false, preset_names);
                        (cm3(cm).release)(cm);
                    }
                    (shf(folder).release)(folder);
                }
            }
        } else {
            let first = Path::new(&paths[0]);
            let parent_path = match first.parent() {
                Some(p) => p,
                None => {
                    (shf(desktop).release)(desktop);
                    return NativeResult::Unavailable;
                }
            };
            let parent_str = parent_path.to_string_lossy().into_owned();

            if let Some(ppidl) = parse(desktop, hwnd, &parent_str) {
                let mut parent: *mut c_void = core::ptr::null_mut();
                let hr = (shf(desktop).bind_to_object)(
                    desktop,
                    ppidl,
                    core::ptr::null_mut(),
                    &IID_ISHELLFOLDER,
                    &mut parent,
                );
                CoTaskMemFree(ppidl as _);

                if hr >= 0 && !parent.is_null() {
                    let mut child_pidls: Vec<*const c_void> = Vec::new();
                    let mut ok = true;
                    for p in paths {
                        let name = match Path::new(p).file_name() {
                            Some(n) => n.to_string_lossy().into_owned(),
                            None => {
                                ok = false;
                                break;
                            }
                        };
                        match parse(parent, hwnd, &name) {
                            Some(cp) => child_pidls.push(cp),
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }

                    if ok {
                        let mut cm: *mut c_void = core::ptr::null_mut();
                        let chr = (shf(parent).get_ui_object_of)(
                            parent,
                            hwnd,
                            child_pidls.len() as u32,
                            child_pidls.as_ptr(),
                            &IID_I_CONTEXTMENU3,
                            core::ptr::null_mut(),
                            &mut cm,
                        );
                        if chr >= 0 && !cm.is_null() {
                            result = popup(cm, hwnd, x, y, true, preset_names);
                            (cm3(cm).release)(cm);
                        }
                    }

                    for cp in &child_pidls {
                        CoTaskMemFree(*cp as _);
                    }
                    (shf(parent).release)(parent);
                }
            }
        }

        (shf(desktop).release)(desktop);
        result
    }
}
