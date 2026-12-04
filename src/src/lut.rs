// LUT 引擎與媒體庫（2026-11-28）。
// 職責：
//   1) 解析 .cube（3D LUT 文字檔）與圖片式 LUT（條帶圖／HALD 圖）；
//   2) 把 LUT 以三線性插值套到 RGB 圖上（只做套用，不做參數編輯）；
//   3) 依「資料夾＋檔案」的實際結構掃出 分類／子分類／LUT，並提供變更簽名，
//      讓 UI 可以像媒體庫那樣自動重掃、不用使用者按重新整理。
// 不含 UI：本檔只吐資料，繪製在 ui/home.rs 的 LUT 分支與 ui/lutedit.rs。

use image::RgbImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 一顆 3D LUT：size×size×size 的 RGB 三維表。
/// 索引順序依 .cube 規範：red 最快、green 次之、blue 最外（idx = r + g*N + b*N*N）。
#[derive(Clone)]
pub struct Lut3d {
    pub size: usize,
    pub data: Vec<[f32; 3]>,
    /// 輸入座標域（.cube 的 DOMAIN_MIN/MAX；預設 0..1）。
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    /// .cube 內的 TITLE（沒有則為 None）。
    pub title: Option<String>,
}

impl Lut3d {
    fn idx(&self, r: usize, g: usize, b: usize) -> usize {
        r + g * self.size + b * self.size * self.size
    }

    /// 把單通道輸入座標按 domain 歸一到 0..1（span 防除零）。
    fn norm(&self, v: f32, lo: f32, hi: f32) -> f32 {
        let span = (hi - lo).abs().max(1e-6);
        ((v - lo) / span).clamp(0.0, 1.0)
    }

    /// 取樣（輸入 0..1），三線性插值。越界會先夾在網格內。
    #[inline]
    pub fn sample(&self, r: f32, g: f32, b: f32) -> [f32; 3] {
        let n = self.size as f32 - 1.0;
        let cr = self.norm(r, self.domain_min[0], self.domain_max[0]) * n;
        let cg = self.norm(g, self.domain_min[1], self.domain_max[1]) * n;
        let cb = self.norm(b, self.domain_min[2], self.domain_max[2]) * n;
        let r0 = (cr as usize).min(self.size - 1);
        let g0 = (cg as usize).min(self.size - 1);
        let b0 = (cb as usize).min(self.size - 1);
        let r1 = (r0 + 1).min(self.size - 1);
        let g1 = (g0 + 1).min(self.size - 1);
        let b1 = (b0 + 1).min(self.size - 1);
        let fr = cr - r0 as f32;
        let fg = cg - g0 as f32;
        let fb = cb - b0 as f32;
        let mut out = [0.0f32; 3];
        // 8 個角
        let corners = [
            (r0, g0, b0, (1.0 - fr) * (1.0 - fg) * (1.0 - fb)),
            (r0, g0, b1, (1.0 - fr) * (1.0 - fg) * fb),
            (r0, g1, b0, (1.0 - fr) * fg * (1.0 - fb)),
            (r0, g1, b1, (1.0 - fr) * fg * fb),
            (r1, g0, b0, fr * (1.0 - fg) * (1.0 - fb)),
            (r1, g0, b1, fr * (1.0 - fg) * fb),
            (r1, g1, b0, fr * fg * (1.0 - fb)),
            (r1, g1, b1, fr * fg * fb),
        ];
        for (ri, gi, bi, w) in corners {
            let v = self.data[self.idx(ri, gi, bi)];
            out[0] += v[0] * w;
            out[1] += v[1] * w;
            out[2] += v[2] * w;
        }
        out
    }
}

/// 讀 .cube 檔案；解析失敗回傳原因字串。只認 3D。
/// 相容常見的.non-UTF8 標題（Big5／GBK 寫在 TITLE 裡）：資料行都是 ASCII，
/// 用 lossy 解碼只會把標題.replace 成佔位字，不會讓整顆 LUT 報錯。
pub fn parse_cube(path: &Path) -> Result<Lut3d, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("讀取失敗：{e}"))?;
    let txt = decode_cube_bytes(&bytes);
    parse_cube_text(&txt)
}

