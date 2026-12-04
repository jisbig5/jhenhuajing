// 盒子（桌面收納格）吸附求解器。
// 直接移植 DeskBox（github.com/Tianyu199509/DeskBox）的 Services/WidgetSnapCalculator.cs：
// 同一套邊對邊候選、同樣的 5px 相鄰間距、8px 進入門檻／12px 釋放門檻（滯回），
// 讓盒子的拖動與縮放跟它的「格子」操作手感一致。
//
// 座標一律用浮點矩形（左上角 + 寬高），呼叫方自行決定座標系（像素或畫布）。

use egui::Pos2;

/// 相鄰兩格之間的理想間距（DeskBox SettingsService.DefaultWidgetSnapSpacing = 5）。
pub const SNAP_SPACING: f32 = 5.0;
/// 吸附進入門檻（DeskBox SnapEngageThresholdDips = 8）。
pub const SNAP_ENGAGE: f32 = 8.0;
/// 已吸住後的釋放門檻，避免在門檻邊界抖動（DeskBox SnapReleaseThresholdDips = 12）。
pub const SNAP_RELEASE: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn is_horizontal(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SnapMatch {
    pub source: Edge,
    pub target: Edge,
    pub coordinate: f32,
    pub resolved_origin: f32,
    pub uses_spacing: bool,
    pub delta: f32,
}

#[derive(Clone, Copy)]
struct Candidate {
    m: SnapMatch,
    priority: u8,
    perp_gap: f32,
    perp_center: f32,
}

fn edge_coord(r: Rect, e: Edge) -> f32 {
    match e {
        Edge::Left => r.min.x,
        Edge::Right => r.max.x,
        Edge::Top => r.min.y,
        Edge::Bottom => r.max.y,
    }
}

fn interval_gap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    if a1 < b0 {
        b0 - a1
    } else if b1 < a0 {
        a0 - b1
    } else {
        0.0
    }
}

fn candidate(
    source: Rect,
    source_edge: Edge,
    target_edge: Edge,
    coordinate: f32,
    uses_spacing: bool,
    priority: u8,
    perp_gap: f32,
    perp_center: f32,
) -> Candidate {
    let cur = edge_coord(source, source_edge);
    let resolved_origin = match source_edge {
        Edge::Left => coordinate,
        Edge::Right => coordinate - source.width(),
        Edge::Top => coordinate,
        Edge::Bottom => coordinate - source.height(),
    };
    let m = SnapMatch {
        source: source_edge,
        target: target_edge,
        coordinate,
        resolved_origin,
        uses_spacing,
        delta: (cur - coordinate).abs(),
    };
    Candidate { m, priority, perp_gap, perp_center }
}

fn better(new: &Candidate, cur: &Candidate) -> bool {
    if new.m.delta < cur.m.delta {
        return true;
    }
    if new.m.delta > cur.m.delta {
        return false;
    }
    if new.priority != cur.priority {
        return new.priority < cur.priority;
    }
    if new.perp_gap != cur.perp_gap {
        return new.perp_gap < cur.perp_gap;
    }
    new.perp_center < cur.perp_center
}

fn consider(c: Candidate, threshold: f32, best: &mut Option<Candidate>) {
    if c.m.delta > threshold {
        return;
    }
    if let Some(b) = best {
        if !better(&c, b) {
            return;
        }
    }
    *best = Some(c);
}

fn evaluate_against_target(
    source: Rect,
    other: Rect,
    spacing: f32,
    source_edge: Edge,
    threshold: f32,
    best: &mut Option<Candidate>,
) {
    let perp_gap = if source_edge.is_horizontal() {
        interval_gap(source.min.y, source.max.y, other.min.y, other.max.y)
    } else {
        interval_gap(source.min.x, source.max.x, other.min.x, other.max.x)
    };
    let perp_center = if source_edge.is_horizontal() {
        ((source.min.y + source.max.y) / 2.0 - (other.min.y + other.max.y) / 2.0).abs()
    } else {
        ((source.min.x + source.max.x) / 2.0 - (other.min.x + other.max.x) / 2.0).abs()
    };
    match source_edge {
        Edge::Left => {
            consider(candidate(source, Edge::Left, Edge::Left, other.min.x, false, 2, perp_gap, perp_center), threshold, best);
            consider(candidate(source, Edge::Left, Edge::Right, other.max.x + spacing, true, 1, perp_gap, perp_center), threshold, best);
        }
        Edge::Right => {
            consider(candidate(source, Edge::Right, Edge::Right, other.max.x, false, 2, perp_gap, perp_center), threshold, best);
            consider(candidate(source, Edge::Right, Edge::Left, other.min.x - spacing, true, 1, perp_gap, perp_center), threshold, best);
        }
        Edge::Top => {
            consider(candidate(source, Edge::Top, Edge::Top, other.min.y, false, 2, perp_gap, perp_center), threshold, best);
            consider(candidate(source, Edge::Top, Edge::Bottom, other.max.y + spacing, true, 1, perp_gap, perp_center), threshold, best);
        }
        Edge::Bottom => {
            consider(candidate(source, Edge::Bottom, Edge::Bottom, other.max.y, false, 2, perp_gap, perp_center), threshold, best);
            consider(candidate(source, Edge::Bottom, Edge::Top, other.min.y - spacing, true, 1, perp_gap, perp_center), threshold, best);
        }
    }
}

