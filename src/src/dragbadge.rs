//! 全局拖曳動作小標籤：所有搬運型拖曳都跟著指針顯示「移動／複製／加入／打標」。
//! 只讀各既有的拖曳狀態與本幀落點表，不改任何拖曳結算邏輯。

use eframe::egui::{self, Align2, Color32, FontId, Id, LayerId, Order, Pos2, Rect, Stroke, Vec2};

use crate::app::App;
use crate::pathbrowse::PathBrowseKind;
use crate::theme::Pal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragAct {
    /// 移動：紅（OneCommander 同款，拖動物上直接標「移動」）。
    Move,
    /// 複製：綠。
    Copy,
    /// 加入收藏／關鍵字：accent。
    Add,
    /// 打標：紫。
    Tag,
    /// 刪除／回收桶：深紅。
    Delete,
    /// 調序／改層級：灰藍。
    Sort,
    /// 沒有落點，放手取消：灰。
    Cancel,
    /// 只切換分頁：accent。
    Navigate,
}

impl DragAct {
    fn color(self, p: &Pal) -> Color32 {
        match self {
            DragAct::Move => Color32::from_rgb(0xC8, 0x3C, 0x3C),
            DragAct::Copy => Color32::from_rgb(0x2E, 0x8B, 0x57),
            DragAct::Add => p.accent,
            DragAct::Tag => Color32::from_rgb(0x8E, 0x5A, 0xC8),
            DragAct::Delete => Color32::from_rgb(0xA0, 0x30, 0x30),
            DragAct::Sort => Color32::from_rgb(0x5A, 0x6B, 0x82),
            DragAct::Cancel => Color32::from_rgb(0x8A, 0x92, 0x9B),
            DragAct::Navigate => p.accent,
        }
    }
}

fn browse_action(b: &crate::pathbrowse::PathBrowse) -> (String, DragAct) {
    // 拖起時就說清楚「遞給誰、會變成什麼」：三本通訊錄／關鍵字磚各有各的名字。
    // 主頁「疊印旁」入口喚出的多欄瀏覽器：拖出＝建立主頁收藏（門口展示桌）。
    if b.from_home && b.kind() == PathBrowseKind::Path {
        return ("建立主葉收藏（門口展示桌）".into(), DragAct::Add);
    }
    match b.kind() {
        PathBrowseKind::Path => ("加入ribbon收藏（牆上工具板）".into(), DragAct::Add),
        PathBrowseKind::Keyword => ("加入關鍵字（貼到關鍵字磚）".into(), DragAct::Add),
    }
}

fn doc_tab_action(app: &App, id: &str) -> (String, DragAct) {
    let Some(rest) = id.strip_prefix("__doctab_") else {
        return ("移動".into(), DragAct::Move);
    };
    let Some((ps, ts)) = rest.split_once('_') else {
        return ("移動".into(), DragAct::Move);
    };
    let Ok(pane) = ps.parse::<usize>() else { return ("移動".into(), DragAct::Move) };
    let Ok(_ti) = ts.parse::<usize>() else { return ("移動".into(), DragAct::Move) };
    let same = app.doc.box_drag.as_ref().map(|d| d.from_pane == pane).unwrap_or(false);
    if app.cfg.doc_box_copy && !same {
        ("複製到此分葉".into(), DragAct::Copy)
    } else if same {
        ("取消".into(), DragAct::Cancel)
    } else {
        ("移動到此分葉".into(), DragAct::Move)
    }
}

