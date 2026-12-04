// 文件模式專用壓縮（2026-11-30）。移植 BKPK（UZIP2）的壓縮設定面，不含解壓縮。
//
// 兩條引擎：
//   1) 外部 7z.exe（使用者指定路徑）── BKPK 本來就靠它，能吃 7z／ZIP、演算法 -m0、
//      固實 -ms、隱藏檔名 -mhe、密碼 -p、額外參數，全部照抄。
//   2) 內建 ZIP 寫入器（flate2 deflate，無外部依賴）── 沒有 7z.exe 時的退路，
//      只支援 ZIP／store／deflate／級別；7z 專屬欄位會明確報錯而不是靜默降級。
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use flate2::write::DeflateEncoder;
use flate2::Compression;

/// GUI 程式查 PATH 都要用這顆：CREATE_NO_WINDOW，否則每跑一次就閃一個 where 黑框。
/// 壓縮面板找不到 7z 時會每幀呼叫 detect_sevenz，裸 Command 會变成「不斷彈窗」。
fn no_window_command(finder: &str) -> Command {
    let mut c = Command::new(finder);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// 自動偵測本機 7z：先看程式同目錄（綠色版／隨包附帶），再找 PATH，最後掃常見安裝位置。
/// 只認真正存在的檔案，找不到就回 None（UI 顯示「7z 未設」）。
pub fn detect_sevenz() -> Option<PathBuf> {
    let names = ["7z.exe", "7za.exe", "7z", "7za", "7zz"];
    // 1) 程式同目錄（使用者常把綠色版 7z 放在程式旁邊）
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in names {
                let p = dir.join(n);
                if p.is_file() { return Some(p); }
            }
        }
    }
    // 2) PATH（where / which 的輸出逐行比對）
    let finder = if cfg!(windows) { "where" } else { "which" };
    for n in names {
        if let Ok(out) = no_window_command(finder).arg(n).stdin(Stdio::null()).output() {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    let t = line.trim().trim_matches('"');
                    if !t.is_empty() {
                        let p = PathBuf::from(t);
                        if p.is_file() { return Some(p); }
                    }
                }
            }
        }
    }
    // 3) 常見安裝位置
    let mut cands: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for base in ["C:\\Program Files", "C:\\Program Files (x86)"] {
            cands.push(PathBuf::from(base).join("7-Zip").join("7z.exe"));
            cands.push(PathBuf::from(base).join("7-Zip").join("7za.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            cands.push(PathBuf::from(pf).join("7-Zip").join("7z.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles(x86)") {
            cands.push(PathBuf::from(pf).join("7-Zip").join("7z.exe"));
        }
        if let Ok(pd) = std::env::var("ProgramData") {
            cands.push(PathBuf::from(pd).join("chocolatey").join("bin").join("7z.exe"));
        }
        if let Ok(la) = std::env::var("LOCALAPPDATA") {
            cands.push(PathBuf::from(la).join("Programs").join("7-Zip").join("7z.exe"));
        }
    } else {
        for p in ["/usr/bin/7z", "/usr/local/bin/7z", "/usr/bin/7zz", "/usr/local/bin/7zz",
                  "/opt/homebrew/bin/7zz", "/opt/homebrew/bin/7z", "/snap/bin/7z"] {
            cands.push(PathBuf::from(p));
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

/// 壓縮進度訊息：背景執行緒逐條送回 UI。
#[derive(Debug)]
pub enum ZipMsg {
    Started { total: usize },
    Item { done: usize, total: usize, name: String },
    /// 外部引擎回報的百分比與訊息行。
    Percent { pct: u32, line: String },
    Done { files: usize, bytes: u64, outs: Vec<String>, pw: String },
    Err(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZ,
}

impl Format {
#[cfg(test)]
    pub fn label(self) -> &'static str {
        match self {
            Format::Zip => "ZIP",
            Format::SevenZ => "7Z",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Format::Zip => "zip",
            Format::SevenZ => "7z",
        }
    }
    pub fn parse(s: &str) -> Format {
        if s.eq_ignore_ascii_case("7z") || s.eq_ignore_ascii_case("sevenz") { Format::SevenZ } else { Format::Zip }
    }
}

/// 一個壓縮任務的參數快照（由 UI 傳進來，背景執行緒不碰 App）。
#[derive(Clone, Debug)]
pub struct ZipJob {
    pub srcs: Vec<PathBuf>,
    pub out_dir: Option<PathBuf>,
    /// 是否套用自訂檔名模板；false＝來源主名＋格式副檔名。
    pub use_template: bool,
    pub template: String,
    pub format: Format,
    /// 級別 0–9；0＝僅打包。
    pub level: u32,
    /// ZIP 用 store／deflate；7Z 用 lzma2／lzma／copy／bzip2／deflate／ppmd／zstd。
    pub method: String,
    /// 固實（僅 7z）。
    pub solid: bool,
    pub extra: String,
    pub password: String,
    /// 隱藏壓縮檔內容（7z 的 -mhe=on）。
    pub hide_names: bool,
    pub sub_each: bool,
    /// 壓縮成功後刪除來源。
    pub del_src: bool,
    /// 包含／排除的萬用字元清單（逗號或分號分隔，比對檔名）。
    pub include: String,
    pub exclude: String,
    /// 使用者指定的 7z.exe；None＝沒設定。
    pub sevenz: Option<PathBuf>,
    /// 把密碼寫進成品檔名（相簿【pass】.zip）。
    pub pw_to_name: bool,
    /// 檔名密碼的左右符號（成對）。
    pub pw_open: String,
    pub pw_close: String,
    /// 成品檔名要先把來源名裡的「符號＋密碼」那段去掉（從檔名抽密碼時用）。
    pub pw_strip: bool,
}

impl ZipJob {
    /// 實際可用的外部引擎（路徑存在才算）。
    pub fn engine(&self) -> Option<&Path> {
        self.sevenz.as_deref().filter(|p| p.is_file())
    }

    /// 這次任務一定得用外部引擎嗎？（7z 格式、密碼、隱藏檔名、非 deflate 方法）
    pub fn needs_external(&self) -> bool {
        self.format == Format::SevenZ
            || !self.password.is_empty()
            || self.hide_names
            || matches!(self.method.as_str(), "lzma2" | "lzma" | "copy" | "bzip2" | "ppmd" | "zstd")
    }
}

// ---------------------------------------------------------------------------
// CRC32（自帶表，內建 ZIP 用）
// ---------------------------------------------------------------------------

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        t[i as usize] = c;
    }
    t
}

fn crc32(data: &[u8]) -> u32 {
    let t = crc_table();
    let mut c: u32 = 0xFFFF_FFFF;
    for b in data {
        c = t[((c ^ (*b as u32)) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

// ---------------------------------------------------------------------------
// 內建 ZIP 寫入
// ---------------------------------------------------------------------------

struct CenEntry {
    name: String,
    method: u16,
    crc: u32,
    csize: u32,
    usize_: u32,
    offset: u32,
}

fn dos_time(t: chrono::DateTime<chrono::Local>) -> (u16, u16) {
    use chrono::{Datelike, Timelike};
    let d = ((t.year() - 1980).max(0) as u16) << 9 | (t.month() as u16) << 5 | t.day() as u16;
    let s = (t.hour() as u16) << 11 | (t.minute() as u16) << 5 | (t.second() as u16 / 2);
    (d, s)
}

fn write_zip(dst: &Path, entries: &[(PathBuf, String)], level: u32) -> io::Result<(usize, u64)> {
    let mut out = File::create(dst)?;
    let (dtime, ddate) = dos_time(chrono::Local::now());
    let mut cen: Vec<CenEntry> = Vec::new();
    let mut offset: u32 = 0;
    let mut raw_total: u64 = 0;

    for (abs, name) in entries {
        let mut raw = Vec::new();
        File::open(abs)?.read_to_end(&mut raw)?;
        raw_total += raw.len() as u64;
        let crc = crc32(&raw);
        let (method, payload) = if level == 0 || raw.len() < 64 {
            (0u16, raw.clone())
        } else {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::new(level.min(9)));
            enc.write_all(&raw)?;
            let body = enc.finish()?;
            if body.len() < raw.len() { (8u16, body) } else { (0u16, raw.clone()) }
        };

        out.write_all(&0x0403_4B50u32.to_le_bytes())?;
        out.write_all(&20u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&method.to_le_bytes())?;
        out.write_all(&ddate.to_le_bytes())?;
        out.write_all(&dtime.to_le_bytes())?;
        out.write_all(&crc.to_le_bytes())?;
        out.write_all(&(payload.len() as u32).to_le_bytes())?;
        out.write_all(&(raw.len() as u32).to_le_bytes())?;
        out.write_all(&(name.len() as u16).to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(name.as_bytes())?;
        out.write_all(&payload)?;

        cen.push(CenEntry { name: name.clone(), method, crc, csize: payload.len() as u32, usize_: raw.len() as u32, offset });
        offset = offset.saturating_add(30 + name.len() as u32 + payload.len() as u32);
    }

    let cen_start = offset;
    for e in &cen {
        out.write_all(&0x0201_4B50u32.to_le_bytes())?;
        out.write_all(&20u16.to_le_bytes())?;
        out.write_all(&20u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&e.method.to_le_bytes())?;
        out.write_all(&ddate.to_le_bytes())?;
        out.write_all(&dtime.to_le_bytes())?;
        out.write_all(&e.crc.to_le_bytes())?;
        out.write_all(&e.csize.to_le_bytes())?;
        out.write_all(&e.usize_.to_le_bytes())?;
        out.write_all(&(e.name.len() as u16).to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(&e.offset.to_le_bytes())?;
        out.write_all(e.name.as_bytes())?;
    }
    let cen_size = (cen.len() as u32)
        .saturating_mul(46)
        .saturating_add(cen.iter().map(|e| e.name.len() as u32).sum::<u32>());

    out.write_all(&0x0605_4B50u32.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.write_all(&(cen.len() as u16).to_le_bytes())?;
    out.write_all(&(cen.len() as u16).to_le_bytes())?;
    out.write_all(&cen_size.to_le_bytes())?;
    out.write_all(&cen_start.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.flush()?;
    Ok((cen.len(), raw_total))
}

// ---------------------------------------------------------------------------
// 過濾
// ---------------------------------------------------------------------------

/// 萬用字元比對（* ?），不分大小寫。
pub fn wild_match(pat: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some('?') => !n.is_empty() && go(&p[1..], &n[1..]),
            Some(c) => !n.is_empty() && *c == n[0] && go(&p[1..], &n[1..]),
        }
    }
    let p: Vec<char> = pat.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    go(&p, &n)
}

fn parse_patterns(s: &str) -> Vec<String> {
    s.split([',', ';', '|']).map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| x.to_string()).collect()
}

fn kept_by_filters(job: &ZipJob, name: &str) -> bool {
    let inc = parse_patterns(&job.include);
    let exc = parse_patterns(&job.exclude);
    if !inc.is_empty() {
        return inc.iter().any(|p| wild_match(p, name)) && !exc.iter().any(|p| wild_match(p, name));
    }
    !exc.iter().any(|p| wild_match(p, name))
}

// ---------------------------------------------------------------------------
// 收集檔案
// ---------------------------------------------------------------------------

fn collect(job: &ZipJob, root: &Path, prefix: &str, out: &mut Vec<(PathBuf, String)>) -> io::Result<()> {
    let mut budget = crate::limits::COPY_MAX_ITEMS;
    collect_walk(job, root, prefix, out, 0, &mut budget)
}

fn collect_walk(
    job: &ZipJob,
    root: &Path,
    prefix: &str,
    out: &mut Vec<(PathBuf, String)>,
    depth: usize,
    budget: &mut usize,
) -> io::Result<()> {
    const SKIP_DIRS: [&str; 3] = [".jhenhuajing", ".tsepic", ".chengming"];
    if depth >= crate::limits::COPY_MAX_DEPTH {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("collect depth limit exceeded: {}", root.display()),
        ));
    }
    if root.is_file() {
        out.push((root.to_path_buf(), prefix.to_string()));
        return Ok(());
    }
    let mut items: Vec<PathBuf> = fs::read_dir(root)?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    items.sort();
    for p in items {
        *budget = budget.saturating_sub(1);
        if *budget == 0 {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!("collect item budget exceeded: {}", root.display()),
            ));
        }
        let name = match p.file_name().and_then(|s| s.to_str()) { Some(n) => n, None => continue };
        let sub = if prefix.is_empty() { name.to_string() } else { format!("{}/{}", prefix, name) };
        // 不跟隨 symlink／junction：避免連結環遞迴與把外部目錄打進壓縮包。
        let Ok(meta) = p.symlink_metadata() else { continue };
        let ft = meta.file_type();
        if ft.is_symlink() { continue; }
        if ft.is_dir() {
            if SKIP_DIRS.contains(&name) { continue; }
            collect_walk(job, &p, &sub, out, depth + 1, budget)?;
        } else if ft.is_file() && kept_by_filters(job, name) {
            out.push((p, sub));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 檔名模板
// ---------------------------------------------------------------------------

/// ${NAME}＝主名、${EXT}＝副檔名、${DATE}＝YYYY-MM-DD、${TIME}＝HH-MM-SS。
pub fn expand_template(tpl: &str, src: &Path, fmt: Format) -> String {
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("archive");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("");
    let now = chrono::Local::now();
    let mut s = tpl
        .replace("${NAME}", stem)
        .replace("${EXT}", ext)
        .replace("${DATE}", &now.format("%Y-%m-%d").to_string())
        .replace("${TIME}", &now.format("%H-%M-%S").to_string());
    if s.trim().is_empty() { s = format!("{}.{}", stem, fmt.ext()); }
    let lower = s.to_ascii_lowercase();
    if !lower.ends_with(".zip") && !lower.ends_with(".7z") { s = format!("{}.{}", s, fmt.ext()); }
    s
}

/// 重名依序加 -New1、-New2…。
pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let stem = Path::new(file_name).file_stem().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.to_string());
    let ext = Path::new(file_name).extension().map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "zip".into());
    let mut p = dir.join(file_name);
    let mut n = 1;
    while p.exists() {
        p = dir.join(format!("{}-New{}.{}", stem, n, ext));
        n += 1;
        if n > 9999 { break; }
    }
    p
}

/// 產生隨機密碼：只取英數（大小寫＋數字），長度 8／16／32。
pub fn gen_password(len: u32) -> String {
    const CS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64).unwrap_or(0x9E37_79B9)
        ^ (std::process::id() as u64) << 32;
    let n = len.max(4) as usize;
    let mut out = String::with_capacity(n);
    for _ in 0..n {
        // xorshift64*
        seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
        out.push(CS[(seed % CS.len() as u64) as usize] as char);
    }
    out
}

