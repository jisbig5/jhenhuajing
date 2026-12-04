// 文件模式操作內核（融合 Rove / Pulse / ZSDesk 的常用檔案管理功能）。
//
// 來源與邊界：
// - 批次重新命名（文字替換 + 序號 + 即時預覽 + 衝突檢查 + 撤銷）：Rove / Pulse。
// - 暫存盤（跨目錄收集，最後複製／移動到目標）：Rove staging / Pulse staging tray。
// - 撤銷／重做最近檔案操作：Rove Ctrl+Z / Ctrl+Y。
// - 複製完整路徑：ZSDesk Ctrl+Shift+C。
// - 刪除到資源回收桶：ZSDesk / Rove。
// - 關鍵字／拼音搜尋（Ctrl+F 喚起浮層；地址欄放大鏡按鈕已移除）：全拼與首字母比對沿用本專案 pykey。
//
// 仍遵守文件模式定案：不預覽正文、不解壓、不轉檔、不聯網；收藏仍是虛擬參照，
// 本模組只在「使用者明確點了操作」時才動到磁碟檔案。

use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// 撤銷／重做
// ---------------------------------------------------------------------------

/// 一次可撤銷的檔案操作。
#[derive(Clone, Debug)]
pub struct DocUndoOp {
    /// rename/move/copy：每條 (來源, 目標)。
    pub pairs: Vec<(PathBuf, PathBuf)>,
    /// mkdir：新建的目錄（撤銷＝rmdir；重做＝mkdir）。
    pub made_dirs: Vec<PathBuf>,
    /// 操作標籤（顯示在訊息列）。
    pub label: String,
    /// copy 操作：撤銷要刪目標、重做要再複製；其他操作用 pairs 正反向即可。
    pub is_copy: bool,
}

impl DocUndoOp {
    pub fn renames(pairs: Vec<(PathBuf, PathBuf)>) -> Self {
        Self { pairs, made_dirs: Vec::new(), label: "重新命名".into(), is_copy: false }
    }
    pub fn moves(pairs: Vec<(PathBuf, PathBuf)>) -> Self {
        Self { pairs, made_dirs: Vec::new(), label: "移動".into(), is_copy: false }
    }
    pub fn copies(pairs: Vec<(PathBuf, PathBuf)>) -> Self {
        Self { pairs, made_dirs: Vec::new(), label: "複製".into(), is_copy: true }
    }
    pub fn mkdirs(dirs: Vec<PathBuf>) -> Self {
        Self { pairs: Vec::new(), made_dirs: dirs, label: "新建資料夾".into(), is_copy: false }
    }

