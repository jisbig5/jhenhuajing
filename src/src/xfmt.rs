//! 設計稿格式的「拿得到預覽」能力：Photoshop（.psd／.psb）、Craft 家族（PhotoCraft `.pcraft`、
//! ArtCraft `.acraft`／`.acraftx`、DesignCraft、VectorCraft、FilmCraft、LightCraft）、
//! Affinity（`.afphoto`／`.afdesign`／`.afpub`）。
//!
//! 這幾種都不是一般圖片，瀏覽器不能直接 `image::open`，但每一個都有「本來就為了給別人看」
//! 的內嵌預覽：
//! - `.pcraft`／`.acraft` 這類是 ZIP 容器（見 PhotoCraft 的 `docs/development.md`：
//!   `thumb.png`、`composite/preview.png`、`composite/full.png`），直接從容器裡取；
//! - `.psd` 自己存了合併後的整張圖（8 位元 RGB／灰階、Raw 或 RLE 壓縮），另外還有
//!   資源區的 JPEG 縮圖；
//! - Affinity 檔案裡有一段內嵌的 PNG／JPEG 預覽。
//!
//! 取不到就回 `None`（格子顯示「無預覽」），絕不假裝成功。

use std::io::Read;
use std::path::Path;

use image::DynamicImage;

/// 設計稿格式（瀏覽清單要收、縮圖走這裡）
pub const DESIGN_EXTS: [&str; 12] = [
    "psd", "psb", "pcraft", "acraft", "acraftx", "dcraft", "vcraft", "fcraft", "lcraft",
    "afphoto", "afdesign", "afpub",
];

pub fn is_design_ext(ext: &str) -> bool {
    DESIGN_EXTS.contains(&ext.to_ascii_lowercase().as_str())
}

/// 拿一張預覽（優先原尺寸的合成圖，其次縮圖）
pub fn preview(path: &Path, ext: &str) -> Option<DynamicImage> {
    let ext = ext.to_ascii_lowercase();
    let data = std::fs::read(path).ok()?;
    match ext.as_str() {
        "pcraft" | "acraft" | "acraftx" | "dcraft" | "vcraft" | "fcraft" | "lcraft" => {
            zip_preview(&data).or_else(|| scan_embedded(&data))
        }
        "psd" | "psb" => {
            psd_composite(&data).or_else(|| scan_embedded(&data))
        }
        _ => scan_embedded(&data),
    }
}

// ---------------------------------------------------------------- ZIP 容器
/// 讀 ZIP 中央目錄，挑「最像完整畫面」的那一張
fn zip_preview(data: &[u8]) -> Option<DynamicImage> {
    let names = ["composite/full.png", "composite/preview.png", "thumb.png", "preview.png", "thumbnail.png"];
    for want in names {
        if let Some(img) = zip_entry(data, want).and_then(|b| image::load_from_memory(&b).ok()) {
            return Some(img);
        }
    }
    // 名字不在清單裡就挑最大的 PNG
    let mut best: Option<(usize, Vec<u8>)> = None;
    for (name, bytes) in zip_png_entries(data) {
        if !name.to_ascii_lowercase().ends_with(".png") { continue; }
        if best.as_ref().map(|(s, _)| bytes.len() > *s).unwrap_or(true) { best = Some((bytes.len(), bytes)); }
    }
    best.and_then(|(_, b)| image::load_from_memory(&b).ok())
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    if data.len() < 22 { return None; }
    let stop = data.len().saturating_sub(65558);
    let mut i = data.len() - 22;
    loop {
        if data[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] { return Some(i); }
        if i <= stop { return None; }
        i -= 1;
    }
}

fn u16le(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]))
}
fn u32le(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*d.get(o)?, *d.get(o + 1)?, *d.get(o + 2)?, *d.get(o + 3)?]))
}

/// 走一遍中央目錄，回傳 (檔名, 內容) —— 只回小於 32 MB 的項目，避免把整份文件塞進記憶體
fn zip_png_entries(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![];
    let Some(eocd) = find_eocd(data) else { return out };
    let count = u16le(data, eocd + 10).unwrap_or(0) as usize;
    let Some(cd_off) = u32le(data, eocd + 16).map(|v| v as usize) else { return out };
    let mut p = cd_off;
    for _ in 0..count.min(4096) {
        if u32le(data, p) != Some(0x0201_4b50) { break; }
        let method = u16le(data, p + 10).unwrap_or(0xFFFF);
        let csize = u32le(data, p + 20).unwrap_or(0) as usize;
        let usize_ = u32le(data, p + 24).unwrap_or(0) as usize;
        let nlen = u16le(data, p + 28).unwrap_or(0) as usize;
        let elen = u16le(data, p + 30).unwrap_or(0) as usize;
        let clen = u16le(data, p + 32).unwrap_or(0) as usize;
        let lho = u32le(data, p + 42).unwrap_or(0) as usize;
        let Some(name_bytes) = data.get(p + 46..p + 46 + nlen) else { break };
        let name = String::from_utf8_lossy(name_bytes).to_string();
        p = p + 46 + nlen + elen + clen;
        if csize > 32 * 1024 * 1024 || usize_ > 64 * 1024 * 1024 { continue; }
        let Some(bytes) = zip_entry_at(data, lho, method, csize) else { continue };
        out.push((name, bytes));
    }
    out
}

