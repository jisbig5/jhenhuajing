use crate::model::is_raw_ext;
use image::{DynamicImage, ImageFormat};
use std::path::Path;

pub fn jpeg_end_pub(data: &[u8], start: usize) -> Option<usize> { jpeg_end(data, start) }

fn jpeg_end(data: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 2;
    loop {
        if i + 4 > data.len() { return None; }
        if data[i] != 0xFF { i += 1; continue; }
        let m = data[i + 1];
        if m == 0xD9 { return Some(i + 2); }
        if m == 0xDA {
            // scan entropy data
            let mut j = i + 2;
            while j + 1 < data.len() {
                if data[j] == 0xFF && data[j + 1] == 0xD9 { return Some(j + 2); }
                if data[j] == 0xFF && data[j + 1] != 0x00 && !(0xD0..=0xD7).contains(&data[j + 1]) {
                    // another marker inside scan (shouldn't happen) 
                }
                j += 1;
            }
            return None;
        }
        if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) { i += 2; continue; }
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        i += 2 + len;
    }
}

pub fn embedded_jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let mut best: Option<(usize, usize)> = None;
    let mut i = 0usize;
    while i + 3 < data.len() {
        if data[i] == 0xFF && data[i + 1] == 0xD8 && data[i + 2] == 0xFF {
            if let Some(end) = jpeg_end(data, i) {
                if end > i + 1000 && best.map(|(s, e)| e - s < end - i).unwrap_or(true) {
                    best = Some((i, end));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    best.map(|(s, e)| data[s..e].to_vec())
}

/// 只讀檔頭拿像素尺寸（不解碼整張圖）
fn image_dims(path: &Path) -> Option<(u32, u32)> {
    let r = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    r.into_dimensions().ok()
}

/// JPEG XL：jxl-oxide 解到 DynamicImage。`.jxl` 不走 image crate 的格式猜測，
/// 直接交給 JxlDecoder（容器／裸 codestream 都吃）。
fn decode_jxl(path: &Path) -> Option<DynamicImage> {

    let f = std::fs::File::open(path).ok()?;
    let decoder = jxl_oxide::integration::JxlDecoder::new(f).ok()?;
    DynamicImage::from_decoder(decoder).ok()
}

/// 只讀 JXL 檔頭拿寬高（不解碼像素），供 24MP 閘預先攔截。
fn jxl_dims(path: &Path) -> Option<(u32, u32)> {
    let f = std::fs::File::open(path).ok()?;
    let img = jxl_oxide::JxlImage::builder().read(f).ok()?;
    let sz = &img.image_header().size;
    Some((sz.width, sz.height))
}

pub fn decode_path(path: &Path, ext: &str) -> Option<DynamicImage> {
    // 設計稿格式（PSD／PSB、Craft 家族的 .pcraft/.acraft、Affinity）不是一般圖片，
    // 走 xfmt：PSD 讀合併後的整張圖，ZIP 容器取內嵌預覽，其餘撿內嵌 PNG／JPEG
    if crate::xfmt::is_design_ext(ext) {
        return crate::xfmt::preview(path, ext);
    }
    // .jxl 沒有「內嵌 JPEG 預覽」可撿；先只解析檔頭過 24MP 閘，超限直接拒，不整張解。
    if ext.eq_ignore_ascii_case("jxl") {
        if let Some((w, h)) = jxl_dims(path) {
            if (w as u64) * (h as u64) > crate::limits::DECODE_MAX_PX {
                eprintln!("[decode] 圖片超過 24MP 上限（{w}×{h}），略過整張解碼：{}", path.display());
                return None;
            }
        }
        if let Some(img) = decode_jxl(path) { return Some(img); }
        // 退路：掛鉤註冊過的話 image::open 也能解
        if let Ok(img) = image::open(path) { return Some(img); }
        return None;
    }
    let is_raw = is_raw_ext(ext);
    if !is_raw {
        // 超大圖（掃描稿、全景、大 TIFF）整張解碼會一次吃數百 MB，
        // 三條解碼執行緒同時碰到就直接被系統砍掉（＝閃退）。
        // 超過 24MP 只取內嵌預覽（相機／掃描軟體都會塞一張 JPEG 進去）。
        if let Some((w, h)) = image_dims(path) {
            if (w as u64) * (h as u64) > crate::limits::DECODE_MAX_PX {
                eprintln!("[decode] 圖片超過 24MP 上限（{w}×{h}），只取內嵌預覽：{}", path.display());
                let too_big = std::fs::metadata(path)
                    .map(|m| m.len() > crate::limits::FALLBACK_THUMB_MAX_BYTES)
                    .unwrap_or(false);
                if !too_big {
                    if let Ok(data) = std::fs::read(path) {
                        if let Some(j) = embedded_jpeg(&data) {
                            if let Ok(img) = image::load_from_memory_with_format(&j, ImageFormat::Jpeg) {
                                return Some(img);
                            }
                        }
                    }
                }
                return None;
            }
        }
    }
    if is_raw {
        let data = std::fs::read(path).ok()?;
        let j = embedded_jpeg(&data)?;
        return image::load_from_memory_with_format(&j, ImageFormat::Jpeg).ok();
    }
    if let Ok(img) = image::open(path) { return Some(img); }
    // TIFF 等失敗時嘗試內嵌預覽
    let data = std::fs::read(path).ok()?;
    let j = embedded_jpeg(&data)?;
    image::load_from_memory_with_format(&j, ImageFormat::Jpeg).ok()
}

/// JPEG 的「解碼時就縮小」：照 ImageGlass（PhotoEngine）與 libjpeg-turbo 的做法，
/// 不是先解全尺寸再縮，而是在 DCT 階段就只算 1/2、1/4、1/8 的係數（jpeg-decoder 的 `scale()`）。
/// 6000×4000 的 JPEG 只要 1/4 就剩 1500×1000，像素少 16 倍、時間少一個數量級。
/// 回傳的是「最接近要求尺寸但不小於它」的那一級，呼叫端再補一趟重採樣到精確尺寸。
fn decode_jpeg_scaled(path: &Path, want_w: u32, want_h: u32) -> Option<DynamicImage> {
    use jpeg_decoder::PixelFormat;
    let f = std::fs::File::open(path).ok()?;
    let mut d = jpeg_decoder::Decoder::new(std::io::BufReader::new(f));
    let _ = d.scale(want_w.clamp(1, 65535) as u16, want_h.clamp(1, 65535) as u16);
    let px = d.decode().ok()?;
    let info = d.info()?;
    let (w, h) = (info.width as u32, info.height as u32);
    match info.pixel_format {
        PixelFormat::RGB24 => image::RgbImage::from_raw(w, h, px).map(DynamicImage::ImageRgb8),
        PixelFormat::L8 => image::GrayImage::from_raw(w, h, px).map(DynamicImage::ImageLuma8),
        PixelFormat::L16 => {
            let bytes: Vec<u8> = px.chunks_exact(2).map(|c| c[1]).collect();
            image::GrayImage::from_raw(w, h, bytes).map(DynamicImage::ImageLuma8)
        }
        PixelFormat::CMYK32 => {
            let mut out = Vec::with_capacity((w * h * 3) as usize);
            for c in px.chunks_exact(4) {
                let (k, cc, m, y) = (c[3] as f32, c[0] as f32, c[1] as f32, c[2] as f32);
                let r = 255.0 - ((cc + k) - cc * k / 255.0);
                let g = 255.0 - ((m + k) - m * k / 255.0);
                let b = 255.0 - ((y + k) - y * k / 255.0);
                out.push(r.clamp(0.0, 255.0) as u8);
                out.push(g.clamp(0.0, 255.0) as u8);
                out.push(b.clamp(0.0, 255.0) as u8);
            }
            image::RgbImage::from_raw(w, h, out).map(DynamicImage::ImageRgb8)
        }
    }
}

/// 是不是可以直接走「DCT 縮放」的 JPEG；RAW 檔要先抽內嵌預覽，不走這條。
fn jpeg_fast_path(path: &Path, ext: &str) -> bool {
    let e = ext.to_ascii_lowercase();
    (e == "jpg" || e == "jpeg" || e == "jpe" || e == "jfif") && !is_raw_ext(ext) && path.exists()
}

pub fn apply_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        3 => img.rotate180(),
        6 => img.rotate90(),
        8 => img.rotate270(),
        _ => img,
    }
}

pub fn thumbnail(path: &Path, ext: &str, max: u32, orientation: u32) -> Option<image::RgbaImage> {
    // 先試「解碼時就縮小」：縮圖只需要 max 級別，沒必要先吃一張 24MP 的全圖
    let img = if jpeg_fast_path(path, ext) {
        decode_jpeg_scaled(path, max.saturating_mul(2).max(256), max.saturating_mul(2).max(256))
            .map(|i| apply_orientation(i, orientation))
            .or_else(|| decode_path(path, ext).map(|i| apply_orientation(i, orientation)))
    } else {
        decode_path(path, ext).map(|i| apply_orientation(i, orientation))
    }?;
    let (w, h) = (img.width(), img.height());
    // 縮圖品質：先降到兩倍尺寸（CatmullRom）再 Lanczos3 降到目標尺寸。
    // 一次 box 抽樣縮小在 6000px→200px 這種比例下會糊掉細節／出現階梯，
    // Picrand 用 canvas 的高品質平滑，這裡用同等級的兩段式重採樣對齊。
    if max == 0 || (w <= max && h <= max) {
        return Some(img.to_rgba8());
    }
    let keep = (max as f32 / (w.max(h) as f32)).min(1.0);
    let tw = ((w as f32 * keep).round() as u32).max(1);
    let th = ((h as f32 * keep).round() as u32).max(1);
    // 兩段式只在「一次縮太多」時才需要：解碼階段若已經縮到 3 倍以內，直接一趟 Lanczos 就好，
    // 少一次 750→300 的整張重採樣（縮圖牆大量解碼時這一趟省得很明顯）。
    let long = w.max(h) as f32;
    if long <= (max as f32) * 3.0 {
        return Some(image::imageops::resize(&img.to_rgba8(), tw, th, image::imageops::FilterType::Lanczos3));
    }
    let mid_w = (tw.saturating_mul(2)).max(1);
    let mid_h = (th.saturating_mul(2)).max(1);
    let mid = image::imageops::resize(&img, mid_w, mid_h, image::imageops::FilterType::CatmullRom);
    let t = image::imageops::resize(&mid, tw, th, image::imageops::FilterType::Lanczos3);
    Some(t)
}

pub fn to_egui(img: &image::RgbaImage) -> egui::ColorImage {
    let (w, h) = img.dimensions();
    let pixels: Vec<egui::Color32> = img.pixels().map(|p| egui::Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
    egui::ColorImage { size: [w as usize, h as usize], pixels }
}


/// 瀏覽視窗用的大圖。照 Shutter（ExifPro）的 `ImageDecoder::CalcReductionFactor`：
/// 解碼前先算「原圖 / 目標」的倍率，目標比原圖小很多時不做昂貴的兩段 Lanczos，
/// 直接用一趟重採樣把像素砍到目標尺寸附近——這一步是翻葉速度差最多的關鍵。
/// 倍率 ≥ 2 用 box（thumbnail，最快，等同 Shutter 的 reduction factor 2）；2 倍以內才用 Lanczos。
pub fn viewer_image(path: &Path, ext: &str, max: u32, orientation: u32) -> Option<DynamicImage> {
    if max > 0 && jpeg_fast_path(path, ext) {
        if let Some(i) = decode_jpeg_scaled(path, max, max) {
            let img = apply_orientation(i, orientation);
            let (w, h) = (img.width(), img.height());
            let long = w.max(h) as f32;
            // 只解這一趟就結束：DCT 階段已經砍到附近尺寸，真的差太多（>1.45 倍）才補一趟 box。
            // 照 ImageGlass 的 ImageBox 做法——解出來的東西要嘛直接貼、要嘛一次縮到底，
            // 絕不「解全圖 → 縮 → 再縮」（那是慢 2.7 倍的來源，實測 6000×4000：415ms vs 80ms）。
            if long <= max as f32 * 1.45 { return Some(img); }
            let keep = (max as f32 / long).min(1.0);
            let tw = ((w as f32 * keep).round() as u32).max(1);
            let th = ((h as f32 * keep).round() as u32).max(1);
            return Some(DynamicImage::ImageRgba8(image::imageops::thumbnail(&img.to_rgba8(), tw, th)));
        }
    }
    let img = decode_path(path, ext)?;
    let img = apply_orientation(img, orientation);
    let (w, h) = (img.width(), img.height());
    if max == 0 || (w <= max && h <= max) { return Some(img); }
    let long = w.max(h) as f32;
    let ratio = long / max as f32;
    let keep = (max as f32 / long).min(1.0);
    let tw = ((w as f32 * keep).round() as u32).max(1);
    let th = ((h as f32 * keep).round() as u32).max(1);
    if ratio >= 2.0 {
        return Some(DynamicImage::ImageRgba8(image::imageops::thumbnail(&img.to_rgba8(), tw, th)));
    }
    let small = image::imageops::resize(&img.to_rgba8(), tw, th, image::imageops::FilterType::Lanczos3);
    Some(DynamicImage::ImageRgba8(small))
}





#[cfg(test)]
mod bench {
    use super::*;
    use std::time::Instant;

    /// 手動跑的實測：`JHENHUAJING_BENCH=/path/to.jpg cargo test --release -- --ignored --nocapture big_jpeg`
    /// 比較「整張解碼後再縮」與「DCT 階段就縮（ImageGlass/Photonic 做法）」的耗時。
    #[test]
    #[ignore]
    fn big_jpeg() {
        let Some(path) = crate::debugflags::var(crate::debugflags::Flag::Bench) else { return };
        let p = std::path::PathBuf::from(&path);
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("jpg").to_string();
        let t0 = Instant::now();
        let full = decode_path(&p, &ext);
        println!("FULL  decode: {:?} size={:?}", t0.elapsed(), full.as_ref().map(|i| (i.width(), i.height())));
        for max in [2600u32, 2400, 1200] {
            let t = Instant::now();
            let v = viewer_image(&p, &ext, max, 1);
            println!("viewer_image(max={}) : {:?} -> {:?}", max, t.elapsed(), v.as_ref().map(|i| (i.width(), i.height())));
        }
        // A：整張解（image → zune-jpeg）再 box 縮到 2600
        let t = Instant::now();
        if let Some(img) = decode_path(&p, &ext) {
            let (w, h) = (img.width(), img.height());
            let long = w.max(h) as f32;
            let keep = (2600.0f32 / long).min(1.0);
            let tw = ((w as f32 * keep).round() as u32).max(1);
            let th2 = ((h as f32 * keep).round() as u32).max(1);
            let _ = image::imageops::thumbnail(&img.to_rgba8(), tw, th2);
            println!("A full+box(2600): {:?}", t.elapsed());
        }
        // B：jpeg-decoder 的 scale 解一半，再 box 縮到 2600
        let t = Instant::now();
        if let Some(img) = decode_jpeg_scaled(&p, 2600, 2600) {
            let (w, h) = (img.width(), img.height());
            let long = w.max(h) as f32;
            let keep = (2600.0f32 / long).min(1.0);
            let tw = ((w as f32 * keep).round() as u32).max(1);
            let th2 = ((h as f32 * keep).round() as u32).max(1);
            let _ = image::imageops::thumbnail(&img.to_rgba8(), tw, th2);
            println!("B scaled(1/2)+box(2600): {:?}", t.elapsed());
        }
        // C：jpeg-decoder scale 解完直接用（不再補一趟）
        let t = Instant::now();
        if let Some(img) = decode_jpeg_scaled(&p, 2600, 2600) {
            println!("C scaled only: {:?} {:?}", t.elapsed(), (img.width(), img.height()));
        }
        let t = Instant::now();
        let th = thumbnail(&p, &ext, 150, 1);
        println!("thumbnail(150): {:?} -> {:?}", t.elapsed(), th.map(|i| i.dimensions()));
    }
}