    /// 正向（重做）。
    pub fn apply(&self) -> Result<(), String> {
        for (a, b) in &self.pairs {
            guard_move_pair(a, b)?;
            ensure_parent(b)?;
            if self.is_copy {
                copy_any(a, b, true)?; // 重做複製：來源可能是目錄，必須遞迴
            } else {
                if b.exists() && b != a {
                    return Err(format!("目標已存在：{}", b.file_name().unwrap_or_default().to_string_lossy()));
                }
                std::fs::rename(a, b).map_err(|e| format!("{} → {}：{}", a.display(), b.display(), e))?;
            }
        }
        for d in &self.made_dirs {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// 反向（撤銷）。copy＝刪目標；rename/move＝反向rename；mkdir＝刪空目錄。
    pub fn revert(&self) -> Result<(), String> {
        for (a, b) in &self.pairs {
            guard_move_pair(a, b)?;
            if self.is_copy {
                remove_any(b)?;
            } else {
                if a.exists() && a != b {
                    return Err(format!("撤銷目標已存在：{}", a.display()));
                }
                std::fs::rename(b, a).map_err(|e| e.to_string())?;
            }
        }
        for d in &self.made_dirs {
            let _ = std::fs::remove_dir(d); // 只刪空資料夾；裡面有新檔就保留，不誤刪
        }
        Ok(())
    }
}

/// 撤銷棧上限（與圖片模式一致：最近 20 筆）。
pub const UNDO_LIMIT: usize = 20;

pub fn push_undo(stack: &mut Vec<DocUndoOp>, redo: &mut Vec<DocUndoOp>, op: DocUndoOp) {
    stack.push(op);
    while stack.len() > UNDO_LIMIT { stack.remove(0); }
    redo.clear(); // 新操作切斷重做分支
}

// ---------------------------------------------------------------------------
// 批次重新命名（Rove / Pulse）
// ---------------------------------------------------------------------------

/// 一條重新命名計畫：原名 → 新名；err＝不可執行的原因。
#[derive(Clone, Debug)]
pub struct RenamePlan {
    pub old: PathBuf,
    pub new: PathBuf,
    pub err: Option<String>,
}

/// 名字範本可用的佔位符：${N} 序號、${NAME} 原名、${EXT} 副檔名。
/// nwidth＝序號補零寬度（3 → 001）。
pub fn apply_template(tpl: &str, name: &str, ext: &str, n: u64, nwidth: usize) -> String {
    let seq = format!("{:0width$}", n, width = nwidth.max(1));
    tpl.replace("${N}", &seq)
        .replace("${NAME}", name)
        .replace("${EXT}", ext)
}

/// 產生預覽計畫。只改 main name／ext 由 scope_name / scope_ext 控制；
/// replace 是純文字替換（大小寫可選忽略），不引進正則依賴。
pub fn plan_rename(
    files: &[PathBuf],
    find: &str,
    repl: &str,
    ignore_case: bool,
    tpl: &str,
    start: u64,
    nwidth: usize,
    scope_name: bool,
    scope_ext: bool,
) -> Vec<RenamePlan> {
    let mut plans: Vec<RenamePlan> = Vec::new();
    for (i, old) in files.iter().enumerate() {
        let stem = old.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = old.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let sub = |s: &str| -> String {
            if find.is_empty() { return s.to_string(); }
            if ignore_case {
                let low = s.to_lowercase();
                let f = find.to_lowercase();
                let mut out = String::new();
                let mut rest = s;
                let mut fl = low.as_str();
                while let Some(pos) = fl.find(&f) {
                    out.push_str(&rest[..pos]);
                    out.push_str(repl);
                    rest = &rest[pos + find.len()..];
                    fl = &fl[pos + f.len()..];
                }
                out.push_str(rest);
                out
            } else {
                s.replace(find, repl)
            }
        };
        let new_stem = if scope_name { sub(&stem) } else { stem.clone() };
        let new_ext = if scope_ext { sub(&ext) } else { ext.clone() };
        let base = apply_template(tpl, &new_stem, &new_ext, start + i as u64, nwidth);
        let new_name = if new_ext.is_empty() { base } else { format!("{}.{}", base, new_ext) };
        let new = match old.parent() {
            Some(par) => par.join(&new_name),
            None => PathBuf::from(&new_name),
        };
        let err = validate_name(&new_name, old, &new, &plans);
        plans.push(RenamePlan { old: old.clone(), new, err });
    }
    // 第二輪：計畫內部互相撞名也要抓出來（第一轮只看已確認的舊名）
    for i in 0..plans.len() {
        if plans[i].err.is_some() { continue; }
        for j in 0..i {
            if plans[j].err.is_none() && plans[j].new == plans[i].new {
                plans[i].err = Some("與另一條計畫重名".into());
                break;
            }
        }
    }
    plans
}

fn validate_name(name: &str, old: &Path, new: &Path, done: &[RenamePlan]) -> Option<String> {
    if name.is_empty() { return Some("名字不可為空".into()); }
    if name.len() > 240 { return Some("名字過長".into()); }
    if ['\\', '/', ':', '*', '?', '"', '<', '>', '|'].iter().any(|c| name.contains(*c)) {
        return Some("含非法字元".into());
    }
    let upper = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    let reserved = upper == "CON" || upper == "PRN" || upper == "AUX" || upper == "NUL"
        || (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper[3..].chars().all(|c| c.is_ascii_digit());
    if reserved { return Some("系統保留名稱".into()); }
    if new != old && new.exists() {
        // 若衝突對象正是本批稍後會被改走的檔案，不算錯誤（第二輪統一改）。
        if !done.iter().any(|p| p.old == *new && p.err.is_none()) {
            return Some("目標已存在".into());
        }
    }
    None
}

/// 執行計畫：只處理 err=None 的條目；任一失敗就回報，已完成的仍回傳供撤銷。
pub fn run_rename(plans: &[RenamePlan]) -> (Vec<(PathBuf, PathBuf)>, Option<String>) {
    let mut done = Vec::new();
    let mut err = None;
    for p in plans {
        if p.err.is_some() { continue; }
        if p.old == p.new { continue; }
        match std::fs::rename(&p.old, &p.new) {
            Ok(_) => done.push((p.old.clone(), p.new.clone())),
            Err(e) => { err = Some(format!("{}：{}", p.old.file_name().unwrap_or_default().to_string_lossy(), e)); break; }
        }
    }
    (done, err)
}

// ---------------------------------------------------------------------------
// 暫存盤（Rove / Pulse staging tray）
// ---------------------------------------------------------------------------

/// 暫存盤只記路徑（指標），不搬檔；真正動作在使用者按「複製／移動到這裡」。
pub struct Stage;

impl Stage {
    pub fn add(list: &mut Vec<String>, paths: &[String]) -> usize {
        let mut n = 0;
        for p in paths {
            if !list.contains(p) { list.push(p.clone()); n += 1; }
        }
        n
    }

    pub fn remove(list: &mut Vec<String>, path: &str) {
        list.retain(|p| p != path);
    }

    /// 把暫存盤落的檔案複製／移動到 dest；衝突自動加 -New1/-New2。
    ///
    /// 回傳 `(成功 pairs, 失敗訊息清單)`：逐項處理不因中途失敗中斷，已成功項一併回傳
    /// 讓呼叫端入撤銷棧；`errs` 為空才算全數成功。
    pub fn drop(list: &[String], dest: &Path, cut: bool) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
        Self::drop_with(list, dest, cut, false)
    }

    /// 分裝箱專用：目標必須已存在，路徑失效直接拒絕，絶不盲目建目錄
    /// （FileOrganizer Q2 健康自檢口徑）。其餘與 `drop` 相同。
    pub fn drop_to_box(list: &[String], dest: &Path, cut: bool) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
        Self::drop_with(list, dest, cut, true)
    }

    fn drop_with(list: &[String], dest: &Path, cut: bool, strict: bool)
        -> (Vec<(PathBuf, PathBuf)>, Vec<String>)
    {
        let mut pairs = Vec::new();
        let mut errs = Vec::new();
        if strict && !dest.is_dir() {
            return (pairs, vec![format!("箱子路徑已失效，拒絕歸檔且不建立目錄：{}", dest.display())]);
        }
        if !strict {
            if let Err(e) = std::fs::create_dir_all(dest) {
                return (pairs, vec![e.to_string()]);
            }
        }
        for s in list {
            let src = PathBuf::from(s);
            if !src.exists() {
                errs.push(format!("找不到檔案：{}", src.display()));
                continue;
            }
            let Some(name) = src.file_name() else {
                errs.push(format!("無效路徑：{}", src.display()));
                continue;
            };
            let target = unique_path(dest, name);
            // 自我複製／包含關係防護：來源＝目的，或來源目錄包住目的，直接略過。
            if src == target {
                errs.push(format!("來源與目的相同：{}", src.display()));
                continue;
            }
            if src.is_dir() && target.starts_with(&src) {
                errs.push(format!("目的位於來源目錄內，拒絕遞迴：{}", target.display()));
                continue;
            }
            let res = if cut { move_any(&src, &target) } else { copy_any(&src, &target, true) };
            match res {
                Ok(_) => pairs.push((src, target)),
                Err(e) => errs.push(format!("{}：{}", src.display(), e)),
            }
        }
        (pairs, errs)
    }
}

// ---------------------------------------------------------------------------
// 檔案系統小工具
// ---------------------------------------------------------------------------

pub fn ensure_parent(p: &Path) -> Result<(), String> {
    if let Some(par) = p.parent() {
        if !par.as_os_str().is_empty() && !par.exists() {
            std::fs::create_dir_all(par).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// 一對來源／目的的共同守衛：兩端都不能是系統目錄，來源資料夾不能包住目的。
fn guard_move_pair(a: &Path, b: &Path) -> Result<(), String> {
    for p in [a, b] {
        if let Some(reason) = crate::danger::danger_path_rejected(p) {
            return Err(format!("危險路徑已拒絕（{}）：{}", reason, p.display()));
        }
    }
    if a.is_dir() && crate::danger::path_contains(a, b) {
        return Err(format!("目的位於來源目錄內，拒絕遞迴：{}", b.display()));
    }
    Ok(())
}

/// 衝突自動編號：name.ext → name-New1.ext。
pub fn unique_path(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let out = dir.join(name);
    if !out.exists() { return out; }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension();
    for i in 1..10000 {
        let n = match ext {
            Some(e) => format!("{}-New{}.{}", stem, i, e.to_string_lossy()),
            None => format!("{}-New{}", stem, i),
        };
        let c = dir.join(&n);
        if !c.exists() { return c; }
    }
    out
}

fn copy_any(src: &Path, dst: &Path, recursive: bool) -> Result<(), String> {
    if let Some(reason) = crate::danger::danger_path_rejected(dst) {
        return Err(format!("落點是危險路徑（{}）：{}", reason, dst.display()));
    }
    let meta = std::fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() {
        return Err(format!("已略過連結：{}", src.display()));
    }
    if meta.is_dir() {
        if !recursive { return Err("目錄需要遞迴複製".into()); }
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(src).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let name = e.file_name();
            copy_any(&e.path(), &dst.join(name), true)?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ()).map_err(|e| e.to_string())
    }
}

fn move_any(src: &Path, dst: &Path) -> Result<(), String> {
    for p in [src, dst] {
        if let Some(reason) = crate::danger::danger_path_rejected(p) {
            return Err(format!("危險路徑已拒絕（{}）：{}", reason, p.display()));
        }
    }
    if src.is_dir() && crate::danger::path_contains(src, dst) {
        return Err(format!("目的位於來源目錄內，拒絕遞迴：{}", dst.display()));
    }
    match std::fs::rename(src, dst) {
        Ok(_) => Ok(()),
        Err(_) => { copy_any(src, dst, true)?; remove_any(src) }
    }
}

fn remove_any(p: &Path) -> Result<(), String> {
    if let Some(reason) = crate::danger::danger_path_rejected(p) {
        return Err(format!("危險路徑已拒絕（{}）：{}", reason, p.display()));
    }
    // 經 safe_remove：symlink／junction 只刪連結本體，不跟隨遞迴。
    crate::danger::safe_remove(p).map_err(|e| format!("{}：{}", p.display(), e))
}

/// 複製文字到系統剪貼簿（ZSDesk 複製完整路徑）。
pub fn copy_text(s: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(s.to_string()).map_err(|e| e.to_string())
}

/// 刪除到資源回收桶（Windows Shell；非 Windows 直接永久刪）。
///
/// 前置統一過危險路徑守衛；非 Windows 分支用 `safe_remove`，symlink／junction
/// 只刪連結本體，不進入遞迴。
pub fn delete_to_trash(paths: &[PathBuf]) -> Result<(), String> {
    for p in paths {
        if let Some(reason) = crate::danger::danger_path_rejected(p) {
            return Err(format!("危險路徑已拒絕（{}）：{}", reason, p.display()));
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::{SHFileOperationW, SHFILEOPSTRUCTW, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI};
        let mut buf: Vec<u16> = Vec::new();
        for p in paths {
            for u in p.to_string_lossy().encode_utf16() { buf.push(u); }
            buf.push(0);
        }
        buf.push(0); // 雙 null 結尾
        let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
        op.wFunc = FO_DELETE;
        op.pFrom = buf.as_ptr();
        op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI) as u16;
        let rc = unsafe { SHFileOperationW(&mut op) };
        if rc == 0 && op.fAnyOperationsAborted == 0 { Ok(()) }
        else { Err(format!("回收站操作取消或失敗（{}）", rc)) }
    }
    #[cfg(not(windows))]
    {
        for p in paths {
            crate::danger::safe_remove(p).map_err(|e| format!("{}：{}", p.display(), e))?;
        }
        Ok(())
    }
}

/// 關鍵字／拼音比對：檔名、副檔名、全拼與首字母（文件模式彈出搜尋框專用）。
pub fn fuzzy_hit(name: &str, q: &str) -> bool {
    if q.is_empty() { return true; }
    if name.to_lowercase().contains(q) { return true; }
    let k = crate::pykey::keys_of(name);
    let q = q.to_lowercase();
    k.plain.to_lowercase().contains(&q)
        || k.initials.contains(&q)
        || k.zkeys.starts_with(&q)
        || k.zkeys_alt.starts_with(&q)
}

// ---------------------------------------------------------------------------
// 融合 Double Commander 的常用功能（校驗和／目錄比較／大小寫轉換／目錄統計）
// 對應 DC 原始碼：uhash.pas、usyncdirsmodel.pas、fmultirename.pas。
// 全部只在文件模式內呼叫，且不預覽正文、不解壓、不轉檔、不聯網。
// ---------------------------------------------------------------------------

/// 雜湊演算法（DC uHash 支援多種，此處用專案既有 sha2 實作 SHA-256／SHA-512）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgo {
    Sha256,
    Sha512,
}

impl HashAlgo {
    pub fn label(self) -> &'static str {
        match self { HashAlgo::Sha256 => "SHA-256", HashAlgo::Sha512 => "SHA-512" }
    }
    pub fn all() -> [HashAlgo; 2] { [HashAlgo::Sha256, HashAlgo::Sha512] }
}

/// 計算單一檔案的雜湊（十六進位）；讀不到回錯誤訊息。
pub fn checksum_file(path: &Path, algo: HashAlgo) -> Result<String, String> {
    use sha2::{Digest, Sha256, Sha512};
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    match algo {
        HashAlgo::Sha256 => {
            let mut h = Sha256::new();
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                h.update(&buf[..n]);
            }
            Ok(hex::encode(h.finalize()))
        }
        HashAlgo::Sha512 => {
            let mut h = Sha512::new();
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                h.update(&buf[..n]);
            }
            Ok(hex::encode(h.finalize()))
        }
    }
}