/// 檔名上的密碼裝飾：需要的話先把來源名裡的舊密碼段去掉，再把密碼寫進名字。
fn decorate(job: &ZipJob, stem: &str) -> String {
    let mut base = stem.to_string();
    if job.pw_strip && !job.password.is_empty() {
        let pat = format!("{}{}{}", job.pw_open, job.password, job.pw_close);
        base = base.replace(&pat, "");
        let pat2 = format!("{}{}", job.pw_open, job.password);
        if base.contains(&pat2) { base = base.replace(&pat2, ""); }
    }
    if job.pw_to_name && !job.password.is_empty() {
        format!("{}{}{}{}", base, job.pw_open, job.password, job.pw_close)
    } else {
        base
    }
}

fn dest_for(job: &ZipJob, src: &Path) -> PathBuf {
    let out_dir = match &job.out_dir {
        Some(d) => d.clone(),
        None => src.parent().unwrap_or(Path::new(".")).to_path_buf(),
    };
    let name = if job.use_template {
        let t = expand_template(&job.template, src, job.format);
        let stem = Path::new(&t).file_stem().and_then(|s| s.to_str()).unwrap_or("archive").to_string();
        let ext = Path::new(&t).extension().and_then(|s| s.to_str()).unwrap_or(job.format.ext()).to_string();
        format!("{}.{}", decorate(job, &stem), ext)
    } else {
        let stem = if src.is_dir() {
            src.file_name().and_then(|s| s.to_str()).unwrap_or("archive").to_string()
        } else {
            src.file_stem().and_then(|s| s.to_str()).unwrap_or("archive").to_string()
        };
        format!("{}.{}", decorate(job, &stem), job.format.ext())
    };
    let _ = fs::create_dir_all(&out_dir);
    unique_path(&out_dir, &name)
}

