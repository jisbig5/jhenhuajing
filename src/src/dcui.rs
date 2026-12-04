//! DeckCraft 風格的功能區（Ribbon）與圖示系統。
//!
//! 移植自 GitHub `ildrm/deckcraft` 的：
//!   - `crates/ui-egui/src/ribbon.rs`（tab 列＋白卡＋分組版面）
//!   - `crates/ui-egui/src/widgets.rs`（big_button / small_button / icon_toggle / group / rows）
//!   - `crates/ui-egui/src/icons.rs` + `icons/{draw,geometry}.rs`（24×24 格線、純程式畫線圖示）
//!
//! 設計精髓（照原碼，非猜測）：
//!   1. 圖示一律用 egui painter 基本圖元在 24×24 設計格上「畫線」，不靠 emoji／PNG。
//!      墨色吃主題 text 色，1~2 個固定強調色（藍/橘/綠/紫/金）；停用時全部降為 35% alpha。
//!   2. 大鈕 30px 圖示在上、一至兩行 11px 標籤在下；寬＝文字寬＋10，最小 40；高＝RIBBON_H-2。
//!   3. 小鈕 17px 圖示＋單行 12px 標籤，總高 22；icon_toggle 24×22；分組是內容＋右側細分隔線。
//!   4. RIBBON_H=66，卡片圓角 10、內縮 10×5，三態背景（selected/pressed/hover）。
//!
//! 本模組只服務文件模式，與圖片模式的 `crate::icons`／`kwribbon` 完全無關，互不寫入。

use egui::{
    Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke,
    pos2, vec2,
};
#[cfg(test)]
use egui::{Align2, FontId, Response, Sense, Ui};
use egui::epaint::{Mesh, PathShape};
use std::f32::consts::PI;

#[cfg(test)]
/// 功能區內容高度（照 deckcraft widgets.rs::RIBBON_H）。
pub const RIBBON_H: f32 = 66.0;

// ── 強調色（照 deckcraft icons.rs，固定不隨主題，停用時才降 alpha）──────────
const BLUE: Color32 = Color32::from_rgb(0x2E, 0x6F, 0xD8);
const ORANGE: Color32 = Color32::from_rgb(0xF2, 0x6B, 0x1D);
const GREEN: Color32 = Color32::from_rgb(0x2E, 0xA3, 0x6F);
const PURPLE: Color32 = Color32::from_rgb(0x8A, 0x5C, 0xD8);
const RED: Color32 = Color32::from_rgb(0xD8, 0x3F, 0x6B);
const GOLD: Color32 = Color32::from_rgb(0xE3, 0xB2, 0x1C);
#[cfg(test)]
const DARK: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);

// ── 幾何工具（照 deckcraft icons/geometry.rs）──────────────────────────────
type P2 = (f32, f32);
type Box4 = (f32, f32, f32, f32);

/// 邏輯顏色：K=墨色、B/O/G/PU/R/Y=強調色、W=白、N=透明。
#[derive(Clone, Copy)]
enum C {
    Ink(f32),
    Acc(Color32, f32),
    White,
    None,
}
impl C {
    fn a(self, f: f32) -> C {
        match self {
            C::Ink(a) => C::Ink(a * f),
            C::Acc(c, a) => C::Acc(c, a * f),
            other => other,
        }
    }
}
const K: C = C::Ink(1.0);
const B: C = C::Acc(BLUE, 1.0);
const O: C = C::Acc(ORANGE, 1.0);
const G: C = C::Acc(GREEN, 1.0);
const PU: C = C::Acc(PURPLE, 1.0);
const R: C = C::Acc(RED, 1.0);
const Y: C = C::Acc(GOLD, 1.0);
#[cfg(test)]
const D: C = C::Acc(DARK, 1.0);
const W: C = C::White;
const N: C = C::None;
fn t(c: C) -> C {
    c.a(0.25)
}

#[derive(Clone, Copy)]
enum Glyph {
    Plus,
    Cross,
    Check,
}