/// 依當前所有拖曳狀態＋指針下的落點，算出一个動作標籤。
fn compute(ctx: &egui::Context, app: &App, q: Pos2) -> Option<(String, DragAct)> {
    // 系統拖入（檔案總管 → 本程式）：放開即加入目前資料夾，Shift＝移入。
    let sys_n = ctx.input(|i| i.raw.hovered_files.len());
    if sys_n > 0 {
        let shift = ctx.input(|i| i.modifiers.shift);
        return Some(if shift {
            ("移入目前資料夾".into(), DragAct::Move)
        } else {
            ("加入目前資料夾".into(), DragAct::Add)
        });
    }

    // 文件模式：箱子／另一欄／收藏／回收桶／麵包屑／分頁。
    if app.doc.open {
        if let Some(dg) = app.doc.box_drag.as_ref() {
            if dg.ask {
                return Some(("放開選動作".into(), DragAct::Navigate));
            }
            let hit = app.doc.box_drop_hit.as_deref().or_else(|| app.doc.box_last_hit.as_deref());
            let act = match hit {
                Some("__recycle__") => ("移到回收桶".into(), DragAct::Delete),
                Some(id) if id.starts_with("__doctab_new|") => ("開新分葉（資料夾）".into(), DragAct::Navigate),
                Some(id) if id.starts_with("__doctab_") => doc_tab_action(app, id),
                Some(id) if id.starts_with("__doccrumb|") => {
                    if app.cfg.doc_box_copy {
                        ("複製到此路徑".into(), DragAct::Copy)
                    } else {
                        ("移動到此路徑".into(), DragAct::Move)
                    }
                }
                Some(id) if id.starts_with("__pane") => {
                    let target = id.trim_start_matches("__pane").parse::<usize>().unwrap_or(usize::MAX);
                    let same = app.doc.box_drag.as_ref().map(|d| d.from_pane == target).unwrap_or(false);
                    if same {
                        ("取消".into(), DragAct::Cancel)
                    } else if app.cfg.doc_box_copy {
                        ("複製到另一欄".into(), DragAct::Copy)
                    } else {
                        ("移動到另一欄".into(), DragAct::Move)
                    }
                }
                Some(id) if id.starts_with("__fav") => ("加入ribbon收藏（牆上工具板）".into(), DragAct::Add),
                _ => {
                    if app.cfg.doc_box_copy {
                        ("複製到箱子".into(), DragAct::Copy)
                    } else {
                        ("移動到箱子".into(), DragAct::Move)
                    }
                }
            };
            return Some(act);
        }
        if app.doc.browse.is_dragging() {
            if app.doc.tab_new_drop.is_some() {
                return Some(("開新分葉".into(), DragAct::Navigate));
            }
            return Some(browse_action(&app.doc.browse));
        }
        if app.doc.home_drag.is_some() {
            return Some(("移動／調序".into(), DragAct::Move));
        }
    }

    // 多欄瀏覽器（圖片收藏／關鍵字／文件共用）。
    if app.path_browse.is_dragging() {
        return Some(browse_action(&app.path_browse));
    }

    // 圖片模式：檔案／資料夾拖曳。
    if app.drag_files.is_some() || app.drag_dir.is_some() {
        if app.drop_tag.is_some() {
            return Some(("打標".into(), DragAct::Tag));
        }
        if app.addr_rects.iter().any(|(_, r)| r.expand(2.0).contains(q)) {
            return Some(("移動到此資料夾".into(), DragAct::Move));
        }
        if app.tab_drop_rects.iter().any(|(r, _)| r.expand(2.0).contains(q)) {
            return Some(("切到此分葉".into(), DragAct::Navigate));
        }
        if app.col_rects.iter().any(|z| z.rect.expand(4.0).contains(q))
            || app.col_blank.iter().any(|z| z.rect.expand(2.0).contains(q))
        {
            return Some(("加入ribbon收藏（留在原處）".into(), DragAct::Add));
        }
        return Some(("鬆手取消".into(), DragAct::Cancel));
    }

    // 關鍵字磚／關鍵字樹：打標或改層級。
    if app.tag_drag.is_some() {
        let on_row = app.tag_rows.iter().any(|(_, r, _)| r.contains(q));
        let on_photo = app.thumb_rects.iter().any(|(_, r)| r.contains(q))
            || app.dir_rects.iter().any(|(_, r)| r.contains(q));
        if on_row {
            return Some(("移動／改層級".into(), DragAct::Move));
        }
        if on_photo {
            return Some(("打標".into(), DragAct::Tag));
        }
        return Some(("鬆手取消".into(), DragAct::Cancel));
    }
    if app.tagv_drag_from.is_some() {
        if app.tagv_rows.iter().any(|(_, r)| r.contains(q)) {
            return Some(("移動／合併".into(), DragAct::Move));
        }
        return Some(("鬆手取消".into(), DragAct::Cancel));
    }

    // 收藏磚／主頁組／盒子版面／手動排序：都是調序或位置移動。
    if app.col_drag.is_some() {
        let on_col = app.col_rects.iter().any(|z| z.rect.expand(4.0).contains(q));
        return Some(if on_col {
            ("合併／調序".into(), DragAct::Move)
        } else {
            ("鬆手取消".into(), DragAct::Cancel)
        });
    }
    if app.home_group_drag.is_some()
        || app.manual_drag.is_some()
        || app.doc.tab_drag.is_some()
        || app.rib_tab_drag.is_some()
        || app.subtab_drag.is_some()
        || app.kw_sub_drag.is_some()
    {
        return Some(("調序".into(), DragAct::Sort));
    }
    if app.home_box_drag.is_some() || app.panel_drag.is_some() {
        return Some(("移動位置".into(), DragAct::Move));
    }
    None
}

/// 在置頂圖層畫出跟隨指針的動作小標籤；拖曳未真正起步（<6px）時不畫，避免干擾點擊。
pub fn draw(ctx: &egui::Context, app: &App, p: &Pal) {
    // 系統拖入沒有 primary_down，單獨放行；其餘拖曳都要真的起步 6px 才畫。
    let sys_hover = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !sys_hover && !ctx.input(|i| i.pointer.primary_down()) {
        return;
    }
    let Some(q) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) else {
        return;
    };
    if !sys_hover {
        if let Some(o) = ctx.input(|i| i.pointer.press_origin()) {
            if (q - o).length() < 6.0 {
                return;
            }
        }
    }
    let Some((text, act)) = compute(ctx, app, q) else { return };
    let color = act.color(p);
    let font = FontId::proportional(11.5);
    let lp = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("global_drag_action_badge")));
    let gal = lp.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE);
    let w = (gal.size().x + 20.0).min(230.0);
    let mut pos = Pos2::new(q.x + 18.0, q.y - 27.0);
    let screen = ctx.screen_rect();
    if pos.x + w > screen.max.x - 4.0 {
        pos.x = q.x - w - 18.0;
    }
    if pos.y < screen.min.y + 4.0 {
        pos.y = q.y + 16.0;
    }
    let r = Rect::from_min_size(pos, Vec2::new(w, 22.0));
    crate::theme::pulse_shadow(&lp, r, 3.0);
    lp.rect_filled(r, 5.0, color);
    lp.rect_stroke(r, 5.0, Stroke::new(1.0_f32, Color32::from_white_alpha(80)));
    lp.text(r.center(), Align2::CENTER_CENTER, text, font, Color32::WHITE);
    ctx.request_repaint();
}