// ---------------------------------------------------------------------------
// 外部 7z.exe
// ---------------------------------------------------------------------------

fn spawn_7z(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW：不要每壓一次閃一個黑框。
        c.creation_flags(0x0800_0000);
    }
    c
}

fn run_sevenzip(job: &ZipJob, exe: &Path, dst: &Path, entries: &[(PathBuf, String)],
                tx: &Sender<ZipMsg>) -> Result<(usize, u64), String> {
    // listfile 餵檔名，避免命令列長度爆掉；-scsUTF-8 讓中文檔名不走歪。
    let list = dst.with_extension(format!("{}.list", job.format.ext()));
    let mut body = String::new();
    for (abs, _name) in entries {
        body.push_str(&abs.to_string_lossy());
        body.push('\n');
    }
    fs::write(&list, body.as_bytes()).map_err(|e| e.to_string())?;

    let mut args: Vec<String> = vec![
        "a".into(), "-y".into(), "-scsUTF-8".into(),
        format!("-t{}", job.format.ext()),
        format!("-mx={}", job.level.min(9)),
    ];
    if job.format == Format::SevenZ {
        if !job.method.is_empty() { args.push(format!("-m0={}", job.method)); }
        args.push(format!("-ms={}", if job.solid { "on" } else { "off" }));
    } else if job.method == "store" {
        args.push("-m0=copy".into());
    }
    if job.hide_names && job.format == Format::SevenZ { args.push("-mhe=on".into()); }
    if !job.password.is_empty() { args.push(format!("-p{}", job.password)); }
    for tok in job.extra.split_whitespace() {
        if !tok.is_empty() { args.push(tok.to_string()); }
    }
    args.push(dst.to_string_lossy().into_owned());
    args.push(format!("@{}", list.to_string_lossy()));

    let mut child = spawn_7z(exe)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("叫不起 7z.exe：{}", e))?;

    let mut tail: Vec<String> = Vec::new();
    // stderr 必須有專線排空，否則緩衝區塞滿會反壓把子進程卡住（stdout 同時讀不到）。
    let err_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let mut v: Vec<String> = Vec::new();
            for line in BufReader::new(err).lines() {
                if let Ok(l) = line { v.push(l); }
            }
            v
        })
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if let Some(pos) = trimmed.find('%') {
                let num: String = trimmed[..pos].chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(p) = num.parse::<u32>() {
                    let _ = tx.send(ZipMsg::Percent { pct: p.min(100), line: trimmed.chars().take(60).collect() });
                }
            }
            if !trimmed.is_empty() {
                tail.push(trimmed.to_string());
                if tail.len() > 8 { tail.remove(0); }
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(h) = err_handle {
        if let Ok(err_lines) = h.join() {
            for l in err_lines {
                let t = l.trim().to_string();
                if !t.is_empty() { tail.push(t); if tail.len() > 8 { tail.remove(0); } }
            }
        }
    }
    let _ = fs::remove_file(&list);
    if !status.success() {
        return Err(format!("7z.exe 回報失敗（exit {}）\n{}", status.code().unwrap_or(-1), tail.join("\n")));
    }
    let bytes = fs::metadata(dst).map(|m| m.len()).unwrap_or(0);
    Ok((entries.len(), bytes))
}

