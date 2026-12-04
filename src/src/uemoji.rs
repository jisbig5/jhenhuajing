//! v30.25：工具列的彩色 emoji 風格圖示（自繪向量，不依賴字型裡的彩色 emoji 字形）。
//!
//! 為什麼不用 Unicode emoji 字元：本程式內嵌的是 zpix.ttf 等點陣／CJK 字型，
//! 沒有彩色 emoji 字形，直接畫 ❤️🌳 只會得到豆腐方塊或黑白線稿；Windows 的
//! Segoe UI Emoji 是 COLR/CPAL 彩色字型，egui 的文字後端也只會取到單色輪廓。
//! 所以這裡用 painter 直接畫彩色向量，視覺上就是一顆顆 emoji，且 16～23px 都清晰。
//!
//! 配色原則：**貼合功能**——收藏功能一律是心型，用顏色＋心上的小造型區分；
//! 目錄樹就是一顆 emoji 樹 🌳；其餘按功能配該物件本身的顏色（資料夾黃、垃圾桶灰藍…）。
//! 彩色圖示不吃主題 tint，亮／暗主題都是同一顆彩色圖示；「已選取」也不會被染成單色。
//! 沒列在表裡的 key 由 draw_fallback() 補一顆彩色方片，**不回退單色線稿**。

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2};

fn c(r: u8, g: u8, b: u8) -> Color32 { Color32::from_rgb(r, g, b) }
const WHITE: Color32 = Color32::WHITE;

struct G<'a> {
    painter: &'a egui::Painter,
    ctr: Pos2,
    u: f32,
}

impl<'a> G<'a> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.ctr.x + (x - 12.0) * self.u, self.ctr.y + (y - 12.0) * self.u)
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, col: Color32) {
        self.painter.rect_filled(Rect::from_min_max(self.p(x0, y0), self.p(x1, y1)), r * self.u, col);
    }
    fn circle(&self, cx: f32, cy: f32, r: f32, col: Color32) {
        self.painter.circle_filled(self.p(cx, cy), r * self.u, col);
    }
    fn ring(&self, cx: f32, cy: f32, r: f32, w: f32, col: Color32) {
        self.painter.circle_stroke(self.p(cx, cy), r * self.u, Stroke::new((w * self.u).max(1.0), col));
    }
    fn ln(&self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, col: Color32) {
        self.painter.line_segment([self.p(x0, y0), self.p(x1, y1)], Stroke::new((w * self.u).max(1.0), col));
    }
    /// 圓弧（角度制）：用短線段近似，任何尺寸都不糊
    fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, w: f32, col: Color32) {
        let n = 16;
        for i in 0..n {
            let t0 = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
            let t1 = (a0 + (a1 - a0) * (i + 1) as f32 / n as f32).to_radians();
            self.ln(cx + r * t0.cos(), cy + r * t0.sin(),
                    cx + r * t1.cos(), cy + r * t1.sin(), w, col);
        }
    }
    /// 凸多邊形（點要照順序給，且必須是凸的）
    fn poly(&self, pts: &[(f32, f32)], col: Color32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.painter.add(Shape::convex_polygon(v, col, Stroke::NONE));
    }
    fn tri(&self, a: (f32, f32), b: (f32, f32), d: (f32, f32), col: Color32) {
        self.poly(&[a, b, d], col);
    }

    /// 心型＝兩個圓＋一個倒三角（凸分解，任何尺寸都不會鋸齒或破圖）
    fn heart(&self, base: Color32) {
        self.circle(9.2, 9.0, 4.3, base);
        self.circle(14.8, 9.0, 4.3, base);
        self.tri((4.9, 10.4), (19.1, 10.4), (12.0, 20.4), base);
        // 左上高光：emoji 一貫的玻璃質感
        self.circle(8.3, 7.3, 1.35, Color32::from_white_alpha(115));
    }
    /// 齒輪：8 道短齒＋圓盤＋中心孔（hole 要給「底下那層」的顏色）
    fn gear(&self, cx: f32, cy: f32, r: f32, col: Color32, hole: Color32) {
        for i in 0..8 {
            let a = std::f32::consts::TAU * i as f32 / 8.0;
            self.ln(cx + r * 0.70 * a.cos(), cy + r * 0.70 * a.sin(),
                    cx + r * 1.00 * a.cos(), cy + r * 1.00 * a.sin(), 1.7, col);
        }
        self.circle(cx, cy, r * 0.76, col);
        self.circle(cx, cy, r * 0.30, hole);
    }
    /// 白色加號
    fn plus(&self, cx: f32, cy: f32, w: f32, col: Color32) {
        self.rect(cx - w, cy - 0.7, cx + w, cy + 0.7, 0.4, col);
        self.rect(cx - 0.7, cy - w, cx + 0.7, cy + w, 0.4, col);
    }
    /// 白色小閃光（四角星）
    fn sparkle(&self, cx: f32, cy: f32, r: f32) {
        self.ln(cx - r, cy, cx + r, cy, 1.2, WHITE);
        self.ln(cx, cy - r, cx, cy + r, 1.2, WHITE);
        self.circle(cx, cy, 0.7, WHITE);
    }
    /// 放大鏡
    fn lens(&self) {
        self.ring(10.0, 10.0, 5.8, 1.9, c(41, 128, 246));
        self.circle(10.0, 10.0, 5.2, Color32::from_white_alpha(52));
        self.ln(14.3, 14.3, 20.6, 20.6, 2.6, c(96, 125, 139));
    }
    /// 標籤牌（🏷️）
    fn tag(&self, x0: f32, y0: f32, x1: f32, y1: f32, col: Color32) {
        let my = (y0 + y1) * 0.5;
        self.poly(&[(x0, my), (x0 + 5.2, y0), (x1, y0), (x1, y1), (x0 + 5.2, y1)], col);
        self.circle(x0 + 3.0, my, 1.25, WHITE);
    }
    /// 書籤緞帶（🔖）
    fn ribbon(&self, x0: f32, x1: f32, y0: f32, y1: f32, col: Color32) {
        self.rect(x0, y0, x1, y1 - 2.4, 0.6, col);
        self.tri((x0, y1 - 2.4), (x1, y1 - 2.4), ((x0 + x1) * 0.5, y1), col);
    }
}

