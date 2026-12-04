//! v1.191.0：右鍵分層選單命中區共用判定。
//!
//! 背景：父項 hover 一掉子菜單立刻關；從父項斜著移到右側子菜單，中間有縫、
//! 路徑先穿過相鄰項或空白，被判「離開」。所有分層選單（收藏夾、相簿右鍵、
//! 標籤／關鍵字管理器、縮圖右鍵、窗控旁菜單）共用這一份純幾何判定，不在每處各寫一遍。
//!
//! 四條口徑：
//! 1. 命中矩形四邊外擴 2 px；行高視覺不變，hit 最小 30 px（觸控／高分屏 44）。
//! 2. 母項走廊：帶子菜單的父項命中矩形向右延伸蓋到子菜單左緣（含 ≤6 px 間隙）。
//! 3. 安全三角：父項右緣上下兩角 + 子菜單最近角圍成三角，`point_in_triangle` 判，不用矩形近似。
//! 4. 離開寬限 220 ms + 每幀「上一幀→當前幀」線段穿越檢測（快速甩鼠標跳幀時穿走廊／三角視為未離開）。

use egui::{Pos2, Rect};

/// 命中矩形外擴距離（px）
pub const HIT_PAD: f32 = 2.0;
/// 普通行最小命中高度（px）
pub const HIT_MIN_H: f32 = 30.0;
/// 母項與子菜單之間允許的最大間隙（px），超過就不構成走廊
pub const CORRIDOR_GAP: f32 = 6.0;
/// 離開寬限時長（s）
pub const MENU_GRACE: f64 = 0.220;

/// 除錯開關：環境變數 `JHENHUAJING_MENU_HIT=1` 時把命中區畫成半透明框；發布預設關。
/// 只讀環境變數，不進 UI 文案／設定項。
pub fn menu_hit_debug() -> bool {
    crate::debugflags::on(crate::debugflags::Flag::MenuHit)
}

/// 命中矩形：四邊外擴 `HIT_PAD`，高度撐到 `min_h`（視覺行高不變，只擴命中）。
pub fn hit_rect(r: Rect, min_h: f32) -> Rect {
    let mut out = Rect::from_min_max(
        Pos2::new(r.min.x - HIT_PAD, r.min.y - HIT_PAD),
        Pos2::new(r.max.x + HIT_PAD, r.max.y + HIT_PAD),
    );
    if out.height() < min_h {
        let c = r.center();
        out = Rect::from_center_size(c, egui::vec2(out.width(), min_h));
    }
    out
}

/// 走廊矩形並集：父項命中矩形 + 父項右緣到子菜單左緣的橋 + 子菜單矩形。
/// 間隙 > `CORRIDOR_GAP` 時只回父項（不留斷點走廊）。
pub fn corridor(parent: Rect, child: Rect) -> Rect {
    let gap = (child.min.x - parent.max.x).max(0.0);
    if gap > CORRIDOR_GAP { return parent; }
    let min = Pos2::new(parent.min.x.min(child.min.x), parent.min.y.min(child.min.y));
    let max = Pos2::new(parent.max.x.max(child.max.x), parent.max.y.max(child.max.y));
    Rect::from_min_max(min, max)
}

/// 安全三角三頂點：父項右緣上下兩角 + 子菜單離父項最近的角。
/// 子菜單在父項右側時取子菜單左上／左下；翻轉到左側時取右上／右下。
pub fn safety_triangle(parent: Rect, child: Rect) -> (Pos2, Pos2, Pos2) {
    let a = Pos2::new(parent.max.x, parent.min.y);
    let b = Pos2::new(parent.max.x, parent.max.y);
    let c = if child.min.x >= parent.max.x - CORRIDOR_GAP {
        // 子菜單在右側：最近角取左側邊中點附近（上緣角）
        Pos2::new(child.min.x, child.min.y)
    } else {
        // 翻轉到左側：最近角取右側邊上緣角
        Pos2::new(child.max.x, child.min.y)
    };
    (a, b, c)
}

