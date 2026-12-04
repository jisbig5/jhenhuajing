//! 公共庫：兩個獨立 exe 共用同一份程式碼，但各自進程、各自設定、各自收藏。
//! 入口只透過 run_app(EntryMode) 啟動，不共用 App／cfg／落點表。

use std::sync::OnceLock;

/// 兩個獨立入口：圖片、文件。影片簿與字體簿均已移除。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryMode {
    Image,
    Doc,
}

impl EntryMode {
    pub fn key(self) -> &'static str {
        match self {
            EntryMode::Image => "image",
            EntryMode::Doc => "doc",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            EntryMode::Image => "图片模式",
            EntryMode::Doc => "文件模式",
        }
    }
}

static ENTRY_MODE: OnceLock<EntryMode> = OnceLock::new();

/// 單實例啟動守衛：每個入口各一把 Windows 命名 mutex。
/// 同一入口被重複拉起時第二個進程直接退出，避免「點一次開一堆」的疊窗；
/// 圖片／文件兩個入口互不影響。
mod single_instance {
    #[cfg(windows)]
    use std::sync::OnceLock;

    #[cfg(windows)]
    static MUTEX_HANDLE: OnceLock<isize> = OnceLock::new();

    pub fn mutex_name(key: &str) -> String {
        format!("Local\\JhenHuaJing_{}", key)
    }

    #[cfg(windows)]
    pub fn acquire(key: &str) -> bool {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name = mutex_name(key);
        let wide: Vec<u16> = std::ffi::OsStr::new(&name)
            .encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 1, wide.as_ptr());
            if h == 0 { return true; } // 建立失敗時放行，別把軟件卡在門外
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return false;
            }
            let _ = MUTEX_HANDLE.set(h); // 進程存活期間一直持有，結束時系統自動釋放
            true
        }
    }

    #[cfg(not(windows))]
    pub fn acquire(_key: &str) -> bool { true }

    #[cfg(test)]
    mod tests {
        use super::mutex_name;

        #[test]
        fn image_and_doc_use_distinct_mutexes() {
            assert_ne!(mutex_name("image"), mutex_name("doc"));
            assert!(mutex_name("doc").starts_with("Local\\JhenHuaJing_"));
        }
    }
}

pub fn set_entry_mode(mode: EntryMode) {
    let _ = ENTRY_MODE.set(mode);
}

pub fn entry_mode() -> EntryMode {
    *ENTRY_MODE.get().unwrap_or(&EntryMode::Image)
}

/// 獨立入口守衛：每個 exe 只能進自己的模式，絶不跨模式切換。
pub fn entry_allows(mode: EntryMode) -> bool {
    entry_mode() == mode
}

mod app;
mod cull;
mod dp;
mod db;
mod decode;
mod debugflags;
mod thumbdb;
mod dragout;
mod shellmenu;
mod nativemenu;
mod nativeframe;
mod icons;
mod limits;
mod lut;
/// Bing 每日壁紙：三模式共用的預設壁紙來源（背景下載、隨機 5 張、本機快取）。
mod bingwall;
mod glass;
/// 影片縮圖規則（圖片／文件共用工具，非獨立模式）。
mod vidthumb;
/// 三／四欄級聯瀏覽器（圖片收藏／文件收藏／分裝箱／關鍵字共用 UI 骨架）。
mod pathbrowse;
/// 全局拖曳動作小標籤（移動／複製／加入／打標，跟隨指針置頂繪製）。
mod dragbadge;
mod docbook;
mod doczip;
mod docops;
mod doceffects;
mod danger;
mod tbicons;
mod svgicons;
mod meta;
mod motion;
mod model;
mod opencc;
/// 字形替換（從 TypeSwap 搬進主程序）：OpenCC 之後最後套用，優先於 OpenCC 預設字形。
mod glyphsub;
mod tranx;
mod pykey;
mod search;
mod scrollkit;
mod theme;
mod palette;
mod colorlab;
mod cncolor;
mod jpcolor;
mod commcolor;
mod tradcolor;
mod collect;
/// 文件模式「工具」頁：內附／外部程式的解析與安全啟動。
mod tools;
mod ui;
mod menu_hit;
mod capsule;
mod panelhead;
// H5 動態壁紙已砍除：wallfolder.rs 檔案保留未接線（不 mod、無消費者；單測留檔待復用）。
// mod wallfolder;
mod pagefx;
mod brandmark;
mod filter_pred;
mod pagedrag;
mod uascript;
mod acd;
mod xfmt;
mod uemoji;
mod wairo;
/// DeckCraft 風格 ribbon：照 GitHub ildrm/deckcraft 的 ribbon.rs/widgets.rs/icons.rs
/// 移植的線條圖示＋按鈕元件，只給文件模式 ribbon 用，與圖片模式完全隔離。
mod dcui;

