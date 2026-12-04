//! 置頂膠囊場景定義：項數、順序、文案由本表唯一決定。
//!
//! 膠囊全局唯一一枚，場景切換只換內容；渲染層負責圖標／tooltip／禁用態，
//! 本表不碰 ctx、不碰配置。

/// 膠囊出現的命中場景。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CapsuleScene {
    /// 縮圖區空白右鍵（場景 1）
    EmptyThumbs,
    /// 圖片磚置頂膠囊（場景 2）
    Tile,
    /// 資料夾磚置頂膠囊（場景 3）
    Dir,
    /// 文件模式雙視窗檔案右鍵選單的頂端膠囊（場景 4）。
    /// 第一枚固定「主葉」：點一下直接回文件主葉。
    Doc,
}

/// 單一膠囊項：圖標鍵（對齊既有 icons/svgicons）＋逐字繁中文案（tooltip）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapsuleItem {
    pub icon: &'static str,
    pub label: &'static str,
}

/// 命中區邊長（≥32×32）。
pub const HIT: f32 = 32.0;
/// 圖標邊長。
pub const ICON: f32 = 24.0;
/// 項間距。
pub const GAP: f32 = 8.0;
/// 左右內距。
pub const PAD: f32 = 8.0;

/// k 枚膠囊的總寬（含內距與間距）。
pub fn bar_width(k: usize) -> f32 {
    PAD * 2.0 + k as f32 * HIT + k.saturating_sub(1) as f32 * GAP
}

/// 窄窗收納：從右往左收進 ⋯；index 0（主葉）永不進 ⋯，至少保留 1 枚。
pub fn visible_count(items_len: usize, avail: f32) -> usize {
    let mut v = items_len;
    while v > 1 && bar_width(v) > avail {
        v -= 1;
    }
    v
}

/// 禁用態 tooltip：原文案＋後綴。
pub fn disabled_tip(label: &str) -> String {
    format!("{}（目前不可用）", label)
}

/// 給定場景的膠囊項（順序固定）。
pub fn capsule_items(scene: CapsuleScene) -> &'static [CapsuleItem] {
    match scene {
        CapsuleScene::EmptyThumbs => &[
            CapsuleItem { icon: "home", label: "主葉" },
            CapsuleItem { icon: "folder_add", label: "新增資料夾" },
            CapsuleItem { icon: "up", label: "向上" },
            CapsuleItem { icon: "filter_off", label: "退出篩選模式" },
            CapsuleItem { icon: "refresh", label: "刷新" },
        ],
        CapsuleScene::Tile => &[
            CapsuleItem { icon: "rename", label: "重命名" },
            CapsuleItem { icon: "cut", label: "剪切" },
            CapsuleItem { icon: "paste", label: "粘貼" },
        ],
        CapsuleScene::Dir => &[
            CapsuleItem { icon: "pin_home", label: "釘選主葉" },
            CapsuleItem { icon: "pin_ribbon", label: "釘選ribbon" },
            CapsuleItem { icon: "pin_bm", label: "釘選收藏夾菜單" },
            CapsuleItem { icon: "rename", label: "重命名" },
        ],
        // 文件模式檔案右鍵：主葉是第一枚且永不進 ⋯；其餘為常用檔案操作。
        // 五枚 Baron 總寬 208px，放得進 240px 選單；剪下／重新命名仍在下方文字列。
        CapsuleScene::Doc => &[
            CapsuleItem { icon: "home", label: "主葉" },
            CapsuleItem { icon: "open", label: "開啟文件" },
            CapsuleItem { icon: "copy", label: "複製" },
            CapsuleItem { icon: "paste", label: "貼上" },
            CapsuleItem { icon: "trash", label: "刪除" },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_counts_per_scene() {
        assert_eq!(capsule_items(CapsuleScene::EmptyThumbs).len(), 5);
        assert_eq!(capsule_items(CapsuleScene::Tile).len(), 3);
        assert_eq!(capsule_items(CapsuleScene::Dir).len(), 4);
        assert_eq!(capsule_items(CapsuleScene::Doc).len(), 5);
    }

    #[test]
    fn doc_scene_home_first_and_fits_menu_width() {
        let items = capsule_items(CapsuleScene::Doc);
        // 主葉必須是第一枚（永不進 ⋯、點了回文件主葉）。
        assert_eq!(items[0].icon, "home");
        assert_eq!(items[0].label, "主葉");
        // 五枚要放得進文件右鍵選單 240px 寬（扣左右內距）。
        assert!(bar_width(items.len()) <= 240.0);
    }

    #[test]
    fn scene1_labels_verbatim() {
        let labels: Vec<&str> = capsule_items(CapsuleScene::EmptyThumbs)
            .iter().map(|i| i.label).collect();
        assert_eq!(labels, ["主葉", "新增資料夾", "向上", "退出篩選模式", "刷新"]);
    }

    #[test]
    fn scene2_labels_verbatim() {
        let labels: Vec<&str> = capsule_items(CapsuleScene::Tile)
            .iter().map(|i| i.label).collect();
        assert_eq!(labels, ["重命名", "剪切", "粘貼"]);
    }

    #[test]
    fn scene3_labels_verbatim() {
        let labels: Vec<&str> = capsule_items(CapsuleScene::Dir)
            .iter().map(|i| i.label).collect();
        assert_eq!(labels, ["釘選主葉", "釘選ribbon", "釘選收藏夾菜單", "重命名"]);
    }

    #[test]
    fn hit_area_at_least_32() {
        assert!(HIT >= 32.0);
        assert!(ICON <= HIT);
    }

    #[test]
    fn scene3_fits_220px() {
        // 場景 3 四枚總寬 ≤220 px。
        assert!(bar_width(4) <= 220.0);
    }

    #[test]
    fn collapse_keeps_first_and_packs_right_to_left() {
        // 寬窗全留；窄窗收到只剩主葉（index 0），主葉永不進 ⋯。
        assert_eq!(visible_count(5, 10_000.0), 5);
        assert_eq!(visible_count(5, 40.0), 1);
        assert_eq!(visible_count(4, 40.0), 1);
        // 收納時被藏的永遠是右側項，左側 index 0 恆在。
        let v = visible_count(4, 120.0);
        assert!(v >= 1 && v <= 4);
    }

    #[test]
    fn disabled_tooltip_suffix() {
        assert_eq!(disabled_tip("主葉"), "主葉（目前不可用）");
    }
}
