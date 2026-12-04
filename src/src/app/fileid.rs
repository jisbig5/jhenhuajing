// 功能批 A：庫項唯一身份（FileId）與啟動對賬。
// 身份＝(卷序號, 檔案 id)；path 僅作「最近一次已知路徑」快取，relink 時改寫。
// 本批不接跨卷哈希、即時監聽、定時對賬；相關接口留待後續批次。

/// 跨啟動穩定的檔案唯一身份。
/// Windows：`dwVolumeSerialNumber` ＋ `nFileIndexHigh/Low`；`cfg(unix)` 兜底 `st_dev`＋`st_ino`。
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct FileId {
    pub vol: u64,
    pub idx: u64,
}

impl FileId {
    /// 從檔案路徑解析身份；檔案打不開或取不到元資料回 None。
    pub fn from_path<P: AsRef<Path>>(p: P) -> Option<FileId> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            #[link(name = "kernel32")]
            extern "system" {
                fn GetFileInformationByHandle(h: isize, info: *mut BY_HANDLE_FILE_INFORMATION) -> i32;
            }
            #[repr(C)]
            struct BY_HANDLE_FILE_INFORMATION {
                dwFileAttributes: u32,
                ftCreationTime: u64,
                ftLastAccessTime: u64,
                ftLastWriteTime: u64,
                dwVolumeSerialNumber: u32,
                nFileSizeHigh: u32,
                nFileSizeLow: u32,
                nNumberOfLinks: u32,
                nFileIndexHigh: u32,
                nFileIndexLow: u32,
            }
            let f = std::fs::File::open(p.as_ref()).ok()?;
            let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
            let ok = unsafe { GetFileInformationByHandle(f.as_raw_handle() as isize, &mut info) };
            if ok == 0 {
                return None;
            }
            let idx = ((info.nFileIndexHigh as u64) << 32) | (info.nFileIndexLow as u64);
            Some(FileId { vol: info.dwVolumeSerialNumber as u64, idx })
        }
        #[cfg(unix)]
        {
            let m = std::fs::metadata(p.as_ref()).ok()?;
            use std::os::unix::fs::MetadataExt;
            Some(FileId { vol: m.dev() as u64, idx: m.ino() as u64 })
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = p;
            None
        }
    }
}

/// 失效寬限期：記 pending 後滿 24h（或下次啟動時已逾期）才真正清除。
pub const PENDING_TTL_SECS: f64 = 24.0 * 3600.0;

/// 對賬結果統計（只回摘要，不回全量日誌）。
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct ReconcileStats {
    /// 身份命中、路徑被改寫（改名／移動）。
    pub relinked: usize,
    /// 舊資料只有路徑，補寫上身份。
    pub backfilled: usize,
    /// 本次新標記 pending。
    pub marked_pending: usize,
    /// 逾寬限期被清除。
    pub swept: usize,
}

/// 從庫根遞迴枚舉檔案，建立「身份 → 目前已知路徑」索引。目錄與取不到身份者略過。
pub fn index_roots(roots: &[PathBuf]) -> HashMap<FileId, PathBuf> {
    let mut map: HashMap<FileId, PathBuf> = HashMap::new();
    for root in roots {
        let mut wd = match walkdir::WalkDir::new(root).into_iter() {
            w => w,
        };
        while let Some(entry) = wd.next() {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path().to_path_buf();
            if let Some(id) = FileId::from_path(&p) {
                map.entry(id).or_insert(p);
            }
        }
    }
    map
}

/// 啟動對賬一次：
/// 1. 有身份：按索引 relink 路徑；索引缺但當前路徑仍在 → 補回身份；都不在 → 標 pending。
/// 2. 無身份（舊資料）：當前路徑在 → 補身份；不在 → 標 pending。
/// 3. pending 逾寬限期才清除；未到期保留。只改 path/id/pending_since，分類資料不動。
pub fn reconcile(items: &mut Vec<ColItem>, index: &HashMap<FileId, PathBuf>, now: f64) -> ReconcileStats {
    let mut st = ReconcileStats::default();
    for item in items.iter_mut() {
        let cur_alive = FileId::from_path(&item.path);
        match item.id {
            Some(id) => {
                if let Some(newp) = index.get(&id) {
                    if newp.as_os_str() != Path::new(&item.path).as_os_str() {
                        item.path = newp.to_string_lossy().into_owned();
                        st.relinked += 1;
                    }
                    item.pending_since = None;
                } else if let Some(fid) = cur_alive {
                    if item.id != Some(fid) {
                        item.id = Some(fid);
                    }
                    item.pending_since = None;
                } else if item.pending_since.is_none() {
                    item.pending_since = Some(now);
                    st.marked_pending += 1;
                }
            }
            None => {
                if let Some(fid) = cur_alive {
                    item.id = Some(fid);
                    item.pending_since = None;
                    st.backfilled += 1;
                } else if item.pending_since.is_none() {
                    item.pending_since = Some(now);
                    st.marked_pending += 1;
                }
            }
        }
    }
    // 逾寬限期的 pending 真正清除；未到期保留。
    items.retain(|it| match it.pending_since {
        Some(ts) if now - ts >= PENDING_TTL_SECS => {
            st.swept += 1;
            false
        }
        _ => true,
    });
    st
}