/// .cube 文字解碼：UTF-8／UTF-16 BOM 照認；其餘位元組用 lossy，
/// 避免 Big5／GBK 標題把整顆 LUT 打成解析失敗。
fn decode_cube_bytes(b: &[u8]) -> String {
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(b).into_owned()
}

/// 從 .cube 文字內容解析；帶明確失敗原因。
fn parse_cube_text(text: &str) -> Result<Lut3d, String> {
    let mut size: Option<usize> = None;
    let mut title: Option<String> = None;
    let mut min = [0.0f32; 3];
    let mut max = [1.0f32; 3];
    let mut vals: Vec<[f32; 3]> = Vec::new();
    // 已進入數據區：之後再出現標頭關鍵字屬行序錯誤。
    let mut seen_data = false;
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let first = s.split_whitespace().next().unwrap_or("");
        let first_up = first.to_ascii_uppercase();
        let is_alpha = first.chars().next().is_some_and(|c| c.is_ascii_alphabetic());

        // 標頭關鍵字不得出現在數據行之後（行序校驗）。
        if is_alpha && seen_data {
            return Err(format!("標頭關鍵字出現在數據行之後：`{s}`"));
        }

        if first_up == "TITLE" {
            title = Some(s[5..].trim().trim_matches('"').to_string());
            continue;
        }
        if first_up == "LUT_3D_SIZE" {
            let v = s.split_whitespace().last().and_then(|x| x.parse::<usize>().ok())
                .ok_or("LUT_3D_SIZE 無法解析")?;
            if !(2..=256).contains(&v) {
                return Err(format!("LUT_3D_SIZE {v} 超出範圍（2..=256）"));
            }
            size = Some(v);
            continue;
        }
        // 1D LUT 不支援（本產品只做 3D 套用）
        if first_up.starts_with("LUT_1D") {
            return Err("1D LUT 不支援（僅 3D .cube）".into());
        }
        if first_up == "DOMAIN_MIN" {
            min = cube_triplet(s, "DOMAIN_MIN")?;
            continue;
        }
        if first_up == "DOMAIN_MAX" {
            max = cube_triplet(s, "DOMAIN_MAX")?;
            continue;
        }
        // 頭部未知廠商擴展關鍵字：規格允許，保守忽略，不當數據行。
        if is_alpha {
            continue;
        }

        seen_data = true;
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() != 3 {
            return Err(format!("壞行：`{s}`"));
        }
        let mut row = [0.0f32; 3];
        for (i, p) in parts.iter().enumerate() {
            row[i] = p.parse::<f32>().map_err(|_| format!("壞行：`{s}`"))?;
            if !row[i].is_finite() {
                return Err(format!("非有限數值（nan/inf）：`{s}`"));
            }
        }
        vals.push(row);
    }
    let n = size.ok_or("不是 3D .cube（缺 LUT_3D_SIZE）")?;
    let expected = n * n * n;
    if vals.len() != expected {
        return Err(format!("應有 {expected} 條數據，實際 {} 條", vals.len()));
    }
    // 逐通道確認 DOMAIN_MAX > DOMAIN_MIN，寫反會導致歸一化翻轉。
    for d in 0..3 {
        if max[d] <= min[d] {
            return Err(format!("DOMAIN_MAX 必須大於 DOMAIN_MIN（第 {} 通道）", d + 1));
        }
    }
    Ok(Lut3d { size: n, data: vals, domain_min: min, domain_max: max, title })
}

/// 解析一行 DOMAIN_MIN/MAX 之類的三數值標頭；拒絕非有限值。
fn cube_triplet(line: &str, name: &str) -> Result<[f32; 3], String> {
    let v: Vec<f32> = line.split_whitespace().skip(1).filter_map(|x| x.parse::<f32>().ok()).collect();
    if v.len() != 3 || !v.iter().all(|x| x.is_finite()) {
        return Err(format!("壞 {name}"));
    }
    Ok([v[0], v[1], v[2]])
}

