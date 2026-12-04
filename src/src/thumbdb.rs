//! v1.186.0：縮圖庫搬離照片目錄，集中到應用資料目錄。
//!
//! 規則很單純——**這個庫只放縮圖，不放任何圖片資料**：
//! 不存 EXIF、不存關鍵字、不存評分、不存原圖、不存路徑以外的東西。
//! 每張圖只留四個欄位：檔名、修改時間、縮圖邊長、縮圖 PNG 本體。
//! 檔名用來找圖，修改時間＋邊長用來判斷「原圖換了沒」，換了就自然失效。
//!
//! 位置（v1.186.0 起）：庫**不再住進被瀏覽的照片目錄**，而是集中到應用資料目錄：
//!   - Windows：`%LOCALAPPDATA%\JhenHuaJing\thumbdb\<sha2前16hex>.db`
//!     （取不到 `data_local_dir` 時退回 `data_dir`）；
//!   - Linux：`~/.local/share/JhenHuaJing/thumbdb/<hash>.db`。
//! 檔名是 canonical 路徑的 SHA-256 前 16 hex；庫內 `meta` 表存原始資料夾路徑，
//! 開庫時核對。雜湊撞了就改用 32 hex 全長檔名，絕不把兩個資料夾的縮圖混進同一庫。
//!
//! 為什麼要搬離照片目錄：舊版庫跟著照片走，`-journal`／`-wal`／`-shm` 就跟使用者
//! 照片混在同一夾；一次被 Defender／索引／雲端同步佔用刪不掉，清一次就進一次回收站。
//! 現在附檔全部落在應用資料目錄，照片夾裡連 `.chengming` 都不再出現。
//!
//! 日誌模式：**MEMORY**（首選，磁碟不落地任何 journal／wal／shm）；`synchronous=NORMAL`、
//! `temp_store=MEMORY`。縮圖庫是可重建快取，壞庫（malformed/corrupt）直接刪檔重建，
//! 掉電壞了頂多重解一次原圖。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use sha2::{Digest, Sha256};

/// 是否使用「集中式磁碟縮圖庫」（設定可關，關了就走記憶體快取）
pub static SIDECAR: AtomicBool = AtomicBool::new(true);

/// 一個資料夾至少要有這麼多張圖，才值得給它建庫。
/// 少於這個數字的多半是「臨時資料夾」（暫存、截圖、下載中轉），
/// 建了庫只是留下垃圾，下次還是會重建，所以乾脆不寫。
pub const MIN_FILES: usize = 5;

/// 被判定為「太薄、不建庫」的資料夾（由主執行緒在掃完資料夾後設定）
fn thin_set() -> &'static Mutex<Vec<PathBuf>> {
    static T: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn set_thin(folder: &Path, thin: bool) {
    if let Ok(mut v) = thin_set().lock() {
        let has = v.iter().any(|p| p == folder);
        if thin && !has { v.push(folder.to_path_buf()); }
        if !thin && has { v.retain(|p| p != folder); }
        if v.len() > 4096 { v.drain(0..2048); }
    }
}

fn is_thin(folder: &Path) -> bool {
    thin_set().lock().map(|v| v.iter().any(|p| p == folder)).unwrap_or(false)
}

/// 這張圖所在的資料夾是不是「太薄、不值得建庫」（工作執行緒寫庫前先問一下）
pub fn skip_persist(file: &Path) -> bool {
    match file.parent() { Some(d) => is_thin(d), None => true }
}

const KEEP_ROWS: i64 = 40000;
/// 應用資料目錄內所有縮圖庫的總量上限；超過就按最近最少使用（mtime）直刪最舊的庫
const TOTAL_MAX_BYTES: u64 = 512 * 1024 * 1024;

// ── 庫目錄與檔名 ──────────────────────────────────────────────────────────

fn dir_override() -> &'static Mutex<Option<PathBuf>> {
    static O: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
    O.get_or_init(|| Mutex::new(None))
}

/// 測試用：把庫目錄指到臨時位置，不碰真實使用者資料目錄。
#[cfg(test)]
pub fn set_db_dir_override(p: Option<&Path>) {
    if let Ok(mut g) = dir_override().lock() {
        *g = p.map(|x| x.to_path_buf());
    }
}