/// 一批檔案的雜湊結果。
#[derive(Clone, Debug)]
pub struct HashResult {
    pub path: String,
    pub name: String,
    pub hex: String,
    pub err: Option<String>,
}

/// 對選取檔案計算雜湊。
pub fn checksum_many(paths: &[PathBuf], algo: HashAlgo) -> Vec<HashResult> {
    paths.iter().map(|p| {
        let name = p.file_name().map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| p.to_string_lossy().into_owned());
        match checksum_file(p, algo) {
            Ok(h) => HashResult { path: p.to_string_lossy().into_owned(), name, hex: h, err: None },
            Err(e) => HashResult { path: p.to_string_lossy().into_owned(), name, hex: String::new(), err: Some(e) },
        }
    }).collect()
}

// ---------------------------------------------------------------------------
// 重複檔案偵測（融合 asset-console 的 fingerprint／groupDuplicateAssets）
// ---------------------------------------------------------------------------

/// 取樣指紋：附檔名（小寫）＋檔案大小＋頭 256KB＋尾 256KB 的 SHA-256。
/// 與 asset-console `asset_fingerprint` 同款：大檔不必整檔讀完即可分組，
/// 用於「找出可能的重複檔」；真正的整檔 SHA-256 仍走 checksum_file。
pub fn fingerprint_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};
    const SAMPLE: usize = 256 * 1024;
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase().as_bytes());
    h.update(size.to_le_bytes());
    let head = SAMPLE.min(size as usize);
    if head > 0 {
        let mut buf = vec![0u8; head];
        f.read_exact(&mut buf).map_err(|e| e.to_string())?;
        h.update(&buf);
    }
    if size as usize > SAMPLE {
        let tail = SAMPLE.min(size as usize);
        f.seek(SeekFrom::End(-(tail as i64))).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; tail];
        f.read_exact(&mut buf).map_err(|e| e.to_string())?;
        h.update(&buf);
    }
    Ok(hex::encode(h.finalize()))
}