/// 圖片式 LUT：三種常見排法——
///   a) 橫條：尺寸 (N*N) × N，第 b 張 N×N 切片；切片內 x=red、y=green；
///   b) 豎條：尺寸 N × (N*N)；
///   c) Hald CLUT：邊長 = level³ 的方圖，LUT 解析度 = level²（如 level 8 → 512×512 → 64³）。
/// 讀不出配置就當作不是 LUT。
pub fn parse_image_lut(img: &RgbImage) -> Option<Lut3d> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    fn make(size: usize, mut pix: impl FnMut(usize, usize, usize) -> [u8; 3]) -> Lut3d {
        let mut data = Vec::with_capacity(size * size * size);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    let p = pix(r, g, b);
                    data.push([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]);
                }
            }
        }
        Lut3d { size, data, domain_min: [0.0; 3], domain_max: [1.0; 3], title: None }
    }
    // a) 橫條：N 個 N×N 切片橫向排開
    for n in 2..=256usize {
        if h == n && w == n * n {
            return Some(make(n, |r, g, b| img.get_pixel((b * n + r) as u32, g as u32).0));
        }
    }
    // b) 豎條
    for n in 2..=256usize {
        if w == n && h == n * n {
            return Some(make(n, |r, g, b| img.get_pixel(g as u32, (b * n + r) as u32).0));
        }
    }
    // c) Hald CLUT：邊長 level³，解析度 level²
    for level in 2..=16usize {
        let side = level * level * level;
        if w == side && h == side {
            let size = level * level;
            return Some(make(size, |r, g, b| {
                let k = r + g * size + b * size * size;
                img.get_pixel((k % w) as u32, (k / w) as u32).0
            }));
        }
    }
    None
}

/// 依副檔名載入：.cube 走文字解析，圖片走圖片解析；失敗回傳原因。
/// 相容「檔名直接以 cube 結尾但沒有點號」的老檔案（例：YM-001色調cube）。
pub fn load_any(path: &Path) -> Result<Lut3d, String> {
    let ext = path.extension().map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let name_low = path.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext == "cube" || (ext.is_empty() && name_low.ends_with("cube")) {
        return parse_cube(path);
    }
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "tif" | "tiff" => {
            let img = image::open(path).map_err(|e| format!("圖片開啟失敗：{e}"))?.to_rgb8();
            parse_image_lut(&img).ok_or_else(|| "圖片式 LUT 尺寸無法辨識".to_string())
        }
        other => Err(format!("不支援的格式：{other}")),
    }
}

/// 套用到整張圖（回傳新圖，不改原圖）。逐像素三線性插值。
pub fn apply(img: &RgbImage, lut: &Lut3d) -> RgbImage {
    let mut out = RgbImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let c = lut.sample(
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        );
        out.put_pixel(
            x,
            y,
            image::Rgb([
                (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            ]),
        );
    }
    out
}

/// 這顆 LUT 的「中性灰階輸出」色帶：給卡片底部那條色條用。
pub fn swatch(lut: &Lut3d, n: usize) -> Vec<[u8; 3]> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let v = (i as f32 + 0.5) / n as f32;
        let c = lut.sample(v, v, v);
        out.push([
            (c[0].clamp(0.0, 1.0) * 255.0) as u8,
            (c[1].clamp(0.0, 1.0) * 255.0) as u8,
            (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        ]);
    }
    out
}

// ---------------- 媒體庫：依檔案結構掃描 ----------------

#[derive(Debug, Clone)]
pub struct LutItem {
    pub name: String,
    pub path: PathBuf,
    /// 卡片縮圖快取鍵的一部分（路徑字串）
    pub key: String,
}

#[derive(Debug, Clone, Default)]
pub struct LutCat {
    pub name: String,
    pub items: Vec<LutItem>,
    pub subs: Vec<LutCat>,
}

impl LutCat {
    pub fn count(&self) -> usize {
        self.items.len() + self.subs.iter().map(|s| s.count()).sum::<usize>()
    }