fn rad(deg: f32) -> f32 {
    deg * PI / 180.0
}
fn arc_pts(c: P2, rx: f32, ry: f32, a0: f32, a1: f32) -> Vec<P2> {
    let n = (((a1 - a0).abs() / 9.0).ceil() as usize).max(4);
    (0..=n)
        .map(|i| {
            let a = rad(a0 + (a1 - a0) * i as f32 / n as f32);
            (c.0 + rx * a.cos(), c.1 + ry * a.sin())
        })
        .collect()
}
fn cubic_pts(p0: P2, p1: P2, p2: P2, p3: P2, n: usize) -> Vec<P2> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (
                a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
                a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
            )
        })
        .collect()
}
fn quad_pts(p0: P2, p1: P2, p2: P2, n: usize) -> Vec<P2> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            (
                u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            )
        })
        .collect()
}
fn round_pts(pts: &[P2], r: f32, closed: bool) -> Vec<P2> {
    let n = pts.len();
    if n < 3 || r <= 0.0 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 6);
    for i in 0..n {
        let cur = pts[i];
        let interior = closed || (i > 0 && i + 1 < n);
        if !interior {
            out.push(cur);
            continue;
        }
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let d1 = ((prev.0 - cur.0).powi(2) + (prev.1 - cur.1).powi(2)).sqrt();
        let d2 = ((next.0 - cur.0).powi(2) + (next.1 - cur.1).powi(2)).sqrt();
        if d1 < 1e-4 || d2 < 1e-4 {
            out.push(cur);
            continue;
        }
        let rr = r.min(d1 * 0.5).min(d2 * 0.5);
        let a = (
            cur.0 + (prev.0 - cur.0) / d1 * rr,
            cur.1 + (prev.1 - cur.1) / d1 * rr,
        );
        let b = (
            cur.0 + (next.0 - cur.0) / d2 * rr,
            cur.1 + (next.1 - cur.1) / d2 * rr,
        );
        out.extend(quad_pts(a, cur, b, 4));
    }
    out
}
fn rrect_pts(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<P2> {
    round_pts(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], r, true)
}
fn star_pts(c: P2, ro: f32, ri: f32, n: usize, rot: f32) -> Vec<P2> {
    (0..n * 2)
        .map(|i| {
            let r = if i % 2 == 0 { ro } else { ri };
            let a = rad(rot - 90.0 + i as f32 * 180.0 / n as f32);
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}
fn tf(c: P2, ang: f32, pts: &[P2]) -> Vec<P2> {
    let (s, co) = rad(ang).sin_cos();
    pts.iter()
        .map(|&(u, v)| (c.0 + u * co - v * s, c.1 + u * s + v * co))
        .collect()
}

fn point_in_tri(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let d1 = (p.x - b.x) * (a.y - b.y) - (a.x - b.x) * (p.y - b.y);
    let d2 = (p.x - c.x) * (b.y - c.y) - (b.x - c.x) * (p.y - c.y);
    let d3 = (p.x - a.x) * (c.y - a.y) - (c.x - a.x) * (p.y - a.y);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}
fn triangulate(pts: &[Pos2]) -> Vec<[u32; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let area: f32 = (0..n)
        .map(|i| {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            a.x * b.y - b.x * a.y
        })
        .sum();
    if area < 0.0 {
        idx.reverse();
    }
    let mut tris = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let mut ear = None;
        for i in 0..idx.len() {
            let a = pts[idx[(i + idx.len() - 1) % idx.len()]];
            let b = pts[idx[i]];
            let c = pts[idx[(i + 1) % idx.len()]];
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross <= 1e-6 {
                continue;
            }
            let contains = idx
                .iter()
                .any(|&j| j != idx[i] && j != idx[(i + idx.len() - 1) % idx.len()] && j != idx[(i + 1) % idx.len()] && point_in_tri(pts[j], a, b, c));
            if !contains {
                ear = Some(i);
                break;
            }
        }
        match ear {
            Some(i) => {
                let ia = idx[(i + idx.len() - 1) % idx.len()];
                let ib = idx[i];
                let ic = idx[(i + 1) % idx.len()];
                tris.push([ia as u32, ib as u32, ic as u32]);
                idx.remove(i);
            }
            None => break,
        }
    }
    if let [a, b, c] = idx[..] {
        tris.push([a as u32, b as u32, c as u32]);
    }
    tris
}

/// 畫筆：所有圖示都在 24×24 設計格上座標，`k` 換算到實際像素。
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    k: f32,
    sw: f32,
    ink: Color32,
    dis: bool,
}
impl<'a> Pen<'a> {
    fn pt(&self, (x, y): P2) -> Pos2 {
        pos2(self.o.x + x * self.k, self.o.y + y * self.k)
    }
    fn v(&self, pts: &[P2]) -> Vec<Pos2> {
        pts.iter().map(|&p| self.pt(p)).collect()
    }
    fn col(&self, c: C) -> Color32 {
        let dim = if self.dis { 0.35 } else { 1.0 };
        match c {
            C::Ink(a) => self.ink.gamma_multiply(a * dim),
            C::Acc(col, a) => {
                if self.dis {
                    self.ink.gamma_multiply(a * dim)
                } else {
                    col.gamma_multiply(a)
                }
            }
            C::White => {
                if self.dis {
                    self.ink.gamma_multiply(0.6)
                } else {
                    Color32::WHITE
                }
            }
            C::None => Color32::TRANSPARENT,
        }
    }
    fn stroke(&self, c: C, w: f32) -> Stroke {
        Stroke::new(self.sw * w, self.col(c))
    }
    fn line_w(&self, pts: &[P2], c: C, w: f32) {
        if pts.len() < 2 {
            return;
        }
        let col = self.col(c);
        if col == Color32::TRANSPARENT {
            return;
        }
        let v = self.v(pts);
        if let [a, b] = v[..] {
            let d = b - a;
            let len = d.length();
            let r = self.sw * w * 0.5;
            if len < 1e-3 {
                self.p.circle_filled(a, r, col);
                return;
            }
            let ang = d.y.atan2(d.x);
            let mut cap = Vec::with_capacity(20);
            for (c, start) in [(b, ang - PI * 0.5), (a, ang + PI * 0.5)] {
                for i in 0..=8 {
                    let tt = start + PI * i as f32 / 8.0;
                    cap.push(c + vec2(tt.cos(), tt.sin()) * r);
                }
            }
            self.p.add(PathShape::convex_polygon(cap, col, Stroke::NONE));
            return;
        }
        self.p.add(PathShape::line(v, Stroke::new(self.sw * w, col)));
    }
    fn line(&self, pts: &[P2], c: C) {
        self.line_w(pts, c, 1.0);
    }
    fn seg(&self, a: P2, b: P2, c: C) {
        self.line_w(&[a, b], c, 1.0);
    }
    fn seg_w(&self, a: P2, b: P2, c: C, w: f32) {
        self.line_w(&[a, b], c, w);
    }
    fn rline(&self, pts: &[P2], r: f32, c: C) {
        self.line(&round_pts(pts, r, false), c);
    }
#[cfg(test)]
    fn rline_w(&self, pts: &[P2], r: f32, c: C, w: f32) {
        self.line_w(&round_pts(pts, r, false), c, w);
    }
    fn dashed(&self, pts: &[P2], c: C, dash: f32, gap: f32) {
        let v = self.v(pts);
        self.p
            .extend(Shape::dashed_line(&v, self.stroke(c, 1.0), dash * self.k, gap * self.k));
    }
#[cfg(test)]
    fn dashed_w(&self, pts: &[P2], c: C, dash: f32, gap: f32, w: f32) {
        let v = self.v(pts);
        self.p
            .extend(Shape::dashed_line(&v, self.stroke(c, w), dash * self.k, gap * self.k));
    }
    fn shape_w(&self, pts: &[P2], fill: C, stroke: C, w: f32) {
        if pts.len() < 3 {
            return;
        }
        let v = self.v(pts);
        let fc = self.col(fill);
        if fc != Color32::TRANSPARENT {
            let mut mesh = Mesh::default();
            for &p in &v {
                mesh.colored_vertex(p, fc);
            }
            for [a, b, c] in triangulate(&v) {
                mesh.add_triangle(a, b, c);
            }
            self.p.add(Shape::mesh(mesh));
            if matches!(stroke, C::None) {
                self.p.add(PathShape::closed_line(
                    v.clone(),
                    Stroke::new(0.6_f32.min(self.sw * 0.5), fc),
                ));
            }
        }
        let sc = self.col(stroke);
        if sc != Color32::TRANSPARENT {
            self.p.add(PathShape::closed_line(v, Stroke::new(self.sw * w, sc)));
        }
    }
    fn shape(&self, pts: &[P2], fill: C, stroke: C) {
        self.shape_w(pts, fill, stroke, 1.0);
    }
    fn rshape(&self, pts: &[P2], r: f32, fill: C, stroke: C) {
        self.shape(&round_pts(pts, r, true), fill, stroke);
    }
    fn poly(&self, pts: &[P2], fill: C, stroke: C) {
        self.poly_w(pts, fill, stroke, 1.0);
    }
    fn poly_w(&self, pts: &[P2], fill: C, stroke: C, w: f32) {
        let v = self.v(pts);
        self.p
            .add(PathShape::convex_polygon(v, self.col(fill), self.stroke(stroke, w)));
    }
    fn rect(&self, b: Box4, r: f32, fill: C, stroke: C) {
        let rect = Rect::from_min_max(self.pt((b.0, b.1)), self.pt((b.2, b.3)));
        self.p.rect(rect, Rounding::same((r * self.k) as f32), self.col(fill), self.stroke(stroke, 1.0));
    }
    fn circle(&self, c: P2, r: f32, fill: C, stroke: C) {
        self.p.circle(self.pt(c), r * self.k, self.col(fill), self.stroke(stroke, 1.0));
    }
    fn dot(&self, c: P2, r: f32, fill: C) {
        self.p.circle_filled(self.pt(c), r * self.k, self.col(fill));
    }
#[cfg(test)]
    fn arc(&self, c: P2, r: f32, a0: f32, a1: f32, col: C) {
        self.line(&arc_pts(c, r, r, a0, a1), col);
    }
    fn head(&self, tip: P2, dir: f32, size: f32, c: C) {
        let (s, co) = rad(dir).sin_cos();
        let hw = size * 0.62;
        let back = (tip.0 - co * size, tip.1 - s * size);
        self.poly(&[tip, (back.0 - s * hw, back.1 + co * hw), (back.0 + s * hw, back.1 - co * hw)], c, N);
    }
    fn head_size(&self) -> f32 {
        (2.2 * self.sw / self.k).max(3.6)
    }
    fn arrow(&self, a: P2, b: P2, c: C) {
        let dir = (b.1 - a.1).atan2(b.0 - a.0);
        let hs = self.head_size();
        let end = (b.0 - dir.cos() * hs * 0.7, b.1 - dir.sin() * hs * 0.7);
        self.seg(a, end, c);
        self.head(b, dir.to_degrees(), hs, c);
    }
    fn arc_arrow(&self, c: P2, r: f32, a0: f32, a1: f32, col: C) {
        let hs = self.head_size();
        let sign = if a1 >= a0 { 1.0 } else { -1.0 };
        let back = (hs * 0.6 / r).to_degrees() * sign;
        self.line(&arc_pts(c, r, r, a0, a1 - back), col);
        let tip_a = rad(a1);
        let tip = (c.0 + r * tip_a.cos(), c.1 + r * tip_a.sin());
        let dir = a1 + 90.0 * sign - (hs * 0.5 / r).to_degrees() * sign;
        self.head(tip, dir, hs, col);
    }
    fn curve(&self, p0: P2, p1: P2, p2: P2, p3: P2, c: C) {
        self.line(&cubic_pts(p0, p1, p2, p3, 24), c);
    }
#[cfg(test)]
    fn text(&self, s: &str, at: P2, size: f32, c: C) {
        self.p.text(self.pt(at), Align2::CENTER_CENTER, s, FontId::proportional(size * self.k), self.col(c));
    }
    fn badge(&self, c: P2, r: f32, fill: C, glyph: Glyph) {
        let gc = if self.dis {
            self.circle(c, r, N, fill);
            K
        } else {
            self.circle(c, r, fill, N);
            W
        };
        let g = r * 0.5;
        let w = 0.95;
        match glyph {
            Glyph::Plus => {
                self.seg_w((c.0 - g, c.1), (c.0 + g, c.1), gc, w);
                self.seg_w((c.0, c.1 - g), (c.0, c.1 + g), gc, w);
            }
            Glyph::Cross => {
                let g = g * 0.85;
                self.seg_w((c.0 - g, c.1 - g), (c.0 + g, c.1 + g), gc, w);
                self.seg_w((c.0 + g, c.1 - g), (c.0 - g, c.1 + g), gc, w);
            }
            Glyph::Check => {
                self.line_w(&[(c.0 - g, c.1 + 0.1), (c.0 - g * 0.25, c.1 + g * 0.75), (c.0 + g, c.1 - g * 0.6)], gc, w);
            }
        }
    }
#[cfg(test)]
    fn frame(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.rect((x0, y0, x1, y1), 1.5, N, K);
    }
    /// 文件頁：右上折角的紙張。
    fn page(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: C, stroke: C) {
        let f = ((x1 - x0) * 0.32).min(5.0);
        self.rshape(&[(x0, y0), (x1 - f, y0), (x1, y0 + f), (x1, y1), (x0, y1)], 1.2, fill, stroke);
        self.line(&[(x1 - f, y0), (x1 - f, y0 + f), (x1, y0 + f)], stroke);
    }
    fn magnifier(&self, c: P2, r: f32, lens_fill: C, col: C) {
        self.circle(c, r, lens_fill, col);
        let d = r * 0.707;
        self.seg_w((c.0 + d + 0.6, c.1 + d + 0.6), (c.0 + r * 1.55, c.1 + r * 1.55), col, 1.5);
    }
    fn star(&self, c: P2, ro: f32, fill: C, stroke: C) {
        self.shape(&star_pts(c, ro, ro * 0.47, 5, 0.0), fill, stroke);
    }
    fn gear(&self, c: P2, ro: f32, ri: f32, teeth: usize, fill: C, stroke: C) {
        let step = 360.0 / teeth as f32;
        let mut pts = Vec::with_capacity(teeth * 4);
        for i in 0..teeth {
            let base = i as f32 * step;
            for (a, r) in [(-0.3, ri), (-0.17, ro), (0.17, ro), (0.3, ri)] {
                let ang = rad(base + a * step);
                pts.push((c.0 + r * ang.cos(), c.1 + r * ang.sin()));
            }
        }
        self.shape(&pts, fill, stroke);
    }
    fn tool(&self, (tip, ang): (P2, f32), (len, hw, cone): (f32, f32, f32), body: C, lead: C, (cap_len, cap): (f32, C)) {
        let m = |pts: &[P2]| tf(tip, ang, pts);
        self.poly(&m(&[(0.0, 0.0), (cone, -hw), (cone, hw)]), N, K);
        self.poly(&m(&[(0.0, 0.0), (cone * 0.42, -hw * 0.42), (cone * 0.42, hw * 0.42)]), lead, N);
        self.poly(&m(&[(cone, -hw), (len - cap_len, -hw), (len - cap_len, hw), (cone, hw)]), body, K);
        if cap_len > 0.0 {
            self.poly(&m(&[(len - cap_len, -hw), (len, -hw), (len, hw), (len - cap_len, hw)]), cap, K);
        }
    }
#[cfg(test)]
    fn letter_a(&self, x0: f32, top: f32, x1: f32, bottom: f32, c: C, w: f32) {
        let mx = (x0 + x1) * 0.5;
        self.line_w(&[(x0, bottom), (mx, top), (x1, bottom)], c, w);
        let f = 0.62;
        let y = top + (bottom - top) * f;
        let dx = (x1 - x0) * 0.5 * f;
        self.seg_w((mx - dx, y), (mx + dx, y), c, w);
    }
}