use eframe::egui;
use std::path::PathBuf;

/// 程式名（中文）／英文名（exe 檔名）
pub const APP_NAME: &str = "眞畵境";
pub const APP_NAME_EN: &str = "JhenHuaJing";
pub const VERSION: &str = "v3.7.63";

/// 視窗圖標：編譯期把 PNG 內嵌，執行時解成 egui 的 IconData（工作列／標題列都吃這個）
fn load_icon() -> Option<egui::IconData> {
    // 512×512 的原圖直接丟給 Windows，工作列 16/32 px 會縮成一團；改用預縮好的 128×128
    let bytes = include_bytes!("../assets/jhenhuajing_winicon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    Some(egui::IconData { rgba: img.into_raw(), width: w, height: h })
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut candidates: Vec<(String, u32)> = Vec::new();
    if let (Some(p), Some(i)) = (debugflags::var(debugflags::Flag::Font), debugflags::var(debugflags::Flag::FontIndex)) {
        candidates.push((p, i.parse().unwrap_or(0)));
    }
    candidates.extend([
        ("C:/Windows/Fonts/msjh.ttc".to_string(), 0u32),
        ("C:/Windows/Fonts/msjh.ttf".to_string(), 0),
        ("C:/Windows/Fonts/msjhbd.ttc".to_string(), 0),
        ("C:/Windows/Fonts/msjhl.ttc".to_string(), 0),
        ("C:/Windows/Fonts/mingliu.ttc".to_string(), 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(), 3),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc".to_string(), 3),
        ("/usr/share/fonts/truetype/arphic/uming.ttc".to_string(), 0),
        ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc".to_string(), 0),
    ]);
    for (p, idx) in candidates {
        if let Ok(bytes) = std::fs::read(&p) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = idx;
            let name = "cjk".to_string();
            fonts.font_data.insert(name.clone(), data);
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, name.clone());
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, name);
            eprintln!("FONT {} idx={}", p, idx);
            break;
        }
    }
    // 縮圖關鍵字標籤用像素字（Zpix 最像素）：13px 高度下仍是一格一格的實心筆畫，
    // 比抗鋸齒的細明體清楚得多。獨立成一個 family，其他地方照原字體。
    let zpix = include_bytes!("../assets/fonts/zpix.ttf");
    let mut data = egui::FontData::from_static(zpix);
    data.index = 0;
    fonts.font_data.insert("pixel".to_string(), data);
    // 全域字型改用微軟正黑體（Windows 內建 msjh.ttc；找不到才退回像素字）。
    // 選單、工具列、對話框全都吃這一個 family，字面才跟 Chrome 那套一致。
    #[cfg(windows)]
    {
        let mut loaded = None;
        for p in [r"C:\Windows\Fonts\msjh.ttc", r"C:\Windows\Fonts\msjhbd.ttc"] {
            if let Ok(bytes) = std::fs::read(p) {
                let mut d = egui::FontData::from_owned(bytes);
                d.index = 0;
                fonts.font_data.insert("jhenghei".to_string(), d);
                loaded = Some("jhenghei".to_string());
                break;
            }
        }
        if let Some(f) = loaded {
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, f.clone());
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, f);
        } else {
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "pixel".to_string());
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "pixel".to_string());
        }
    }
    #[cfg(not(windows))]
    {
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "pixel".to_string());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "pixel".to_string());
    }
    fonts.families.insert(
        egui::FontFamily::Name("pixel".into()),
        vec!["pixel".to_string(), "cjk".to_string()],
    );
    // 啟動畫面用的匯文正楷（只留「眞畵境／FOLIO」等幾個字，5KB）
    let kai = include_bytes!("../assets/fonts/huiwen-kai-subset.ttf");
    let mut data = egui::FontData::from_static(kai);
    data.index = 0;
    fonts.font_data.insert("kai".to_string(), data);
    fonts.families.insert(
        egui::FontFamily::Name("kai".into()),
        vec!["kai".to_string(), "cjk".to_string()],
    );
    // 啟動畫面的程式名用匯文正楷：只留「眞畵境」「FOLIO」等幾個字（5KB），
    // 原字型 14MB 不進版控。獨立成 "kai" 字族，介面其他字照原字體。
    let kai = include_bytes!("../assets/fonts/huiwen-kai-subset.ttf");
    let mut data = egui::FontData::from_static(kai);
    data.index = 0;
    fonts.font_data.insert("kai".to_string(), data);
    fonts.families.insert(
        egui::FontFamily::Name("kai".into()),
        vec!["kai".to_string(), "cjk".to_string()],
    );
    ctx.set_fonts(fonts);
}