    /// 依名稱找第一層子分類；鑽取畫廊只認這一層。
    pub fn sub(&self, name: &str) -> Option<&LutCat> {
        self.subs.iter().find(|s| s.name == name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct LutLib {
    pub roots: Vec<PathBuf>,
    pub cats: Vec<LutCat>,
    /// 掃描簽名：目錄 mtime＋檔案數，變了才重掃（媒體庫式自動更新）
    pub sig: u64,
}

/// 背景 LUT 目錄掃描工作；只收集路徑與分類，不在 UI 執行緒開檔解析。
#[derive(Debug, Clone)]
pub struct LutScanCmd {
    pub epoch: u64,
    pub roots: Vec<PathBuf>,
}

/// 背景掃描完成訊息；epoch 用來丟棄中途又觸發的舊工作。
#[derive(Debug, Clone)]
pub struct LutScanMsg {
    pub epoch: u64,
    pub lib: LutLib,
}

fn is_lut_file(p: &Path) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
    if ext == "cube" { return true; }
    // 老檔名可能直接以 cube 結尾而沒有點號（例：YM-001色調cube）。
    if ext.is_empty() {
        return p.file_name().and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase().ends_with("cube")).unwrap_or(false);
    }
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "tif" | "tiff")
}

/// 單次掃描納入的 LUT 檔案上限；超過的部分留待分頁／後續整理，避免異常大庫一次塞滿記憶體。
pub const MAX_LUT_FILES: usize = 5000;
/// 標籤列可先列出的第一層分類上限。
pub const MAX_LUT_CATS: usize = 300;

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>, sig: &mut u64) {
    if out.len() >= MAX_LUT_FILES { return; }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mt = std::fs::metadata(dir)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    *sig = sig.wrapping_mul(131).wrapping_add(mt).wrapping_add(depth as u64);
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                walk(&p, depth + 1, out, sig);
            }
        } else if is_lut_file(&p) {
            // 圖片式候選先只收檔名像 LUT 的（避免把使用者照片當 LUT 塞進來）
            let ext = p.extension().and_then(|x| x.to_str()).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            if ext == "cube" {
                out.push(p.clone());
            } else {
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                if stem.contains("lut") || stem.contains("hald") || stem.contains("cube") {
                    out.push(p.clone());
                }
            }
            *sig = sig.wrapping_add(1);
        }
    }
}

/// 依根目錄掃成 分類 →（子分類）→ LUT。
/// 只保留「最靠近檔案的那兩層資料夾」當分類與子分類，其餘包裝層自動剝掉；
/// 若檔案直接躺在根目錄，歸到「未分類」。
pub fn scan(roots: &[PathBuf], root_label: &dyn Fn(&Path) -> String) -> LutLib {
    let mut sig = 0u64;
    let mut cats: Vec<LutCat> = Vec::new();
    for root in roots {
        let mut files: Vec<PathBuf> = Vec::new();
        if root.is_dir() {
            walk(root, 0, &mut files, &mut sig);
        }
        for f in files {
            let rel = f.strip_prefix(root).unwrap_or(&f);
            let comps: Vec<String> = rel
                .parent()
                .map(|p| {
                    p.components()
                        .filter_map(|c| c.as_os_str().to_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            // 分類＝第一層；子分類＝第二層以後（最多再取一層，避免路徑無限深）
            let cat_name = comps
                .first()
                .cloned()
                .unwrap_or_else(|| root_label(root).to_string());
            let sub_name = comps.get(1).cloned();
            let name = f
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("LUT")
                .to_string();
            let key = f.to_string_lossy().to_string();
            let item = LutItem { name, path: f.clone(), key };

            let ci = ensure_cat(&mut cats, &cat_name);
            match sub_name {
                Some(sub) => {
                    let si = ensure_sub(&mut cats[ci], &sub);
                    push_item(&mut cats[ci].subs[si], item);
                }
                None => push_item(&mut cats[ci], item),
            }
        }
    }
    sort_cat(&mut cats);
    LutLib { roots: roots.to_vec(), cats, sig }
}

fn ensure_cat(cats: &mut Vec<LutCat>, name: &str) -> usize {
    if let Some(i) = cats.iter().position(|c| c.name == name) {
        return i;
    }
    if cats.len() >= MAX_LUT_CATS {
        return 0;
    }
    cats.push(LutCat { name: name.to_string(), items: Vec::new(), subs: Vec::new() });
    cats.len() - 1
}

fn ensure_sub(cat: &mut LutCat, name: &str) -> usize {
    if let Some(i) = cat.subs.iter().position(|c| c.name == name) {
        return i;
    }
    cat.subs.push(LutCat { name: name.to_string(), items: Vec::new(), subs: Vec::new() });
    cat.subs.len() - 1
}

fn push_item(cat: &mut LutCat, item: LutItem) {
    // 同名去重（不同包裝層可能收斂到同一顆）
    if cat.items.iter().any(|i| i.key == item.key) {
        return;
    }
    cat.items.push(item);
}

/// 自然順序：藍調2 排在 藍調10 前面（逐段比數字）
fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut xd = String::new();
                while let Some(c) = ai.peek().copied() {
                    if c.is_ascii_digit() { xd.push(c); ai.next(); } else { break; }
                }
                let mut yd = String::new();
                while let Some(c) = bi.peek().copied() {
                    if c.is_ascii_digit() { yd.push(c); bi.next(); } else { break; }
                }
                let (xn, yn): (u128, u128) = (xd.parse().unwrap_or(0), yd.parse().unwrap_or(0));
                match xn.cmp(&yn) {
                    std::cmp::Ordering::Equal => {}
                    o => return o,
                }
            }
            (Some(x), Some(y)) => {
                match x.cmp(&y) {
                    std::cmp::Ordering::Equal => {}
                    o => return o,
                }
                ai.next();
                bi.next();
            }
        }
    }
}