/// 重複群組中的一個檔案。
#[derive(Clone, Debug)]
pub struct DupFile {
    pub path: String,
    pub name: String,
    pub size: u64,
}

/// 一組含量相同的重複檔（fingerprint 相同、至少 2 筆）。
#[derive(Clone, Debug)]
pub struct DupGroup {
    pub fingerprint: String,
    pub files: Vec<DupFile>,
}

/// 在指定檔案清單中找出重複檔：先依大小分桶（便宜），只在同大小內算取樣指紋。
/// 回傳依「群組大小降冪、再依檔名」排序，與 asset-console 的呈現順序一致。
pub fn find_duplicates(paths: &[PathBuf]) -> Vec<DupGroup> {
    use std::collections::HashMap;
    // size → paths（只收真的檔案；0 位元組也算，但两者以上才成组）
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for p in paths {
        if let Ok(m) = std::fs::metadata(p) {
            if m.is_file() {
                by_size.entry(m.len()).or_default().push(p.clone());
            }
        }
    }
    let mut by_fp: HashMap<String, Vec<DupFile>> = HashMap::new();
    for (size, bucket) in by_size {
        if bucket.len() < 2 { continue; }
        for p in bucket {
            let Ok(fp) = fingerprint_file(&p) else { continue };
            let name = p.file_name().map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string_lossy().into_owned());
            by_fp.entry(fp).or_default().push(DupFile {
                path: p.to_string_lossy().into_owned(), name, size,
            });
        }
    }
    let mut out: Vec<DupGroup> = by_fp.into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(fp, mut files)| {
            files.sort_by(|a, b| a.path.cmp(&b.path));
            DupGroup { fingerprint: fp, files }
        })
        .collect();
    out.sort_by(|a, b| {
        let c = b.files.len().cmp(&a.files.len());
        if c != std::cmp::Ordering::Equal { return c; }
        a.files.first().map(|f| f.name.as_str()).unwrap_or("")
            .cmp(b.files.first().map(|f| f.name.as_str()).unwrap_or(""))
    });
    out
}