/// 測試共用一把鎖：庫目錄 override 是全域狀態，併發跑會互相覆蓋。
#[cfg(test)]
fn test_lock() -> &'static Mutex<()> {
    static L: OnceLock<Mutex<()>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(()))
}

/// 縮圖庫所在的應用資料目錄：`data_local_dir/JhenHuaJing/thumbdb`，
/// 取不到本機資料目錄時退回 `data_dir`，再不行退回家目錄。
fn db_dir() -> PathBuf {
    if let Some(ov) = dir_override().lock().ok().and_then(|g| g.clone()) {
        return ov;
    }
    let base = dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("JhenHuaJing").join("thumbdb")
}

fn canonical(folder: &Path) -> PathBuf {
    folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf())
}

/// 路徑雜湊：canonical 路徑的 SHA-256，取前 `hex_len` 個 hex 字元。
fn hash_of(folder: &Path, hex_len: usize) -> String {
    let mut h = Sha256::new();
    h.update(canonical(folder).to_string_lossy().as_bytes());
    let digest = h.finalize();
    hex::encode(digest)[..hex_len].to_string()
}

/// 某資料夾對應的庫檔路徑（純函式：同一路徑永遠映射到同一個檔名）。
pub fn thumbdb_path_for(folder: &Path) -> PathBuf {
    db_dir().join(format!("{}.db", hash_of(folder, 16)))
}

/// 相容舊呼叫點：等同 `thumbdb_path_for`。
pub fn db_path(folder: &Path) -> PathBuf {
    thumbdb_path_for(folder)
}

/// 讀庫裡記的原始資料夾路徑（`meta` 表）；庫壞掉／沒有 meta 就回 None。
fn stored_folder(db: &Path) -> Option<PathBuf> {
    let conn = rusqlite::Connection::open(db).ok()?;
    let v: Option<String> = conn
        .query_row("SELECT v FROM meta WHERE k='folder'", [], |r| r.get(0))
        .ok()
        .flatten();
    v.map(PathBuf::from)
}

/// 決定實際庫檔路徑：16 hex 短檔名若已存在且記得的資料夾就是當前這個，沿用；
/// 否則（雜湊碰撞／舊庫沒記路徑）改用 32 hex 全長檔名，兩個資料夾絕不共庫。
fn resolve_db_path(folder: &Path) -> PathBuf {
    let canon = canonical(folder);
    let short = db_dir().join(format!("{}.db", hash_of(&canon, 16)));
    if !short.exists() {
        return short;
    }
    match stored_folder(&short) {
        Some(stored) if stored == canon => short,
        _ => db_dir().join(format!("{}.db", hash_of(&canon, 32))),
    }
}

// ── 舊位置一次性清理（只在照片目錄內刪白名單檔名，直刪不進回收站）──────────────

const OLD_SUFFIXES: [&str; 3] = ["-journal", "-wal", "-shm"];

/// 舊檔一律「先截斷成 0 位元組，再刪」。
/// 原因（Windows 實機控制實驗）：某些機器／安全軟體會把**任何**刪除都重定向進資源回收筒——
/// 連 `cmd /c del`、`.NET File.Delete` 刪一個新建的 txt 都會讓回收筒 +1，這不是本程式的行為。
/// 既然如此，105 MB 的 `.folio-thumbs.db-journal` 直接刪就會在回收筒裡再存一份 105 MB；
/// 先截斷可讓回收筒那份變成 0 位元組（空間當場還回來），正常機器上則與直刪完全等價。
fn drop_file(p: &Path) {
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(p) {
        let _ = f.set_len(0);
    }
    let _ = std::fs::remove_file(p);
}