fn sort_cat(cats: &mut [LutCat]) {
    cats.sort_by(|a, b| nat_cmp(&a.name, &b.name));
    for c in cats.iter_mut() {
        c.items.sort_by(|a, b| nat_cmp(&a.name, &b.name));
        sort_cat(&mut c.subs);
    }
}

impl LutLib {
    pub fn total(&self) -> usize {
        self.cats.iter().map(|c| c.count()).sum()
    }
    /// 依名字找分類（給子選項卡用）
    pub fn cat(&self, name: &str) -> Option<&LutCat> {
        self.cats.iter().find(|c| c.name == name)
    }
    pub fn item(&self, key: &str) -> Option<&LutItem> {
        let mut stack: Vec<&LutCat> = self.cats.iter().collect();
        while let Some(c) = stack.pop() {
            if let Some(it) = c.items.iter().find(|i| i.key == key) {
                return Some(it);
            }
            stack.extend(c.subs.iter());
        }
        None
    }
}

/// 依檔名產生「另存新檔」路徑：原名_LUT.副檔名；已存在就加 (2)、(3)…
pub fn saved_as(src: &Path) -> PathBuf {
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("jpg").to_string();
    let dir = src.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut cand = dir.join(format!("{}_LUT.{}", stem, ext));
    let mut i = 2;
    while cand.exists() && i < 999 {
        cand = dir.join(format!("{}_LUT({}).{}", stem, i, ext));
        i += 1;
    }
    cand
}

/// 保存套用結果（沿用原副檔名；jpg 用 image 預設品質）
pub fn save_result(img: &RgbImage, src: &Path) -> Option<PathBuf> {
    let out = saved_as(src);
    let ext = out.extension().and_then(|s| s.to_str()).unwrap_or("jpg").to_ascii_lowercase();
    let ok = match ext.as_str() {
        "png" => image::DynamicImage::ImageRgb8(img.clone()).save(&out).is_ok(),
        "tif" | "tiff" => image::DynamicImage::ImageRgb8(img.clone()).save(&out).is_ok(),
        _ => image::DynamicImage::ImageRgb8(img.clone())
            .save_with_format(&out, image::ImageFormat::Jpeg)
            .is_ok(),
    };
    if ok { Some(out) } else { None }
}

/// 掃描結果快取：避免每幀重掃
#[allow(dead_code)]
pub fn sig_of(roots: &[PathBuf]) -> u64 {
    let mut sig = 0u64;
    for r in roots {
        let mut files = Vec::new();
        if r.is_dir() {
            walk(r, 0, &mut files, &mut sig);
        }
    }
    sig
}

#[allow(dead_code)]
pub fn name_hash(s: &str) -> u64 {
    s.bytes().fold(0u64, |a, b| a.wrapping_mul(131).wrapping_add(b as u64))
}

#[allow(dead_code)]
pub fn empty_lib() -> LutLib {
    LutLib { roots: vec![], cats: Vec::new(), sig: 0 }
}

#[allow(dead_code)]
pub fn dummy_map() -> HashMap<String, String> {
    HashMap::new()
}

// ---------------- UI 狀態（資料與繪製共用的最小容器） ----------------

