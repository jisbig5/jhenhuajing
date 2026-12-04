// ═══════════════════════════════════════════════════════════════════
// 選片（culling）：借鏡 Cullumi 的技術指標 + 相似連拍分組 + 建議三態
//   1. 每張照片算清晰度（Laplacian 變異數）、曝光、對比、細節熵、解析度
//   2. dHash 找出「完全重複」與「相似連拍」，同組只推薦分數最高那張
//   3. 三態建議：0=建議保留、1=可考慮、2=建議移除（只寫入標記，不動檔案）
// ═══════════════════════════════════════════════════════════════════
use std::path::{Path, PathBuf};
use crate::limits::CULL_PAIR_MAX;

/// 建議三態（跟 Cullumi 的 keep / review / remove 對齊）
pub const KEEP: u8 = 0;
pub const REVIEW: u8 = 1;
pub const REMOVE: u8 = 2;

#[derive(Clone, Debug, Default)]
pub struct Shot {
    pub path: PathBuf,
    pub w: u32,
    pub h: u32,
    pub bytes: u64,
    pub mtime: i64,
    pub dh: u64,
    pub score: f32,
    pub verdict: u8,
    pub reason: String,
    /// 相似組編號；0 = 不屬於任何相似組
    pub group: usize,
    /// 這組裡的分數冠軍（建議保留那張）
    pub best: bool,
    /// 位元組完全相同（完全重複）
    pub exact: bool,
}

fn luma_of(img: &image::RgbaImage) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = Vec::with_capacity(w * h);
    for px in img.pixels() {
        let r = px[0] as f32;
        let g = px[1] as f32;
        let b = px[2] as f32;
        out.push(0.2126 * r + 0.7152 * g + 0.0722 * b);
    }
    out
}

/// Laplacian 3x3 卷積後的變異數；數值越低越「軟」
fn laplacian_var(g: &[f32], w: usize, h: usize) -> f32 {
    if w < 3 || h < 3 {
        return 0.0;
    }
    let mut vals: Vec<f32> = Vec::with_capacity((w - 2) * (h - 2));
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let v = -4.0 * g[i] + g[i - 1] + g[i + 1] + g[i - w] + g[i + w];
            vals.push(v);
        }
    }
    if vals.is_empty() {
        return 0.0;
    }
    let mean = vals.iter().sum::<f32>() / vals.len() as f32;
    vals.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / vals.len() as f32
}

fn entropy_of(g: &[f32]) -> f32 {
    if g.is_empty() {
        return 0.0;
    }
    let mut hist = [0f32; 256];
    for v in g {
        let bin = v.clamp(0.0, 255.0) as usize;
        hist[bin] += 1.0;
    }
    let n = g.len() as f32;
    let mut ent = 0.0f32;
    for c in hist {
        if c > 0.0 {
            let p = c / n;
            ent -= p * p.log2();
        }
    }
    ent
}

/// 9×8 的左右差分雜湊（與 decode::dhash 同構，但直接吃已解好的縮圖，省一次解碼）
fn dhash_of(img: &image::RgbaImage) -> u64 {
    let small = image::imageops::resize(
        &image::imageops::resize(img, 9, 8, image::imageops::FilterType::Triangle),
        9,
        8,
        image::imageops::FilterType::Triangle,
    );
    if small.dimensions() != (9, 8) {
        return 0;
    }
    let mut hash = 0u64;
    let mut bit = 0;
    for y in 0..8 {
        for x in 0..8 {
            let a = small.get_pixel(x, y)[0] as i16;
            let b = small.get_pixel(x + 1, y)[0] as i16;
            if a > b {
                hash |= 1 << bit;
            }
            bit += 1;
        }
    }
    hash
}

