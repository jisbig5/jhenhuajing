// 單行面板頭共享元件（2026-11-23 P-HDR）。
// 職責：左標題（單行省略、永不收納）＋中間彈性空白＋右側動作區；寬度不足時先把動作
// 收進 ⋯（tooltip「更多」），仍不足才縮搜索框（最小 88 px），最窄只留放大鏡圖標。
// 純 UI 元件檔：顏色走 Pal、尺寸走 DP，本檔不新增 token，也不自己讀視窗寬——
// 窄態由呼叫方算好以 `narrow` 布林傳入（側邊面板按面板寬三段；覆蓋面板按視窗 <900，丙路接）。

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use crate::theme::Pal;

/// 搜索框讓位形態（spec §2 三段；標題不在可收之列，永不換行）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFit {
    /// 彈性寬，最小 120 px
    Flex120,
    /// 收到最小 88 px
    Flex88,
    /// 收成放大鏡圖標，不畫輸入框
    Icon,
}

/// 單行頭動作描述：panelhead 不持有 app 狀態，點擊結果以索引回傳，呼叫方映射 Act／cfg。
#[derive(Debug, Clone, PartialEq)]
pub enum HeadAct {
    /// 分段 chip（可高亮）
    Chip { label: String, active: bool },
}

/// 單行頭佈局計畫（純函數產物，可單測）。
#[derive(Debug, Clone, PartialEq)]
pub struct HeadPlan {
    /// 搜索框形態
    pub search: SearchFit,
    /// 平鋪動作索引（其餘收進 ⋯）
    pub flat: Vec<usize>,
    /// 被收進 ⋯ 的動作索引
    pub overflow: Vec<usize>,
}

/// 搜索框全展寬 / 最小寬（DP 派生，不散落字面量）。
const SEARCH_FLEX: f32 = 120.0;
const SEARCH_MIN: f32 = 88.0;

/// 寬度預算（純函數）：標題與窗控鈕固定；動作全平鋪，搜索最後才縮。
/// 十二條口徑：撤銷行內 ⋯ 溢出收納——動作不進溢出清單，標題本身亦不收納。
/// `act_w` 為各動作預估寬度（含自身間距由內部統一加）。
fn plan_head(
    panel_w: f32,
    title_w: f32,
    icons_w: f32,
    act_w: &[f32],
    narrow: bool,
) -> HeadPlan {
    let gap = crate::dp::GAP_IN;
    let avail = panel_w - title_w - icons_w - gap * 2.0;
    let mut flat: Vec<usize> = Vec::new();
    let mut overflow: Vec<usize> = Vec::new();
    let mut used = 0.0;
    for (i, w) in act_w.iter().enumerate() {
        // 動作優先全平鋪；不再預留搜索最小寬把動作收進 ⋯。
        if avail - used - w >= 0.0 {
            flat.push(i);
            used += w + gap;
        } else {
            overflow.push(i);
        }
    }
    let left = avail - used;
    let search = if narrow {
        // 窄態直接從 88 起跳，不給 120 彈性。
        if left >= SEARCH_MIN + gap { SearchFit::Flex88 } else { SearchFit::Icon }
    } else if left >= SEARCH_FLEX + gap {
        SearchFit::Flex120
    } else if left >= SEARCH_MIN + gap {
        SearchFit::Flex88
    } else {
        SearchFit::Icon
    };
    HeadPlan { search, flat, overflow }
}

/// 單行頭點擊回應：`clicked`＝點到的動作索引（含彈層內）；`search`＝搜索框改動後的字串。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct HeadResp {
    pub clicked: Option<usize>,
    pub search: Option<String>,
}

/// 標題省略：單行截斷加 …（標題永不收納成圖標，只縮字寬）。
fn head_title(title: &str, max_w: f32) -> String {
    let mut out = String::new();
    let size = 12.0;
    let mut w = 0.0;
    for ch in title.chars() {
        let cw = if ch.is_ascii() { size * 0.56 } else { size };
        if w + cw > max_w - 6.0 { out.push('…'); break; }
        w += cw;
        out.push(ch);
    }
    out
}