/// LUT 管理器在整個 App 裏的狀態。繪製在 ui/home.rs 的 LUT 分支，
/// 展開畫廊與編輯模式在 ui/lutedit.rs。
pub struct LutUi {
    /// 掃出來的庫
    pub lib: LutLib,
    /// 目前選中的子選項卡（分類名）
    pub cat: String,
    /// 目前鑽取的第一層子分類名；None＝整個分類。
    pub sub: Option<String>,
    /// 目前選中的 LUT（item.key）
    pub sel: Option<String>,
    /// 懸停暫存預覽的 LUT key：只影響大圖預覽，移開即回到 sel；點擊才寫入 sel。
    pub hover: Option<String>,
    /// 編輯模式：正在編輯的照片
    pub edit: Option<PathBuf>,
    /// 編輯模式目前套用的 LUT key
    pub edit_lut: Option<String>,
    /// 卡片縮圖快取（tex 名 → texture）
    pub tex: HashMap<String, egui::TextureHandle>,
    /// 解析後的 LUT 快取（item.key → Lut3d），避免每幀重開檔／重解圖片。
    pub luts: HashMap<String, Lut3d>,
    /// 解析失敗快取（item.key → 失敗原因），同一顆不重複報錯。
    pub fails: HashMap<String, String>,
    /// 每顆 LUT 的中性灰階色條快取（item.key → 8 格）。
    pub bands: HashMap<String, Vec<[u8; 3]>>,
    /// 預覽小圖快取（photo|mtime|max_w → RgbImage），不同寬度不互相擠掉。
    pub smalls: HashMap<String, image::RgbImage>,
    /// 編輯模式的大圖快取（路徑|mtime → 原尺寸圖）
    pub big: Option<(String, image::RgbImage)>,
    /// 大圖套用結果（lut key|photo key → texture）
    pub big_tex: Option<(String, egui::TextureHandle)>,
    /// 帶子展開（Office 畫廊式）
    pub expand: bool,
    /// 上次自動重掃的時間（秒）
    pub last: f64,
    /// 一下子的小提示（訊息, 到期時間）
    pub msg: Option<(String, f64)>,
}