fn zip_entry(data: &[u8], want: &str) -> Option<Vec<u8>> {
    let eocd = find_eocd(data)?;
    let count = u16le(data, eocd + 10)? as usize;
    let cd_off = u32le(data, eocd + 16)? as usize;
    let mut p = cd_off;
    for _ in 0..count.min(4096) {
        if u32le(data, p) != Some(0x0201_4b50) { return None; }
        let method = u16le(data, p + 10)?;
        let csize = u32le(data, p + 20)? as usize;
        let nlen = u16le(data, p + 28)? as usize;
        let elen = u16le(data, p + 30)? as usize;
        let clen = u16le(data, p + 32)? as usize;
        let lho = u32le(data, p + 42)? as usize;
        let name = String::from_utf8_lossy(data.get(p + 46..p + 46 + nlen)?).to_string();
        if name.eq_ignore_ascii_case(want) {
            return zip_entry_at(data, lho, method, csize);
        }
        p = p + 46 + nlen + elen + clen;
    }
    None
}

fn zip_entry_at(data: &[u8], lho: usize, method: u16, csize: usize) -> Option<Vec<u8>> {
    if u32le(data, lho) != Some(0x0403_4b50) { return None; }
    let nlen = u16le(data, lho + 26)? as usize;
    let elen = u16le(data, lho + 28)? as usize;
    let start = lho + 30 + nlen + elen;
    let raw = data.get(start..start.checked_add(csize)?)?;
    match method {
        0 => Some(raw.to_vec()),
        8 => {
            // ZIP 用的是「裸 deflate」（RFC1951），不是 zlib 包頭那種；
            // 少數工具會多包一層，所以裸的失敗再試 zlib。
            let mut out = vec![];
            if flate2::read::DeflateDecoder::new(raw).read_to_end(&mut out).is_ok() && !out.is_empty() {
                return Some(out);
            }
            out.clear();
            flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out).ok()?;
            Some(out)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- PSD 合成圖
/// Photoshop 檔頭：`8BPS`、版本、尺寸、位深、色彩模式
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PsdHead {
    pub version: u16,
    pub channels: u16,
    pub height: u32,
    pub width: u32,
    pub depth: u16,
    pub mode: u16,
}

pub fn psd_header(d: &[u8]) -> Option<PsdHead> {
    if d.get(0..4)? != b"8BPS" { return None; }
    let version = u16le(d, 4)?;
    let channels = u16le(d, 12)?;
    let height = u32le(d, 14)?;
    let width = u32le(d, 18)?;
    let depth = u16le(d, 22)?;
    let mode = u16le(d, 24)?;
    if version != 1 && version != 2 { return None; }
    if width == 0 || height == 0 || channels == 0 { return None; }
    if width as u64 * height as u64 > 100_000_000 { return None; }
    Some(PsdHead { version, channels, height, width, depth, mode })
}

/// 讀合併後的整張圖（只認 8 位元的 RGB／灰階；其他位深／模式交給內嵌預覽）
pub fn psd_composite(data: &[u8]) -> Option<DynamicImage> {
    let h = psd_header(data)?;
    if h.depth != 8 { return None; }
    // 與一般圖片同一條線：超過 24MP 整張解碼會一次吃數百 MB，改用檔內預覽
    if h.width as u64 * h.height as u64 > crate::limits::DECODE_MAX_PX { return None; }
    if h.mode != 3 && h.mode != 1 { return None; }
    let mut p = 26usize;
    // 色彩模式資料
    let cm = u32le(data, p)? as usize;
    p += 4 + cm;
    // 影像資源
    let res = u32le(data, p)? as usize;
    p += 4 + res;
    // 圖層與遮罩：PSD 是 4 bytes，PSB 是 8 bytes
    let layer_len = if h.version == 2 {
        let v = u64::from_le_bytes([
            *data.get(p)?, *data.get(p + 1)?, *data.get(p + 2)?, *data.get(p + 3)?,
            *data.get(p + 4)?, *data.get(p + 5)?, *data.get(p + 6)?, *data.get(p + 7)?,
        ]);
        p += 8;
        v as usize
    } else {
        let v = u32le(data, p)? as usize;
        p += 4;
        v
    };
    p = p.checked_add(layer_len)?;
    let comp = u16le(data, p)?;
    p += 2;

    let w = h.width as usize;
    let ht = h.height as usize;
    let planes = h.channels as usize;
    let npx = w.checked_mul(ht)?;
    let mut plane: Vec<Vec<u8>> = Vec::with_capacity(planes);
    match comp {
        0 => {
            // Raw：一個通道一整面
            for c in 0..planes {
                let s = p.checked_add(c * npx)?;
                let sl = data.get(s..s + npx)?;
                plane.push(sl.to_vec());
            }
        }
        1 => {
            // RLE：先是一組「每一列的位元組數」，再是各列的 RLE 資料
            let rows_total = planes * ht;
            let mut counts = Vec::with_capacity(rows_total);
            let mut q = p;
            for _ in 0..rows_total {
                counts.push(u16le(data, q)? as usize);
                q += 2;
            }
            let mut cur = q;
            for c in 0..planes {
                let mut buf = Vec::with_capacity(npx);
                for row in 0..ht {
                    let len = *counts.get(c * ht + row)? as usize;
                    let packed = data.get(cur..cur.checked_add(len)?)?;
                    cur += len;
                    let mut x = 0usize;
                    let mut i = 0usize;
                    while i < packed.len() && x < w {
                        let n = packed[i] as i8;
                        i += 1;
                        if n >= 0 {
                            let run = (n as usize) + 1;
                            let take = run.min(w - x).min(packed.len().saturating_sub(i));
                            buf.extend_from_slice(&packed[i..i + take]);
                            i += run;
                            x += run;
                        } else if n != -128 {
                            let run = (1 - n as isize) as usize;
                            let v = *packed.get(i)?;
                            i += 1;
                            buf.extend(std::iter::repeat(v).take(run));
                            x += run;
                        }
                    }
                    // 補齊短掉的列，避免整張圖錯位
                    while buf.len() < (row + 1) * w { buf.push(0); }
                }
                plane.push(buf);
            }
        }
        _ => return None,
    }

    let mut img = image::RgbaImage::new(h.width, h.height);
    for y in 0..ht {
        for x in 0..w {
            let idx = y * w + x;
            let r = *plane.first()?.get(idx)?;
            let (r, g, b) = if h.mode == 1 {
                (r, r, r)
            } else {
                (r, *plane.get(1)?.get(idx)?, *plane.get(2)?.get(idx)?)
            };
            let a = if h.mode == 3 && planes >= 4 { *plane.get(3)?.get(idx).unwrap_or(&255) } else { 255 };
            img.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, a]));
        }
    }
    Some(DynamicImage::ImageRgba8(img))
}