/// 清理舊版留在照片目錄裡的縮圖庫與附檔。嚴格白名單：
///   - `<夾>/.chengming/thumbs.db[-journal|-wal|-shm]`
///   - `<夾>/.tsepic/thumbs.db[-journal|-wal|-shm]`
///   - `<夾>/.folio-thumbs.db[-journal|-wal|-shm]`
/// 一律 `std::fs::remove_file` 直刪（不走 shell／資源管理器，不進回收站）。
/// `config.json`、`.xmp` 等其餘檔案一律不碰；子夾清空後才刪目錄，否則保留。
fn cleanup_old_locations(folder: &Path) {
    let mut targets: Vec<PathBuf> = Vec::new();
    for sub in [".chengming", ".tsepic"] {
        let d = folder.join(sub);
        targets.push(d.join("thumbs.db"));
        for s in OLD_SUFFIXES {
            targets.push(d.join(format!("thumbs.db{s}")));
        }
    }
    targets.push(folder.join(".folio-thumbs.db"));
    for s in OLD_SUFFIXES {
        targets.push(folder.join(format!(".folio-thumbs.db{s}")));
    }
    for p in targets {
        if p.is_file() {
            drop_file(&p);
        }
    }
    for sub in [".chengming", ".tsepic"] {
        let d = folder.join(sub);
        let empty = std::fs::read_dir(&d)
            .map(|r| r.flatten().next().is_none())
            .unwrap_or(false);
        if d.is_dir() && empty {
            let _ = std::fs::remove_dir(&d);
        }
    }
}

// ── 連線：開庫、自癒、收尾 ──────────────────────────────────────────────────

/// Windows：把庫檔標成隱藏（不加新的 crate feature，直接叫 kernel32）
#[cfg(windows)]
fn hide_file(p: &Path) {
    use std::os::windows::ffi::OsStrExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    extern "system" {
        fn SetFileAttributesW(lpfilename: *const u16, dwfileattributes: u32) -> i32;
        fn GetFileAttributesW(lpfilename: *const u16) -> u32;
    }
    unsafe {
        let cur = GetFileAttributesW(wide.as_ptr());
        if cur != u32::MAX {
            let _ = SetFileAttributesW(wide.as_ptr(), cur | FILE_ATTRIBUTE_HIDDEN);
        }
    }
}

#[cfg(not(windows))]
fn hide_file(_p: &Path) {}

/// 清掉某庫檔旁邊可能殘留的 `-journal`／`-wal`／`-shm`（只在應用資料目錄內）。
fn remove_app_sidecars(db: &Path) {
    let Some(parent) = db.parent() else { return };
    let Some(stem) = db.file_stem() else { return };
    for suffix in OLD_SUFFIXES {
        let side = parent.join(format!("{}{}", stem.to_string_lossy(), suffix));
        if side.is_file() {
            drop_file(&side);
        }
    }
}

/// 錯誤是不是「庫壞了」等級：這類直接刪庫重建（縮圖可重建，不值得修）。
fn is_recoverable_corrupt(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::*;
    matches!(
        e.sqlite_error_code(),
        Some(DatabaseCorrupt) | Some(NotADatabase) | Some(ReadOnly)
    )
}

/// 開庫；壞庫先直刪重建一次。`no such table` 不算壞（全新庫還沒建表）。
fn open_healthy(path: &Path) -> Option<rusqlite::Connection> {
    let mut healed = false;
    loop {
        let conn = rusqlite::Connection::open(path).ok()?;
        let check = conn.query_row("SELECT COUNT(*) FROM t", [], |r| r.get::<_, i64>(0));
        match check {
            Ok(_) => return Some(conn),
            Err(e) if !healed && is_recoverable_corrupt(&e) => {
                drop(conn);
                remove_app_sidecars(path);
                let _ = std::fs::remove_file(path);
                healed = true;
            }
            Err(_) => return Some(conn),
        }
    }
}

fn conns() -> &'static Mutex<Vec<(PathBuf, PathBuf, rusqlite::Connection)>> {
    static C: OnceLock<Mutex<Vec<(PathBuf, PathBuf, rusqlite::Connection)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Vec::new()))
}

/// 程式退出前收尾：顯式關掉快取裡所有連線，再 best-effort 清應用目錄附檔。
/// 只在應用資料目錄清附檔，**絕不進任何照片目錄刪東西**。
pub fn close_all() {
    if let Ok(mut cache) = conns().lock() {
        while let Some((_, _, conn)) = cache.pop() {
            drop(conn);
        }
    }
    sweep_app_dir_sidecars();
}