impl Default for LutUi {
    fn default() -> Self {
        Self {
            lib: LutLib::default(),
            cat: String::new(),
            sub: None,
            sel: None,
            hover: None,
            edit: None,
            edit_lut: None,
            tex: HashMap::new(),
            luts: HashMap::new(),
            fails: HashMap::new(),
            bands: HashMap::new(),
            smalls: HashMap::new(),
            big: None,
            big_tex: None,
            expand: false,
            last: 0.0,
            msg: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hald_standard_square_is_parsed() {
        // 標準 Hald CLUT：level 4 → 邊長 4³=64，解析度 4²=16（16³ 色）。
        let level = 4usize;
        let side = level * level * level;
        let img = RgbImage::new(side as u32, side as u32);
        let lut = parse_image_lut(&img).expect("standard HALD square LUT not parsed");
        assert_eq!(lut.size, level * level);
        assert_eq!(lut.data.len(), (level * level).pow(3));
    }

    #[test]
    fn lut_strip_layout_is_parsed() {
        // 橫條：33³ 的 LUT 排成 1089×33（33 張 33×33 切片）。
        let n = 16usize;
        let img = RgbImage::new((n * n) as u32, n as u32);
        let lut = parse_image_lut(&img).expect("strip LUT not parsed");
        assert_eq!(lut.size, n);
    }

    #[test]
    fn cube_with_non_utf8_title_still_parses() {
        // 常見老檔：TITLE 用 Big5 中文，其餘資料行都是 ASCII。
        let mut body = b"TITLE \"".to_vec();
        body.extend_from_slice(&[0xB6, 0xAC, 0xBC, 0xBE]); // 非 UTF-8 中文字節
        body.extend_from_slice(b"\"\nLUT_3D_SIZE 2\n");
        for _ in 0..8 { body.extend_from_slice(b"0.5 0.5 0.5\n"); }
        let txt = decode_cube_bytes(&body);
        let lut = parse_cube_text(&txt).expect("non-UTF8 title should not break parsing");
        assert_eq!(lut.size, 2);
    }

    #[test]
    fn cube_roundtrip_skips_header() {
        let n = 4usize;
        let mut body = String::from("TITLE \"test\"\nLUT_3D_SIZE 4\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1 1 1\n");
        for _ in 0..n * n * n {
            body.push_str("0.5 0.5 0.5\n");
        }
        let dir = std::env::temp_dir().join("jhenhuajing_cube_t");
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("t.cube");
        std::fs::write(&f, body).unwrap();
        let lut = parse_cube(&f).unwrap();
        assert_eq!(lut.size, n);
        assert_eq!(lut.data.len(), n * n * n);
        let _ = std::fs::remove_file(&f);
    }

    fn cube_body(title: &str, min: &str, max: &str, n: usize, row: &str) -> String {
        let mut s = format!("TITLE {title}\nLUT_3D_SIZE {n}\nDOMAIN_MIN {min}\nDOMAIN_MAX {max}\n");
        for _ in 0..n * n * n {
            s.push_str(row);
        }
        s
    }

    #[test]
    fn cube_keeps_title_and_domain() {
        let body = cube_body("\"My Look\"", "0.1 0.2 0.3", "0.9 0.8 0.7", 4, "0.5 0.5 0.5\n");
        let lut = parse_cube_text(&body).unwrap();
        assert_eq!(lut.title.as_deref(), Some("My Look"));
        assert_eq!(lut.domain_min, [0.1, 0.2, 0.3]);
        assert_eq!(lut.domain_max, [0.9, 0.8, 0.7]);
    }

    #[test]
    fn cube_rejects_nonfinite() {
        let body = cube_body("\"x\"", "0 0 0", "1 1 1", 2, "nan 0 0\n");
        assert!(parse_cube_text(&body).is_err());
    }

    #[test]
    fn cube_rejects_wrong_entry_count() {
        assert!(parse_cube_text("LUT_3D_SIZE 4\n0.5 0.5 0.5\n").is_err());
    }

    #[test]
    fn cube_rejects_1d() {
        assert!(parse_cube_text("LUT_1D_SIZE 4\n0 0 0\n").is_err());
    }

    #[test]
    fn cube_rejects_reversed_domain() {
        // 第 1 通道 DOMAIN_MAX <= DOMAIN_MIN → 拒絕。
        let body = cube_body("\"x\"", "0.5 0.2 0.3", "0.4 0.8 0.7", 2, "0.5 0.5 0.5\n");
        assert!(parse_cube_text(&body).is_err());
    }

    #[test]
    fn cube_rejects_keyword_after_data() {
        let mut body = String::from("LUT_3D_SIZE 2\n");
        body.push_str("0 0 0\n");
        body.push_str("TITLE oops\n");
        for _ in 1..8 {
            body.push_str("0 0 0\n");
        }
        assert!(parse_cube_text(&body).is_err());
    }

    #[test]
    fn cube_ignores_unknown_vendor_header() {
        let mut body = String::from("LUT_3D_SIZE 2\nLUT_VENDOR_XYZ foo bar\n");
        for _ in 0..8 {
            body.push_str("0.5 0.5 0.5\n");
        }
        let lut = parse_cube_text(&body).unwrap();
        assert_eq!(lut.size, 2);
        assert_eq!(lut.data.len(), 8);
    }

    #[test]
    fn cube_identity_preserves_rgb_axis_order() {
        // 2³ identity：輸出＝輸入網格座標；標準 .cube 行序 red 最快、blue 最外。
        // 若索引把 R/B 軸反轉，下列取樣會拿到互換後的格點而失敗。
        let n = 2usize;
        let mut body = String::from("LUT_3D_SIZE 2\n");
        for b in 0..n {
            for g in 0..n {
                for r in 0..n {
                    body.push_str(&format!("{} {} {}\n", r, g, b));
                }
            }
        }
        let lut = parse_cube_text(&body).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        let r = lut.sample(1.0, 0.0, 0.0);
        assert!(near(r[0], 1.0) && near(r[1], 0.0) && near(r[2], 0.0));
        let g = lut.sample(0.0, 1.0, 0.0);
        assert!(near(g[0], 0.0) && near(g[1], 1.0) && near(g[2], 0.0));
        let b = lut.sample(0.0, 0.0, 1.0);
        assert!(near(b[0], 0.0) && near(b[1], 0.0) && near(b[2], 1.0));
    }
}