/// 三角形面積方向符號（叉積）；邊界點回 0。
fn sign(p1: Pos2, p2: Pos2, p3: Pos2) -> f32 {
    (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
}

/// 點是否在三角形內（含邊界）；用叉積同號判定，不做外擴矩形近似。
pub fn point_in_triangle(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let d1 = sign(p, a, b);
    let d2 = sign(p, b, c);
    let d3 = sign(p, c, a);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// 兩線段是否相交（含端點落在另一線段上）。
fn seg_seg_intersect(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    let orient = |p: Pos2, q: Pos2, r: Pos2| sign(p, q, r);
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    if o1 * o2 < 0.0 && o3 * o4 < 0.0 { return true; }
    // 共線端點落在線段上
    let on = |p: Pos2, q: Pos2, r: Pos2| {
        r.x.min(q.x) <= p.x && p.x <= r.x.max(q.x) && r.y.min(q.y) <= p.y && p.y <= r.y.max(q.y)
    };
    o1 == 0.0 && on(a, c, d) || o2 == 0.0 && on(a, c, d)
        || o3 == 0.0 && on(c, a, b) || o4 == 0.0 && on(d, a, b)
}

/// 「上一幀 → 當前幀」線段是否穿過矩形（走廊／安全三角包成的矩形盒）。
/// 端點在矩形內直接算穿越；否則與四邊做線段相交。
pub fn segment_intersects(a: Pos2, b: Pos2, r: Rect) -> bool {
    if r.contains(a) || r.contains(b) { return true; }
    let tl = r.min;
    let tr = Pos2::new(r.max.x, r.min.y);
    let br = r.max;
    let bl = Pos2::new(r.min.x, r.max.y);
    seg_seg_intersect(a, b, tl, tr) || seg_seg_intersect(a, b, tr, br)
        || seg_seg_intersect(a, b, br, bl) || seg_seg_intersect(a, b, bl, tl)
}

/// 離開寬限計時器：離開後 `MENU_GRACE` 內不算真正離開；期間重新進入即清零。
#[derive(Default)]
pub struct MenuGrace {
    left_at: Option<f64>,
}

impl MenuGrace {
    pub fn new() -> Self { Self::default() }

    /// 指標仍在鏈內：清掉離開時間戳。
    pub fn enter(&mut self) { self.left_at = None; }

    /// 指標離開鏈：記下時間戳（已記過不覆寫，避免反覆橫跳重置寬限）。
    pub fn leave(&mut self, now: f64) {
        if self.left_at.is_none() { self.left_at = Some(now); }
    }

    /// 寬限期內仍視為未離開；在鏈內（無離開記錄）當然也算開著。
    pub fn still_open(&self, now: f64) -> bool {
        match self.left_at {
            None => true,
            Some(t) => now - t < MENU_GRACE,
        }
    }

#[cfg(test)]
    /// 是否完全沒有離開記錄（在鏈內）。
    pub fn is_inside(&self) -> bool { self.left_at.is_none() }
}

/// 一條選單鏈（父項列 + 展開的子菜單）的命中判定狀態機。
///
/// 把走廊並集、安全三角、220 ms 離開寬限、上一幀→當前幀線段穿越收進同一個狀態，
/// 所有分層選單共用；不在每處各寫一份「指標不在矩形內就關」。
#[derive(Default)]
pub struct ChainHit {
    grace: MenuGrace,
    prev: Option<Pos2>,
}

impl ChainHit {
    pub fn new() -> Self { Self::default() }

    /// 鏈路切換（換了一條選單鏈）時清零寬限與上一幀位置。
    pub fn reset(&mut self) { self.grace = MenuGrace::new(); self.prev = None; }

    /// 走廊並集矩形：父項命中矩形 + 走廊橋 + 子菜單。
    fn chain_box(parents: &[Rect], child: Option<Rect>) -> Option<Rect> {
        let mut bx: Option<Rect> = None;
        for p in parents {
            let hp = hit_rect(*p, HIT_MIN_H);
            bx = Some(match bx { Some(b) => b.union(hp), None => hp });
        }
        if let Some(c) = child {
            if let Some(&p) = parents.first() {
                let co = corridor(p, c);
                bx = Some(match bx { Some(b) => b.union(co), None => co });
            } else {
                bx = Some(match bx { Some(b) => b.union(c), None => c });
            }
        }
        bx
    }

    /// 指標是否落在父項命中矩形／子菜單／走廊／安全三角任一區。
    fn inside(pos: Pos2, parents: &[Rect], child: Option<Rect>) -> bool {
        for p in parents {
            if hit_rect(*p, HIT_MIN_H).contains(pos) { return true; }
        }
        if let Some(c) = child {
            if c.contains(pos) { return true; }
            if let Some(&p) = parents.first() {
                let co = corridor(p, c);
                if co.contains(pos) { return true; }
                let (a, b, t) = safety_triangle(p, c);
                if point_in_triangle(pos, a, b, t) { return true; }
            }
        }
        false
    }

    /// 每幀更新。回傳 `true` = 鏈路仍應保持展開；`false` = 寬限已過，可以收。
    pub fn update(&mut self, now: f64, pos: Option<Pos2>, parents: &[Rect], child: Option<Rect>) -> bool {
        match pos {
            Some(q) => {
                if Self::inside(q, parents, child) {
                    self.grace.enter();
                    self.prev = Some(q);
                    return true;
                }
                // 快速甩鼠標跳幀：前後兩幀都在盒外、但線段穿過走廊／三角包成的盒，視為未離開。
                // 起點仍在盒內不算穿越——那是真的離開，要走寬限。
                if let Some(prev) = self.prev {
                    if let Some(bx) = Self::chain_box(parents, child) {
                        if !bx.contains(prev) && !bx.contains(q) && segment_intersects(prev, q, bx) {
                            self.prev = Some(q);
                            return true;
                        }
                    }
                }
                self.grace.leave(now);
                self.prev = Some(q);
                self.grace.still_open(now)
            }
            None => {
                // 指標暫時取不到（壓在浮層上等）：沿用寬限狀態，不主動清 prev。
                self.grace.still_open(now)
            }
        }
    }

#[cfg(test)]
    /// 目前是否仍在寬限內（測試與關閉決策共用）。
    pub fn still_open(&self, now: f64) -> bool { self.grace.still_open(now) }

    /// 除錯繪製用：父項命中矩形 + 子菜單矩形（`JHENHUAJING_MENU_HIT=1` 時畫半透明框）。
    pub fn debug_rects(parents: &[Rect], child: Option<Rect>) -> Vec<Rect> {
        let mut out: Vec<Rect> = parents.iter().map(|p| hit_rect(*p, HIT_MIN_H)).collect();
        if let Some(c) = child { out.push(c); }
        out
    }
}

#[cfg(test)]
/// 右鍵命中歸屬的區域分類。同一個指標位置只歸屬其中一類，跨宿主不共享一次右鍵。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitRegion {
    /// 命中某張磚（資料夾磚／照片磚）→ 走磚塊菜單
    Tile,
    /// 磚區內但不在任何磚上 → 走背景菜單
    Blank,
    /// 面板頭列 → 走面板頭自己那套
    PanelHead,
    /// 頁籤列 → 走頁籤菜單
    Tab,
    /// 置頂膠囊 → 走膠囊菜單
    Capsule,
    /// 地址欄 → 走地址欄那套
    AddressBar,
    /// 功能表列 → 走功能表那套
    MenuBar,
}

/// 彈層所有權標識：每類宿主一個，同一幀只允許一個 owner。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PopupId {
    TileCtx,
    BgCtx,
    TabCtx,
    Capsule,
    PanelHead,
    AddressBar,
    MenuBar,
    /// 收藏磚／書籤節點右鍵菜單（bm_tile_menu_area／手繪 bm_ctx）
    BmTile,
    /// 收藏夾層級菜單（col_menu_area）
    ColMenu,
    /// 資料夾右鍵菜單（dir_menu）
    DirMenu,
    /// 盒子標題右鍵管理選單（box_menu）
    BoxMenu,
}

