// 影片縮圖規則（共用工具，不是獨立模式）。
// 圖片模組與文件模組都走這一套：不靠 Windows 影片縮圖提供者，固定 ffmpeg 抽幀；
// 黑邊裁掉、黑屏剔除、四格拼接規則集中在這裡，兩個模組只消費結果。

use std::path::{Path, PathBuf};
use std::process::Command;

/// 編譯期嵌入的 Windows 獨立抽幀工具（靜態連結、無外部 DLL），只服務縮圖。
#[cfg(windows)]
const BUNDLED_FFMPEG: &[u8] = include_bytes!("../assets/runtime/ffmpeg.exe");

/// 內附 ffmpeg 只解包一次。縮圖執行緒池同時抽多支影片時，若每條執行緒各自
/// 檢查並重寫 33MB 的 ffmpeg.exe，會互踩：一條正在寫、另一條已拿它去執行，
/// 讀到寫一半的檔就直接啟動失敗 → 整批影片縮圖變佔位。用 OnceLock 保證
/// 「檢查＋解包」全域只做一次，之後所有執行緒共用同一條路徑。
#[cfg(windows)]
static BUNDLED_FFMPEG_PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// 常見影片副檔名；未知編碼仍列入，抽幀失敗留佔位。
pub const VIDEO_EXTS: [&str; 14] = [
    "mp4", "m4v", "mov", "avi", "mkv", "webm", "wmv", "flv", "mpeg", "mpg", "ts", "vob", "ogv", "3gp",
];

pub fn is_video_ext(ext: &str) -> bool {
    VIDEO_EXTS.contains(&ext.to_ascii_lowercase().as_str())
}

/// 整幀平均亮度低於此值視為黑屏，不進縮圖（單幀／四格同套門檻）。
pub const BLACK_LUMA_MAX: u32 = 13;
/// 每支影片最多保留的關鍵幀數：懸停預覽固定顯示這麼多（不足則按實際數量）。
pub const KEYFRAME_MAX: usize = 9;
/// 縮圖拼接可選檔位：2／4／6／9 張；只管縮圖，不影響懸停預覽。
pub const CELL_MODES: [usize; 4] = [2, 4, 6, 9];
/// 非法檔位回落 4 格。
pub fn normalize_cells(n: usize) -> usize {
    if CELL_MODES.contains(&n) { n } else { 4 }
}
/// 檔位 → (欄數, 列數)：2→2×1，4→2×2，6→3×2，9→3×3。
fn grid_for_cells(cells: usize) -> (u32, u32) {
    match normalize_cells(cells) { 2 => (2, 1), 6 => (3, 2), 9 => (3, 3), _ => (2, 2) }
}
/// 候選取樣數：先均勻取樣，再按畫面差異挑出代表各分鏡的關鍵幀。
/// 加大到 24 才能從中挑滿 9 張不同分鏡。
const CANDIDATE_COUNT: usize = 24;
/// 前後兩張候選的平均灰階差低於此值視為同一分鏡，不重複進拼接。
const SCENE_DIFF_MIN: u8 = 14;
/// 黑邊判定：整條暗、且幾乎沒有亮點就算邊。
/// 舊碼要求「每一像素都 ≤16」，壓縮噪點或深灰黑邊會整條失效——這正是
/// 「影片明明有黑邊，預覽和縮圖卻沒去掉」的根因。
const BAR_LUMA_MAX: u8 = 32;
/// 一條邊上允許的亮點比例（台標／壓縮噪點不該毀掉整條判定）。
const BAR_DIRTY_RATIO: f32 = 0.04;

fn px_luma(p: &image::Rgba<u8>) -> u8 {
    (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).round() as u8
}

/// Rec.601 平均亮度（0–255），只做黑白判定。
pub fn mean_luma(img: &image::RgbaImage) -> u32 {
    if img.width() == 0 || img.height() == 0 { return 0; }
    let mut sum: u64 = 0;
    for p in img.pixels() {
        sum += px_luma(p) as u64;
    }
    (sum / (img.width() as u64 * img.height() as u64)) as u32
}

pub fn is_black_frame(img: &image::RgbaImage) -> bool {
    mean_luma(img) <= BLACK_LUMA_MAX
}