/// 畫一顆工具列 emoji；不在表裡回 false（呼叫端退回舊的單色線稿）。
pub fn draw(painter: &egui::Painter, ctr: Pos2, kind: &str, sz: f32) -> bool {
    let g = G { painter, ctr, u: sz / 24.0 };
    match kind {
        // ══════════ 收藏家族：一律心型，靠顏色＋心上的小造型區分 ══════════
        // ❤️ 收藏目前資料夾：紅心＋白色加號
        "star" => {
            let red = c(232, 62, 58);
            g.heart(red);
            g.plus(12.0, 12.4, 3.0, WHITE);
        }
        // 💖 收藏夾選單：粉紅心＋兩顆閃光
        "bm" => {
            g.heart(c(240, 86, 145));
            g.sparkle(17.3, 5.0, 1.9);
            g.sparkle(6.6, 6.4, 1.3);
        }
        // 💙 收藏夾面板：藍心＋白色資料夾
        "p_fav" | "fav" => {
            let blue = c(46, 134, 246);
            g.heart(blue);
            g.rect(8.0, 11.6, 16.0, 16.4, 0.7, WHITE);
            g.rect(8.0, 10.2, 11.6, 11.8, 0.4, WHITE);
            g.ln(8.7, 13.4, 15.3, 13.4, 0.9, blue);
            g.ln(8.7, 15.0, 13.4, 15.0, 0.9, blue);
        }

        // ══════════ v30.26：掃描新項目 ══════════
        // 🔄 掃描新項目：藍＋綠兩道循環箭頭，中間一顆黃點代表「新項目」
        "scannew" => {
            let blue = c(41, 128, 246);
            let green = c(38, 166, 118);
            g.arc(12.0, 12.0, 8.0, -50.0, 130.0, 2.7, blue);
            g.tri((3.4, 5.4), (3.3, 11.4), (8.2, 7.6), blue);
            g.arc(12.0, 12.0, 8.0, 130.0, 310.0, 2.7, green);
            g.tri((20.6, 18.6), (20.7, 12.6), (15.8, 16.4), green);
            g.circle(12.0, 12.0, 2.2, c(255, 196, 61));
            g.circle(11.4, 11.4, 0.7, Color32::from_white_alpha(160));
        }
        // ══════════ 檢視與面板 ══════════
        // 📋 清單
        "list" => {
            g.rect(4.0, 2.8, 20.0, 21.2, 1.6, c(250, 251, 253));
            g.rect(4.0, 2.8, 20.0, 7.0, 1.6, c(41, 128, 246));
            for y in [10.2f32, 14.0, 17.8] {
                g.circle(6.9, y, 1.15, c(41, 128, 246));
                g.rect(9.2, y - 0.7, 17.6, y + 0.7, 0.5, c(144, 164, 190));
            }
        }
        // 📊 詳細資料
        "detail" => {
            g.rect(3.0, 4.0, 21.0, 20.0, 1.4, c(250, 251, 253));
            g.rect(3.0, 4.0, 21.0, 8.4, 1.4, c(41, 128, 246));
            g.ln(11.0, 8.4, 11.0, 20.0, 1.0, c(207, 216, 226));
            g.ln(3.0, 13.2, 21.0, 13.2, 1.0, c(207, 216, 226));
            g.ln(3.0, 16.8, 21.0, 16.8, 1.0, c(207, 216, 226));
        }
        // 🖼️ 縮圖設定：四格彩色縮圖
        "thumb" => {
            for (x0, y0, x1, y1, col) in [
                (3.0, 3.0, 10.5, 10.5, c(66, 165, 245)),
                (13.5, 3.0, 21.0, 10.5, c(255, 167, 38)),
                (3.0, 13.5, 10.5, 21.0, c(102, 187, 106)),
                (13.5, 13.5, 21.0, 21.0, c(171, 71, 188)),
            ] { g.rect(x0, y0, x1, y1, 1.3, col); }
        }
        // 🔲 網格
        "grid" => {
            for gy in 0..2 { for gx in 0..3 {
                let x0 = 2.4 + gx as f32 * 6.8;
                let y0 = 4.2 + gy as f32 * 8.0;
                g.rect(x0, y0, x0 + 5.6, y0 + 6.4, 1.0,
                       if (gx + gy) % 2 == 0 { c(66, 165, 245) } else { c(129, 158, 200) });
            } }
        }
        // 🖼️ 自適應：四角取景框＋中間小圖
        "fit" => {
            let col = c(56, 142, 60);
            for (x0, y0, x1, y1) in [
                (3.0, 3.0, 9.4, 4.8), (3.0, 3.0, 4.8, 9.4),
                (14.6, 3.0, 21.0, 4.8), (19.2, 3.0, 21.0, 9.4),
                (3.0, 19.2, 9.4, 21.0), (3.0, 14.6, 4.8, 21.0),
                (14.6, 19.2, 21.0, 21.0), (19.2, 14.6, 21.0, 21.0),
            ] { g.rect(x0, y0, x1, y1, 0.6, col); }
            g.rect(7.0, 8.0, 17.0, 16.0, 1.0, c(144, 202, 249));
            g.circle(14.6, 10.8, 1.5, c(255, 213, 79));
            g.tri((7.0, 16.0), (12.0, 10.4), (17.0, 16.0), c(76, 175, 105));
        }
        // 🧱 瀑布流：三列不等高
        "mason" => {
            g.rect(2.6, 4.0, 8.0, 14.0, 1.0, c(66, 165, 245));
            g.rect(9.4, 4.0, 14.8, 20.4, 1.0, c(255, 167, 38));
            g.rect(16.2, 4.0, 21.6, 16.8, 1.0, c(102, 187, 106));
        }
        // 📚 相簿：相框裡的風景照（山＋太陽）
        "p_album" | "photo" => {
            g.rect(2.8, 4.2, 21.2, 19.8, 1.5, c(139, 90, 43));
            g.rect(4.4, 5.8, 19.6, 18.2, 0.8, c(143, 211, 244));
            g.circle(15.6, 9.4, 1.9, c(255, 211, 78));
            g.tri((4.4, 18.2), (10.8, 10.4), (17.2, 18.2), c(76, 175, 105));
            g.tri((11.2, 18.2), (16.4, 12.4), (19.6, 18.2), c(47, 145, 72));
        }
        // 🏷️ 關鍵字
        "p_kw" | "kw" => {
            g.tag(3.0, 4.0, 21.0, 20.0, c(245, 166, 35));
            g.ln(10.0, 12.0, 18.6, 12.0, 1.3, WHITE);
        }
        // 🔖 關鍵字查看：兩枚疊放的書籤
        "p_kwb" | "kwb" => {
            g.ribbon(11.0, 18.2, 4.4, 19.2, c(255, 167, 38));
            g.ribbon(4.4, 11.4, 4.4, 21.0, c(255, 202, 69));
        }
        // ℹ️ 資訊
        "p_info" | "pinfo" => {
            g.circle(12.0, 12.0, 9.2, c(46, 134, 246));
            g.circle(12.0, 7.8, 1.5, WHITE);
            g.rect(10.8, 10.4, 13.2, 17.0, 0.8, WHITE);
        }
        // 📂 資料夾／位置
        "p_loc" | "ploc" | "folder_open" | "folder" => {
            g.rect(3.4, 8.0, 20.6, 18.8, 1.2, c(233, 185, 73));
            g.rect(3.4, 6.4, 9.6, 8.8, 0.7, c(233, 185, 73));
            g.rect(6.0, 9.4, 17.6, 12.2, 0.6, WHITE);
            g.poly(&[(3.0, 12.2), (20.0, 12.2), (21.4, 19.2), (2.6, 19.2)], c(246, 201, 91));
        }
        // ⚙️ 設定
        "sliders" | "gear" => {
            g.gear(12.0, 12.0, 9.4, c(96, 125, 139), WHITE);
        }
        // 🗑️ 資源回收筒
        "trash" => {
            g.rect(4.0, 5.4, 20.0, 7.2, 0.9, c(84, 110, 122));
            g.rect(9.0, 3.4, 15.0, 5.4, 0.7, c(84, 110, 122));
            g.poly(&[(5.4, 8.2), (18.6, 8.2), (17.2, 21.0), (6.8, 21.0)], c(144, 164, 174));
            g.ln(9.6, 11.0, 9.6, 18.0, 1.2, WHITE);
            g.ln(14.4, 11.0, 14.4, 18.0, 1.2, WHITE);
        }
        // 🗄️ 目錄資料庫：三層抽屜
        "db" => {
            g.rect(3.0, 3.8, 21.0, 20.2, 1.5, c(55, 71, 79));
            for (y0, col) in [(5.2f32, c(66, 165, 245)), (10.0, c(25, 118, 210)), (14.8, c(13, 71, 161))] {
                g.rect(5.0, y0, 19.0, y0 + 3.8, 0.7, col);
                g.rect(10.2, y0 + 1.3, 13.8, y0 + 2.2, 0.4, WHITE);
            }
        }

        // ══════════ 搜尋與縮圖大小 ══════════
        "search" | "zoom_in" | "zoom_out" => {
            g.lens();
            if kind == "zoom_in" {
                g.plus(10.0, 10.0, 2.6, c(41, 128, 246));
            } else if kind == "zoom_out" {
                g.rect(7.6, 9.4, 12.4, 10.6, 0.4, c(41, 128, 246));
            }
        }

        // ══════════ 其它工具列會用到的通用小圖 ══════════
        // ☰
        "menu" => {
            for y in [6.6f32, 12.0, 17.4] { g.rect(3.4, y - 1.1, 20.6, y + 1.1, 0.8, c(66, 165, 245)); }
        }
        // 窗格
        "panel" => {
            g.rect(2.8, 4.2, 21.2, 19.8, 1.3, c(144, 202, 249));
            g.rect(2.8, 4.2, 9.4, 19.8, 1.0, c(41, 128, 246));
            g.ln(9.4, 4.2, 9.4, 19.8, 1.0, WHITE);
        }
        // ✅
        "check" => {
            g.circle(12.0, 12.0, 9.2, c(67, 176, 106));
            g.ln(7.6, 12.2, 10.8, 15.6, 1.8, WHITE);
            g.ln(10.8, 15.6, 16.6, 8.4, 1.8, WHITE);
        }
        _ => return false,
    }
    true
}