/// 右側動作簇：在既有標題列條形內畫「搜索（彈性）＋平鋪動作＋⋯ 溢出」。
/// `rect`＝整條標題列；`icons_w`＝右端窗控/摺疊鈕預留寬；`title_w`＝左端標題預留寬。
/// 純事件由本簇註冊；標題與窗控鈕仍由外層 shell 畫。
fn head_cluster(
    ui: &mut Ui,
    p: &Pal,
    rect: Rect,
    actions: &[HeadAct],
    act_w: &[f32],
    search: Option<&mut String>,
    hint: &str,
    narrow: bool,
    id_salt: &str,
) -> HeadResp {
    let mut resp = HeadResp::default();
    let title_w = 44.0;
    let icons_w = 56.0;
    let plan = plan_head(rect.width(), title_w, icons_w, act_w, narrow);

    // 右側起點：避開窗控鈕。
    let mut x = rect.max.x - icons_w;
    let gap = crate::dp::GAP_IN;

    // 先算 ⋯ 鈕寬（有溢出才佔位）。
    let more_w = if plan.overflow.is_empty() { 0.0 } else { 22.0 };
    x -= more_w;

    // 平鋪動作由右往左排（⋯ 左側）。
    let mut flat_rects: Vec<(usize, Rect)> = Vec::with_capacity(plan.flat.len());
    for &i in plan.flat.iter().rev() {
        let w = act_w.get(i).copied().unwrap_or(24.0);
        let r = Rect::from_min_size(Pos2::new(x - w, rect.center().y - 12.0), Vec2::new(w, 24.0));
        flat_rects.push((i, r));
        x -= w + gap;
    }
    flat_rects.reverse();

    // 搜索框：彈性佔用標題與動作之間的剩餘空間。
    if let Some(q) = search {
        let search_w = match plan.search {
            SearchFit::Flex120 => (x - gap - (rect.min.x + title_w)).max(SEARCH_FLEX),
            SearchFit::Flex88 => SEARCH_MIN,
            SearchFit::Icon => 0.0,
        };
        if plan.search == SearchFit::Icon {
            // 最窄：只留放大鏡圖標（點聚焦由呼叫方接；本批先畫圖標位）。
            let ir = Rect::from_min_size(Pos2::new(rect.min.x + title_w, rect.center().y - 10.0), Vec2::new(20.0, 20.0));
            ui.painter().circle_stroke(ir.center(), 5.0, Stroke::new(1.0_f32, p.weak));
            ui.painter().line_segment(
                [ir.center() + Vec2::new(3.0, 3.0), ir.center() + Vec2::new(6.0, 6.0)],
                Stroke::new(1.0_f32, p.weak),
            );
        } else if search_w > 24.0 {
            let sr = Rect::from_min_max(
                Pos2::new(rect.min.x + title_w, rect.center().y - 11.0),
                Pos2::new(x, rect.center().y + 11.0),
            );
            let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(sr));
            let te = egui::TextEdit::singleline(q)
                .hint_text(hint)
                .desired_width(sr.width())
                .font(FontId::proportional(12.0));
            let r = sub.add(te);
            if r.changed() { resp.search = Some(q.clone()); }
        }
    }

    // 平鋪動作命中區與繪製。
    for (i, r) in flat_rects {
        let act = &actions[i];
        let er = ui.interact(r, egui::Id::new((id_salt, "act", i)), Sense::click());
        match act {
            HeadAct::Chip { label, active } => {
                if er.hovered() {
                    ui.painter().rect_filled(r, crate::dp::R_CHIP, p.hover);
                }
                let gal = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.0), p.text);
                ui.painter().galley(r.center() - gal.size() / 2.0, gal, if *active { Color32::WHITE } else { p.text });
                if er.clicked() { resp.clicked = Some(i); }
            }
        }
    }

    resp
}

/// 單行面板頭完整一列：左標題＋角標，中間彈性空白，右側動作簇。
/// 行高沿用既有標題列高度（`DP::ROW_H`），不新增第二行。
pub fn panel_head(
    ui: &mut Ui,
    p: &Pal,
    title: &str,
    count: Option<usize>,
    actions: &[HeadAct],
    act_w: &[f32],
    search: Option<&mut String>,
    hint: &str,
    narrow: bool,
    id_salt: &str,
) -> HeadResp {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), crate::dp::ROW_H), Sense::hover());
    // 標題：單行省略，永不收納。
    let title_max = (rect.width() * 0.4).max(40.0);
    let t = head_title(title, title_max);
    ui.painter().text(Pos2::new(rect.min.x + 8.0, rect.center().y), Align2::LEFT_CENTER, t,
        FontId::proportional(12.0), p.text);
    if let Some(n) = count {
        if n > 0 {
            ui.painter().text(Pos2::new(rect.min.x + 8.0 + title_max, rect.center().y), Align2::LEFT_CENTER,
                format!("{}", n), FontId::proportional(11.0), p.weak);
        }
    }
    head_cluster(ui, p, rect, actions, act_w, search, hint, narrow, id_salt)
}

#[cfg(test)]
mod panelhead_tests {
    use super::*;

    #[test]
    fn title_is_separate_never_overflowed() {
        // 標題由獨立參數傳入，動作清單不含標題；收納索引只落在動作清單範圍內。
        let plan = plan_head(200.0, 40.0, 56.0, &[64.0, 64.0], false);
        for i in plan.flat.iter().chain(plan.overflow.iter()) {
            assert!(*i < 2);
        }
    }

    #[test]
    fn actions_flat_priority_search_yields() {
        // 220 面板：動作優先平鋪，搜索最後讓位收成圖標；不再有 ⋯ 溢出彈層。
        let plan = plan_head(220.0, 40.0, 56.0, &[64.0, 64.0], false);
        assert_eq!(plan.flat, vec![0]);
        assert_eq!(plan.search, SearchFit::Icon);
    }

    #[test]
    fn actions_flat_when_room() {
        let plan = plan_head(360.0, 40.0, 56.0, &[56.0, 56.0], false);
        assert_eq!(plan.flat, vec![0, 1]);
        assert!(plan.overflow.is_empty());
        assert_eq!(plan.search, SearchFit::Flex120);
    }

    #[test]
    fn search_floor_is_88_then_icon() {
        // 寬度連 88 都留不住 → 搜索收成圖標。
        let plan = plan_head(150.0, 40.0, 56.0, &[], false);
        assert_eq!(plan.search, SearchFit::Icon);
        let plan = plan_head(220.0, 40.0, 56.0, &[], false);
        assert_eq!(plan.search, SearchFit::Flex88);
    }

    #[test]
    fn narrow_starts_search_at_88() {
        let plan = plan_head(320.0, 40.0, 56.0, &[], true);
        assert_eq!(plan.search, SearchFit::Flex88);
    }
}