fn row_blank(img: &image::RgbaImage, y: u32) -> bool {
    let w = img.width();
    if w == 0 { return false; }
    let mut sum: u64 = 0;
    let mut dirty = 0usize;
    for x in 0..w {
        let l = px_luma(img.get_pixel(x, y));
        sum += l as u64;
        if l > BAR_LUMA_MAX { dirty += 1; }
    }
    (sum / w as u64) as u8 <= BAR_LUMA_MAX
        && dirty as f32 / w as f32 <= BAR_DIRTY_RATIO
}
fn col_blank(img: &image::RgbaImage, x: u32) -> bool {
    let h = img.height();
    if h == 0 { return false; }
    let mut sum: u64 = 0;
    let mut dirty = 0usize;
    for y in 0..h {
        let l = px_luma(img.get_pixel(x, y));
        sum += l as u64;
        if l > BAR_LUMA_MAX { dirty += 1; }
    }
    (sum / h as u64) as u8 <= BAR_LUMA_MAX
        && dirty as f32 / h as f32 <= BAR_DIRTY_RATIO
}

/// 裁掉上下 letterbox／左右 pillarbox；找不到非黑內容時原圖回傳。
/// 萬一整張都是暗場，強制留下至少四分之一，避免把黑夜場景裁成空圖。
pub fn crop_black_bars(img: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 { return img.clone(); }
    let mut top = 0;
    while top < h && row_blank(img, top) { top += 1; }
    let mut bottom = h.saturating_sub(1);
    while bottom > top && row_blank(img, bottom) { bottom -= 1; }
    let mut left = 0;
    while left < w && col_blank(img, left) { left += 1; }
    let mut right = w.saturating_sub(1);
    while right > left && col_blank(img, right) { right -= 1; }
    if bottom.saturating_sub(top) + 1 < h / 4 {
        top = 0;
        bottom = h - 1;
    }
    if right.saturating_sub(left) + 1 < w / 4 {
        left = 0;
        right = w - 1;
    }
    if top > bottom || left > right { return img.clone(); }
    let cw = right - left + 1;
    let ch = bottom - top + 1;
    let mut out = image::ImageBuffer::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            *out.get_pixel_mut(x, y) = *img.get_pixel(left + x, top + y);
        }
    }
    out
}

/// 16×16 灰階指紋：只拿來比較相鄰候選是否同一分鏡，不進 UI。
fn frame_signature(img: &image::RgbaImage) -> Vec<u8> {
    const N: u32 = 16;
    let small = image::imageops::resize(img, N, N, image::imageops::FilterType::Triangle);
    small.pixels().map(|p| {
        (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).round() as u8
    }).collect()
}

fn signature_distance(a: &[u8], b: &[u8]) -> u8 {
    if a.len() != b.len() || a.is_empty() { return u8::MAX; }
    let sum: u64 = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
    (sum / a.len() as u64).min(255) as u8
}

/// 把候選幀按時間順序挑成「一镜一帧」：差異夠大就換鏡，太像就跳過。
/// 全都不夠差異時仍按順序補滿，避免短片只剩一張。
fn pick_keyframes(cands: Vec<(image::RgbaImage, Vec<u8>)>, want: usize) -> Vec<image::RgbaImage> {
    let want = want.min(KEYFRAME_MAX);
    let mut picked: Vec<image::RgbaImage> = Vec::with_capacity(want);
    let mut used: Vec<Vec<u8>> = Vec::with_capacity(want);
    let mut last: Option<Vec<u8>> = None;
    for (img, sig) in cands.iter() {
        if picked.len() >= want { break; }
        let distinct = last.as_ref().map_or(true, |s| signature_distance(s, sig) >= SCENE_DIFF_MIN);
        if distinct {
            picked.push(img.clone());
            used.push(sig.clone());
            last = Some(sig.clone());
        }
    }
    if picked.len() < want {
        for (img, sig) in cands.into_iter() {
            if picked.len() >= want { break; }
            if !used.iter().any(|s| *s == sig) {
                picked.push(img);
                used.push(sig);
            }
        }
    }
    picked
}