/// 掃應用資料目錄，刪掉可能殘留的 `-journal`／`-wal`／`-shm`。
fn sweep_app_dir_sidecars() {
    let Ok(rd) = std::fs::read_dir(db_dir()) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.ends_with("-journal") || n.ends_with("-wal") || n.ends_with("-shm") {
            drop_file(&e.path());
        }
    }
}

fn open_db(folder: &Path) -> Option<(PathBuf, rusqlite::Connection)> {
    // 每次開某資料夾的庫時，順手清掉它舊位置的殘留檔（不做全域掃描）
    cleanup_old_locations(folder);
    let path = resolve_db_path(folder);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = open_healthy(&path)?;
    #[cfg(windows)]
    hide_file(&path);
    // 日誌模式：MEMORY——journal 留在記憶體，磁碟上不落地任何日誌／wal／shm。
    // 不用 WAL：WAL 的 -wal/-shm 會常駐，一被清就進回收站。
    let _ = conn.pragma_update(None, "journal_mode", "MEMORY");
    let _ = conn.pragma_update(None, "synchronous", "NORMAL");
    let _ = conn.pragma_update(None, "temp_store", "MEMORY");
    let _ = conn.pragma_update(None, "busy_timeout", 3000);
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS t(
            name  TEXT PRIMARY KEY COLLATE NOCASE,
            mtime INTEGER NOT NULL,
            dim   INTEGER NOT NULL,
            png   BLOB    NOT NULL
         );
         CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT);",
    )
    .ok()?;
    let canon = canonical(folder);
    let _ = conn.execute(
        "INSERT OR IGNORE INTO meta(k,v) VALUES('folder',?1)",
        rusqlite::params![canon.to_string_lossy().to_string()],
    );
    // C-02：容量淘汰不在持鎖期間做——evict_if_over_cap 內部還要取 conns() 鎖，
    // 持著鎖回頭取同一把非遞歸 Mutex 就是自死鎖。淘汰統一交給 with_conn 鎖外執行。
    Some((path, conn))
}

/// 借用某個資料夾的庫連線（過程中獨佔鎖，SQLite 本來也是單寫）。
///
/// 鎖分兩段：第一段持鎖查表／開新庫／快取滿淘汰最舊連線，做完立刻放鎖；
/// 鎖外才跑舊庫檔 LRU 淘汰；第二段重新取鎖把連線交給回調。回調只發 SQL，
/// 不會回頭進 with_conn。
fn with_conn<T>(folder: &Path, f: impl FnOnce(&rusqlite::Connection) -> T) -> Option<T> {
    let opened_new = {
        let mut cache = conns().lock().ok()?;
        match cache.iter().position(|(p, _, _)| p == folder) {
            Some(_) => false,
            None => {
                let (path, conn) = open_db(folder)?;
                cache.insert(0, (folder.to_path_buf(), path, conn));
                if cache.len() > crate::limits::CACHE_ENTRY_MAX {
                    // 淘汰最舊連線：顯式丟掉，不把附檔留給應用目錄以外的地方
                    if let Some((_, _, old)) = cache.pop() {
                        drop(old);
                    }
                }
                true
            }
        }
    };
    // 鎖外執行 LRU 淘汰：此函數內部會再取 conns() 鎖，絕不能在持鎖區段呼叫。
    if opened_new {
        evict_if_over_cap();
    }
    let folder_key = folder.to_path_buf();
    let cache = conns().lock().ok()?;
    let idx = cache.iter().position(|(p, _, _)| p == &folder_key)?;
    Some(f(&cache[idx].2))
}

// ── 容量治理 ────────────────────────────────────────────────────────────────