// ── 圖示枚舉（只留文件模式會用到的，畫法照 deckcraft icons.rs/draw.rs）──────
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    OpenFolder,
    File,
    NewFile,
    Save,
    Copy,
    Cut,
    Paste,
    Delete,
    Rename,
    Search,
    Star,
    Gear,
    Plus,
    Minus,
    Check,
    Close,
    Lock,
    Unlock,
    Grid,
    List,
    Home,
    Export,
    Info,
    Help,
    Image,
    Refresh,
    Undo,
    More,
    Eye,
    Link,
    Group,
    ChevronDown,
    ChevronRight,
    ZoomIn,
    ZoomOut,
    Archive,
    Layers,
    Box,
    Pen,
    Clock,
}

fn stroke_width(size: f32) -> f32 {
    let t = ((size - 16.0) / 16.0).clamp(0.0, 1.0);
    (size / (16.0 + 4.0 * t)).max(1.0)
}

/// 把 `icon` 畫進 `rect`（照 deckcraft icons.rs::paint）。
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, ink: Color32, disabled: bool) {
    let size = rect.width().min(rect.height());
    if !size.is_finite() || size <= 0.5 {
        return;
    }
    let origin = rect.center() - vec2(size * 0.5, size * 0.5);
    let pen = Pen {
        p: painter,
        o: origin,
        k: size / 24.0,
        sw: stroke_width(size),
        ink,
        dis: disabled,
    };
    draw(&pen, icon);
}