/// 彩色兜底：萬一有工具列 key 沒列進表裡，也補一顆彩色圓角方片＋白色字首，
/// **絕不退回單色線稿**。顏色由 key 穩定散列決定，同一顆按鈕每次都是同一色。
pub fn draw_fallback(painter: &egui::Painter, ctr: Pos2, kind: &str, sz: f32) {
    let g = G { painter, ctr, u: sz / 24.0 };
    let mut h: u32 = 2166136261;
    for b in kind.bytes() { h = (h ^ b as u32).wrapping_mul(16777619); }
    let palette = [
        c(66, 165, 245), c(240, 98, 146), c(102, 187, 106), c(255, 167, 38),
        c(149, 117, 205), c(38, 166, 154), c(239, 83, 80), c(93, 124, 163),
    ];
    let base = palette[(h as usize) % palette.len()];
    g.rect(2.4, 2.4, 21.6, 21.6, 5.2, base);
    g.rect(4.2, 4.2, 10.2, 6.0, 1.8, Color32::from_white_alpha(60));
    let ch = kind.chars().find(|x| x.is_ascii_alphanumeric())
        .unwrap_or('*').to_ascii_uppercase();
    painter.text(ctr + Vec2::new(0.0, 1.0), Align2::CENTER_CENTER,
        ch.to_string(), FontId::proportional(sz * 0.44), WHITE);
}
