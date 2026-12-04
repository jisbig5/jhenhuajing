//! 色彩數學與色表匹配骨架。**本模塊不持有任何色表**：色表由各獨立模塊自帶
//! （`cncolor` 中式／`jpcolor` 日式／`commcolor` 商用／`wairo` 和色），彼此不得合池。
//!
//! 色彩空間與最近色搜尋照 Picrand `F1Panel.vue` 的 rgb2lab + CIEDE2000，以 Rust 重寫。
//! 色表資料源見 `assets/refs/picrand-color-db.json`。

use std::sync::OnceLock;

/// 一格色表：簡體名 / 英文名 / 繁體名 / sRGB。
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: &'static str,
    pub en: &'static str,
    pub tname: &'static str,
    pub rgb: [u8; 3],
}

/// 一筆匹配結果。
#[derive(Clone, Debug)]
pub struct Hit {
    /// 簡體名
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    /// 英文名（無則空字串）
    #[cfg_attr(not(test), allow(dead_code))]
    pub en: &'static str,
    /// 繁體名（顯示用）
    pub tname: &'static str,
    /// 命中色表的 RGB
    pub rgb: [u8; 3],
    /// 被查的來源色 RGB（照片主色）
    pub src: [u8; 3],
    /// CIEDE2000 色差
    pub de: f32,
    /// 是否來自商用色表（供呼叫端分辨，不代表同池）
    pub commercial: bool,
}

/// `#RRGGBB`。
pub fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn srgb_to_linear(v: f32) -> f32 {
    let c = v / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// sRGB -> CIELAB (D65)。係數與 Picrand `rgb2lab` 一致。
pub fn rgb_to_lab(rgb: [u8; 3]) -> [f32; 3] {
    let r = srgb_to_linear(rgb[0] as f32);
    let g = srgb_to_linear(rgb[1] as f32);
    let b = srgb_to_linear(rgb[2] as f32);
    let x = (r * 0.4124564 + g * 0.3575761 + b * 0.1804375) / 0.95047;
    let y = r * 0.2126729 + g * 0.7151522 + b * 0.0721750;
    let z = (r * 0.0193339 + g * 0.1191920 + b * 0.9503041) / 1.08883;
    let f = |t: f32| -> f32 { if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 } };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIEDE2000 色差（kL=kC=kH=1），照 Picrand `ciede2000` 重寫。
pub fn ciede2000(l1: [f32; 3], l2: [f32; 3]) -> f32 {
    let (l_1, a1, b1) = (l1[0], l1[1], l1[2]);
    let (l_2, a2, b2) = (l2[0], l2[1], l2[2]);
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let cb = (c1 + c2) * 0.5;
    let cb7 = cb.powi(7);
    let g = 0.5 * (1.0 - (cb7 / (cb7 + 25.0f32.powi(7))).sqrt());
    let a1p = a1 * (1.0 + g);
    let a2p = a2 * (1.0 + g);
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();
    let rad = |d: f32| d.to_radians();
    let h1p = (b1.atan2(a1p).to_degrees() + 360.0) % 360.0;
    let h2p = (b2.atan2(a2p).to_degrees() + 360.0) % 360.0;
    let dlp = l_2 - l_1;
    let dcp = c2p - c1p;
    let mut dhp = if c1p * c2p == 0.0 { 0.0 } else { h2p - h1p };
    if dhp > 180.0 { dhp -= 360.0; }
    if dhp < -180.0 { dhp += 360.0; }
    let dhp_ = 2.0 * (c1p * c2p).sqrt() * rad(dhp * 0.5).sin();
    let lb = (l_1 + l_2) * 0.5;
    let cbp = (c1p + c2p) * 0.5;
    let hsum2 = (h1p + h2p) * 0.5;
    let hb = if c1p * c2p == 0.0 { h1p + h2p }
        else if (h1p - h2p).abs() > 180.0 {
            if hsum2 < 180.0 { hsum2 + 180.0 } else { hsum2 - 180.0 }
        } else { hsum2 };
    let t = 1.0 - 0.17 * rad(hb - 30.0).cos() + 0.24 * rad(2.0 * hb).cos()
        + 0.32 * rad(3.0 * hb + 6.0).cos() - 0.2 * rad(4.0 * hb - 63.0).cos();
    let d50 = lb - 50.0;
    let sl = 1.0 + (0.015 * d50 * d50) / (20.0 + d50 * d50).sqrt();
    let sc = 1.0 + 0.045 * cbp;
    let sh = 1.0 + 0.015 * cbp * t;
    let cbp7 = cbp.powi(7);
    let rt = -2.0 * (cbp7 / (cbp7 + 25.0f32.powi(7))).sqrt()
        * rad(60.0 * (-((hb - 275.0) / 25.0).powi(2)).exp()).sin();
    let a = dlp / sl;
    let b = dcp / sc;
    let c = dhp_ / sh;
    (a * a + b * b + c * c + rt * b * c).max(0.0).sqrt()
}

/// 單一色表的最近鄰匹配（**只查這一張表，呼叫端不得自行把多表接起來**）。
///
/// `cache`：該表的 LAB 預算快取，每個色表模塊各自持有一個 `OnceLock`。
/// 獨占最近鄰：依照片主色順序認領，同一格不會重複出現。
pub fn match6(
    table: &'static [Entry],
    cache: &'static OnceLock<Vec<[f32; 3]>>,
    pal: &[[u8; 4]],
) -> Vec<Hit> {
    let labs = cache.get_or_init(|| table.iter().map(|c| rgb_to_lab(c.rgb)).collect());
    let mut used: Vec<usize> = Vec::new();
    let mut out: Vec<Hit> = Vec::new();
    for c in pal.iter().take(6) {
        let src = [c[0], c[1], c[2]];
        let lab = rgb_to_lab(src);
        let mut best: Option<(usize, f32)> = None;
        for (i, t) in labs.iter().enumerate() {
            if used.contains(&i) {
                continue;
            }
            let de = ciede2000(lab, *t);
            if best.map(|(_, bd)| de < bd).unwrap_or(true) {
                best = Some((i, de));
            }
        }
        if let Some((i, de)) = best {
            used.push(i);
            let e = table[i];
            out.push(Hit {
                name: e.name,
                en: e.en,
                tname: e.tname,
                rgb: e.rgb,
                src,
                de,
                commercial: false,
            });
        }
    }
    out
}