// ---- 跨卷哈希 / 即時監聽 / 定時對賬本批不接線；接口留待收尾功能批再補，本批不留殼。 ----

#[cfg(test)]
mod fileid_tests {
    use super::*;
    use crate::app::ColItem;

    fn tmpdir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        p.push(format!("jhj-fileid-{}-{}-{}", tag, std::process::id(), nanos));
        let _ = std::fs::create_dir_all(&p);
        p
    }

    fn touch(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, b"jhenhuajing").unwrap();
        p
    }

    #[test]
    fn rename_same_volume_relinks_path() {
        // 同卷改名：inode 不變，對賬按身份把舊路徑 relink 到新路徑。
        let dir = tmpdir("rename");
        let old = touch(&dir, "a.jpg");
        let id = FileId::from_path(&old).unwrap();
        let new = dir.join("b.jpg");
        std::fs::rename(&old, &new).unwrap();
        let mut index = HashMap::new();
        index.insert(id, new.clone());
        let mut items = vec![ColItem { path: old.to_string_lossy().into_owned(), added: 0.0, id: Some(id), pending_since: None, source_url: String::new() }];
        let st = reconcile(&mut items, &index, 1_000_000.0);
        assert_eq!(items[0].path, new.to_string_lossy().into_owned());
        assert_eq!(items[0].pending_since, None);
        assert_eq!(st.relinked, 1);
    }

    #[test]
    fn move_same_volume_relinks_path() {
        // 同卷移動到子目錄：身份不變，路徑被改寫到新位置。
        let dir = tmpdir("move");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let old = touch(&dir, "m.jpg");
        let id = FileId::from_path(&old).unwrap();
        let new = sub.join("m.jpg");
        std::fs::rename(&old, &new).unwrap();
        let mut index = HashMap::new();
        index.insert(id, new.clone());
        let mut items = vec![ColItem { path: old.to_string_lossy().into_owned(), added: 0.0, id: Some(id), pending_since: None, source_url: String::new() }];
        let st = reconcile(&mut items, &index, 2_000_000.0);
        assert_eq!(items[0].path, new.to_string_lossy().into_owned());
        assert_eq!(st.relinked, 1);
    }

    #[test]
    fn deleted_item_swept_after_ttl() {
        // 真刪除：pending 記錄已逾 24h，對賬後真正清除。
        let now = 5_000_000.0;
        let old = now - PENDING_TTL_SECS - 60.0;
        let mut items = vec![ColItem { path: "/gone/x.jpg".into(), added: 0.0, id: None, pending_since: Some(old), source_url: String::new() }];
        let index = HashMap::new();
        let st = reconcile(&mut items, &index, now);
        assert!(items.is_empty());
        assert_eq!(st.swept, 1);
    }

    #[test]
    fn legacy_path_only_backfills_id() {
        // 舊資料只有路徑沒有身份：路徑仍在 → 啟動按路徑補寫身份。
        let dir = tmpdir("backfill");
        let p = touch(&dir, "legacy.jpg");
        let expect = FileId::from_path(&p).unwrap();
        let mut items = vec![ColItem { path: p.to_string_lossy().into_owned(), added: 0.0, id: None, pending_since: None, source_url: String::new() }];
        let index = HashMap::new();
        let st = reconcile(&mut items, &index, 3_000_000.0);
        assert_eq!(items[0].id, Some(expect));
        assert_eq!(items[0].pending_since, None);
        assert_eq!(st.backfilled, 1);
    }

    #[test]
    fn pending_within_ttl_is_kept() {
        // pending 未滿 24h：不刪，保留待下次啟動/到期再清。
        let now = 6_000_000.0;
        let recent = now - 3600.0;
        let mut items = vec![ColItem { path: "/gone/y.jpg".into(), added: 0.0, id: None, pending_since: Some(recent), source_url: String::new() }];
        let index = HashMap::new();
        let st = reconcile(&mut items, &index, now);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].pending_since, Some(recent));
        assert_eq!(st.swept, 0);
    }

    #[test]
    fn missing_path_old_data_marked_pending_not_deleted() {
        // 舊資料路徑已不存在：先標 pending，不做激進刪除。
        let mut items = vec![ColItem { path: "/never/here.jpg".into(), added: 0.0, id: None, pending_since: None, source_url: String::new() }];
        let index = HashMap::new();
        let st = reconcile(&mut items, &index, 4_000_000.0);
        assert_eq!(items.len(), 1);
        assert!(items[0].pending_since.is_some());
        assert_eq!(st.marked_pending, 1);
        assert_eq!(st.swept, 0);
    }
}