/// 等比塞進格子：不拉變形，留邊用和卡片相近的淺灰。
/// 舊碼用 [18,18,18] 深灰，等於把剛裁掉的黑邊又畫回去；改淺灰後留白一眼可見，
/// 不會再被誤認成「去除黑邊失敗」。
fn fit_into_cell(frame: &image::RgbaImage, cell_w: u32, cell_h: u32) -> image::RgbaImage {
    let mut cell = image::ImageBuffer::from_pixel(
        cell_w, cell_h, image::Rgba::from([242, 242, 242, 255]));
    let src = frame.width().max(1) as f32 / frame.height().max(1) as f32;
    let dst = cell_w.max(1) as f32 / cell_h.max(1) as f32;
    let (w, h) = if src > dst {
        (cell_w, (cell_w as f32 / src).round().max(1.0) as u32)
    } else {
        ((cell_h as f32 * src).round().max(1.0) as u32, cell_h)
    };
    let fitted = image::imageops::resize(frame, w, h, image::imageops::FilterType::Lanczos3);
    let ox = ((cell_w.saturating_sub(w)) / 2) as i64;
    let oy = ((cell_h.saturating_sub(h)) / 2) as i64;
    image::imageops::overlay(&mut cell, &fitted, ox, oy);
    cell
}

/// 任意欄列拼接：每格先裁黑邊再等比塞入；拼完整張再裁一次外圈黑邊。
/// 格子間距和不足格都用淺灰，不給縮圖再添一層深色假黑邊。
pub fn stitch_grid(
    frames: &[image::RgbaImage], cell_w: u32, cell_h: u32, cols: u32, rows: u32,
) -> Option<image::RgbaImage> {
    if frames.is_empty() || cell_w == 0 || cell_h == 0 || cols == 0 || rows == 0 { return None; }
    let gap = 4u32;
    let bg = image::Rgba::from([242, 242, 242, 255]);
    let full_w = cell_w * cols + gap * cols.saturating_sub(1);
    let full_h = cell_h * rows + gap * rows.saturating_sub(1);
    let mut canvas = image::ImageBuffer::from_pixel(full_w, full_h, bg);
    for (i, frame) in frames.iter().enumerate().take((cols * rows) as usize) {
        let cropped = crop_black_bars(frame);
        let cell = fit_into_cell(&cropped, cell_w, cell_h);
        let cx = i as u32 % cols;
        let cy = i as u32 / cols;
        let px = cx * (cell_w + gap);
        let py = cy * (cell_h + gap);
        image::imageops::overlay(&mut canvas, &cell, px as i64, py as i64);
    }
    Some(crop_black_bars(&canvas))
}

/// 2×2 拼接（舊入口）：保留給既有呼叫點與單測。
pub fn stitch_2x2(frames: &[image::RgbaImage], cell_w: u32, cell_h: u32) -> Option<image::RgbaImage> {
    stitch_grid(frames, cell_w, cell_h, 2, 2)
}

/// 找 ffmpeg：環境變數 JH_FFMPEG → exe 同目錄（含 bin/、ffmpeg/）→ PATH。
pub fn find_ffmpeg() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("JH_FFMPEG") {
        let p = PathBuf::from(v);
        if p.is_file() { return Some(p); }
    }
    // 內附檔第一次用到時解到設定目錄 runtime/；長度不符代表版本更新，重解。
    // 內嵌檔只服務影片縮圖，不提供播放器等其它功能。
    // 解包全程只做一次（OnceLock），且先寫暫存再原子替換——縮圖執行緒池並發抽幀時
    // 不會有「一條還在寫、另一條已拿去執行」而啟動失敗；跨進程也不會讀到半截檔。
    #[cfg(windows)]
    {
        let target = BUNDLED_FFMPEG_PATH.get_or_init(|| {
            let dir = crate::app::config_dir().join("runtime");
            let _ = std::fs::create_dir_all(&dir);
            let target = dir.join("ffmpeg.exe");
            let stale = !target.is_file()
                || target.metadata().map(|m| m.len() as usize != BUNDLED_FFMPEG.len()).unwrap_or(true);
            if stale {
                let tmp = dir.join("ffmpeg.exe.tmp");
                if std::fs::write(&tmp, BUNDLED_FFMPEG).is_ok() {
                    // Windows：目標已存在時先刪再改名，等價於原子替換。
                    if target.is_file() { let _ = std::fs::remove_file(&target); }
                    if std::fs::rename(&tmp, &target).is_err() {
                        // 改名失敗（罕見）就退回直接寫目標，至少下次能因為長度不符重解。
                        let _ = std::fs::write(&target, BUNDLED_FFMPEG);
                    }
                }
            }
            target
        });
        if target.is_file() {
            return Some(target.clone());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(base) = exe.parent() {
            let candidates = [
                base.join("ffmpeg.exe"), base.join("bin").join("ffmpeg.exe"),
                base.join("ffmpeg").join("ffmpeg.exe"), base.join("ffmpeg"), base.join("bin").join("ffmpeg"),
                // 隨程式攜帶的 ffmpeg：放 assets/runtime 或上層 bin/ffmpeg 都認。
                base.join("assets").join("runtime").join("ffmpeg.exe"),
                base.join("assets").join("runtime").join("ffmpeg"),
                base.join("..").join("bin").join("ffmpeg.exe"),
                base.join("..").join("bin").join("ffmpeg"),
            ];
            for c in candidates { if c.is_file() { return Some(c); } }
        }
    }
    let path_env = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_env) {
        let mut names = vec!["ffmpeg".to_string()];
        #[cfg(windows)] names.push("ffmpeg.exe".to_string());
        for n in names {
            let p = dir.join(n);
            if p.is_file() { return Some(p); }
        }
    }
    None
}