#[cfg(test)]
/// 清除重複群組：保留每群第一個（路徑最小者），其餘移到資源回收桶。
/// 回傳 (成功數, 錯誤訊息)；永不直接 rm。
pub fn dedupe_keep_first(groups: &[DupGroup]) -> (usize, Option<String>) {
    let mut victims: Vec<PathBuf> = Vec::new();
    for g in groups {
        for f in g.files.iter().skip(1) {
            victims.push(PathBuf::from(&f.path));
        }
    }
    if victims.is_empty() { return (0, None); }
    match delete_to_trash(&victims) {
        Ok(()) => (victims.len(), None),
        Err(e) => (0, Some(e)),
    }
}

/// 名稱比較結果（DC Synced dirs 的比較視圖；只比對後設資料，不搬檔）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSide {
    LeftOnly,
    RightOnly,
    Differ,
}

impl DiffSide {
    pub fn label(self) -> &'static str {
        match self {
            DiffSide::LeftOnly => "僅左",
            DiffSide::RightOnly => "僅右",
            DiffSide::Differ => "不同",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiffRow {
    pub name: String,
    pub side: DiffSide,
    pub left_size: u64,
    pub right_size: u64,
    pub left_modified: u64,
    pub right_modified: u64,
    pub left_path: String,
    pub right_path: String,
}

/// 讀一個目錄的淺層索引：檔名 →（大小, 修改時間, 完整路徑）。
fn shallow_index(dir: &Path) -> std::collections::HashMap<String, (u64, u64, String)> {
    let mut map = std::collections::HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return map; };
    for ent in rd.flatten() {
        let Ok(md) = ent.metadata() else { continue; };
        let name = ent.file_name().to_string_lossy().into_owned();
        let modified = md.modified().ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs()).unwrap_or(0);
        map.insert(name, (md.len(), modified, ent.path().to_string_lossy().into_owned()));
    }
    map
}