/// 單張分析。門檻採 Cullumi「平衡模式」的絕對值，換算到 512px 縮圖尺度。
pub fn analyze(path: &Path, ext: &str) -> Option<Shot> {
    let (fw, fh) = image::image_dimensions(path).ok()?;
    let thumb = crate::decode::thumbnail(path, ext, 512, 1)?;
    let g = luma_of(&thumb);
    let (tw, th) = (thumb.width() as usize, thumb.height() as usize);
    let lum = g.iter().sum::<f32>() / g.len().max(1) as f32;
    let contrast = {
        let mean = lum;
        (g.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / g.len().max(1) as f32).sqrt()
    };
    let dark = g.iter().filter(|v| **v <= 8.0).count() as f32 / g.len().max(1) as f32;
    let bright = g.iter().filter(|v| **v >= 247.0).count() as f32 / g.len().max(1) as f32;
    let sharp = laplacian_var(&g, tw, th);
    let entropy = entropy_of(&g);
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    // 門檻直接吃 512px 縮圖上的 Laplacian 變異數（跟 Cullumi 同一把尺），
    // 不再按原圖長邊折算——折了會把 6000px 照片的門檻放大成 3 萬，全部誤判成失焦。
    let blur_review = 260.0;
    let blur_remove = 120.0;

    let mut remove: Vec<&str> = vec![];
    let mut review: Vec<&str> = vec![];
    if sharp < blur_remove {
        remove.push("嚴重失焦");
    } else if sharp < blur_review {
        review.push("畫面偏軟");
    }
    let dark_severe = lum < 22.0 && dark > 0.72;
    if dark_severe {
        remove.push("嚴重欠曝");
    } else if lum < 38.0 && dark > 0.55 {
        review.push("畫面偏暗");
    }
    if bright > 0.42 {
        remove.push("高光嚴重溢出");
    } else if bright > 0.18 {
        review.push("高光溢出");
    }
    if contrast < 18.0 {
        remove.push("對比度極低");
    } else if contrast < 28.0 {
        review.push("對比度偏低");
    }
    if entropy < 3.8 {
        remove.push("細節極少");
    } else if entropy < 4.8 {
        review.push("細節偏少");
    }
    let mp = (fw as f32 * fh as f32) / 1_000_000.0;
    if mp < 0.1 {
        remove.push("解析度過低");
    } else if mp < 0.5 {
        review.push("解析度偏低");
    }
    let kb = bytes as f32 / 1024.0;
    if kb < 1.0 {
        remove.push("檔案異常小");
    } else if kb < 20.0 {
        review.push("檔案較小");
    }

    // 綜合分數：清晰度 0.45、曝光 0.25、對比 0.12、細節 0.10、解析度 0.08
    let s_sharp = (sharp / blur_review.max(1.0)).min(1.0);
    let s_expo = ((1.0 - (lum - 140.0).abs() / 140.0).max(0.0)) * (1.0 - (dark + bright).min(1.0));
    let s_contrast = (contrast / 55.0).min(1.0);
    let s_detail = (entropy / 7.4).min(1.0);
    let s_res = (mp / 12.0).min(1.0);
    let score = (s_sharp * 0.45 + s_expo * 0.25 + s_contrast * 0.12 + s_detail * 0.10 + s_res * 0.08)
        * 100.0;

    let (verdict, reason) = if !remove.is_empty() {
        (REMOVE, remove.join("、"))
    } else if !review.is_empty() {
        (REVIEW, review.join("、"))
    } else {
        (KEEP, String::new())
    };

    Some(Shot {
        path: path.to_path_buf(),
        w: fw,
        h: fh,
        bytes,
        mtime: std::fs::metadata(path).ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64).unwrap_or(0),
        dh: dhash_of(&thumb),
        score,
        verdict,
        reason,
        group: 0,
        best: false,
        exact: false,
    })
}

fn aspect_diff(a: &Shot, b: &Shot) -> f32 {
    if a.w == 0 || a.h == 0 || b.w == 0 || b.h == 0 {
        return 1.0;
    }
    let ra = a.w as f32 / a.h as f32;
    let rb = b.w as f32 / b.h as f32;
    ((ra - rb) / ra.max(rb)).abs()
}