// ---------------------------------------------------------------------------
// 任務
// ---------------------------------------------------------------------------

fn write_out(job: &ZipJob, exe: Option<&Path>, dst: &Path, entries: &[(PathBuf, String)],
             tx: &Sender<ZipMsg>) -> Result<(usize, u64), String> {
    match exe {
        Some(exe) => run_sevenzip(job, exe, dst, entries, tx),
        None => {
            if job.format != Format::Zip {
                return Err("內建引擎只能寫 ZIP；7Z 格式需要 7z.exe".into());
            }
            if !job.password.is_empty() || job.hide_names {
                return Err("內建引擎不支援密碼／隱藏檔名，需要 7z.exe".into());
            }
            let lv = if job.method == "store" { 0 } else { job.level };
            let (n, _raw) = write_zip(dst, entries, lv).map_err(|e| e.to_string())?;
            // 回報成品大小（原始大小對使用者沒意義，他要看壓完多大）
            let size = fs::metadata(dst).map(|m| m.len()).unwrap_or(0);
            Ok((n, size))
        }
    }
}

fn run_one(job: &ZipJob, src: &Path, tx: &Sender<ZipMsg>) -> Result<(usize, u64, Vec<PathBuf>), String> {
    let exe = job.engine().map(|p| p.to_path_buf());
    if job.needs_external() && exe.is_none() {
        return Err("這個設定需要 7z.exe：請在設定框「壓縮」分類填 7z.exe 路徑（BKPK 資料夾那份可直接用），\
                    或把格式改回 ZIP、清掉密碼／隱藏檔名".to_string());
    }

    // 子夾各包：一級子夾各自一包，頂層散檔另外併一包。
    if src.is_dir() && job.sub_each {
        let mut subs: Vec<PathBuf> = Vec::new();
        let mut loose: Vec<PathBuf> = Vec::new();
        for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if p.is_dir() { subs.push(p) } else if p.is_file() { loose.push(p) }
        }
        subs.sort();
        let mut files = 0usize;
        let mut bytes = 0u64;
        let mut outs: Vec<PathBuf> = Vec::new();
        for sub in subs {
            let mut one: Vec<(PathBuf, String)> = Vec::new();
            let sname = sub.file_name().and_then(|s| s.to_str()).unwrap_or("sub").to_string();
            collect(job, &sub, &sname, &mut one).map_err(|e| e.to_string())?;
            if one.is_empty() { continue; }
            let out_dir = job.out_dir.clone().unwrap_or_else(|| src.to_path_buf());
            let _ = fs::create_dir_all(&out_dir);
            let name = if job.use_template {
                expand_template(&job.template, &sub, job.format)
            } else {
                format!("{}.{}", decorate(job, &sname), job.format.ext())
            };
            let dst = unique_path(&out_dir, &name);
            let (n, b) = write_out(job, exe.as_deref(), &dst, &one, tx)?;
            files += n; bytes += b;
            outs.push(dst.clone());
            let _ = tx.send(ZipMsg::Item { done: 0, total: 0, name: dst.to_string_lossy().into_owned() });
            delete_source_checked(job, &sub, &[dst.clone()])?;
        }
        if !loose.is_empty() {
            let mut entries: Vec<(PathBuf, String)> = Vec::new();
            for p in loose {
                let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("f").to_string();
                if kept_by_filters(job, &n) { entries.push((p, n)); }
            }
            if !entries.is_empty() {
                let dst = dest_for(job, src);
                let (n, b) = write_out(job, exe.as_deref(), &dst, &entries, tx)?;
                files += n; bytes += b;
                outs.push(dst);
            }
        }
        delete_source_checked(job, src, &outs)?;
        return Ok((files, bytes, outs));
    }

    let mut entries: Vec<(PathBuf, String)> = Vec::new();
    if src.is_dir() {
        let root_name = src.file_name().and_then(|s| s.to_str()).unwrap_or("folder").to_string();
        collect(job, src, &root_name, &mut entries).map_err(|e| e.to_string())?;
    } else {
        let n = src.file_name().and_then(|s| s.to_str()).unwrap_or("f").to_string();
        entries.push((src.to_path_buf(), n));
    }
    if entries.is_empty() { return Ok((0, 0, Vec::new())); }

    let dst = dest_for(job, src);
    let (n, b) = write_out(job, exe.as_deref(), &dst, &entries, tx)?;
    delete_source_checked(job, src, &[dst.clone()])?;
    Ok((n, b, vec![dst]))
}