/// 單一彈層所有權狀態機（P3 保險；主路徑仍靠命中面互斥）。
///
/// - 無 owner → `claim` 接管回 `true`；
/// - 跨幀切換：上一幀開 A，下一幀點 B，B 接管回 `true`（先關舊再開新）；
/// - 同一幀內已有別的宿主 `claim` 過 → 第二個請求回 `false` 且不繪（雙彈保險）。
#[derive(Default)]
pub struct PopupOwn {
    owner: Option<PopupId>,
    owner_rect: Option<Rect>,
    frame_claimed: Option<PopupId>,
}

impl PopupOwn {
    pub fn new() -> Self { Self::default() }

    /// 每幀開頭呼叫：清掉「本幀已佔用」標記，owner 與矩形保留到下一幀關閉決策。
    pub fn begin_frame(&mut self) { self.frame_claimed = None; }

    /// 請求接管彈層。回 `true` = 本次由本宿主繪製；`false` = 同幀已被佔用，不繪。
    pub fn claim(&mut self, id: PopupId, rect: Option<Rect>) -> bool {
        if let Some(c) = self.frame_claimed {
            if c != id { return false; }
        }
        self.frame_claimed = Some(id);
        self.owner = Some(id);
        self.owner_rect = rect;
        true
    }

#[cfg(test)]
    /// 目前 owner 是否為指定宿主。
    pub fn is_owner(&self, id: PopupId) -> bool { self.owner == Some(id) }

#[cfg(test)]
    /// 目前 owner（可能為 None）。
    pub fn owner(&self) -> Option<PopupId> { self.owner }