// ---------------------------------------------------------------- 內嵌串流
/// 在檔案裡找內嵌的 PNG／JPEG，挑面積最大的那張（Affinity 與各種自家容器都吃這一招）
pub fn scan_embedded(data: &[u8]) -> Option<DynamicImage> {
    let mut best: Option<((u64, u64), DynamicImage)> = None;
    let mut consider = |img: DynamicImage| {
        let dims = (img.width() as u64, img.height() as u64);
        if best.as_ref().map(|(d, _)| dims.0 * dims.1 > d.0 * d.1).unwrap_or(true) {
            best = Some((dims, img));
        }
    };
    let sigs: [(&[u8], bool); 2] = [(&b"\x89PNG\r\n\x1a\n"[..], true), (&b"\xff\xd8\xff"[..], false)];
    for (sig, is_png) in sigs {
        let mut from = 0usize;
        while let Some(i) = find_sub(data, sig, from) {
            from = i + 1;
            if is_png {
                if let Ok(img) = image::load_from_memory(data.get(i..).unwrap_or(&[])) { consider(img); }
            } else {
                // JPEG 從 SOI 一路解到 EOI
                let tail = data.get(i..).unwrap_or(&[]);
                if let Some(end) = crate::decode::jpeg_end_pub(tail, 0) {
                    if let Ok(img) = image::load_from_memory_with_format(&tail[..end], image::ImageFormat::Jpeg) {
                        consider(img);
                    }
                }
            }
            if from > data.len() { break; }
        }
    }
    best.map(|(_, img)| img)
}