/// 應用目錄總量超過 `TOTAL_MAX_BYTES` 時，按 mtime 最舊優先直刪庫檔（LRU）；
/// 正在連線的庫不刪。每 16 次開庫才掃一次，避免每次開庫都遍歷目錄。
fn evict_if_over_cap() {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    if COUNT.fetch_add(1, Ordering::Relaxed) % 16 != 0 {
        return;
    }
    let dir = db_dir();
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = rd
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.ends_with(".db") { return None; }
            let md = e.metadata().ok()?;
            let mt = md.modified().ok()?;
            Some((e.path(), md.len(), mt))
        })
        .collect();
    let total: u64 = files.iter().map(|(_, s, _)| *s).sum();
    if total <= TOTAL_MAX_BYTES || files.len() <= 1 {
        return;
    }
    files.sort_by_key(|(_, _, mt)| *mt); // 最舊在前
    let busy = conns()
        .lock()
        .map(|c| c.iter().map(|(_, p, _)| p.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut over = total;
    for (p, sz, _) in files {
        if over <= TOTAL_MAX_BYTES {
            break;
        }
        if busy.contains(&p) {
            continue;
        }
        drop_file(&p);
        remove_app_sidecars(&p);
        over = over.saturating_sub(sz);
    }
}

fn stamp(file: &Path) -> Option<i64> {
    let m = std::fs::metadata(file).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(t.as_secs() as i64)
}

fn key_name(file: &Path) -> Option<String> {
    file.file_name().map(|n| n.to_string_lossy().to_string())
}

fn parent_dir(file: &Path) -> Option<&Path> {
    file.parent()
}

/// 取縮圖 PNG 位元組（原圖改過、尺寸不對就當作沒命中）
pub fn get(file: &Path, size: u32) -> Option<Vec<u8>> {
    if !SIDECAR.load(Ordering::Relaxed) { return None; }
    let folder = parent_dir(file)?;
    let name = key_name(file)?;
    let mt = stamp(file)?;
    with_conn(folder, |c| {
        let r = c.query_row(
            "SELECT png FROM t WHERE name=?1 AND mtime=?2 AND dim=?3",
            rusqlite::params![name, mt, size as i64],
            |row| row.get::<_, Vec<u8>>(0),
        );
        r.ok()
    })?
}

/// 存縮圖（只存縮圖本體；失敗回 false，呼叫端自行退回記憶體快取）
pub fn put(file: &Path, size: u32, png: &[u8]) -> bool {
    if !SIDECAR.load(Ordering::Relaxed) { return false; }
    let (folder, name) = match (parent_dir(file), key_name(file)) {
        (Some(d), Some(n)) => (d.to_path_buf(), n),
        _ => return false,
    };
    let mt = match stamp(file) { Some(t) => t, None => return false };
    let ok = with_conn(&folder, |c| {
        c.execute(
            "INSERT OR REPLACE INTO t(name, mtime, dim, png) VALUES(?1, ?2, ?3, ?4)",
            rusqlite::params![name, mt, size as i64, png],
        ).is_ok()
    }).unwrap_or(false);
    if ok { trim_if_big(&folder); }
    ok
}

/// 庫太大就只留最近寫入的 KEEP_ROWS 筆（縮圖可重建，不值得為它撐大數百 MB）
///
/// 每 64 張才檢查一次大小；超標只做 DELETE，不順手 VACUUM（空閒葉面留給
/// 設定葉的「最佳化」或下次背景清理）；砍掉的列很多時才重寫整庫。
fn trim_if_big(folder: &Path) {
    static PUTS: AtomicUsize = AtomicUsize::new(0);
    let n = PUTS.fetch_add(1, Ordering::Relaxed);
    if n % 64 != 0 { return; }
    let p = db_path(folder);
    let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    if sz < crate::limits::THUMB_DISK_MAX_BYTES { return; }
    let rows: i64 = with_conn(folder, |c| {
        c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get::<_, i64>(0)).unwrap_or(0)
    }).unwrap_or(0);
    let cut = (rows - KEEP_ROWS).max(0) as usize;
    let _ = with_conn(folder, |c| {
        let _ = c.execute(
            "DELETE FROM t WHERE rowid NOT IN (SELECT rowid FROM t ORDER BY rowid DESC LIMIT ?1)",
            rusqlite::params![KEEP_ROWS],
        );
    });
    if cut >= 200 && cut * 4 >= rows.max(1) as usize {
        let _ = with_conn(folder, |c| { let _ = c.execute_batch("VACUUM;"); });
    }
}

