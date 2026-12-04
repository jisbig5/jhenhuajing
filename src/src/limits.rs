//! limits：快取／執行緒／遞迴／解碼／日誌等資源上限常量集中層。
//!
//! 跨模組共用的資源上限只准在本層定義；業務代碼引用 [`crate::limits`]，
//! 不許再散落地寫魔數。每條常量附編譯期斷言，保證上限落在合理區間。
//! 第二段命名統一時本層隨之改名，調用點不動。
#![deny(warnings)]

/// 解碼畫素上限（寬×高）：24MP；超過就只取內嵌預覽，不整張解。
pub const DECODE_MAX_PX: u64 = 24_000_000;

/// 後備縮圖／預覽讀入位元組上限：超過直接放棄，避免整張大檔塞進記憶體。
pub const FALLBACK_THUMB_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// 單一縮圖庫磁碟容量上限（位元組）。
pub const THUMB_DISK_MAX_BYTES: u64 = 96 * 1024 * 1024;

/// 同時保留的資料夾連線／快取條目上限。
pub const CACHE_ENTRY_MAX: usize = 6;

/// 檢視器大圖邊長上限（px）：Job 的 max 超過此值先夾住。
pub const VIEW_CACHE_PX_MAX: u32 = 4096;

/// 目錄遞迴複製／收集的最大深度。
pub const COPY_MAX_DEPTH: usize = 6;

/// 一次遞迴複製允許的條目總數上限（預算閘，防止失控遞迴掃爆磁碟）。
pub const COPY_MAX_ITEMS: usize = 200_000;

/// 目錄監視最多跟蹤的目錄數。
pub const WATCH_DIR_MAX: usize = 96;

/// 目錄簽名條目／掃描結果最多保留條目數。
pub const SCAN_MAX_ITEMS: usize = 3000;

/// 背景縮圖工作執行緒的並發上限。
pub const POOL_MAX: usize = 3;

/// 遷移日誌單檔位元組上限：超過就輪轉。
pub const LOG_MAX_BYTES: u64 = 256 * 1024;

/// 去重比對配對數上限：超過即停止配對，避免 O(n²) 在大量相片上失控。
pub const CULL_PAIR_MAX: usize = 3_000;

/// 日誌輪轉保留的舊檔份數。
pub const LOG_ROTATE_KEEP: usize = 5;

/// 臨時檔／後備快取齡期上限（天）：超過即納入回收候選。
pub const TEMP_AGE_DAYS: u64 = 7;

/// 重解碼並發上限（信號量許可數）；其餘解碼請求排隊，避免大圖併發打滿記憶體。
pub const DECODE_MAX_CONCURRENCY: usize = 2;

/// 後備縮圖／預覽快取齡期上限（秒）：7 天。
pub const FALLBACK_THUMB_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

const _: () = assert!(DECODE_MAX_PX > 0);
const _: () = assert!(FALLBACK_THUMB_MAX_BYTES > 0);
const _: () = assert!(THUMB_DISK_MAX_BYTES > 1024 * 1024);
const _: () = assert!(CACHE_ENTRY_MAX > 0);
const _: () = assert!(VIEW_CACHE_PX_MAX >= 256);
const _: () = assert!(COPY_MAX_DEPTH > 0);
const _: () = assert!(COPY_MAX_ITEMS > 0);
const _: () = assert!(WATCH_DIR_MAX > 0);
const _: () = assert!(SCAN_MAX_ITEMS > 0);
const _: () = assert!(POOL_MAX > 0);
const _: () = assert!(LOG_MAX_BYTES > 0);
const _: () = assert!(CULL_PAIR_MAX > 0);
const _: () = assert!(LOG_ROTATE_KEEP > 0);
const _: () = assert!(TEMP_AGE_DAYS > 0);
const _: () = assert!(DECODE_MAX_CONCURRENCY > 0);
const _: () = assert!(FALLBACK_THUMB_MAX_AGE_SECS > 0);