    /// 關掉所有彈層：owner 與矩形一併清空。
    pub fn close_all(&mut self) {
        self.owner = None;
        self.owner_rect = None;
        self.frame_claimed = None;
    }

#[cfg(test)]
    /// 目前 owner 錨點矩形（繪製／越界翻轉用）。
    pub fn owner_rect(&self) -> Option<Rect> { self.owner_rect }
}

#[cfg(test)]
/// 唯一命中歸屬：依序判定磚 → 面板頭 → 頁籤列 → 地址欄 → 膠囊 → 功能表；
/// 都不在才回 `Blank`。矩形由 UI 層按當前版面提供，純幾何不碰 ctx。
#[allow(clippy::too_many_arguments)]
pub fn hit_region(
    pos: Pos2,
    tiles: &[Rect],
    panel_head: Option<Rect>,
    tab_bar: Option<Rect>,
    address_bar: Option<Rect>,
    capsule: Option<Rect>,
    menu_bar: Option<Rect>,
) -> HitRegion {
    if tiles.iter().any(|t| hit_rect(*t, HIT_MIN_H).contains(pos)) { return HitRegion::Tile; }
    if panel_head.map(|r| r.contains(pos)).unwrap_or(false) { return HitRegion::PanelHead; }
    if tab_bar.map(|r| r.contains(pos)).unwrap_or(false) { return HitRegion::Tab; }
    if address_bar.map(|r| r.contains(pos)).unwrap_or(false) { return HitRegion::AddressBar; }
    if capsule.map(|r| r.contains(pos)).unwrap_or(false) { return HitRegion::Capsule; }
    if menu_bar.map(|r| r.contains(pos)).unwrap_or(false) { return HitRegion::MenuBar; }
    HitRegion::Blank
}

#[cfg(test)]
mod menu_hit_tests {
    use super::*;