/// 比較兩個資料夾：名稱集合差異 + 大小／修改時間不同。
pub fn compare_dirs(left: &Path, right: &Path) -> Result<Vec<DiffRow>, String> {
    if !left.is_dir() { return Err("左欄不是有效資料夾".into()); }
    if !right.is_dir() { return Err("右欄不是有效資料夾".into()); }
    let a = shallow_index(left);
    let b = shallow_index(right);
    let mut names: Vec<String> = a.keys().chain(b.keys()).cloned().collect();
    names.sort();
    names.dedup();
    let mut rows = Vec::new();
    for name in names {
        let l = a.get(&name);
        let r = b.get(&name);
        let (side, ls, rs, lm, rm) = match (l, r) {
            (Some(x), None) => (DiffSide::LeftOnly, x.0, 0, x.1, 0),
            (None, Some(y)) => (DiffSide::RightOnly, 0, y.0, 0, y.1),
            (Some(x), Some(y)) if x.0 != y.0 || x.1 != y.1 =>
                (DiffSide::Differ, x.0, y.0, x.1, y.1),
            _ => continue,
        };
        rows.push(DiffRow {
            name, side,
            left_size: ls, right_size: rs, left_modified: lm, right_modified: rm,
            left_path: l.map(|x| x.2.clone()).unwrap_or_default(),
            right_path: r.map(|y| y.2.clone()).unwrap_or_default(),
        });
    }
    Ok(rows)
}