/// 完全重複 + 相似連拍分組，並在每組裡挑出分數冠軍。
/// 回傳組數（不含單張）。同組成員 verdict 會被改寫成「組內有更佳」。
pub fn group_and_rank(shots: &mut [Shot]) -> usize {
    let n = shots.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    // 相似度門檻：dHash 距離 ≤ 10 且長寬比接近（避免把不同裁切的照片硬湊一組）
    // 配對數有上限：大量照片時 O(n²) 必須提前收口，超出後僅保留前面已成立的分組。
    let mut pairs: usize = 0;
    'pair_budget: for i in 0..n {
        for j in (i + 1)..n {
            pairs += 1;
            if pairs > CULL_PAIR_MAX { break 'pair_budget; }
            if aspect_diff(&shots[i], &shots[j]) > 0.03 {
                continue;
            }
            let d = (shots[i].dh ^ shots[j].dh).count_ones();
            let same_bytes = shots[i].bytes == shots[j].bytes
                && shots[i].w == shots[j].w
                && shots[i].h == shots[j].h;
            // 同一個時段（1 小時內）的 dHash 相近才算連拍；跨時段只有「幾乎一樣」(≤6) 才併組，
            // 避免把不同場合、碰巧構圖相近的照片硬湊成一組
            let dt = (shots[i].mtime - shots[j].mtime).abs();
            if d <= 10 && (dt <= 3600 || d <= 6) {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                if a != b {
                    parent[a] = b;
                }
                if same_bytes && d == 0 {
                    shots[i].exact = true;
                    shots[j].exact = true;
                }
            }
        }
    }
    // 收組
    let mut groups: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..n {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut gid = 0usize;
    let mut counted = 0usize;
    for (_, members) in groups {
        if members.len() < 2 {
            continue;
        }
        gid += 1;
        counted += 1;
        let mut best = members[0];
        for &m in &members {
            if shots[m].score > shots[best].score {
                best = m;
            }
        }
        for &m in &members {
            shots[m].group = gid;
            if m == best {
                shots[m].best = true;
                // 冠軍若本身被判定移除（整組都爛），保留原判定，不要假裝推薦
                if shots[m].verdict == REMOVE {
                    shots[m].best = false;
                } else {
                    shots[m].verdict = KEEP;
                    shots[m].reason = if shots[m].exact { "完全重複（組內最佳）".into() } else { "相似組最佳".into() };
                }
            } else if shots[m].verdict != REMOVE {
                shots[m].verdict = REMOVE;
                let mut why = String::from("組內有更佳");
                if shots[m].exact {
                    why.push_str("（完全重複）");
                }
                shots[m].reason = why;
            }
        }
    }
    counted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(dh: u64, score: f32, verdict: u8, exact: bool) -> Shot {
        Shot {
            path: PathBuf::from("x.jpg"),
            w: 4000,
            h: 3000,
            bytes: 100,
            dh,
            score,
            verdict,
            exact,
            ..Default::default()
        }
    }

    #[test]
    fn grouping_marks_best_and_rejects_rest() {
        let mut v = vec![
            shot(0b0000, 40.0, REMOVE, false),
            shot(0b0001, 88.0, KEEP, false),
            shot(0b0010, 60.0, REVIEW, false),
            shot(0xFFFF_FFFF_FFFF_0000, 90.0, KEEP, false),
        ];
        let g = group_and_rank(&mut v);
        assert_eq!(g, 1);
        assert!(v[1].best);
        assert_eq!(v[1].verdict, KEEP);
        assert_eq!(v[2].verdict, REMOVE);
        assert_eq!(v[2].reason, "組內有更佳");
        // 距離很遠的那張自成單張，不受影響
        assert_eq!(v[3].verdict, KEEP);
        assert_eq!(v[3].group, 0);
    }

    #[test]
    fn all_bad_group_keeps_its_remove_verdict() {
        let mut v = vec![shot(1, 10.0, REMOVE, false), shot(2, 12.0, REMOVE, false)];
        group_and_rank(&mut v);
        assert_eq!(v[0].verdict, REMOVE);
        assert!(!v[0].best);
        assert!(!v[1].best);
    }
}