fn resolve_best(
    source: Rect,
    targets: &[Rect],
    work: Option<Rect>,
    spacing: f32,
    threshold: f32,
    horizontal: bool,
) -> Option<SnapMatch> {
    let mut best: Option<Candidate> = None;
    let edges = if horizontal { [Edge::Left, Edge::Right] } else { [Edge::Top, Edge::Bottom] };
    for e in edges {
        for t in targets {
            evaluate_against_target(source, *t, spacing, e, threshold, &mut best);
        }
        if let Some(w) = work {
            // 工作區（桌面可視範圍）貼邊＝零間距，優先級最低。
            let coordinate = match e {
                Edge::Left => w.min.x,
                Edge::Right => w.max.x,
                Edge::Top => w.min.y,
                Edge::Bottom => w.max.y,
            };
            consider(candidate(source, e, e, coordinate, false, 0, 0.0, 0.0), threshold, &mut best);
        }
    }
    best.map(|c| c.m)
}

fn sticky_hold(proposed_origin: f32, release: f32, sticky: Option<SnapMatch>, horizontal: bool) -> Option<SnapMatch> {
    let m = sticky?;
    if horizontal != m.source.is_horizontal() {
        return None;
    }
    let delta = (proposed_origin - m.resolved_origin).abs();
    if delta <= release {
        Some(SnapMatch { delta, ..m })
    } else {
        None
    }
}

/// 拖動整格：回傳（吸附後的矩形、水平命中、垂直命中）。
/// `sticky_*` 帶上一幀的命中，讓吸附在放開門檻內保持不彈。
pub fn resolve_move(
    proposed: Rect,
    targets: &[Rect],
    work: Option<Rect>,
    spacing: f32,
    engage: f32,
    release: f32,
    sticky_h: Option<SnapMatch>,
    sticky_v: Option<SnapMatch>,
) -> (Rect, Option<SnapMatch>, Option<SnapMatch>) {
    let horizontal = sticky_hold(proposed.min.x, release, sticky_h, true)
        .or_else(|| resolve_best(proposed, targets, work, spacing, engage, true));
    let vertical = sticky_hold(proposed.min.y, release, sticky_v, false)
        .or_else(|| resolve_best(proposed, targets, work, spacing, engage, false));
    let out = Rect::from_min_size(
        Pos2::new(
            horizontal.map(|m| m.resolved_origin).unwrap_or(proposed.min.x),
            vertical.map(|m| m.resolved_origin).unwrap_or(proposed.min.y),
        ),
        Vec2::new(proposed.width(), proposed.height()),
    );
    (out, horizontal, vertical)
}

/// 縮放單一方向的邊：回傳命中的吸附（呼叫方自行把邊移到 `coordinate`）。
pub fn resolve_resize_edge(
    proposed: Rect,
    source_edge: Edge,
    targets: &[Rect],
    work: Option<Rect>,
    spacing: f32,
    threshold: f32,
) -> Option<SnapMatch> {
    let mut best: Option<Candidate> = None;
    for t in targets {
        evaluate_against_target(proposed, *t, spacing, source_edge, threshold, &mut best);
    }
    if let Some(w) = work {
        let coordinate = match source_edge {
            Edge::Left => w.min.x,
            Edge::Right => w.max.x,
            Edge::Top => w.min.y,
            Edge::Bottom => w.max.y,
        };
        consider(candidate(proposed, source_edge, source_edge, coordinate, false, 0, 0.0, 0.0), threshold, &mut best);
    }
    best.map(|c| c.m)
}