/// 某張圖的縮圖沒了：刪掉那一列（改名／刪檔時叫一下，庫不會越積越多）
pub fn forget(file: &Path) {
    let (folder, name) = match (parent_dir(file), key_name(file)) {
        (Some(d), Some(n)) => (d.to_path_buf(), n),
        _ => return,
    };
    let _ = with_conn(&folder, |c| {
        let _ = c.execute("DELETE FROM t WHERE name=?1", rusqlite::params![name]);
    });
}

/// 這個資料夾有沒有縮圖庫（給設定葉／診斷用）
pub fn has_db(folder: &Path) -> bool {
    db_path(folder).is_file()
}


/// 主執行緒啟動時把設定同步進來
pub fn set_enabled(on: bool) {
    SIDECAR.store(on, Ordering::Relaxed);
}


/// 把縮圖編成 PNG 位元組（存庫用；只在工作執行緒呼叫）
pub fn encode_png(img: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    let enc = image::codecs::png::PngEncoder::new(&mut buf);
    image::ImageEncoder::write_image(
        enc,
        img.as_raw(),
        img.width(),
        img.height(),
        image::ExtendedColorType::Rgba8,
    ).ok()?;
    Some(buf)
}

/// 最佳化結果：刪掉幾筆、留下幾筆、庫檔縮了多少
pub struct Opt {
    pub removed: usize,
    pub kept: usize,
    pub before: u64,
    pub after: u64,
}

/// v1.78.0：「資料庫」面板要的數字——這個資料夾的縮圖庫現在幾列、多大、在哪。
pub struct Info {
    pub path: PathBuf,
    pub rows: usize,
    pub bytes: u64,
}

pub fn info(folder: &Path) -> Info {
    let path = db_path(folder);
    let bytes = db_bytes(folder);
    let rows = if bytes == 0 { 0 } else {
        with_conn(folder, |c| {
            c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get::<_, i64>(0)).ok().unwrap_or(0) as usize
        }).unwrap_or(0)
    };
    Info { path, rows, bytes }
}

/// 「壓縮」按鈕：真的 VACUUM 一次（刪過列之後檔案才會縮）
pub fn vacuum_folder(folder: &Path) { vacuum(folder); }

/// 「清空」按鈕：把這個資料夾的縮圖全部丟掉（照片本身不動）
pub fn clear_folder(folder: &Path) -> usize {
    let n = with_conn(folder, |c| {
        let n = c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get::<_, i64>(0)).ok().unwrap_or(0) as usize;
        let _ = c.execute_batch("DELETE FROM t;");
        n
    }).unwrap_or(0);
    vacuum(folder);
    n
}

pub fn db_bytes(folder: &Path) -> u64 {
    std::fs::metadata(db_path(folder)).map(|m| m.len()).unwrap_or(0)
}

fn all_names(folder: &Path) -> Vec<String> {
    with_conn(folder, |c| {
        let mut out: Vec<String> = Vec::new();
        if let Ok(mut st) = c.prepare("SELECT name FROM t") {
            if let Ok(rows) = st.query_map([], |r| r.get::<_, String>(0)) {
                for r in rows.flatten() { out.push(r); }
            }
        }
        out
    }).unwrap_or_default()
}

fn delete_names(folder: &Path, names: &[String]) -> usize {
    if names.is_empty() { return 0; }
    with_conn(folder, |c| {
        let mut n = 0usize;
        for nm in names {
            if c.execute("DELETE FROM t WHERE name=?1", rusqlite::params![nm]).is_ok() { n += 1; }
        }
        n
    }).unwrap_or(0)
}

fn vacuum(folder: &Path) {
    let _ = with_conn(folder, |c| { let _ = c.execute_batch("VACUUM;"); });
}

fn finish(folder: &Path, before: u64, removed: usize, kept: usize) -> Opt {
    if removed >= 200 && removed * 4 >= kept.max(1) { vacuum(folder); }
    Opt { removed, kept, before, after: db_bytes(folder) }
}