fn draw(p: &Pen<'_>, icon: Icon) {
    use Icon as I;
    match icon {
        I::Folder => {
            p.rshape(&[(2.5, 4.5), (9.0, 4.5), (11.0, 7.0), (21.5, 7.0), (21.5, 19.5), (2.5, 19.5)], 1.2, t(Y), K);
            p.rshape(&[(2.5, 10.0), (21.5, 10.0), (21.5, 19.5), (2.5, 19.5)], 1.2, Y.a(0.6), K);
        }
        I::OpenFolder => {
            p.rline(&[(18.5, 9.0), (18.5, 6.5), (10.0, 6.5), (8.0, 4.0), (2.5, 4.0), (2.5, 19.5), (18.0, 19.5)], 1.0, K);
            p.rline(&[(2.5, 19.5), (6.0, 10.0), (22.0, 10.0), (18.0, 19.5)], 1.0, K);
        }
        I::File => {
            p.page(4.5, 2.0, 19.5, 22.0, N, K);
            p.seg((8.0, 12.5), (16.0, 12.5), B);
            p.seg((8.0, 16.5), (14.0, 16.5), B);
        }
        I::NewFile => {
            p.rline(&[(14.0, 2.5), (5.0, 2.5), (5.0, 21.5), (19.0, 21.5), (19.0, 7.5), (14.0, 2.5), (14.0, 7.5), (19.0, 7.5)], 0.8, K);
            p.badge((18.0, 18.0), 4.6, G, Glyph::Plus);
        }
        I::Save => {
            p.rshape(&[(3.0, 3.0), (17.5, 3.0), (21.0, 6.5), (21.0, 21.0), (3.0, 21.0)], 1.5, t(B), B);
            p.rect((7.0, 3.0, 15.0, 8.5), 0.6, N, B);
            p.rect((6.5, 13.0, 17.5, 21.0), 0.8, N, B);
        }
        I::Copy => {
            p.rline(&[(8.0, 16.0), (3.0, 16.0), (3.0, 2.5), (14.0, 2.5), (14.0, 7.0)], 1.5, K);
            p.rect((8.0, 7.5, 20.5, 21.5), 1.5, t(B), B);
            p.seg((11.0, 12.5), (17.5, 12.5), B);
            p.seg((11.0, 16.5), (16.0, 16.5), B);
        }
        I::Cut => {
            p.seg((8.6, 14.6), (16.5, 2.5), K);
            p.seg((15.4, 14.6), (7.5, 2.5), K);
            p.circle((6.8, 17.6), 3.3, N, O);
            p.circle((17.2, 17.6), 3.3, N, O);
            p.dot((12.0, 9.4), 1.0, K);
        }
        I::Paste => {
            p.rline(&[(10.5, 21.5), (3.5, 21.5), (3.5, 4.5), (17.0, 4.5), (17.0, 9.0)], 2.0, K);
            p.rect((7.0, 2.5, 13.5, 6.5), 1.2, Y, K);
            p.rect((10.5, 10.0, 21.0, 22.0), 1.2, t(B), B);
            p.seg((13.0, 14.0), (18.5, 14.0), B);
            p.seg((13.0, 18.0), (17.0, 18.0), B);
        }
        I::Delete => {
            p.rline(&[(4.0, 6.5), (20.0, 6.5)], 1.0, K);
            p.rline(&[(9.0, 6.5), (9.0, 4.0), (15.0, 4.0), (15.0, 6.5)], 1.0, K);
            p.rline(&[(6.0, 6.5), (7.0, 21.0), (17.0, 21.0), (18.0, 6.5)], 1.2, K);
            p.seg((10.0, 10.0), (10.0, 17.5), R);
            p.seg((14.0, 10.0), (14.0, 17.5), R);
        }
        I::Rename | I::Pen => {
            p.tool(((3.5, 20.5), -45.0), (22.0, 2.6, 5.0), Y, K, (3.5, R));
        }
        I::Search => p.magnifier((10.0, 10.0), 6.5, N, K),
        I::Star => p.star((12.0, 12.8), 10.0, t(Y), Y),
        I::Gear => {
            p.gear((12.0, 12.0), 9.8, 7.3, 8, N, K);
            p.circle((12.0, 12.0), 3.0, N, K);
        }
        I::Plus => {
            p.seg((12.0, 4.5), (12.0, 19.5), K);
            p.seg((4.5, 12.0), (19.5, 12.0), K);
        }
        I::Minus => p.seg((4.5, 12.0), (19.5, 12.0), K),
        I::Check => p.line_w(&[(4.0, 12.5), (9.5, 18.0), (20.0, 6.5)], G, 1.3),
        I::Close => {
            p.seg_w((5.5, 5.5), (18.5, 18.5), K, 1.1);
            p.seg_w((18.5, 5.5), (5.5, 18.5), K, 1.1);
        }
        I::Lock => {
            let mut sh = vec![(7.5, 10.5), (7.5, 8.0)];
            sh.extend(arc_pts((12.0, 8.0), 4.5, 4.5, 180.0, 360.0));
            sh.push((16.5, 10.5));
            p.line(&sh, K);
            p.rect((5.5, 10.0, 18.5, 20.5), 1.5, t(O), O);
            p.dot((12.0, 15.0), 1.4, O);
        }
        I::Unlock => {
            let mut sh = vec![(8.0, 10.5), (8.0, 7.0)];
            sh.extend(arc_pts((13.0, 7.0), 4.5, 4.5, 180.0, 360.0));
            p.line(&sh, K);
            p.rect((5.5, 10.0, 18.5, 20.5), 1.5, t(G), G);
        }
        I::Grid => {
            for (x, y) in [(3.0, 3.0), (13.0, 3.0), (3.0, 13.0), (13.0, 13.0)] {
                p.rect((x, y, x + 8.0, y + 8.0), 1.5, N, K);
            }
        }
        I::List => {
            for y in [5.5, 12.0, 18.5] {
                p.dot((4.5, y), 1.5, K);
                p.seg((9.0, y), (21.0, y), K);
            }
        }
        I::Home => {
            p.rect((10.0, 14.5, 14.0, 21.0), 0.8, B, N);
            p.line(&[(2.5, 11.5), (12.0, 3.0), (21.5, 11.5)], K);
            p.rline(&[(5.0, 9.5), (5.0, 21.0), (19.0, 21.0), (19.0, 9.5)], 1.2, K);
        }
        I::Export => {
            p.rline(&[(15.0, 8.5), (15.0, 2.5), (3.0, 2.5), (3.0, 21.5), (15.0, 21.5), (15.0, 15.5)], 1.5, K);
            p.arrow((8.5, 12.0), (22.0, 12.0), B);
        }
        I::Info => {
            p.circle((12.0, 12.0), 9.8, N, K);
            p.dot((12.0, 7.3), 1.3, B);
            p.seg((12.0, 10.8), (12.0, 17.5), B);
        }
        I::Help => {
            p.circle((12.0, 12.0), 9.8, N, K);
            let mut q = arc_pts((12.0, 9.4), 3.2, 3.0, 180.0, 400.0);
            q.push((12.0, 13.0));
            p.line(&q, B);
            p.dot((12.0, 17.3), 1.3, B);
        }
        I::Image => {
            p.rect((2.5, 4.0, 21.5, 20.0), 1.5, N, K);
            p.circle((16.0, 9.0), 1.8, N, Y);
            p.line(&[(2.5, 17.5), (8.5, 11.0), (14.0, 16.5), (16.5, 14.0), (21.5, 18.5)], G);
        }
        I::Refresh => {
            p.arc_arrow((12.0, 12.0), 8.0, -30.0, 250.0, B);
        }
        I::Undo => {
            p.arc_arrow((13.0, 13.0), 6.0, -30.0, -290.0, K);
            p.seg((13.0, 7.0), (6.0, 7.0), K);
        }
        I::More => {
            for x in [5.0, 12.0, 19.0] {
                p.dot((x, 12.0), 1.9, K);
            }
        }
        I::Eye => {
            p.curve((2.5, 12.0), (7.0, 5.0), (17.0, 5.0), (21.5, 12.0), K);
            p.curve((2.5, 12.0), (7.0, 19.0), (17.0, 19.0), (21.5, 12.0), K);
            p.circle((12.0, 12.0), 3.2, t(B), B);
        }
        I::Link => {
            let link = |c: P2, col: C| {
                let local = rrect_pts(-5.5, -2.8, 5.5, 2.8, 2.8);
                p.shape(&tf(c, -45.0, &local), N, col);
            };
            link((8.5, 15.5), K);
            link((15.5, 8.5), K);
        }
        I::Group => {
            p.dashed(&[(2.5, 2.5), (21.5, 2.5), (21.5, 21.5), (2.5, 21.5), (2.5, 2.5)], B, 2.0, 1.6);
            p.rect((5.5, 5.5, 13.0, 13.0), 0.8, t(G), G);
            p.circle((15.5, 15.5), 4.3, t(O), O);
        }
        I::ChevronDown => p.line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], K),
        I::ChevronRight => p.line(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], K),
        I::ZoomIn | I::ZoomOut => {
            p.magnifier((10.0, 10.0), 7.0, N, K);
            p.seg((7.0, 10.0), (13.0, 10.0), K);
            if icon == I::ZoomIn {
                p.seg((10.0, 7.0), (10.0, 13.0), K);
            }
        }
        I::Archive => {
            p.rect((2.5, 3.0, 21.5, 8.0), 1.0, t(B), B);
            p.rect((2.5, 8.0, 21.5, 21.0), 1.2, N, K);
            p.rect((9.5, 12.0, 14.5, 16.5), 0.8, t(Y), Y);
        }
        I::Layers => {
            p.poly(&[(12.0, 2.5), (21.5, 7.5), (12.0, 12.5), (2.5, 7.5)], t(B), B);
            p.line(&[(2.5, 12.0), (12.0, 17.0), (21.5, 12.0)], G);
            p.line(&[(2.5, 16.5), (12.0, 21.5), (21.5, 16.5)], O);
        }
        I::Box => {
            p.poly(&[(12.0, 2.5), (21.0, 7.0), (21.0, 17.0), (12.0, 21.5), (3.0, 17.0), (3.0, 7.0)], t(PU), PU);
            p.line(&[(3.0, 7.0), (12.0, 12.0), (21.0, 7.0)], K);
            p.seg((12.0, 12.0), (12.0, 21.5), K);
        }
        I::Clock => {
            p.circle((12.0, 12.0), 9.5, N, K);
            p.seg((12.0, 12.0), (12.0, 6.5), B);
            p.seg((12.0, 12.0), (16.5, 14.0), B);
        }
    }
}

