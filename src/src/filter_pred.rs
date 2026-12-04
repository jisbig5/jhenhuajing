//! v1.193（H7／F2 前置）：共用篩選謂詞。
//! H7 先用日期條件；F2 批次復用本模組，不另寫一套。
//!
//! filter 編碼：0＝全部，1＝最近 7 天，2＝最近 30 天。

#[cfg(test)]
pub const FILTER_ALL: u8 = 0;
pub const FILTER_RECENT7: u8 = 1;
pub const FILTER_RECENT30: u8 = 2;

/// 各日期條件對應的天數窗口；None＝不限日期。
pub fn days_window(filter: u8) -> Option<f64> {
    match filter {
        FILTER_RECENT7 => Some(7.0),
        FILTER_RECENT30 => Some(30.0),
        _ => None,
    }
}

/// 單張檔案是否通過篩選。mtime 為 unix 秒；日期條件下缺 mtime 視為不通過。
pub fn passes(filter: u8, mtime: Option<f64>, now: f64) -> bool {
    let Some(days) = days_window(filter) else { return true };
    let Some(mt) = mtime else { return false };
    now - mt <= days * 86_400.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent7_boundary() {
        let now = 1_000_000.0;
        // 6 天前 → 通過；8 天前 → 不通過
        assert!(passes(FILTER_RECENT7, Some(now - 6.0 * 86_400.0), now));
        assert!(!passes(FILTER_RECENT7, Some(now - 8.0 * 86_400.0), now));
        // 全部條件恆通過
        assert!(passes(FILTER_ALL, None, now));
        // 日期條件缺 mtime 不通過
        assert!(!passes(FILTER_RECENT7, None, now));
    }
}