/// 依「這次掃到的檔案清單」刪掉庫裡已經不存在的圖（不碰磁碟，最省）
/// 注意：呼叫端只在「清單完整」（沒有被張數／時間閘門截斷）時才該用這個。
pub fn prune_by_names(folder: &Path, live: &std::collections::HashSet<String>) -> Opt {
    let before = db_bytes(folder);
    if before == 0 { return Opt { removed: 0, kept: 0, before: 0, after: 0 }; }
    let names = all_names(folder);
    let kept_total = names.len();
    let dead: Vec<String> = names.into_iter().filter(|n| !live.contains(n)).collect();
    let removed = delete_names(folder, &dead);
    finish(folder, before, removed, kept_total.saturating_sub(removed))
}

/// 逐筆回磁碟確認（手動「最佳化」用，清單不一定在手邊時最可靠）
pub fn prune_folder(folder: &Path) -> Opt {
    let before = db_bytes(folder);
    if before == 0 { return Opt { removed: 0, kept: 0, before: 0, after: 0 }; }
    let names = all_names(folder);
    let kept_total = names.len();
    let dead: Vec<String> = names.into_iter()
        .filter(|n| !folder.join(n).is_file())
        .collect();
    let removed = delete_names(folder, &dead);
    finish(folder, before, removed, kept_total.saturating_sub(removed))
}

/// 背景清理：掃完資料夾後把「庫裡已經不存在」的列刪掉，這件事不能壓在主執行緒
pub fn prune_by_names_async(folder: &Path, live: std::collections::HashSet<String>) {
    use std::sync::mpsc::{channel, Sender};
    use std::sync::OnceLock;
    static TX: OnceLock<Sender<(PathBuf, std::collections::HashSet<String>)>> = OnceLock::new();
    let _tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<(PathBuf, std::collections::HashSet<String>)>();
        std::thread::spawn(move || {
            while let Ok((folder, live)) = rx.recv() {
                let _ = prune_by_names(&folder, &live);
            }
        });
        tx
    });
    if let Some(tx) = TX.get() { let _ = tx.send((folder.to_path_buf(), live)); }
}

#[cfg(test)]
mod bench_tests {
    use super::*;

    /// 縮圖庫的成本實測：240 筆寫入 + 一次清理。
    #[test]
    fn put_240_and_prune_are_fast_enough() {
        let _g = test_lock().lock().unwrap();
        let dir = std::env::temp_dir().join(format!("jhenhuajing-thumbdb-bench-{}", std::process::id()));
        let ov = std::env::temp_dir().join(format!("jhenhuajing-thumbdb-bench-ov-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&ov);
        std::fs::create_dir_all(&dir).unwrap();
        set_db_dir_override(Some(&ov));
        let png = {
            let img = image::RgbaImage::from_pixel(160, 160, image::Rgba([200, 120, 40, 255]));
            encode_png(&img).unwrap()
        };
        let mut files = Vec::new();
        for i in 0..240 {
            let f = dir.join(format!("p{:03}.jpg", i));
            std::fs::write(&f, b"x").unwrap();
            files.push(f);
        }
        let t0 = std::time::Instant::now();
        for f in &files { let _ = put(f, 200, &png); }
        let put_ms = t0.elapsed().as_millis();
        let live: std::collections::HashSet<String> = files.iter().take(120)
            .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().to_string())).collect();
        for f in files.iter().skip(120) { let _ = std::fs::remove_file(f); }
        let t1 = std::time::Instant::now();
        let _ = prune_by_names(&dir, &live);
        let prune_ms = t1.elapsed().as_millis();
        println!("thumbdb: 240 put = {} ms, prune = {} ms, db = {} bytes", put_ms, prune_ms, db_bytes(&dir));
        assert!(put_ms < 4000, "240 筆寫入不該超過 4 秒：{} ms", put_ms);
        assert!(prune_ms < 3000, "一次清理不該超過 3 秒：{} ms", prune_ms);
        close_all();
        set_db_dir_override(None);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&ov);
    }
}