// ── Ribbon widgets（照 deckcraft widgets.rs）───────────────────────────────

#[cfg(test)]
/// 三態背景：選取 > 按下 > 懸停。
fn bg(ui: &Ui, r: &Response, selected: bool, hover: Color32, pressed: Color32, sel: Color32) -> Option<Color32> {
    if !r.sense.click && !r.sense.drag {
        return None;
    }
    if selected {
        Some(sel)
    } else if r.is_pointer_button_down_on() {
        Some(pressed)
    } else if r.hovered() && ui.is_enabled() {
        Some(hover)
    } else {
        None
    }
}

#[cfg(test)]
fn wrap_label(label: &str) -> Vec<String> {
    if let Some((a, b)) = label.split_once('\n') {
        return vec![a.to_string(), b.to_string()];
    }
    vec![label.to_string()]
}

#[cfg(test)]
/// 大鈕：30px 圖示在上、一至兩行 11px 標籤在下（照 big_button_ex）。
/// `ink` 為主題墨色，`hover/sel` 為三態底色。回傳點擊Response。
pub fn big_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    ink: Color32,
    enabled: bool,
    selected: bool,
    hover: Color32,
    sel: Color32,
) -> Response {
    let font = FontId::proportional(11.0);
    let lines = wrap_label(label);
    let text_w = lines
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), ink).size().x)
        .fold(0.0f32, f32::max);
    let w = (text_w + 10.0).max(40.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, RIBBON_H - 2.0), if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter_at(rect.expand(1.0));
    if let Some(c) = bg(ui, &resp, selected, hover, hover, sel) {
        painter.rect_filled(rect, Rounding::same(4.0), c);
    }
    let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 19.0), vec2(30.0, 30.0));
    paint(&painter, icon_rect, icon, ink, !enabled);
    let col = if enabled { ink } else { ink.gamma_multiply(0.4) };
    let mut y = rect.min.y + 39.0;
    for l in &lines {
        let lw = painter.layout_no_wrap(l.clone(), font.clone(), col).size().x;
        painter.text(pos2(rect.center().x - lw / 2.0, y), Align2::LEFT_TOP, l, font.clone(), col);
        y += 12.5;
    }
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[cfg(test)]
/// 小鈕：17px 圖示＋單行 12px 標籤，高 22（照 small_button_named）。
pub fn small_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    ink: Color32,
    enabled: bool,
    selected: bool,
    hover: Color32,
    sel: Color32,
) -> Response {
    let font = FontId::proportional(12.0);
    let tw = if label.is_empty() {
        0.0
    } else {
        ui.painter().layout_no_wrap(label.to_string(), font.clone(), ink).size().x + 5.0
    };
    let w = 24.0 + tw;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter_at(rect);
    if let Some(c) = bg(ui, &resp, selected, hover, hover, sel) {
        painter.rect_filled(rect, Rounding::same(4.0), c);
    }
    if let Some(k) = icon {
        paint(&painter, Rect::from_center_size(pos2(rect.min.x + 12.0, rect.center().y), vec2(17.0, 17.0)), k, ink, !enabled);
    }
    if !label.is_empty() {
        painter.text(
            pos2(rect.min.x + 24.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            if enabled { ink } else { ink.gamma_multiply(0.4) },
        );
    }
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[cfg(test)]
/// 方形圖示開關 24×22（照 icon_toggle）。
pub fn icon_toggle(
    ui: &mut Ui,
    icon: Icon,
    tip: &str,
    ink: Color32,
    enabled: bool,
    on: bool,
    hover: Color32,
    sel: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter_at(rect);
    if let Some(c) = bg(ui, &resp, on, hover, hover, sel) {
        painter.rect_filled(rect, Rounding::same(4.0), c);
    }
    paint(&painter, rect.shrink(3.0), icon, ink, !enabled);
    resp.on_hover_text(tip)
}

#[cfg(test)]
/// 分組：內容橫排（間距 1px），右側接一條細分隔線（照 group + separator）。
pub fn group<R>(ui: &mut Ui, sep_col: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
        add(ui)
    });
    separator(ui, sep_col);
    r.inner
}

#[cfg(test)]
/// 垂直分隔線（照 separator）。
pub fn separator(ui: &mut Ui, col: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(13.0, RIBBON_H - 6.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.center().x, rect.min.y + 6.0), pos2(rect.center().x, rect.max.y - 4.0)],
        Stroke::new(1.0_f32, col),
    );
}

#[cfg(test)]
/// 兩或三行小控制堆疊（照 rows）。
pub fn rows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        add(ui)
    })
    .inner
}