/// 「壓縮後刪來源」的統一守衛。
///
/// 三重閘：危險路徑不刪、沒有非空成品不刪、成品落在來源目錄內不刪
/// （否則 sub_each 預設輸出就放在來源資料夾，會把剛壓好的包一起刪掉）。
/// 移除走 `safe_remove`，junction／symlink 只刪連結本體，不進目標。
fn delete_source_checked(job: &ZipJob, src: &Path, outs: &[PathBuf]) -> Result<(), String> {
    if !job.del_src { return Ok(()); }
    if let Some(reason) = crate::danger::danger_path_rejected(src) {
        return Err(format!("拒絕刪除危險來源（{}）：{}", reason, src.display()));
    }
    if outs.is_empty() {
        return Err(format!("沒有壓縮成品，拒絕刪除來源：{}", src.display()));
    }
    for out in outs {
        let meta = fs::metadata(out)
            .map_err(|e| format!("找不到壓縮成品 {}：{}", out.display(), e))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(format!("壓縮成品空白，拒絕刪除來源：{}", out.display()));
        }
        if crate::danger::path_contains(src, out) {
            return Err(format!("成品位於來源目錄內，拒絕刪除來源：{}", src.display()));
        }
    }
    crate::danger::safe_remove(src)
        .map_err(|e| format!("刪除來源失敗 {}：{}", src.display(), e))
}