fn parse_duration(line: &str) -> f64 {
    let Some(idx) = line.find("Duration:") else { return 0.0; };
    let body = line[idx + "Duration:".len()..].trim_start();
    let mut parts = body.split(|c: char| c == ':' || c == ',' || c == '.');
    let h: f64 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    let m: f64 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    let s: f64 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0.0);
    let frac = parts.next()
        .map(|s| (s.trim(), s.trim().len()))
        .and_then(|(s, d)| s.parse::<f64>().ok().map(|f| f / 10f64.powi(d as i32)))
        .unwrap_or(0.0);
    h * 3600.0 + m * 60.0 + s + frac
}

fn parse_resolution(line: &str) -> (u32, u32) {
    let Some(x) = line.find('x') else { return (0, 0); };
    let before: String = line[..x].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
    let after: String = line[x + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
    (before.parse().unwrap_or(0), after.parse().unwrap_or(0))
}

fn parse_codec(line: &str) -> String {
    let Some(idx) = line.find("Video:") else { return String::new(); };
    let body = line[idx + "Video:".len()..].trim_start();
    body.split(',').next().unwrap_or("")
        .split('(').next().unwrap_or("").trim().to_string()
}

/// 讀 ffmpeg 中繼：時長、解析度、編碼。
pub fn probe_video(ffmpeg: &Path, path: &Path) -> (f64, u32, u32, String) {
    let Ok(out) = Command::new(ffmpeg).arg("-hide_banner").arg("-i").arg(path).output() else {
        return (0.0, 0, 0, String::new());
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut duration = 0.0;
    let mut res = (0u32, 0u32);
    let mut codec = String::new();
    for line in stderr.lines() {
        if line.contains("Duration:") { duration = parse_duration(line); }
        if line.contains("Video:") { res = parse_resolution(line); codec = parse_codec(line); }
    }
    (duration, res.0, res.1, codec)
}

fn grab_frame_rgba(ffmpeg: &Path, path: &Path, sec: f64, size: u32) -> Option<image::RgbaImage> {
    let scale = size.max(64);
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-hide_banner").arg("-loglevel").arg("error");
    if sec > 0.0 { cmd.arg("-ss").arg(format!("{sec:.3}")); }
    cmd.arg("-i").arg(path)
        .arg("-vf").arg(format!("scale={scale}:-2"))
        .arg("-frames:v").arg("1")
        .arg("-f").arg("image2pipe")
        .arg("-vcodec").arg("png")
        .arg("-");
    let out = cmd.output().ok()?;
    if out.stdout.is_empty() { return None; }
    image::load_from_memory(&out.stdout).ok().map(|d| d.to_rgba8())
}

/// 時長 15%～85% 均勻抽候選幀；逐幀裁黑邊、剔黑屏，
/// 再以灰階指紋挑出代表不同分鏡的關鍵幀，回傳順序＝時間先後。
pub fn grab_frames(ffmpeg: &Path, path: &Path, duration: f64, size: u32) -> Vec<image::RgbaImage> {
    let mut cands = Vec::with_capacity(CANDIDATE_COUNT);
    let lo = 0.15;
    let span = if duration > 0.0 { (0.85 - lo) * duration } else { 0.0 };
    for i in 0..CANDIDATE_COUNT {
        // 時長探測失敗（部分 mkv／串流沒有 Duration 行）時不能全擠在 0 秒：
        // 24 個候選都抽到同一幀，pick_keyframes 去重後只剩 1 張，
        // 拼接圖就只有一格有畫面、懸停預覽也只剩一張。改用固定間隔秒數往後試，
        // ffmpeg 對超出時長的 -ss 會自然抽不到而跳過，留下能抽到的不同幀。
        let sec = if duration > 0.0 {
            lo * duration + span * (i as f64 / (CANDIDATE_COUNT - 1) as f64)
        } else {
            i as f64 * 1.0
        };
        let Some(raw) = grab_frame_rgba(ffmpeg, path, sec, size) else { continue; };
        let cropped = crop_black_bars(&raw);
        if is_black_frame(&cropped) { continue; }
        let sig = frame_signature(&cropped);
        cands.push((cropped, sig));
    }
    pick_keyframes(cands, KEYFRAME_MAX)
}

/// 圖片／文件兩模組共用的取縮圖入口：15%～85% 均勻取樣、按畫面差異挑一镜一帧，
/// 逐幀裁黑邊剔黑屏，按 cells 檔位（2／4／6／9）拼成對應網格後再裁整張外圈黑邊。
/// 全程 ffmpeg 抽幀，不碰 Windows 影片縮圖提供者。
/// 同時回傳全部已去黑邊剔黑屏的關鍵幀（最多 9 張），供懸停浮層逐幀預覽；
/// 懸停預覽固定显示全部，不受 cells 檔位影響（檔位只管縮圖拼圖）。
pub fn extract_thumb_with_frames(
    path: &Path, size: u32, cells: usize,
) -> Option<(egui::ColorImage, Vec<egui::ColorImage>)> {
    let ffmpeg = find_ffmpeg()?;
    let (duration, _, _, _) = probe_video(&ffmpeg, path);
    let cells = normalize_cells(cells);
    let (cols, rows) = grid_for_cells(cells);
    // 拼接格邊長：讓拼圖長邊約等於 size。
    let cell = (size / cols.max(rows)).max(64);
    // 關鍵幀抽幀尺寸與檔位無關：固定用 size（至少一定下限）抽，
    // 才不會「9 格時關鍵幀只有 size/3、2 格時有 size/2」——檔位只該管縮圖拼幾格，
    // 不該影響懸停預覽每一幀的清晰度。拼圖時 stitch_grid 內部會等比縮到 cell。
    let frame_px = size.max(256);
    let frames = grab_frames(&ffmpeg, path, duration, frame_px);
    if frames.is_empty() { return None; }
    let sheet = stitch_grid(&frames, cell, cell, cols, rows)?;
    // 關鍵幀在 grab_frames 內已逐幀裁黑邊、剔黑屏；這裡直接轉貼圖，
    // 不再塞進深灰格子，避免懸停時看到假黑邊。
    let keys = frames.iter().map(|f| crate::decode::to_egui(f)).collect();
    Some((crate::decode::to_egui(&sheet), keys))
}

/// 只要拼接圖的舊入口（保留給其它潛在呼叫點）；cells 由呼叫方給，預設 4。
pub fn extract_thumb(path: &Path, size: u32) -> Option<egui::ColorImage> {
    extract_thumb_with_frames(path, size, 4).map(|(sheet, _)| sheet)
}

/// 交系統預設播放器；失敗靜默，不偽裝成功。
pub fn open_video(path: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            ShellExecuteW(0, verb.as_ptr(), wide.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
        }
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(path).spawn();
        #[cfg(not(target_os = "macos"))]
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_frame_and_bar_crop() {
        let black = image::ImageBuffer::from_pixel(8, 8, image::Rgba::from([0, 0, 0, 255]));
        assert!(is_black_frame(&black));
        let mut bar = image::ImageBuffer::from_pixel(10, 10, image::Rgba::from([0, 0, 0, 255]));
        for y in 2..8 { for x in 0..10 { *bar.get_pixel_mut(x, y) = image::Rgba::from([180, 180, 180, 255]); } }
        assert_eq!(crop_black_bars(&bar).dimensions(), (10, 6));
    }

    #[test]
    fn crop_black_bars_tolerates_noisy_and_gray_bars() {
        // 深灰黑邊＋少許亮點（台標／壓縮噪點）在舊碼完全裁不到。
        let mut img = image::ImageBuffer::from_pixel(30, 10, image::Rgba::from([180, 180, 180, 255]));
        for y in 0..2 {
            for x in 0..30 { *img.get_pixel_mut(x, y) = image::Rgba::from([24, 24, 24, 255]); }
        }
        for y in 8..10 {
            for x in 0..30 { *img.get_pixel_mut(x, y) = image::Rgba::from([24, 24, 24, 255]); }
        }
        *img.get_pixel_mut(0, 0) = image::Rgba::from([200, 200, 200, 255]);
        *img.get_pixel_mut(29, 9) = image::Rgba::from([200, 200, 200, 255]);
        assert_eq!(crop_black_bars(&img).dimensions(), (30, 6));
    }

    #[test]
    fn crop_black_bars_keeps_whole_dark_scene() {
        // 整張都是暗場時不能把畫面裁掉，四分之一下限保底。
        let dark = image::ImageBuffer::from_pixel(32, 32, image::Rgba::from([20, 20, 20, 255]));
        assert_eq!(crop_black_bars(&dark).dimensions(), (32, 32));
    }

    #[test]
    fn stitch_size() {
        let f = image::ImageBuffer::from_pixel(20, 12, image::Rgba::from([120, 60, 60, 255]));
        let out = stitch_2x2(&[f.clone(), f], 20, 12).unwrap();
        assert_eq!(out.dimensions(), (44, 28));
        assert!(stitch_2x2(&[], 20, 12).is_none());
    }

    #[test]
    fn video_ext() {
        assert!(is_video_ext("MP4"));
        assert!(!is_video_ext("jpg"));
    }

    #[test]
    fn keyframes_skip_same_scene() {
        let a = image::ImageBuffer::from_pixel(32, 32, image::Rgba::from([60, 60, 60, 255]));
        let a2 = a.clone();
        let b = image::ImageBuffer::from_pixel(32, 32, image::Rgba::from([210, 210, 210, 255]));
        let cands = vec![
            (a.clone(), frame_signature(&a)),
            (a2.clone(), frame_signature(&a2)),
            (b.clone(), frame_signature(&b)),
        ];
        let picked = pick_keyframes(cands, 9);
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].get_pixel(0, 0)[0], 60);
        assert_eq!(picked[1].get_pixel(0, 0)[0], 210);
    }

    #[test]
    fn stitched_sheet_keeps_gap_but_drops_outer_black() {
        let frame = image::ImageBuffer::from_pixel(20, 12, image::Rgba::from([120, 60, 60, 255]));
        let out = stitch_2x2(&[frame], 20, 12).unwrap();
        // 淺灰格線不算黑邊，整張外框仍在。
        assert_eq!(out.dimensions(), (44, 28));
    }

    #[test]
    fn cell_modes_normalize_and_grid() {
        assert_eq!(normalize_cells(2), 2);
        assert_eq!(normalize_cells(6), 6);
        assert_eq!(normalize_cells(9), 9);
        assert_eq!(normalize_cells(0), 4);
        assert_eq!(normalize_cells(7), 4);
        assert_eq!(grid_for_cells(2), (2, 1));
        assert_eq!(grid_for_cells(4), (2, 2));
        assert_eq!(grid_for_cells(6), (3, 2));
        assert_eq!(grid_for_cells(9), (3, 3));
    }

    #[test]
    fn stitch_grid_matches_cell_count() {
        let frame = image::ImageBuffer::from_pixel(20, 20, image::Rgba::from([120, 60, 60, 255]));
        let six: Vec<_> = (0..6).map(|_| frame.clone()).collect();
        // 3 欄 2 列、每格 20×20、間距 4 → 3*20+2*4=68 寬，2*20+4=44 高。
        let out = stitch_grid(&six, 20, 20, 3, 2).unwrap();
        assert_eq!(out.dimensions(), (68, 44));
    }
}