fn find_sub(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    let last = hay.len() - needle.len();
    let mut i = from.min(last);
    while i <= last {
        if &hay[i..i + needle.len()] == needle { return Some(i); }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("jhenhuajing-xfmt-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// 造一張最小的 PSD：8 位元 RGB、Raw（未壓縮）、2×2
    fn psd_raw_2x2() -> Vec<u8> {
        let mut d: Vec<u8> = vec![];
        d.extend_from_slice(b"8BPS");
        d.extend_from_slice(&1u16.to_le_bytes());          // version
        d.extend_from_slice(&[0u8; 6]);                    // reserved
        d.extend_from_slice(&3u16.to_le_bytes());          // channels
        d.extend_from_slice(&2u32.to_le_bytes());          // height
        d.extend_from_slice(&2u32.to_le_bytes());          // width
        d.extend_from_slice(&8u16.to_le_bytes());          // depth
        d.extend_from_slice(&3u16.to_le_bytes());          // mode = RGB
        d.extend_from_slice(&0u32.to_le_bytes());          // color mode data
        d.extend_from_slice(&0u32.to_le_bytes());          // image resources
        d.extend_from_slice(&0u32.to_le_bytes());          // layer & mask
        d.extend_from_slice(&0u16.to_le_bytes());          // compression = raw
        d.extend_from_slice(&[255, 0, 128, 64]);           // R
        d.extend_from_slice(&[0, 255, 0, 128]);            // G
        d.extend_from_slice(&[0, 0, 255, 255]);            // B
        d
    }

    /// 造一個只有 stored 項目的 ZIP（縮圖用 PNG）
    fn zip_stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out: Vec<u8> = vec![];
        let mut central: Vec<u8> = vec![];
        for (name, body) in entries {
            let lho = out.len() as u32;
            out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
            out.extend_from_slice(&0u16.to_le_bytes());       // version
            out.extend_from_slice(&0u16.to_le_bytes());       // flags
            out.extend_from_slice(&0u16.to_le_bytes());       // method: stored
            out.extend_from_slice(&0u16.to_le_bytes());       // time
            out.extend_from_slice(&0u16.to_le_bytes());       // date
            out.extend_from_slice(&0u32.to_le_bytes());       // crc (不看)
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(body);

            central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&(body.len() as u32).to_le_bytes());
            central.extend_from_slice(&(body.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&lho.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_off = (out.len()) as u32;
        let cd_len = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn psd_composite_reads_raw_rgb() {
        let img = psd_composite(&psd_raw_2x2()).expect("PSD 合成圖要讀得出來");
        assert_eq!((img.width(), img.height()), (2, 2));
        let px = img.to_rgba8();
        assert_eq!(px.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(px.get_pixel(1, 0).0, [0, 255, 0, 255], "第二個像素是純綠");
        assert_eq!(px.get_pixel(0, 1).0, [128, 0, 255, 255]);
    }

    #[test]
    fn psd_non_photoshop_is_rejected() {
        assert!(psd_header(b"not a psd").is_none());
        let mut d = psd_raw_2x2();
        d[0] = b'X';
        assert!(psd_composite(&d).is_none());
    }

    #[test]
    fn craft_zip_preview_is_taken_from_thumb() {
        let dir = tmp("zip");
        let png = {
            let mut b = std::io::Cursor::new(Vec::new());
            let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([12, 34, 56, 255]));
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut b, image::ImageFormat::Png).unwrap();
            b.into_inner()
        };
        let zip = zip_stored(&[("manifest.json", b"{}"), ("thumb.png", &png)]);
        let path = dir.join("a.pcraft");
        std::fs::write(&path, &zip).unwrap();
        let img = preview(&path, "pcraft").expect("要從 ZIP 拿出 thumb.png");
        assert_eq!((img.width(), img.height()), (4, 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn affinity_embedded_png_is_found() {
        let dir = tmp("af");
        let png = {
            let mut b = std::io::Cursor::new(Vec::new());
            let img = image::RgbaImage::from_pixel(7, 5, image::Rgba([200, 100, 50, 255]));
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut b, image::ImageFormat::Png).unwrap();
            b.into_inner()
        };
        // 假裝是 Affinity：前面塞一段二進位雜訊，中間放預覽
        let mut data = vec![0u8; 128];
        data.extend_from_slice(&png);
        let path = dir.join("b.afphoto");
        std::fs::write(&path, &data).unwrap();
        let img = preview(&path, "afphoto").expect("要找到內嵌 PNG");
        assert_eq!((img.width(), img.height()), (7, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn design_exts_are_recognised() {
        for e in ["PSD", "psb", "pcraft", "acraft", "afphoto", "afdesign", "afpub"] {
            assert!(is_design_ext(e), "{} 要認得", e);
        }
        assert!(!is_design_ext("jpg"));
    }
}