/// 背景執行整個任務。
pub fn run_job(tx: Sender<ZipMsg>, job: ZipJob) {
    let total = job.srcs.len();
    let _ = tx.send(ZipMsg::Started { total });
    let mut done = 0usize;
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut outs: Vec<String> = Vec::new();
    for i in 0..job.srcs.len() {
        let src = job.srcs[i].clone();
        match run_one(&job, &src, &tx) {
            Ok((n, b, o)) => {
                files += n; bytes += b; done += 1;
                outs.append(&mut o.into_iter().map(|x| x.to_string_lossy().into_owned()).collect());
                let _ = tx.send(ZipMsg::Item { done, total, name: src.to_string_lossy().into_owned() });
            }
            Err(e) => { let _ = tx.send(ZipMsg::Err(e)); return; }
        }
    }
    let _ = tx.send(ZipMsg::Done { files, bytes, outs, pw: job.password.clone() });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(fmt: Format, level: u32, method: &str) -> ZipJob {
        ZipJob {
            srcs: vec![], out_dir: None, use_template: false, template: "${NAME}.zip".into(),
            format: fmt, level, method: method.into(), solid: false, extra: String::new(),
            password: String::new(), hide_names: false, sub_each: false, del_src: false,
            include: String::new(), exclude: String::new(), sevenz: None,
            pw_to_name: false, pw_open: "【".into(), pw_close: "】".into(), pw_strip: false,
        }
    }

    #[test]
    fn template_expands_and_forces_suffix() {
        let p = Path::new("/tmp/報告.pdf");
        assert_eq!(expand_template("${NAME}.zip", p, Format::Zip), "報告.zip");
        assert_eq!(expand_template("${NAME}-備份", p, Format::Zip), "報告-備份.zip");
        assert_eq!(expand_template("固定名.ZIP", p, Format::Zip), "固定名.ZIP");
        assert_eq!(expand_template("${NAME}_x", p, Format::SevenZ), "報告_x.7z");
        let t = expand_template("${DATE}", p, Format::Zip);
        assert!(t.ends_with(".zip"));
        assert_eq!(t.len(), "YYYY-MM-DD.zip".len());
    }

    #[test]
    fn random_password_has_requested_length() {
        for n in [8u32, 16, 32] {
            let p = gen_password(n);
            assert_eq!(p.chars().count(), n as usize, "長度不符：{}", p);
            assert!(p.chars().all(|c| c.is_ascii_alphanumeric()), "只能用英數：{}", p);
        }
        // 兩次不該一樣（xorshift 有時間種子）
        assert_ne!(gen_password(16), gen_password(16));
    }

    #[test]
    fn decorate_writes_password_into_name() {
        let mut j = job(Format::Zip, 6, "deflate");
        j.password = "abc123".into();
        j.pw_to_name = true;
        assert_eq!(decorate(&j, "相簿"), "相簿【abc123】");
        j.pw_to_name = false;
        assert_eq!(decorate(&j, "相簿"), "相簿");
    }

    #[test]
    fn decorate_strips_password_from_name() {
        let mut j = job(Format::Zip, 6, "deflate");
        j.password = "abc123".into();
        j.pw_strip = true;
        assert_eq!(decorate(&j, "相簿【abc123】"), "相簿");
        // 寫進檔名＋抽密碼同時開：先去掉舊段再補新段
        j.pw_to_name = true;
        assert_eq!(decorate(&j, "相簿【abc123】"), "相簿【abc123】");
    }

    #[test]
    fn detect_sevenz_only_returns_existing_file() {
        // 偵測器只認真正存在的檔案；本機沒有 7z 時回 None。
        if let Some(p) = super::detect_sevenz() { assert!(p.is_file(), "偵測結果必須是真實檔案：{}", p.display()); }
    }

    #[test]
    fn crc32_matches_known_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn wildcard_matching() {
        assert!(wild_match("*.jpg", "a.JPG"));
        assert!(wild_match("IMG_????.png", "img_0001.PNG"));
        assert!(!wild_match("*.jpg", "a.png"));
    }

    #[test]
    fn filters_use_include_then_exclude() {
        let mut j = job(Format::Zip, 5, "deflate");
        j.exclude = "*.tmp,thumbs.db".into();
        assert!(kept_by_filters(&j, "a.txt"));
        assert!(!kept_by_filters(&j, "a.tmp"));
        assert!(!kept_by_filters(&j, "Thumbs.db"));
        j.include = "*.jpg;*.png".into();
        assert!(kept_by_filters(&j, "x.png"));
        assert!(!kept_by_filters(&j, "x.txt"));
    }

    #[test]
    fn unique_path_adds_new_suffix() {
        let d = std::env::temp_dir().join("jh_zip_test_unq");
        let _ = fs::create_dir_all(&d);
        let _ = fs::write(d.join("包.zip"), b"x");
        let next = unique_path(&d, "包.zip");
        assert_eq!(next.file_name().unwrap().to_str().unwrap(), "包-New1.zip");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn builtin_writes_readable_container() {
        let d = std::env::temp_dir().join("jh_zip_test_write");
        let _ = fs::create_dir_all(&d);
        let f1 = d.join("a.txt");
        fs::write(&f1, b"hello zip").unwrap();
        let out = d.join("out.zip");
        let (n, bytes) = write_zip(&out, &[(f1, "dir/a.txt".to_string())], 6).unwrap();
        assert_eq!(n, 1);
        assert_eq!(bytes, 9);
        let data = fs::read(&out).unwrap();
        assert_eq!(&data[0..4], b"PK\x03\x04");
        assert!(data.windows(4).any(|w| w == b"PK\x05\x06"));
        assert!(data.windows(9).any(|w| w == b"dir/a.txt"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn run_job_end_to_end_builtin() {
        let root = std::env::temp_dir().join("jh_zip_e2e");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("夾/子")).unwrap();
        fs::write(root.join("夾/a.txt"), b"aaaaaaaa").unwrap();
        fs::write(root.join("夾/子/b.txt"), b"bbbbbbbb").unwrap();
        let out = root.join("輸出");
        let (tx, rx) = std::sync::mpsc::channel();
        let mut j = job(Format::Zip, 9, "deflate");
        j.srcs = vec![root.join("夾")];
        j.out_dir = Some(out.clone());
        j.use_template = true;
        j.template = "${NAME}-${DATE}".into();
        run_job(tx, j);
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                ZipMsg::Done { files, .. } => { assert_eq!(files, 2); done = true; }
                ZipMsg::Err(e) => panic!("壓縮失敗：{}", e),
                _ => {}
            }
        }
        assert!(done, "必須回報 Done");
        let zips: Vec<_> = fs::read_dir(&out).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(zips.len(), 1, "輸出資料夾應該只有一個 zip");
        let data = fs::read(&zips[0]).unwrap();
        let needle = "夾/子/b.txt".as_bytes();
        assert!(data.windows(needle.len()).any(|w| w == needle), "包內要保留子夾結構");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn builtin_refuses_what_needs_sevenzip() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let j = job(Format::SevenZ, 5, "lzma2");
        assert!(j.needs_external());
        assert!(write_out(&j, None, Path::new("/tmp/x.7z"), &[], &tx).is_err());
        let mut p = job(Format::Zip, 5, "deflate");
        p.password = "pw".into();
        assert!(p.needs_external());
        assert!(write_out(&p, None, Path::new("/tmp/x.zip"), &[], &tx).is_err());
        let s = job(Format::Zip, 0, "store");
        assert!(!s.needs_external());
    }

    #[test]
    fn delete_source_checked_blocks_dangerous_and_self_contained_outputs() {
        // temp_dir() 在 Windows 落於 AppData，會被安全守衛正當拒絕。
        let base = std::env::current_dir().unwrap().join(format!("jhen_zip_del_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let out = base.join("pkg.zip");
        fs::write(&out, b"x").unwrap();

        let mut j = job(Format::Zip, 5, "deflate");
        j.del_src = true;
        // 系統路徑即使有成品也拒絕刪除。
        assert!(delete_source_checked(&j, Path::new("C:\\Windows"), &[out.clone()]).is_err());

        // 成品放在來源資料夾裡，刪來源等於把剛壓好的包一起刪掉。
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        let inner = src.join("pkg.zip");
        fs::write(&inner, b"x").unwrap();
        assert!(delete_source_checked(&j, &src, &[inner]).is_err());
        assert!(src.exists());

        // 正常情況：成品在外、非空，來源才被安全移除。
        delete_source_checked(&j, &src, &[out]).unwrap();
        assert!(!src.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn collect_stops_at_depth_limit() {
        let base = std::env::temp_dir().join(format!("jhen_zip_depth_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let mut deep = base.join("src");
        fs::create_dir_all(&deep).unwrap();
        for i in 0..=crate::limits::COPY_MAX_DEPTH {
            deep = deep.join(format!("d{i}"));
            fs::create_dir_all(&deep).unwrap();
        }
        let j = job(Format::Zip, 5, "deflate");
        let mut out = Vec::new();
        assert!(collect(&j, &base.join("src"), "", &mut out).is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
