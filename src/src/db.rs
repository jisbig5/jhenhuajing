//! 資料庫條件（v1.78.0：跟隨資料夾的縮圖庫上線後，這裡不再有 SQLite 目錄庫）
//!
//! 這一版使用者定調「資料庫只存縮圖、分散到各圖片資料夾」：
//! 真正的庫是 `thumbdb`（每個圖片資料夾內一份 `.tsepic/thumbs.db`，只放縮圖 PNG），
//! 原本集中在 `.tsepic/catalog.db` 的檔名／尺寸／評分／關鍵字索引整組撤掉，
//! 所以「資料庫搜尋／珍藏／待分類／隨機」改成**在目前清單上做條件比對**——
//! 母體是使用者眼前這個資料夾（或目前這個集合），不再假裝有一份全機索引。
//!
//! `DbQuery` 保留原本的欄位（評分區間、格式、日期、尺寸、位元組、關鍵字…），
//! 只是把 SQL 換成記憶體比對；對使用者而言條件介面完全一樣。

use crate::model::Item;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DbQuery {
    /// 檔名／資料夾／關鍵字的模糊比對
    pub text: String,
    /// 關鍵字條件
    pub keywords: Vec<String>,
    /// 0＝全部都要（AND）1＝任一（OR）2＝排除（NOT）
    pub kw_mode: u8,
    /// 評分區間（0＝不限）
    pub rating_min: u8,
    pub rating_max: u8,
    /// 格式白名單（小寫副檔名，不含點）
    pub exts: Vec<String>,
    /// 只找某個資料夾；subfolders=true 時連子資料夾一起
    pub folder: String,
    pub subfolders: bool,
    /// 修改日期區間（Unix 秒，0＝不限）
    pub date_from: i64,
    pub date_to: i64,
    /// 像素／位元組上下限（0＝不限）
    pub w_min: i64,
    pub w_max: i64,
    pub h_min: i64,
    pub h_max: i64,
    pub bytes_min: i64,
    pub bytes_max: i64,
    pub unrated: bool,
    pub untagged: bool,
    /// 只看珍藏（愛心）
    pub favorite_only: bool,
    /// 0 檔名 1 修改日期 2 評分 3 檔案大小 4 資料夾 5 隨機
    pub sort: u8,
    pub desc: bool,
    pub limit: usize,
}

fn norm(s: &str) -> String { s.to_lowercase() }

impl DbQuery {
    /// 一張圖是否符合這份條件。關鍵字／評分／珍藏都取自圖片的 meta（XMP 才是真相）。
    pub fn matches(&self, it: &Item) -> bool {
        let m = it.meta.as_ref();
        let kws: Vec<String> = m.map(|x| x.keywords.clone()).unwrap_or_default();

        if !self.text.trim().is_empty() {
            let pat = norm(self.text.trim());
            let hit_name = norm(&it.name).contains(&pat);
            let dir = it.path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
            let hit_dir = norm(&dir).contains(&pat);
            let hit_kw = kws.iter().any(|k| norm(k).contains(&pat));
            if !(hit_name || hit_dir || hit_kw) { return false; }
        }

        let sel: Vec<String> = self.keywords.iter().map(|k| norm(k.trim())).filter(|k| !k.is_empty()).collect();
        if !sel.is_empty() {
            // 條件與關鍵字都是「包含」比對，跟舊 SQL 的 LIKE 行為一致
            let has = |k: &str| kws.iter().any(|x| norm(x).contains(k));
            match self.kw_mode {
                1 => { if !sel.iter().any(|k| has(k)) { return false; } }
                2 => { if sel.iter().any(|k| has(k)) { return false; } }
                _ => { if !sel.iter().all(|k| has(k)) { return false; } }
            }
        }

        let rating = m.map(|x| x.rating.max(0) as u8).unwrap_or(0);
        if self.rating_min > 0 && rating < self.rating_min { return false; }
        if self.rating_max > 0 && rating > self.rating_max { return false; }
        if self.unrated && rating != 0 { return false; }
        if self.untagged && !kws.is_empty() { return false; }
        if self.favorite_only && !m.map(|x| x.favorite).unwrap_or(false) { return false; }

        if !self.exts.is_empty() {
            let e = norm(&it.ext);
            if !self.exts.iter().any(|x| norm(x) == e) { return false; }
        }

        if !self.folder.trim().is_empty() {
            let f = norm(self.folder.trim_end_matches(['\\', '/']));
            let dir = norm(&it.path.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default());
            let ok = if self.subfolders { dir == f || dir.starts_with(&f) } else { dir == f };
            if !ok { return false; }
        }

        let mt = it.mtime.and_utc().timestamp();
        if self.date_from > 0 && mt < self.date_from { return false; }
        if self.date_to > 0 && mt > self.date_to { return false; }

        let w = it.width() as i64;
        let h = it.height() as i64;
        let bytes = it.size as i64;
        if self.w_min > 0 && w < self.w_min { return false; }
        if self.w_max > 0 && w > self.w_max { return false; }
        if self.h_min > 0 && h < self.h_min { return false; }
        if self.h_max > 0 && h > self.h_max { return false; }
        if self.bytes_min > 0 && bytes < self.bytes_min { return false; }
        if self.bytes_max > 0 && bytes > self.bytes_max { return false; }
        true
    }

    /// 對目前清單跑一次條件＋排序＋上限。
    pub fn apply(&self, items: Vec<Item>) -> Vec<Item> {
        let mut out: Vec<Item> = items.into_iter().filter(|it| self.matches(it)).collect();
        match self.sort {
            1 => out.sort_by(|a, b| a.mtime.cmp(&b.mtime)),
            2 => out.sort_by_key(|i| i.meta.as_ref().map(|m| m.rating).unwrap_or(0)),
            3 => out.sort_by_key(|i| i.size),
            4 => out.sort_by(|a, b| a.path.parent().cmp(&b.path.parent())),
            5 => shuffle(&mut out),
            _ => out.sort_by(|a, b| norm(&a.name).cmp(&norm(&b.name))),
        }
        if self.desc && self.sort != 5 { out.reverse(); }
        if self.limit > 0 && out.len() > self.limit { out.truncate(self.limit); }
        out
    }
}

/// 沒有 rand crate，就用時間當種子做一次 Fisher-Yates。
/// 這個「隨機」只是打散目前清單，不像舊版那樣抽整台機器。
fn shuffle(v: &mut [Item]) {
    let mut s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        | 1;
    for i in (1..v.len()).rev() {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let j = (s % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
}