#[cfg(test)]
mod path_journal_tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jhenhuajing-thumbdb-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn path_stable_and_distinct() {
        let _g = test_lock().lock().unwrap();
        let a = tmp("a1");
        let b = tmp("b1");
        let ov = tmp("ov1");
        set_db_dir_override(Some(&ov));
        let p1 = thumbdb_path_for(&a);
        let p2 = thumbdb_path_for(&a);
        let p3 = thumbdb_path_for(&b);
        assert_eq!(p1, p2, "同一資料夾兩次呼叫應得到同一路徑");
        assert_ne!(p1, p3, "不同資料夾應得到不同路徑");
        assert!(p1.starts_with(&ov), "庫應落在應用目錄：{p1:?}");
        set_db_dir_override(None);
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
        let _ = std::fs::remove_dir_all(&ov);
    }

    #[test]
    fn photo_dir_keeps_no_db_files() {
        let _g = test_lock().lock().unwrap();
        let photo = tmp("photo");
        let ov = tmp("ov2");
        set_db_dir_override(Some(&ov));
        let f = photo.join("a.jpg");
        std::fs::write(&f, b"x").unwrap();
        let png = {
            let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]));
            encode_png(&img).unwrap()
        };
        assert!(put(&f, 100, &png));
        // 照片目錄裡不該有任何 db／journal／wal／shm／part
        for e in std::fs::read_dir(&photo).unwrap().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            assert!(
                !n.ends_with(".db") && !n.contains("journal") && !n.contains("wal")
                    && !n.contains("shm") && !n.ends_with(".part"),
                "照片夾出現資料庫附檔：{n}"
            );
        }
        let db = thumbdb_path_for(&photo);
        assert!(db.is_file(), "庫應在應用目錄：{db:?}");
        close_all();
        // 退出後應用目錄只剩 .db，無 sidecar 殘留
        for e in std::fs::read_dir(&ov).unwrap().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            assert!(n.ends_with(".db"), "不該有附檔：{n}");
        }
        set_db_dir_override(None);
        let _ = std::fs::remove_dir_all(&photo);
        let _ = std::fs::remove_dir_all(&ov);
    }

    #[test]
    fn uses_memory_journal_no_sidecar_files() {
        let _g = test_lock().lock().unwrap();
        let photo = tmp("mem");
        let ov = tmp("ov3");
        set_db_dir_override(Some(&ov));
        let f = photo.join("a.jpg");
        std::fs::write(&f, b"x").unwrap();
        let png = {
            let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]));
            encode_png(&img).unwrap()
        };
        assert!(put(&f, 100, &png));
        let mode = with_conn(&photo, |c| {
            c.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).ok()
        })
        .flatten()
        .unwrap_or_default();
        assert_eq!(mode.to_lowercase(), "memory", "應走 MEMORY，實際 {mode}");
        close_all();
        set_db_dir_override(None);
        let _ = std::fs::remove_dir_all(&photo);
        let _ = std::fs::remove_dir_all(&ov);
    }

    #[test]
    fn eight_threads_concurrent_put_no_deadlock() {
        // C-02 回歸：8 條工作執行緒同時寫同一資料夾的庫，不可在連線鎖上自鎖；
        // 64 筆全部寫入成功，且回讀能命中。
        let _g = test_lock().lock().unwrap();
        let photo = tmp("conc");
        let ov = tmp("conc-ov");
        set_db_dir_override(Some(&ov));
        let png = {
            let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([7, 8, 9, 255]));
            encode_png(&img).unwrap()
        };
        const N: usize = 64;
        let mut files = Vec::new();
        for i in 0..N {
            let f = photo.join(format!("c{:03}.jpg", i));
            std::fs::write(&f, b"x").unwrap();
            files.push(f);
        }
        let mut handles = Vec::new();
        for t in 0..8 {
            let files = files.clone();
            let png = png.clone();
            handles.push(std::thread::spawn(move || {
                let mut ok = 0usize;
                for (i, f) in files.iter().enumerate() {
                    if i % 8 == t && put(f, 100, &png) { ok += 1; }
                }
                ok
            }));
        }
        let mut total = 0usize;
        for h in handles { total += h.join().unwrap(); }
        assert_eq!(total, N, "64 筆寫入都該成功");
        let hit = files.iter().take(10).filter(|f| get(f, 100).is_some()).count();
        assert!(hit >= 8, "回讀命中過低：{hit}/10");
        close_all();
        set_db_dir_override(None);
        let _ = std::fs::remove_dir_all(&photo);
        let _ = std::fs::remove_dir_all(&ov);
    }
}