/// 崩潰日誌：Windows 是 GUI 子系統（沒有主控台），panic 訊息會被吞掉。
/// 這裡裝一個 hook，把 panic 訊息＋位置寫進 `%TEMP%/jhenhuajing/crash.log`，
/// 出事才有證據可查，而不是「閃退」兩個字。日誌不落使用者相簿／設定目錄。
fn install_panic_log() {
    let dir = app::app_temp_dir();
    let _ = std::fs::create_dir_all(&dir);
    let log = dir.join("crash.log");
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let mut line = format!("[{}] {}\n", when, info);
        if let Some(loc) = info.location() {
            line.push_str(&format!("    at {}:{}:{}\n", loc.file(), loc.line(), loc.column()));
        }
        // v1.179：附上呼叫堆疊，下次不必再靠行號比對
        line.push_str(&format!("{}\n", std::backtrace::Backtrace::force_capture()));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
            let _ = f.write_all(line.as_bytes());
        }
        eprintln!("{}", line);
    }));
}

/// 四個 bin 共用的啟動流程。每個 bin 傳自己的 EntryMode；
/// 設定路徑、收藏資料、App 狀態都按 mode 隔離。
pub fn run_app(mode: EntryMode) -> eframe::Result<()> {
    set_entry_mode(mode);
    // v1.174：啟動排障日誌（%TEMP%/jhenhuajing.log）。Windows 是 windows_subsystem，
    // 沒有主控台，panic 完全看不到；這裡把啟動標記與 panic 都寫進檔案。
    {
        use std::io::Write;
        let logp = app::app_temp_dir().join("jhenhuajing.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&logp) {
            let _ = writeln!(f, "--- start {} / {} ---", VERSION, mode.title());
        }
        std::panic::set_hook(Box::new(|info| {
            use std::io::Write;
            let logp = app::app_temp_dir().join("jhenhuajing.log");
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&logp) {
                let _ = writeln!(f, "PANIC: {}", info);
            }
        }));
    }
    install_panic_log();
    if !single_instance::acquire(mode.key()) {
        log_line("another instance already running; exit");
        return Ok(());
    }
    log_line("config loading...");
    // 後面的調色盤與浮層才有東西可依。
    // JPEG XL：把 `image` crate 的 .jxl 解碼掛鉤註冊進來（jxl-oxide 純 Rust 解碼，
    // 不帶 libjxl 的 DLL，Windows 單一 exe 照樣能直接開 .jxl）。
    let _ = jxl_oxide::integration::register_image_decoding_hook();
    let mut cfg = app::load_config();
    log_line("config loaded");
    // v1.200.1：CLI 顯式開關（release 也生效；僅顯式傳參開，不走環境變數、不受 debug_assertions 閘影響）。
    // `--capture[=path]`：寫逐幀 frames.log；`--ui-script=<file>`：啟動讀腳本逐幀合成輸入事件。
    {
        let mut capture: Option<PathBuf> = None;
        let mut uascript: Option<PathBuf> = None;
        let mut debug_flags: Vec<String> = Vec::new();
        for arg in std::env::args().skip(1) {
            if let Some(v) = arg.strip_prefix("--capture=") {
                capture = Some(PathBuf::from(v));
            } else if arg == "--capture" {
                capture = Some(app::app_temp_dir().join("frames.log"));
            } else if let Some(v) = arg.strip_prefix("--ui-script=") {
                uascript = Some(PathBuf::from(v));
            } else if let Some(v) = arg.strip_prefix("--debug-flag=") {
                debug_flags.extend(v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()));
            }
        }
        debugflags::set_cli_capture(capture);
        debugflags::set_cli_uascript(uascript);
        debugflags::set_cli_debug_flag(debug_flags);
        if debugflags::cli_capture_log().is_some() { log_line("--capture: frame log enabled"); }
        if debugflags::cli_uascript().is_some() { log_line("--ui-script: script enabled"); }
    }
    if let Some(arg) = std::env::args().nth(1) {
        let is_flag = arg.starts_with("--");
        let p = PathBuf::from(arg);
        if !is_flag && p.is_dir() {
            // 命令列帶資料夾時只「補進」根清單，不要清掉使用者原本加入的資料夾
            if !cfg.roots.iter().any(|r| r == &p) { cfg.roots.push(p.clone()); }
            cfg.history = vec![p];
        }
    }
    // v30.71 驗證鉤子：JHENHUAJING_VIEW=details|list|tiles|content|extra-large-icons… 直接指定起始檢視
    if let Some(v) = debugflags::var(debugflags::Flag::StartView) {
        let t = v.trim().to_string();
        ui::apply_view_mode_cfg(&mut cfg, &t);
        // 指定檢視時連 ribbon 選項卡一起切過去：以前只改 cfg.view，
        // 但 ribbon_tab 先看 cfg.ribbon（上次留下來的），結果畫面上高亮的是舊選項卡、
        // 浮動設定窗開出來的也是舊那張卡，兩個地方對不上。
        cfg.ribbon = t.clone();
    }
    let mut vp = egui::ViewportBuilder::default()
        .with_inner_size([1340.0, 980.0])
        // 視窗尺寸不得超過螢幕：以前固定 1340×980，在 1366×768、1280×720 這種
        // 小螢幕上啟動就把視窗撐出畫面（標題列被吸到螢幕外、底部工具列看不到）。
        // eframe 的 clamp_size_to_monitor_size 會在建立視窗時自動按可用區域縮。
        .with_clamp_size_to_monitor_size(true)
        .with_min_inner_size([960.0, 600.0])
        // 去掉系統標題列（自繪標題列在 top_bar 內）
        .with_decorations(false)
        .with_title(format!("{} {} {} · {}", APP_NAME, APP_NAME_EN, VERSION, mode.title()))
        // v30.217：不再開透明視窗（玻璃／Mica 已整套移除）。
        // v1.174：改回「建立即顯示」。原本先隱藏、等第一幀畫完才 Visible(true)，
        // 只要首幀被掃描／字型載入拖住，視窗就永遠不現身——使用者看到的就是
        // 「雙擊沒反應、沒有介面」。寧可先看到一幀底色，也不能整個視窗不出來。
        .with_transparent(false)
        .with_visible(true);
    if let Some(icon) = load_icon() { vp = vp.with_icon(std::sync::Arc::new(icon)); }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    // 包一層 catch_unwind：winit/eframe 在 X11 關窗瞬間可能拋 X11 錯誤 panic，
    // 若不接住，panic 會直接解構整個 main，下面的 close_all 跑不到，-wal/-shm
    // 就殘在使用者相簿。不論正常返回還是 panic，都先把縮圖庫連線 checkpoint 收尾。
    let res = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    eframe::run_native(
            APP_NAME,
            opts,
            Box::new(move |cc| {
                load_fonts(&cc.egui_ctx);
                log_line("creator: window is being built");
                let mut a = app::App::new(cc, cfg);
                log_line("creator: app constructed");
                // 獨立入口：啟動即進入自己的模式；其餘模式永遠不會在這個進程裡啟動。
                match mode {
                    EntryMode::Image => {}
                    EntryMode::Doc => ui::doc_enter(&mut a),
                }
                Ok(Box::new(a))
            }),
        )
    })) {
        Ok(r) => r,
        Err(p) => {
            log_line("run_native panicked; closing thumbdb connections before unwind");
            crate::thumbdb::close_all();
            std::panic::resume_unwind(p);
        }
    };
    match &res {
        Ok(()) => log_line("run_native returned Ok (event loop ended)"),
        Err(e) => log_line(&format!("run_native ERROR: {:?}", e)),
    }
    // 退出前把縮圖庫連線 checkpoint 收尾，不把 -wal 留在使用者相簿裡
    crate::thumbdb::close_all();
    res
}

/// v1.175：把啟動階段寫進 %TEMP%/jhenhuajing.log（Windows 無主控台也要看得到）
pub fn log_line(s: &str) {
    use std::io::Write;
    let logp = app::app_temp_dir().join("jhenhuajing.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&logp) {
        let _ = writeln!(f, "{}", s);
    }
}