#[cfg(test)]
mod box_snap_tests {
    // 對照 DeskBox tests/DeskBox.Tests/WidgetSnapCalculatorTests.cs 的同一組案例。
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
    }

    fn target() -> Rect {
        rect(202.0, 202.0, 100.0, 100.0)
    }

    fn mv(p: Rect) -> (Rect, Option<SnapMatch>, Option<SnapMatch>) {
        resolve_move(p, &[target()], None, SNAP_SPACING, SNAP_ENGAGE, SNAP_RELEASE, None, None)
    }

    #[test]
    fn move_right_edge_keeps_gap_before_target() {
        let (b, h, _) = mv(rect(96.0, 220.0, 100.0, 60.0));
        assert_eq!(b.min.x, 97.0);
        let m = h.expect("horizontal");
        assert_eq!(m.source, Edge::Right);
        assert_eq!(m.target, Edge::Left);
        assert!(m.uses_spacing);
        assert_eq!(m.coordinate, 197.0);
    }

    #[test]
    fn move_left_edge_keeps_gap_after_target() {
        let t = rect(0.0, 20.0, 100.0, 100.0);
        let (b, h, _) = resolve_move(rect(104.0, 40.0, 100.0, 60.0), &[t], None, 5.0, 8.0, 12.0, None, None);
        assert_eq!(b.min.x, 105.0);
        let m = h.expect("h");
        assert_eq!(m.source, Edge::Left);
        assert_eq!(m.target, Edge::Right);
        assert!(m.uses_spacing);
    }

    #[test]
    fn move_bottom_edge_keeps_gap_above_target() {
        let (b, _, v) = mv(rect(220.0, 96.0, 60.0, 100.0));
        assert_eq!(b.min.y, 97.0);
        let m = v.expect("v");
        assert_eq!(m.source, Edge::Bottom);
        assert_eq!(m.target, Edge::Top);
        assert!(m.uses_spacing);
    }

    #[test]
    fn move_top_edge_keeps_gap_below_target() {
        let t = rect(20.0, 0.0, 100.0, 100.0);
        let (b, _, v) = resolve_move(rect(40.0, 104.0, 60.0, 100.0), &[t], None, 5.0, 8.0, 12.0, None, None);
        assert_eq!(b.min.y, 105.0);
        let m = v.expect("v");
        assert_eq!(m.source, Edge::Top);
        assert_eq!(m.target, Edge::Bottom);
    }

    #[test]
    fn move_same_edge_alignment_adds_no_spacing() {
        let (b, h, _) = mv(rect(205.0, 220.0, 80.0, 60.0));
        assert_eq!(b.min.x, 202.0);
        let m = h.expect("h");
        assert_eq!(m.source, Edge::Left);
        assert_eq!(m.target, Edge::Left);
        assert!(!m.uses_spacing);
    }

    #[test]
    fn move_work_area_edges_zero_gap() {
        let (b, h, v) = resolve_move(
            rect(901.0, 701.0, 100.0, 100.0),
            &[],
            Some(rect(0.0, 0.0, 1000.0, 800.0)),
            5.0,
            8.0,
            12.0,
            None,
            None,
        );
        assert_eq!(b.min.x, 900.0);
        assert_eq!(b.min.y, 700.0);
        assert!(h.is_some() && v.is_some());
    }

    #[test]
    fn move_sticky_holds_until_release_threshold() {
        let (_, engaged, _) = mv(rect(96.0, 220.0, 100.0, 60.0));
        let sticky = engaged.expect("engaged");
        let (held, h1, _) = resolve_move(rect(108.0, 220.0, 100.0, 60.0), &[target()], None, 5.0, 8.0, 12.0, Some(sticky), None);
        let (rel, h2, _) = resolve_move(rect(110.0, 220.0, 100.0, 60.0), &[target()], None, 5.0, 8.0, 12.0, Some(sticky), None);
        assert_eq!(held.min.x, 97.0);
        assert!(h1.is_some());
        assert_eq!(rel.min.x, 110.0);
        assert!(h2.is_none());
    }

    #[test]
    fn resize_right_edge_uses_gap() {
        let m = resolve_resize_edge(rect(96.0, 220.0, 100.0, 60.0), Edge::Right, &[target()], None, 5.0, 8.0).expect("m");
        assert_eq!(m.coordinate, 197.0);
        assert!(m.uses_spacing);
    }
}