/// 大小寫轉換模式（DC fMultiRename 的 UTF-8 大小寫功能）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaseMode {
    #[default]
    None,
    Lower,
    Upper,
    FirstUpper,
    EveryWordUpper,
}

impl CaseMode {
    pub fn label(self) -> &'static str {
        match self {
            CaseMode::None => "不變",
            CaseMode::Lower => "全小寫",
            CaseMode::Upper => "全大寫",
            CaseMode::FirstUpper => "首字母大寫",
            CaseMode::EveryWordUpper => "每詞首字母大寫",
        }
    }
    pub fn all() -> [CaseMode; 5] {
        [CaseMode::None, CaseMode::Lower, CaseMode::Upper, CaseMode::FirstUpper, CaseMode::EveryWordUpper]
    }
}

/// 對名稱套用大小寫轉換。
pub fn convert_case(s: &str, mode: CaseMode) -> String {
    match mode {
        CaseMode::None => s.to_string(),
        CaseMode::Lower => s.to_lowercase(),
        CaseMode::Upper => s.to_uppercase(),
        CaseMode::FirstUpper => {
            let mut it = s.chars();
            match it.next() {
                None => String::new(),
                Some(c) => c.to_uppercase().collect::<String>() + &it.as_str().to_lowercase(),
            }
        }
        CaseMode::EveryWordUpper => {
            let mut out = String::new();
            let mut at_word = true;
            for c in s.chars() {
                if c.is_alphanumeric() {
                    if at_word { out.extend(c.to_uppercase()); } else { out.extend(c.to_lowercase()); }
                    at_word = false;
                } else {
                    out.push(c);
                    at_word = true;
                }
            }
            out
        }
    }
}