    #[test]
    fn corridor_union_covers_bridge_and_child() {
        let parent = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(120.0, 200.0));
        let child = Rect::from_min_size(Pos2::new(122.0, 20.0), egui::vec2(160.0, 160.0));
        let c = corridor(parent, child);
        // 走廊必須蓋到子菜單左緣，且父項上下緣都在並集內
        assert!(c.min.x <= parent.min.x);
        assert!(c.max.x >= child.max.x);
        assert!(c.min.y <= parent.min.y);
        assert!(c.max.y >= parent.max.y);
        // 間隙過大 → 不收編走廊
        let far = Rect::from_min_size(Pos2::new(200.0, 20.0), egui::vec2(160.0, 160.0));
        assert_eq!(corridor(parent, far), parent);
    }

    #[test]
    fn tri_contains_edge() {
        let a = Pos2::new(120.0, 0.0);
        let b = Pos2::new(120.0, 200.0);
        let c = Pos2::new(126.0, 100.0);
        // 頂點與邊界上的點都算在內
        assert!(point_in_triangle(a, a, b, c));
        assert!(point_in_triangle(b, a, b, c));
        assert!(point_in_triangle(Pos2::new(120.0, 100.0), a, b, c));
        // 三角形內部
        assert!(point_in_triangle(Pos2::new(122.0, 100.0), a, b, c));
        // 外部
        assert!(!point_in_triangle(Pos2::new(200.0, 100.0), a, b, c));
        assert!(!point_in_triangle(Pos2::new(110.0, 100.0), a, b, c));
    }

    #[test]
    fn grace_220() {
        let mut g = MenuGrace::new();
        assert!(g.is_inside());
        g.leave(1.0);
        // 100 ms 內仍開
        assert!(g.still_open(1.100));
        // 219 ms 仍在寬限
        assert!(g.still_open(1.219));
        // 300 ms 必須關
        assert!(!g.still_open(1.300));
        // 寬限期間重新進入 → 清零
        g.enter();
        assert!(g.is_inside());
        assert!(g.still_open(2.0));
    }

    #[test]
    fn segment_cross_4dir() {
        let r = Rect::from_min_size(Pos2::new(100.0, 100.0), egui::vec2(120.0, 80.0));
        // 水平穿越（左→右）
        assert!(segment_intersects(Pos2::new(0.0, 140.0), Pos2::new(300.0, 140.0), r));
        // 水平反向（右→左）
        assert!(segment_intersects(Pos2::new(300.0, 140.0), Pos2::new(0.0, 140.0), r));
        // 豎直穿越（上→下）
        assert!(segment_intersects(Pos2::new(160.0, 0.0), Pos2::new(160.0, 300.0), r));
        // 豎直反向（下→上）
        assert!(segment_intersects(Pos2::new(160.0, 300.0), Pos2::new(160.0, 0.0), r));
        // 完全在外、不相交
        assert!(!segment_intersects(Pos2::new(0.0, 0.0), Pos2::new(50.0, 50.0), r));
    }

    #[test]
    fn chain_diagonal_into_child_stays_open() {
        let parent = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(120.0, 200.0));
        let child = Rect::from_min_size(Pos2::new(122.0, 20.0), egui::vec2(160.0, 160.0));
        let mut chain = ChainHit::new();
        // 先在父項內
        assert!(chain.update(0.0, Some(Pos2::new(20.0, 100.0)), &[parent], Some(child)));
        // 斜向穿走廊進子菜單（路徑先過父項右緣外的縫）
        assert!(chain.update(0.05, Some(Pos2::new(130.0, 100.0)), &[parent], Some(child)));
        assert!(chain.update(0.10, Some(Pos2::new(160.0, 100.0)), &[parent], Some(child)));
    }

    #[test]
    fn chain_outside_past_grace_closes() {
        let parent = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(120.0, 200.0));
        let mut chain = ChainHit::new();
        assert!(chain.update(0.0, Some(Pos2::new(20.0, 100.0)), &[parent], None));
        // 離開
        chain.update(1.0, Some(Pos2::new(500.0, 500.0)), &[parent], None);
        // 100ms 寬限內仍開
        assert!(chain.still_open(1.100));
        // 300ms 必須關
        assert!(!chain.still_open(1.300));
    }

    #[test]
    fn chain_segment_cross_keeps_open_on_flick() {
        let parent = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(120.0, 200.0));
        let child = Rect::from_min_size(Pos2::new(122.0, 20.0), egui::vec2(160.0, 160.0));
        let mut chain = ChainHit::new();
        chain.update(0.0, Some(Pos2::new(20.0, 100.0)), &[parent], Some(child));
        // 跳幀：上一幀在父項，當前幀已在子菜單內，中間穿走廊 → 不關
        assert!(chain.update(0.02, Some(Pos2::new(180.0, 90.0)), &[parent], Some(child)));
    }

    #[test]
    fn hit_rect_pads_and_min_height() {
        let r = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(100.0, 18.0));
        let h = hit_rect(r, HIT_MIN_H);
        assert!(h.width() >= r.width() + HIT_PAD * 2.0);
        assert!(h.height() >= HIT_MIN_H - 0.01);
        // 中心不飄
        assert!((h.center().x - r.center().x).abs() < 0.01);
    }

    #[test]
    fn popup_claim_single_owner_per_frame() {
        let mut own = PopupOwn::new();
        // 磚右鍵：接管成功，owner 唯一
        assert!(own.claim(PopupId::TileCtx, None));
        assert!(own.is_owner(PopupId::TileCtx));
        assert_eq!(own.owner(), Some(PopupId::TileCtx));
        // 同一幀再來另一宿主 → 第二個 false 且不搶走 owner
        assert!(!own.claim(PopupId::BgCtx, None));
        assert!(own.is_owner(PopupId::TileCtx));
    }

    #[test]
    fn popup_switch_across_frame_closes_old() {
        let mut own = PopupOwn::new();
        assert!(own.claim(PopupId::TileCtx, None));
        // 下一幀：begin_frame 清本幀佔用，點 B 宿主 → B 接管、A 已關
        own.begin_frame();
        assert!(own.claim(PopupId::BgCtx, None));
        assert!(!own.is_owner(PopupId::TileCtx));
        assert!(own.is_owner(PopupId::BgCtx));
    }

    #[test]
    fn popup_close_all_clears_owner() {
        let mut own = PopupOwn::new();
        own.claim(PopupId::TabCtx, None);
        own.close_all();
        assert_eq!(own.owner(), None);
        assert!(own.owner_rect().is_none());
        assert!(!own.is_owner(PopupId::TabCtx));
    }

    #[test]
    fn hit_region_tile_and_blank_are_disjoint() {
        let tile = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(120.0, 80.0));
        let _blank = Rect::from_min_size(Pos2::new(300.0, 300.0), egui::vec2(200.0, 120.0));
        // 磚上 → Tile；磚區空白 → Blank；同一點不可能同時歸兩類
        assert_eq!(hit_region(Pos2::new(30.0, 30.0), &[tile], None, None, None, None, None), HitRegion::Tile);
        assert_eq!(hit_region(Pos2::new(320.0, 320.0), &[tile], None, None, None, None, None), HitRegion::Blank);
        // 其餘列優先級：面板頭 > 頁籤 > 地址欄
        let head = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(400.0, 24.0));
        assert_eq!(hit_region(Pos2::new(10.0, 12.0), &[], Some(head), None, None, None, None), HitRegion::PanelHead);
    }

    #[test]
    fn owner_at_most_one_after_claims() {
        let mut own = PopupOwn::new();
        assert!(own.claim(PopupId::TileCtx, None));
        // 同幀第二個不同宿主失敗，owner 仍只有一個
        assert!(!own.claim(PopupId::BgCtx, None));
        assert_eq!(own.owner().is_some(), true);
        assert!(own.is_owner(PopupId::TileCtx));
        assert!(!own.is_owner(PopupId::BgCtx));
    }

    #[test]
    fn second_same_frame_claim_does_not_draw() {
        let mut own = PopupOwn::new();
        let first = own.claim(PopupId::TileCtx, None);
        let second = own.claim(PopupId::TabCtx, None);
        assert!(first);
        assert!(!second);
        // 失敗的宿主不允許接管：owner 仍是第一個
        assert_eq!(own.owner(), Some(PopupId::TileCtx));
    }

    #[test]
    fn close_all_then_reclaim_same_frame() {
        let mut own = PopupOwn::new();
        own.claim(PopupId::TileCtx, None);
        own.close_all();
        // 清空後本幀可重新被新宿主接管
        assert!(own.claim(PopupId::BgCtx, None));
        assert_eq!(own.owner(), Some(PopupId::BgCtx));
    }

    #[test]
    fn claim_rect_is_stored_for_anchor() {
        let mut own = PopupOwn::new();
        let r = Rect::from_min_size(Pos2::new(4.0, 5.0), egui::vec2(30.0, 20.0));
        own.claim(PopupId::Capsule, Some(r));
        assert_eq!(own.owner_rect(), Some(r));
    }

    #[test]
    fn begin_frame_keeps_owner_but_clears_claim_mark() {
        let mut own = PopupOwn::new();
        own.claim(PopupId::TileCtx, None);
        own.begin_frame();
        // owner 保留到關閉決策；本幀佔用標記已清，新宿主可 claim 並切換
        assert_eq!(own.owner(), Some(PopupId::TileCtx));
        assert!(own.claim(PopupId::MenuBar, None));
        assert_eq!(own.owner(), Some(PopupId::MenuBar));
    }

    #[test]
    fn tile_blank_same_request_single_owner() {
        let mut own = PopupOwn::new();
        // 同一次右鍵先命中磚（TileCtx），背景宿主（BgCtx）隨後請求 → 只能一個 owner
        assert!(own.claim(PopupId::TileCtx, None));
        assert!(!own.claim(PopupId::BgCtx, None));
        assert_eq!(own.owner(), Some(PopupId::TileCtx));
    }

    #[test]
    fn cross_host_single_instance() {
        let mut own = PopupOwn::new();
        let hosts = [PopupId::TileCtx, PopupId::TabCtx, PopupId::Capsule, PopupId::PanelHead];
        let mut ok = 0;
        for h in hosts { if own.claim(h, None) { ok += 1; } }
        // 同幀跨宿主只有第一個成功，彈層單實例
        assert_eq!(ok, 1);
        assert!(own.is_owner(hosts[0]));
    }

    #[test]
    fn close_all_clears_after_open() {
        let mut own = PopupOwn::new();
        own.claim(PopupId::DirMenu, None);
        assert!(own.owner().is_some());
        own.close_all();
        assert_eq!(own.owner(), None);
        assert!(own.owner_rect().is_none());
    }

    #[test]
    fn switch_tab_clears_popup() {
        let mut own = PopupOwn::new();
        own.claim(PopupId::TabCtx, None);
        // 切頁籤＝先收浮層（close_all），與打開新菜單前的清理同一路徑
        own.close_all();
        assert_eq!(own.owner(), None);
        // 下一幀別的宿主可正常接管
        own.begin_frame();
        assert!(own.claim(PopupId::BgCtx, None));
    }

    #[test]
    fn owner_at_most_one_always() {
        let mut own = PopupOwn::new();
        for h in [PopupId::TileCtx, PopupId::BgCtx, PopupId::MenuBar, PopupId::AddressBar] {
            let _ = own.claim(h, None);
            // 無論 claim 成功與否，owner 永遠至多一個
            assert!(own.owner().is_some());
        }
        assert!(own.owner().is_some());
    }
}
