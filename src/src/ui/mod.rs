use crate::app::{Act, App, Group, Source, TagNode};
use crate::model::{ColorLabel, Flag, Item};
use crate::menu_hit;
use crate::scrollkit::{
    scroll_box, scroll_viewport, scroll_thumb_geom, set_h_offset, Axis, ScrollOpts,
};
use crate::theme::{lighten, mix, Pal};
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};
use std::path::PathBuf;

include!("kwicon.rs");
include!("ficon.rs");
include!("kwtile.rs");
include!("kwribbon.rs");
include!("ribbon.rs");
include!("home.rs");
include!("lutedit.rs");
include!("docbook.rs");
include!("panel.rs");
include!("wairo.rs");
include!("thumb.rs");
include!("viewer.rs");
include!("bgcollage.rs");
include!("menu.rs");
include!("dialog.rs");
include!("glyphsub.rs");

/// 首次提示：入口照舊，只在使用者第一次滑過時多補一句大白話；看過即記住（本次執行內）。
/// `base` 是永久 tooltip，`first` 是第一次才追加的解釋；不改任何資料、不收入口進深層選單。
pub(crate) fn first_hint(
    ctx: &egui::Context,
    resp: Response,
    key: &str,
    base: &str,
    first: &str,
) {
    let id = egui::Id::new("jhen_first_hints_seen");
    let mut seen: Vec<String> = ctx.data(|d| d.get_temp::<Vec<String>>(id).unwrap_or_default());
    if resp.hovered() && !seen.iter().any(|s| s == key) {
        seen.push(key.to_string());
        ctx.data_mut(|d| d.insert_temp(id, seen));
        resp.on_hover_text(format!("{}\n{}", base, first));
    } else {
        resp.on_hover_text(base.to_string());
    }
}

/// 首次通知：菜单第一次打开时给一句轻提示（走底部訊息列），看過不再出現。
pub(crate) fn first_notice(ctx: &egui::Context, key: &str, text: &str) -> Option<String> {
    let id = egui::Id::new("jhen_first_hints_seen");
    let mut seen: Vec<String> = ctx.data(|d| d.get_temp::<Vec<String>>(id).unwrap_or_default());
    if seen.iter().any(|s| s == key) { return None; }
    seen.push(key.to_string());
    ctx.data_mut(|d| d.insert_temp(id, seen));
    Some(text.to_string())
}

/// Windows 式原地改名：输入框贴着触发位置（選中項 rect／最近指標），不再螢幕置中＋全屏遮罩。
/// `anchor` 傳被改名物件的 rect；沒有就退回最近指標。自動收進螢幕範圍內。
pub fn inplace_rename_rect(ctx: &egui::Context, anchor: Option<Rect>, w: f32, h: f32) -> Rect {
    let scr = ctx.screen_rect();
    let p = anchor.map(|r| Pos2::new(r.min.x, r.max.y + 3.0))
        .or_else(|| ctx.input(|i| i.pointer.latest_pos()))
        .unwrap_or_else(|| scr.center());
    let w = w.min(scr.width() - 16.0).max(120.0);
    let mut r = Rect::from_min_size(p, Vec2::new(w, h));
    if r.max.x > scr.max.x - 8.0 { r = r.translate(Vec2::new(scr.max.x - 8.0 - r.max.x, 0.0)); }
    if r.max.y > scr.max.y - 8.0 { r = r.translate(Vec2::new(0.0, scr.max.y - 8.0 - r.max.y)); }
    if r.min.x < scr.min.x + 8.0 { r = r.translate(Vec2::new(scr.min.x + 8.0 - r.min.x, 0.0)); }
    if r.min.y < scr.min.y + 8.0 { r = r.translate(Vec2::new(0.0, scr.min.y + 8.0 - r.min.y)); }
    r
}

/// 就地命名框的位置鎖：第一次打開按觸發點算一次，之後每幀固定，不再跟著滑鼠到處跑。
/// 快取帶時間戳，框關閉後 0.8s 自動失效（無須呼叫方清除）；並把框壓進工作區、
/// 避開自繪標題列（28px）與功能區，避免貼到視窗頂端被裁切（新建盒子失效的根因）。
pub fn pinned_edit_rect(ctx: &egui::Context, key: &str, w: f32, h: f32) -> Rect {
    pinned_edit_rect_at(ctx, key, None, w, h)
}

/// 同 `pinned_edit_rect`，但可指定被改名物件的 rect。
/// 葉籤改名要貼著那一葉下方，不能用最近指標；其餘命名框照舊用 `pinned_edit_rect`。
pub fn pinned_edit_rect_at(ctx: &egui::Context, key: &str, anchor: Option<Rect>, w: f32, h: f32) -> Rect {
    let pos_id = egui::Id::new(("jhhj_edit_pin_pos", key));
    let open_id = egui::Id::new(("jhhj_edit_pin_open", key));
    let now = ctx.input(|i| i.time);
    if let Some((r, t)) = ctx.data(|d| d.get_temp::<(Rect, f64)>(pos_id)) {
        if now - t < 0.8 {
            ctx.data_mut(|d| d.insert_temp(pos_id, (r, now)));
            return r;
        }
    }
    // 新的一次打開：記下時刻，供焦點保護期判斷。
    ctx.data_mut(|d| d.insert_temp(open_id, now));
    let mut r = inplace_rename_rect(ctx, anchor, w, h);
    let scr = ctx.screen_rect();
    let top = scr.min.y + 40.0; // 標題列 28 + 12 餘量
    if r.min.y < top { r = r.translate(Vec2::new(0.0, top - r.min.y)); }
    if r.max.y > scr.max.y - 8.0 { r = r.translate(Vec2::new(0.0, scr.max.y - 8.0 - r.max.y)); }
    ctx.data_mut(|d| d.insert_temp(pos_id, (r, now)));
    r
}

/// 就地 TextEdit（不經 `pinned_edit_rect*` 的，例如標籤上直接改名的那種）
/// 用這個記下「這次打開」的時刻。只記第一次，關閉時可用 `disarm_edit_focus` 清掉。
pub fn arm_edit_focus(ctx: &egui::Context, key: &str) {
    let id = egui::Id::new(("jhhj_edit_focus_arm", key));
    if ctx.data(|d| d.get_temp::<f64>(id)).is_none() {
        ctx.data_mut(|d| d.insert_temp(id, ctx.input(|i| i.time)));
    }
}

pub fn disarm_edit_focus(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|d| d.remove_temp::<f64>(egui::Id::new(("jhhj_edit_focus_arm", key))));
}

/// 命名框焦點保護：剛打開的 0.12s 內 TextEdit 還沒真正拿到焦點，
/// 這期間的 lost_focus() 是誤判，不能當「確認」提交（否則空名提交＝點了沒反應）。
pub fn edit_focus_ready(ctx: &egui::Context, key: &str) -> bool {
    let pin_id = egui::Id::new(("jhhj_edit_pin_open", key));
    let arm_id = egui::Id::new(("jhhj_edit_focus_arm", key));
    let now = ctx.input(|i| i.time);
    let pin = ctx.data(|d| d.get_temp::<f64>(pin_id)).unwrap_or(-1.0);
    let arm = ctx.data(|d| d.get_temp::<f64>(arm_id)).unwrap_or(-1.0);
    now - pin.max(arm) > 0.12
}