/// 目錄統計結果（DC「計算佔用空間」）。
#[derive(Clone, Copy, Debug, Default)]
pub struct DirStats {
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
}

/// 遞迴統計目錄；只讀中繼資料，不讀取檔案內容。
pub fn dir_stats(path: &Path) -> Result<DirStats, String> {
    if !path.is_dir() { return Err("不是有效資料夾".into()); }
    let mut out = DirStats::default();
    for ent in walkdir::WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        let Ok(md) = ent.metadata() else { continue; };
        if md.is_dir() { out.dirs += 1; } else { out.files += 1; out.bytes += md.len(); }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_drop_to_missing_dir_refuses_without_creating() {
        // FileOrganizer Q2：箱子路徑失效要拒絕，絶不盲目建目錄。
        let base = std::env::temp_dir().join("jh_box_strict_test");
        let _ = std::fs::remove_dir_all(&base);
        let missing = base.join("does_not_exist");
        let src = base.join("src.txt");
        let _ = std::fs::create_dir_all(&base);
        let _ = std::fs::write(&src, b"keep");
        let (pairs, errs) = Stage::drop_to_box(&[src.to_string_lossy().into_owned()], &missing, false);
        assert!(pairs.is_empty());
        assert_eq!(errs.len(), 1);
        assert!(!missing.exists(), "失效路徑絶不能被建立");
        assert!(src.exists(), "來源檔必須原樣保留");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn fuzzy_matches_pinyin() {
        assert!(fuzzy_hit("計算器", "jsq"));
        assert!(fuzzy_hit("計算器", "jisuanqi"));
        assert!(!fuzzy_hit("計算器", "xyz"));
    }

    #[test]
    fn template_placeholders() {
        assert_eq!(apply_template("第${N}版 ${NAME}.${EXT}", "報告", "pdf", 7, 3),
                   "第007版 報告.pdf");
    }

    #[test]
    fn rename_plan_flags_invalid_and_duplicate() {
        let files = vec![PathBuf::from("/x/a.txt"), PathBuf::from("/x/b.txt")];
        let plans = plan_rename(&files, "a", "b", false, "b", 1, 3, true, false);
        assert!(plans.iter().any(|p| p.err.is_some()));
    }

    #[test]
    fn fingerprint_differs_by_content_and_size() {
        let dir = std::env::temp_dir().join("jh_dup_test");
        let _ = std::fs::create_dir_all(&dir);
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        let c = dir.join("c.txt");
        std::fs::write(&a, b"same content").unwrap();
        std::fs::write(&b, b"same content").unwrap();
        std::fs::write(&c, b"other content").unwrap();
        let fa = fingerprint_file(&a).unwrap();
        let fb = fingerprint_file(&b).unwrap();
        let fc = fingerprint_file(&c).unwrap();
        assert_eq!(fa, fb, "相同內容＋大小＋副檔名應同指紋");
        assert_ne!(fa, fc, "不同內容應不同指紋");
        let groups = find_duplicates(&[a.clone(), b.clone(), c.clone()]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn move_guard_rejects_system_and_self_contained() {
        assert!(guard_move_pair(Path::new("C:\\"), Path::new("D:\\tmp")).is_err());
        assert!(guard_move_pair(Path::new("D:\\src"), Path::new("C:\\Windows")).is_err());
        // temp_dir() 在 Windows 落於 AppData，會被守衛正當拒絕；測試改用工作區資料夾。
        let root = std::env::current_dir().unwrap().join(format!("jhen_docops_move_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(guard_move_pair(&root, &root.join("sub")).is_err());
        assert!(guard_move_pair(&root.join("sub"), &root).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
