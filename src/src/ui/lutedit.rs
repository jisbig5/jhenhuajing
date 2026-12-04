use std::path::Path;

// LUT 管理器 UI（2026-11-28）。
// 三個部分：
//   1) Ribbon 的 LUT 帶：主選項卡「LUT」→ 子選項卡（分類）→ 效果縮圖卡；
//   2) 展開畫廊（只展開當前子選項卡；內容溢出或含子分類時才出現）；
//   3) 編輯模式：只針對右鍵那張照片，底部保存／取消，不保存即撤銷。
// 庫本身像媒體庫：每 1.5 秒比對一次目錄簽名，變了才重掃（見 lut_ensure）。
/// LUT 分類晶片列高度；這條留在白卡外，不計入白卡內部高度。
pub const LUT_CHIP_H: f32 = 22.0;
/// LUT 特效縮圖固定高度：ribbon 主列與展開畫廊共用同一顆常數，
/// 兩邊顯示一樣大；不再隨白卡高度浮動、也不各自放大。
/// 取 ribbon 白卡原本的成像高度為準，展開畫廊縮到同一尺寸。
pub const LUT_THUMB_H: f32 = 70.0;
/// 縮圖取樣解析度上限：兩邊共用，保證清晰度一致。
const LUT_THUMB_PX: u32 = 300;

/// 從 LUT 子分類找出一個代表資料夾路徑（本層第一項的父資料夾，找不到再鑽子分類）。
/// 用來跟收藏夾／主畫面共用同一套資料夾取色，讓 LUT 子資料夾磚的夾子外形與顏色一致。
fn lut_cat_dir_hint(cat: &crate::lut::LutCat) -> Option<std::path::PathBuf> {
    if let Some(it) = cat.items.first() {
        if let Some(p) = it.path.parent() { return Some(p.to_path_buf()); }
    }
    for s in &cat.subs {
        if let Some(p) = lut_cat_dir_hint(s) { return Some(p); }
    }
    None
}

pub(crate) fn lut_ensure(app: &mut App, time: f64) {
    // 先收背景掃描完成的結果；舊庫留在標籤列，新庫回來後才替換。
    while let Ok(msg) = app.lut_rx.try_recv() {
        if msg.epoch != app.lut_epoch { continue; }
        app.lut_scanning = false;
        let changed = msg.lib.roots != app.lut.lib.roots
            || msg.lib.sig != app.lut.lib.sig
            || app.lut.lib.cats.is_empty();
        if changed {
            // 換庫時保留還存在的分類／選中 LUT，避免「重新掃描＝已導入的 LUT 全部不見」。
            let keep_cat = app.lut.cat.clone();
            let keep_sub = app.lut.sub.clone();
            let keep_sel = app.lut.sel.clone();
            app.lut.lib = msg.lib;
            // 快取鍵帶 mtime，舊快取可安全保留；只有選中項真的不在新庫裡才清。
            if let Some(k) = keep_sel {
                if app.lut.lib.item(&k).is_none() { app.lut.sel = None; }
            }
            if !keep_cat.is_empty() && app.lut.lib.cat(&keep_cat).is_some() {
                app.lut.cat = keep_cat;
            } else if app.lut.cat.is_empty() || app.lut.lib.cat(&app.lut.cat).is_none() {
                app.lut.cat = app.lut.lib.cats.first().map(|c| c.name.clone()).unwrap_or_default();
            }
            let sub_still_exists = app.lut.lib.cat(&app.lut.cat)
                .and_then(|c| keep_sub.as_deref().and_then(|s| c.sub(s)))
                .is_some();
            app.lut.sub = if sub_still_exists { keep_sub } else { None };
        } else {
            app.lut.lib.roots = msg.lib.roots;
        }
    }

    let stale = app.lut.last > 0.0 && time - app.lut.last > 5.0;
    if app.lut.last > 0.0 && time - app.lut.last < 1.5 {
        return;
    }
    app.lut.last = time;
    let roots: Vec<PathBuf> = app.cfg.lut_roots.clone();
    if roots.is_empty() {
        app.lut_scanning = false;
        if !app.lut.lib.roots.is_empty() {
            app.lut.lib = crate::lut::LutLib::default();
            app.lut.tex.clear();
            app.lut.luts.clear();
            app.lut.fails.clear();
            app.lut.bands.clear();
            app.lut.smalls.clear();
            app.lut.sel = None;
            app.lut.hover = None;
            app.lut.sub = None;
            app.lut.cat.clear();
        }
        return;
    }
    // 已有背景工作在跑就不重複送；標籤仍顯示上一次庫，不卡在等待掃描。
    if app.lut_scanning {
        return;
    }
    let roots_changed = app.lut.lib.roots != roots;
    if roots_changed || app.lut.lib.cats.is_empty() || stale {
        app.lut_epoch += 1;
        let cmd = crate::lut::LutScanCmd { epoch: app.lut_epoch, roots: roots.clone() };
        if app.lut_cmd_tx.send(cmd).is_ok() {
            app.lut_scanning = true;
        }
    }
}

fn lut_msg(app: &mut App, t: &str, time: f64) {
    app.lut.msg = Some((t.to_string(), time + 3.0));
}

/// 目前用來當縮圖素材的照片：正在看的那張 → 選取的第一張 → 本夾第一張
pub(crate) fn lut_photo_of(app: &App) -> Option<PathBuf> {
    if let Some(f) = app.focus.clone() {
        if f.is_file() {
            return Some(f);
        }
    }
    if let Some(s) = app.sel.iter().next() {
        if s.is_file() {
            return Some(s.clone());
        }
    }
    let mut keys: Vec<&PathBuf> = app.thumbs.keys().collect();
    keys.sort();
    keys.first().map(|p| (*p).clone())
}

fn mtime_of(p: &Path) -> u64 {
    std::fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn tex_from_rgb(ctx: &egui::Context, name: &str, img: &image::RgbImage) -> egui::TextureHandle {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut bytes = Vec::with_capacity(w * h * 4);
    for p in img.pixels() {
        bytes.extend_from_slice(&[p.0[0], p.0[1], p.0[2], 255]);
    }
    let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], &bytes);
    ctx.load_texture(name.to_string(), ci, egui::TextureOptions::LINEAR)
}

/// 縮圖寬高比；紋理還沒準備好時先用常見橫圖比例，避免卡片暫態變成正方形。
fn lut_preview_aspect(tex: Option<&egui::TextureHandle>) -> f32 {
    tex.map(|t| {
        let s = t.size_vec2();
        if s.x > 0.5 && s.y > 0.5 {
            (s.x / s.y).clamp(0.5, 3.0)
        } else {
            1.5
        }
    })
    .unwrap_or(1.5)
}

/// 確保「素材小圖」是這張照片的（寬度 max_w）；不同寬度各自快取，不互相擠掉。
fn lut_small(app: &mut App, photo: &Path, max_w: u32) -> Option<image::RgbImage> {
    let key = format!("{}|{}|{}", photo.display(), mtime_of(photo), max_w);
    if let Some(i) = app.lut.smalls.get(&key) {
        return Some(i.clone());
    }
    let ext = photo
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpg")
        .to_ascii_lowercase();
    let img = crate::decode::thumbnail(photo, &ext, max_w, 1)
        .or_else(|| crate::decode::viewer_image(photo, &ext, max_w, 1).map(|d| d.to_rgba8()));
    let rgba = img?;
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    app.lut.smalls.insert(key, rgb.clone());
    Some(rgb)
}

/// 快取鍵帶檔案修改時間：LUT 被換檔後自動重解析，不會吃到舊記憶體表。
fn lut_cache_key(item: &crate::lut::LutItem) -> String {
    format!("{}|{}", item.key, mtime_of(&item.path))
}

/// 取解析後的 LUT（帶快取）：同一顆只開檔／解圖一次，之後複用記憶體表；失敗原因記入 fails。
fn lut_cached<'a>(app: &'a mut App, item: &crate::lut::LutItem) -> Option<&'a crate::lut::Lut3d> {
    let key = lut_cache_key(item);
    if !app.lut.luts.contains_key(&key) && !app.lut.fails.contains_key(&key) {
        match crate::lut::load_any(&item.path) {
            Ok(l) => { app.lut.luts.insert(key.clone(), l); }
            Err(e) => {
                app.lut.fails.insert(key.clone(), e.clone());
                lut_msg(app, &format!("「{}」解析失敗：{}", item.name, e), app.lut.last);
            }
        }
    }
    app.lut.luts.get(&key)
}

/// 這顆 LUT 的灰階色條（卡片底部 8 格，帶快取）。
fn lut_band_cached(app: &mut App, item: &crate::lut::LutItem) -> Vec<[u8; 3]> {
    let key = lut_cache_key(item);
    if let Some(b) = app.lut.bands.get(&key) {
        return b.clone();
    }
    let band = match lut_cached(app, item) {
        Some(l) => crate::lut::swatch(l, 8),
        None => vec![[128, 128, 128]; 8],
    };
    app.lut.bands.insert(key, band.clone());
    band
}

/// 取得「這張照片套這顆 LUT」的縮圖紋理（有快取）
pub(crate) fn lut_card_tex(
    app: &mut App,
    ctx: &egui::Context,
    photo: &Path,
    item: &crate::lut::LutItem,
    max_w: u32,
) -> Option<egui::TextureHandle> {
    let key = format!("{}|{}|{}|{}", photo.display(), mtime_of(photo), item.key, max_w);
    if let Some(t) = app.lut.tex.get(&key) {
        return Some(t.clone());
    }
    let small = lut_small(app, photo, max_w)?;
    let lut = lut_cached(app, item)?;
    let out = crate::lut::apply(&small, lut);
    let t = tex_from_rgb(ctx, &key, &out);
    // 超過上限時只淘汰到一半，不整庫清空，避免滾動畫廊反覆重建紋理。
    if app.lut.tex.len() > 160 {
        let drain: Vec<String> = app.lut.tex.keys().take(app.lut.tex.len() / 2).cloned().collect();
        for k in drain {
            app.lut.tex.remove(&k);
        }
    }
    app.lut.tex.insert(key, t.clone());
    Some(t)
}

/// 目前分類「可用於第一行」的 LUT：先本層直放，再依序取子資料夾的。
/// 有子資料夾但本層沒直放 LUT 時，第一行不能是空的（使用者定案）。
fn lut_first_row_items(cat: &crate::lut::LutCat, max: usize) -> Vec<crate::lut::LutItem> {
    let mut out: Vec<crate::lut::LutItem> = cat.items.iter().cloned().collect();
    if out.len() < max {
        for sub in &cat.subs {
            for it in &sub.items {
                if out.len() >= max { return out; }
                out.push(it.clone());
            }
        }
    }
    out.truncate(max);
    out
}

/// 卡片預覽：套用失敗時退回原圖，不再整格空白灰。
fn lut_preview_tex(
    app: &mut App,
    ctx: &egui::Context,
    photo: &Path,
    item: &crate::lut::LutItem,
    max_w: u32,
) -> Option<egui::TextureHandle> {
    lut_card_tex(app, ctx, photo, item, max_w).or_else(|| {
        let small = lut_small(app, photo, max_w)?;
        Some(tex_from_rgb(ctx, &format!("lut_orig|{}|{}", photo.display(), max_w), &small))
    })
}

pub(crate) fn lut_pick_root(app: &mut App, time: f64) {
    let Some(d) = app.pick_folder() else {
        lut_msg(app, "未選擇資料夾（原有 LUT 全部保留）", time);
        return;
    };
    let s = d.to_string_lossy().to_string();
    if app.cfg.lut_roots.iter().any(|p| p.to_string_lossy() == s) {
        lut_msg(app, "這個 LUT 資料夾已經加入過了", time);
        return;
    }
    app.cfg.lut_roots.push(d);
    app.mark_cfg_dirty();
    // 只觸發重掃：舊庫與快取全部留著，直到背景掃描回來才整批替換。
    // 以前在這裡直接 lib=default()，按一次「加入」就把已匯入的 LUT 全清掉。
    app.lut.last = 0.0;
    app.lut_scanning = false;
    app.lut_epoch += 1; // 作廢還在跑的舊掃描，避免它回來蓋掉新根目錄
    lut_msg(app, "已加入 LUT 資料夾，正在掃描…（原有 LUT 保留）", time);
}

/// 關閉目前已匯入的 LUT 資料夾：清掉登記的根目錄與記憶體庫／快取，
/// 磁碟上的原始 LUT 檔案不動；關閉後可再用「＋ 選擇 LUT 資料夾」重新匯入。
pub(crate) fn lut_close_roots(app: &mut App, time: f64) {
    app.cfg.lut_roots.clear();
    app.lut.lib = crate::lut::LutLib::default();
    app.lut.tex.clear();
    app.lut.luts.clear();
    app.lut.fails.clear();
    app.lut.bands.clear();
    app.lut.smalls.clear();
    app.lut.big = None;
    app.lut.big_tex = None;
    app.lut.sel = None;
    app.lut.hover = None;
    app.lut.sub = None;
    app.lut.cat.clear();
    app.lut.edit = None;
    app.lut.edit_lut = None;
    app.lut.last = 0.0;
    app.lut_scanning = false;
    // 遞增 epoch：丟棄還在背景跑的舊掃描結果，避免它回來又把舊庫填回來。
    app.lut_epoch += 1;
    app.mark_cfg_dirty();
    lut_msg(app, "已關閉 LUT 資料夾（原始檔案保留在磁碟），可重新選擇資料夾", time);
}

/// 分類標籤先用固定估算寬度分頁；不在 UI 執行緒為整庫逐項量文字。
fn lut_label_w(name: &str, n: usize) -> f32 {
    let chars = name.chars().count() as f32;
    let digits = n.to_string().len() as f32;
    (108.0 + chars * 7.0 + digits * 6.0).min(200.0)
}

/// 依估算寬度回傳 LUT 主標籤頁簽鍵序列：lut / lut2 / …；一頁放不下的分類開下一張。
pub(crate) fn lut_tab_keys(app: &App, avail: f32) -> Vec<String> {
    let cats: Vec<(String, usize)> = app
        .lut
        .lib
        .cats
        .iter()
        .map(|c| (c.name.clone(), c.count()))
        .collect();
    let pages = lut_split_pages(&cats, avail);
    pages
        .iter()
        .enumerate()
        .map(|(i, _)| if i == 0 { "lut".to_string() } else { format!("lut{}", i + 1) })
        .collect()
}

/// 依估算寬度把分類切成若干頁（一頁放不下的就開下一張 LUT 主標籤）。
fn lut_split_pages(cats: &[(String, usize)], avail: f32) -> Vec<Vec<String>> {
    let mut pages: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut w = 0.0f32;
    for (name, n) in cats {
        let cw = lut_label_w(name, *n);
        if w + cw > avail && !cur.is_empty() {
            pages.push(cur);
            cur = Vec::new();
            w = 0.0;
        }
        w += cw + 4.0;
        cur.push(name.clone());
    }
    if !cur.is_empty() {
        pages.push(cur);
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

/// Ribbon 的 LUT 帶：頂部分類晶片＋一列等寬縮圖卡；溢出才在右緣覆蓋一條展開條。
/// 匯入／清空不收常駐按鈕，全部走面板本體右鍵選單。
/// 算出目前分頁要顯示的分類；空庫／空分類回 None。
fn lut_page_cats(app: &mut App, tab: &str, avail_w: f32) -> Option<Vec<(String, usize)>> {
    let cats: Vec<(String, usize)> = app
        .lut
        .lib
        .cats
        .iter()
        .map(|c| (c.name.clone(), c.count()))
        .collect();
    if cats.is_empty() {
        return None;
    }
    let pages = lut_split_pages(&cats, avail_w);
    let page_idx = if tab == "lut" {
        0
    } else {
        tab[3..].parse::<usize>().ok().map(|n| n.saturating_sub(1)).unwrap_or(0)
    };
    let page_idx = page_idx.min(pages.len() - 1);
    let page_cats: Vec<(String, usize)> = pages[page_idx]
        .iter()
        .filter_map(|n| cats.iter().find(|(m, _)| m == n).cloned())
        .collect();
    if page_cats.is_empty() {
        return None;
    }
    if !page_cats.iter().any(|(n, _)| n == &app.lut.cat) {
        app.lut.cat = page_cats[0].0.clone();
        app.lut.sel = None;
        app.lut.hover = None;
        app.lut.sub = None;
    }
    Some(page_cats)
}

/// Ribbon 白卡上方的分類晶片列；晶片不佔白卡縮圖列高度。
pub(crate) fn lut_chip_row(
    ui: &mut egui::Ui,
    app: &mut App,
    rc: &Rib,
    p: &Pal,
    _acts: &mut Vec<Act>,
    area: Rect,
    tab: &str,
) -> Option<Vec<(String, usize)>> {
    let page_cats = lut_page_cats(app, tab, (area.width() - 96.0).max(160.0))?;
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("lut_pages"), 1usize.max(page_cats.len())));

    let chip_y = area.min.y;
    let chip_h = LUT_CHIP_H;
    let mut x = area.min.x + 2.0;
    for (name, _n) in &page_cats {
        let font = FontId::proportional(12.0);
        let raw_w = ui.painter().layout_no_wrap(name.clone(), font.clone(), rc.ink).size().x;
        let remaining = (area.max.x - x - 4.0).max(0.0);
        let w = ((raw_w + 16.0).min(120.0).min(remaining)).max(36.0);
        if remaining < 36.0 { break; }
        let mut label = name.clone();
        let mut g = ui.painter().layout_no_wrap(label.clone(), font.clone(), rc.ink);
        while label.chars().count() > 1 && g.size().x > w - 12.0 {
            label.pop();
            g = ui.painter().layout_no_wrap(label.clone(), font.clone(), rc.ink);
        }
        if label != *name {
            label.push('…');
            g = ui.painter().layout_no_wrap(label.clone(), font.clone(), rc.ink);
            while label.chars().count() > 2 && g.size().x > w - 12.0 {
                label.pop();
                g = ui.painter().layout_no_wrap(label.clone(), font.clone(), rc.ink);
            }
        }
        let r = Rect::from_min_size(Pos2::new(x, chip_y), Vec2::new(w, chip_h));
        let on = app.lut.cat == *name;
        let resp = ui.interact(r, egui::Id::new(("lut_cat", name)), Sense::click());
        if resp.hovered() && !on {
            ui.painter().rect_filled(r, 4.0, rc.hover);
        }
        if on {
            ui.painter().rect_filled(r, 4.0, rc.white);
            ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0_f32, rc.line));
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(r.min.x + 4.0, r.max.y - 2.5), Pos2::new(r.max.x - 4.0, r.max.y - 0.5)),
                1.0,
                p.accent,
            );
        }
        let col = if on { rc.ink } else { rc.weak };
        ui.painter().with_clip_rect(r).galley(r.center() - g.size() / 2.0, g, col);
        let clicked = resp.clicked();
        resp.on_hover_text(name.clone());
        if clicked {
            app.lut.cat = name.clone();
            app.lut.sub = None;
            app.lut.sel = None;
            app.lut.hover = None;
            app.lut.expand = false;
        }
        x += w + 4.0;
    }
    Some(page_cats)
}

/// Ribbon 白卡本體：只放一列等寬縮圖卡；分類晶片已由 lut_chip_row 排在卡外。
pub(crate) fn lut_card_row(
    ui: &mut egui::Ui,
    app: &mut App,
    rc: &Rib,
    p: &Pal,
    _acts: &mut Vec<Act>,
    area: Rect,
    _tab: &str,
    page_cats: Option<Vec<(String, usize)>>,
) {
    let time = ui.ctx().input(|i| i.time);
    lut_ensure(app, time);
    ui.allocate_space(egui::vec2(area.width(), area.height()));

    let body_resp = ui.interact(area, egui::Id::new("lut_body_hit"), Sense::click());
    if body_resp.secondary_clicked() {
        if let Some(q) = ui.ctx().input(|i| i.pointer.interact_pos()) {
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new("lut_ctx"), q);
                d.insert_temp(egui::Id::new("lut_ctx_t"), time);
            });
        }
    }

    if app.lut.lib.roots.is_empty() {
        let msg = "還沒有 LUT 資料夾。在面板上按右鍵選擇 LUT 資料夾，程式會依資料夾結構自動分類。";
        ui.painter().text(
            Pos2::new(area.min.x + 8.0, area.min.y + area.height() / 2.0 - 6.0),
            Align2::LEFT_TOP,
            msg,
            FontId::proportional(12.0),
            rc.weak,
        );
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("lut_pages"), 1usize));
        return;
    }

    let cats: Vec<(String, usize)> = app
        .lut
        .lib
        .cats
        .iter()
        .map(|c| (c.name.clone(), c.count()))
        .collect();
    if cats.is_empty() {
        let msg = if app.lut_scanning {
            "正在背景整理 LUT 分類，目前先保留上次的標籤…"
        } else {
            "資料夾裏沒找到 .cube 或圖片式 LUT。"
        };
        ui.painter().text(
            Pos2::new(area.min.x + 8.0, area.min.y + area.height() / 2.0 - 6.0),
            Align2::LEFT_TOP,
            msg,
            FontId::proportional(12.0),
            rc.weak,
        );
        return;
    }

    if page_cats.is_none() { return; }
    let Some(cat) = app.lut.lib.cat(&app.lut.cat).cloned() else { return };
    let photo = lut_photo_of(app);
    let top = area.min.y + 2.0;
    let gap = 6.0;
    let min_w = 72.0;
    let bar_w = 12.0;

    let folder_mode = !cat.subs.is_empty();
    let folder_w = 220.0;
    let folder_gap = 14.0;
    let fit = if folder_mode {
        (((area.width() - 6.0 - bar_w) / (folder_w + folder_gap)).floor() as usize).max(1)
    } else {
        (((area.width() - 6.0 - bar_w) / (min_w + gap)).floor() as usize).max(1)
    };
    let items = lut_first_row_items(&cat, fit);
    let overflow = folder_mode || items.len() > fit;
    let list_right = if overflow { area.max.x - bar_w } else { area.max.x - 3.0 };
    // 卡片高度跟白卡走，但缩图本身用固定高度：与展开画廊一致，不因窗口拉高而变大。
    let card_h = (area.max.y - 3.0 - top).max(LUT_THUMB_H + 14.0);
    let img_h = LUT_THUMB_H;

    let mut main_hover = false;
    if folder_mode {
        let mut x = area.min.x + 3.0;
        for sub in &cat.subs {
            if x + folder_w > list_right { break; }
            let r = Rect::from_min_size(Pos2::new(x, top), Vec2::new(folder_w, card_h));
            let selected = app.lut.sub.as_deref() == Some(sub.name.as_str());
            let resp = ui.interact(r, egui::Id::new(("lut_sub_folder", &sub.name)), Sense::click())
                .on_hover_text("點擊顯示這個資料夾的濾鏡");
            let fill = if selected { rc.white } else if resp.hovered() { rc.hover } else { Color32::WHITE };
            ui.painter().rect_filled(r, 5.0, fill);
            ui.painter().rect_stroke(r, 5.0, Stroke::new(
                if selected { 2.0_f32 } else { 1.0_f32 },
                if selected { p.accent } else { rc.line },
            ));
            let icon_r = Rect::from_min_size(
                Pos2::new(r.min.x + 10.0, r.center().y - 20.0),
                Vec2::new(54.0, 40.0));
            // 跟收藏夾／主畫面同一套資料夾圖標：山巒風景卡＋按資料夾路徑分配的傳統色（層級配色）。
            let dir_hint = lut_cat_dir_hint(sub)
                .unwrap_or_else(|| Path::new(&sub.name).to_path_buf());
            let rgb = crate::ui::ficon_dir_rgb(&dir_hint, &[]);
            crate::ui::ficon_scene_icon(ui.painter(), icon_r, rgb, false);
            let text_x = icon_r.max.x + 14.0;
            let mut name = sub.name.clone();
            while name.chars().count() > 1
                && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.0), rc.ink).size().x > folder_w - (text_x - r.min.x) - 10.0
            { name.pop(); }
            ui.painter().text(
                Pos2::new(text_x, r.center().y - 10.0), Align2::LEFT_CENTER, name,
                FontId::proportional(13.0), rc.ink);
            ui.painter().text(
                Pos2::new(text_x, r.center().y + 10.0), Align2::LEFT_CENTER,
                format!("{} 顆濾鏡", sub.count()),
                FontId::proportional(10.5), rc.weak);
            if resp.clicked() {
                // 有子資料夾時：點資料夾＝直接展開並只顯示這個資料夾的濾鏡。
                app.lut.sub = Some(sub.name.clone());
                app.lut.expand = true;
            }
            x += folder_w + folder_gap;
        }
    } else {
    let mut x = area.min.x + 3.0;
    for item in &items {
        if x + min_w > list_right { break; }
        let tex = match photo.as_ref() {
            Some(ph) => lut_preview_tex(app, ui.ctx(), ph, item, LUT_THUMB_PX),
            None => None,
        };
        let aspect = lut_preview_aspect(tex.as_ref());
        let img_w = (img_h * aspect).clamp(36.0, 160.0);
        let card_w = img_w + 4.0;
        if x + card_w > list_right { break; }

        let r = Rect::from_min_size(Pos2::new(x, top), Vec2::new(card_w, card_h));
        let sel = app.lut.sel.as_deref() == Some(item.key.as_str());
        let resp = ui.interact(r, egui::Id::new(("lut_card", &item.key)), Sense::click());
        if resp.hovered() {
            app.lut.hover = Some(item.key.clone());
            main_hover = true;
            if !sel {
                ui.painter().rect_filled(r, 3.0, rc.hover);
            }
        }
        let img_r = Rect::from_min_size(Pos2::new(r.min.x + 2.0, r.min.y + 2.0), Vec2::new(card_w - 4.0, img_h));
        if let Some(t) = &tex {
            ui.painter().rect_filled(img_r, 2.0, rc.line);
            ui.painter().image(t.id(), img_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        } else {
            ui.painter().rect_filled(img_r, 2.0, rc.line);
        }
        ui.painter().rect_stroke(img_r, 2.0, Stroke::new(1.0_f32, Color32::from_black_alpha(56)));
        let band = lut_band_cached(app, item);
        let bw = (card_w - 6.0) / band.len() as f32;
        for (k, c) in band.iter().enumerate() {
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(img_r.min.x + k as f32 * bw, img_r.max.y + 1.0), Vec2::new(bw, 3.0)),
                0.0, Color32::from_rgb(c[0], c[1], c[2]));
        }
        let mut nm = item.name.clone();
        while nm.chars().count() > 3
            && ui.painter().layout_no_wrap(nm.clone(), FontId::proportional(10.0), rc.ink).size().x > card_w - 8.0
        { nm.pop(); }
        ui.painter().text(
            Pos2::new(r.center().x, img_r.max.y + 5.0), Align2::CENTER_TOP, nm,
            FontId::proportional(10.0), rc.ink);
        if sel {
            ui.painter().rect_stroke(r.shrink(1.0), 3.0, Stroke::new(2.0_f32, Color32::from_rgb(58, 148, 158)));
        }
        if resp.clicked() {
            app.lut.sel = Some(item.key.clone());
            app.lut.edit_lut = Some(item.key.clone());
        }
        x += card_w + gap;
    }
    }
    // 展開畫廊的懸停由畫廊層在本幀稍後寫回；主列這裡不能先清掉，否則既有大圖預覽下一幀讀不到。
    if !main_hover && !app.lut.expand {
        app.lut.hover = None;
    }

    if overflow {
        let bar_r = Rect::from_min_max(
            Pos2::new(list_right, top),
            Pos2::new(area.max.x, area.max.y - 2.0));
        let br = ui.interact(bar_r, egui::Id::new("lut_expand_bar"), Sense::click())
            .on_hover_text(if folder_mode {
                "點擊顯示這張子標籤葉全部濾鏡（仍按資料夾分組）"
            } else {
                "點擊展開全部濾鏡"
            });
        if br.hovered() || app.lut.expand {
            ui.painter().rect_filled(bar_r, 2.0, rc.hover);
        }
        let thumb_h = 26.0;
        let thumb_r = Rect::from_min_size(
            Pos2::new(bar_r.center().x - 3.0, bar_r.center().y - thumb_h / 2.0),
            Vec2::new(6.0, thumb_h));
        ui.painter().rect_filled(thumb_r, 3.0, p.accent);
        if br.clicked() {
            if folder_mode {
                // 有子資料夾：滾動條＝顯示整張子標籤頁的所有濾鏡，仍按資料夾分組；
                // 已經停在「全部」時再點才收起。從資料夾視圖點過來會先切到全部。
                if app.lut.expand && app.lut.sub.is_none() {
                    app.lut.expand = false;
                } else {
                    app.lut.sub = None;
                    app.lut.expand = true;
                }
            } else {
                // 沒有子資料夾的分類維持原有收合行為。
                app.lut.expand = !app.lut.expand;
            }
        }
    }

    if app.lut.msg.as_ref().map(|(_, u)| *u > time).unwrap_or(false) {
        if let Some((m, _)) = app.lut.msg.clone() {
            ui.painter().text(
                Pos2::new(area.min.x + 4.0, area.max.y - 10.0),
                Align2::LEFT_BOTTOM,
                m,
                FontId::proportional(10.5),
                rc.weak,
            );
        }
    }
}

/// 展開畫廊（Office 佈景主題 Gallery 樣式）：
///   標題列 → 各分類群組（標題＋多列縮圖卡）→ 底部說明與連結。
///   每張卡＝套用這顆 LUT 的縮圖＋底部灰階色條；選中卡的框線隨目前選用樣式。
pub(crate) fn lut_expand_overlay(ctx: &egui::Context, app: &mut App, _p: &Pal) {
    if !app.lut.expand {
        return;
    }
    let Some(cat) = app.lut.lib.cat(&app.lut.cat).cloned() else { return };
    let selected_sub = app.lut.sub.as_deref().and_then(|n| cat.sub(n));
    let screen = ctx.screen_rect();
    let top = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache")))
        .unwrap_or(210.0)
        + 6.0;
    let panel_w = screen.width() - 48.0;
    let area = Rect::from_min_max(
        Pos2::new(screen.min.x + 24.0, top),
        Pos2::new(screen.min.x + 24.0 + panel_w, (top + 680.0).min(screen.max.y - 16.0)),
    );
    let photo = lut_photo_of(app);
    app.lut.hover = None;
    // 編輯態下這層要和 lut_edit_overlay 同層（Tooltip），並在它之後繪製；
    // 不然深色遮罩會蓋住展開畫廊，使用者點「展開」只看到按鈕變「收起」、下方一片黑。
    let order = if app.lut.edit.is_some() { egui::Order::Tooltip } else { egui::Order::Foreground };
    // Office 風格配色：白底、淡灰分隔線、藍色選中框。
    const GALLERY_BG: Color32 = Color32::from_rgb(255, 255, 255);
    const GALLERY_LINE: Color32 = Color32::from_rgb(218, 221, 226);
    const GALLERY_INK: Color32 = Color32::from_rgb(38, 42, 48);
    const GALLERY_WEAK: Color32 = Color32::from_rgb(112, 118, 126);
    const GALLERY_ACCENT: Color32 = Color32::from_rgb(0, 120, 215);
    // 展開畫廊特效縮圖：與 ribbon 用同一固定尺寸（LUT_THUMB_H），不再各自放大；
    // 仍保留按資料夾分組與捲動。
    const CARD_H: f32 = LUT_THUMB_H;
    const GAP: f32 = 8.0;

    egui::Area::new(egui::Id::new("lut_expand"))
        .order(order)
        .fixed_pos(area.min)
        .show(ctx, |ui| {
            ui.set_width(area.width());
            let frame = egui::Frame::none()
                .fill(GALLERY_BG)
                .stroke(Stroke::new(1.0_f32, GALLERY_LINE))
                .rounding(egui::Rounding::same(3.0))
                .shadow(crate::theme::no_shadow())
                .inner_margin(egui::Margin { left: 12.0, right: 12.0, top: 8.0, bottom: 10.0 });
            frame.show(ui, |ui| {
                // 標題列：左標題、右收起／關閉
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("LUT · {}", cat.name)).size(13.0).strong().color(GALLERY_INK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").clicked() { app.lut.expand = false; }
                        if ui.small_button("收起 ▲").clicked() { app.lut.expand = false; }
                    });
                });
                ui.add_space(3.0);

                // 卡片繪製器：固定預覽高度，寬度跟著原圖比例；不裁切、不拉長。
                let draw_row = |ui: &mut egui::Ui, items: &[crate::lut::LutItem], app: &mut App, selected_key: Option<&String>| {
                    if items.is_empty() { return; }
                    let avail = ui.available_width();
                    let origin = ui.cursor().min;
                    let mut x = origin.x;
                    let mut y = origin.y;
                    // 卡片結構與 ribbon 完全一致：圖片區固定 CARD_H 高、寬照原圖比例；
                    // 這樣展開畫廊與 ribbon 的縮圖是同一顆像素尺寸，不是「看起來差不多」。
                    let card_h = CARD_H + 14.0;
                    let row_h = card_h + GAP;
                    for it in items {
                        let tex = match photo.as_ref() {
                            Some(ph) => lut_preview_tex(app, ui.ctx(), ph, it, LUT_THUMB_PX),
                            None => None,
                        };
                        let aspect = lut_preview_aspect(tex.as_ref());
                        let img_w = (CARD_H * aspect).clamp(36.0, 160.0);
                        let card_w = img_w + 4.0;
                        if x + card_w > origin.x + avail && x > origin.x {
                            x = origin.x;
                            y += row_h;
                        }
                        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
                        let img_r = Rect::from_min_size(
                            Pos2::new(r.min.x + 2.0, r.min.y + 2.0), Vec2::new(card_w - 4.0, CARD_H));
                        let sel = selected_key == Some(&it.key);
                        let resp = ui.interact(r, egui::Id::new(("lut_gal_card", &it.key)), Sense::click());
                        if resp.hovered() {
                            app.lut.hover = Some(it.key.clone());
                        }
                        if let Some(t) = &tex {
                            ui.painter().rect_filled(img_r, 2.0, GALLERY_LINE);
                            ui.painter().image(t.id(), img_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(img_r, 2.0, GALLERY_LINE);
                        }
                        ui.painter().rect_stroke(img_r, 2.0, Stroke::new(1.0_f32, Color32::from_black_alpha(56)));
                        // 卡片下方色條（由 LUT 的中性灰階取 8 格）
                        let band = lut_band_cached(app, it);
                        let bw = (card_w - 6.0) / band.len() as f32;
                        for (k, c) in band.iter().enumerate() {
                            ui.painter().rect_filled(
                                Rect::from_min_size(Pos2::new(img_r.min.x + k as f32 * bw, img_r.max.y + 1.0), Vec2::new(bw, 3.0)),
                                0.0, Color32::from_rgb(c[0], c[1], c[2]));
                        }
                        let mut nm = it.name.clone();
                        while nm.chars().count() > 3
                            && ui.painter().layout_no_wrap(nm.clone(), FontId::proportional(10.0), GALLERY_INK).size().x > card_w - 8.0
                        { nm.pop(); }
                        ui.painter().text(Pos2::new(r.center().x, img_r.max.y + 5.0), Align2::CENTER_TOP, nm,
                            FontId::proportional(10.0), GALLERY_INK);
                        if sel {
                            ui.painter().rect_stroke(r.shrink(1.0), 3.0, Stroke::new(2.0_f32, GALLERY_ACCENT));
                        }
                        if resp.clicked() {
                            app.lut.sel = Some(it.key.clone());
                            app.lut.edit_lut = Some(it.key.clone());
                        }
                        x += card_w + GAP;
                    }
                    ui.allocate_space(Vec2::new(avail, y - origin.y + row_h));
                };

                let sel_key = app.lut.sel.clone();

                egui::ScrollArea::vertical().max_height((area.height() - 170.0).max(120.0)).show(ui, |ui| {
                    if let Some(sub) = selected_sub {
                        ui.label(egui::RichText::new(format!("{}  ·  {} 顆", sub.name, sub.count())).size(11.5).strong().color(GALLERY_WEAK));
                        ui.add_space(2.0);
                        draw_row(ui, &sub.items, app, sel_key.as_ref());
                    } else if cat.subs.is_empty() {
                        ui.label(egui::RichText::new(cat.name.clone()).size(11.5).strong().color(GALLERY_WEAK));
                        ui.add_space(2.0);
                        draw_row(ui, &cat.items, app, sel_key.as_ref());
                    } else {
                        for sub in &cat.subs {
                            ui.label(egui::RichText::new(format!("{}  ·  {} 顆", sub.name, sub.count())).size(11.5).strong().color(GALLERY_WEAK));
                            ui.add_space(2.0);
                            draw_row(ui, &sub.items, app, sel_key.as_ref());
                            ui.add_space(6.0);
                        }
                        if !cat.items.is_empty() {
                            ui.label(egui::RichText::new("本層直放").size(11.5).strong().color(GALLERY_WEAK));
                            ui.add_space(2.0);
                            draw_row(ui, &cat.items, app, sel_key.as_ref());
                        }
                    }
                });

                ui.painter().hline(
                        egui::Rangef::new(ui.cursor().min.x, ui.cursor().max.x),
                        ui.cursor().min.y, Stroke::new(1.0_f32, GALLERY_LINE));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.small_button("＋ 加入 LUT 資料夾…").clicked() { lut_pick_root(app, ctx.input(|i| i.time)); }
                    if ui.small_button("重新計算縮圖").clicked() { app.lut.tex.clear(); }
                    if ui.small_button("開啟所在資料夾").clicked() {
                        if let Some(it) = app.lut.sel.clone().and_then(|k| app.lut.lib.item(&k).cloned()) {
                            if let Some(dir) = it.path.parent() {
                                app.apply(Act::Open(crate::app::Source::Folder(dir.to_path_buf())), ui.ctx());
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("共 {} 顆", app.lut.lib.total())).size(10.5).color(GALLERY_WEAK));
                    });
                });
            });
        });
}

/// 退出編輯模式：統一收尾，回到原本的收藏頁，清掉大圖／展開態，不留孤兒浮層。
fn lut_edit_end(app: &mut App) {
    app.lut.edit = None;
    app.lut.big = None;
    app.lut.big_tex = None;
    app.lut.edit_lut = None;
    app.lut.expand = false;
    // 編輯進來時切到 lut 頁；退出要回收藏，否則功能區停在一個空 LUT 頁，
    // 看起來像「LUT 標籤消失／導入按鈕不見」。
    app.bm_switch_tab(crate::app::TAB_FAV);
}

/// 進入編輯模式（右鍵菜單呼叫）
pub(crate) fn lut_edit_start(app: &mut App, path: PathBuf) {
    app.lut.edit = Some(path);
    app.lut.big = None;
    app.lut.big_tex = None;
    app.lut.hover = None;
    // 展開畫廊別跟編輯態疊在一起，否則它的前景浮層會擋住分類晶片。
    app.lut.expand = false;
    // 進編輯立刻條件式重掃，確保庫還沒載入時也能自己長出分類。
    app.lut.last = 0.0;
    // 首次進編輯先挑一顆，右側大圖不用等使用者再點一次才有東西。
    if app.lut.sel.is_none() {
        let first = app.lut.lib.cats.first()
            .and_then(|c| c.items.first().or_else(|| c.subs.first().and_then(|s| s.items.first())))
            .map(|i| i.key.clone());
        if let Some(k) = first { app.lut.sel = Some(k.clone()); app.lut.edit_lut = Some(k); }
    }
    // 切到 LUT 功能區：走 bm_switch_tab 才能一併收掉既有浮層／拖曳態；
    // 退出後由主頁兜底切回收藏。
    app.bm_switch_tab("lut");
    // 編輯態需展開功能區，分類晶片與縮圖卡才看得到。
    app.cfg.rib_collapsed = false;
    app.mark_cfg_dirty();
}

/// 編輯模式覆蓋層：只這張照片、大預覽、底部保存／取消。
pub(crate) fn lut_edit_overlay(ctx: &egui::Context, app: &mut App, _p: &Pal) {
    // 從縮圖直接進來時 ribbon 可能還收著，這裡補一次庫掃描，頂部帶才有分類。
    lut_ensure(app, ctx.input(|i| i.time));
    let Some(photo) = app.lut.edit.clone() else { return };
    let time = ctx.input(|i| i.time);
    // Esc＝取消編輯（不保存，原檔不動）。避免進去後只能找底部小 button 離開。
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        lut_edit_end(app);
        return;
    }
    let screen = ctx.screen_rect();
    // 讓出主頁頂部列（標籤條＋LUT 功能區白卡）：編輯覆蓋層從這條下方才鋪深色遮罩。
    let top_y = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::new("top_rows_cache")))
        .unwrap_or(0.0);

    // 大圖（原尺寸上限 1600 寬，只解一次）
    let pk = format!("{}|{}", photo.display(), mtime_of(&photo));
    if app.lut.big.as_ref().map(|(k, _)| k != &pk).unwrap_or(true) {
        let ext = photo.extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_ascii_lowercase();
        if let Some(d) = crate::decode::viewer_image(&photo, &ext, 1600, 1) {
            app.lut.big = Some((pk.clone(), d.to_rgb8()));
        }
        app.lut.big_tex = None;
    }

    // 大圖預覽優先用懸停暫存（臨時試套），沒有懸停才用已選定；保存仍只認 sel。
    let lut_key = app.lut.hover.clone().or_else(|| app.lut.sel.clone());
    let want = format!("{}|{:?}", pk, lut_key);
    if app.lut.big_tex.as_ref().map(|(k, _)| k != &want).unwrap_or(true) {
        let src = app.lut.big.as_ref().map(|(_, i)| i.clone());
        if let (Some(src), Some(key)) = (src, lut_key.as_ref()) {
            if let Some(item) = app.lut.lib.item(key).cloned() {
                if let Some(l) = lut_cached(app, &item) {
                    let out = crate::lut::apply(&src, l);
                    let t = tex_from_rgb(ctx, &format!("lut_big|{}", want), &out);
                    app.lut.big_tex = Some((want.clone(), t));
                }
            }
        } else if let Some(src) = app.lut.big.as_ref().map(|(_, i)| i.clone()) {
            let t = tex_from_rgb(ctx, &format!("lut_big|{}|orig", pk), &src);
            app.lut.big_tex = Some((want.clone(), t));
        }
    }

    // 底部條預設隱藏：只有指標靠近大圖底端（或畫面底緣）才半透明浮出。
    let img_bottom_bar_y = screen.height() - 64.0;
    let mut img_rect: Option<Rect> = None;

    // 關鍵：這個 Area 本體自帶一層Sense::click 的命中矩形。若從 screen.min 鋪滿全螢幕，
    // 它會在 Tooltip 層蓋住上方 LUT 功能區，egui 命中測試只留最上層 → 分類晶片／效果卡
    // 全都點不到，編輯模式等於不能用。讓 Area 只從功能區下沿開始，上方完整留給主頁。
    egui::Area::new(egui::Id::new("lut_edit_overlay"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(Pos2::new(screen.min.x, top_y))
        .show(ctx, |ui| {
            ui.set_width(screen.width());
            ui.set_height((screen.max.y - top_y).max(0.0));
            // 頂部列（標籤條＋功能區白卡）保留給主頁；這裡只吃掉下方區域的點擊，避免誤觸背後縮圖。
            let bg_rect = Rect::from_min_max(
                Pos2::new(screen.min.x, top_y), Pos2::new(screen.max.x, screen.max.y));
            let bg = ui.interact(bg_rect, egui::Id::new("lut_edit_bg"), Sense::click());
            ui.painter().rect_filled(bg_rect, 0.0, Color32::from_rgb(38, 38, 38));

            // 大預覽
            let avail = Rect::from_min_max(
                Pos2::new(24.0, top_y + 16.0),
                Pos2::new(screen.width() - 24.0, screen.height() - 78.0),
            );
            if let Some((_, t)) = app.lut.big_tex.as_ref() {
                let sz = t.size_vec2();
                let k = (avail.width() / sz.x).min(avail.height() / sz.y).min(1.0);
                let dest = Rect::from_center_size(avail.center(), sz * k);
                img_rect = Some(dest);
                ui.painter().image(t.id(), dest, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                ui.painter().rect_stroke(dest, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(20, 20, 20)));
                // 檔名
                let nm = photo.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                let lutn = lut_key.clone().and_then(|k| app.lut.lib.item(&k).cloned()).map(|i| i.name).unwrap_or_default();
                ui.painter().text(
                    Pos2::new(dest.min.x, dest.min.y - 18.0),
                    Align2::LEFT_TOP,
                    format!("{}　·　{}", nm, lutn),
                    FontId::proportional(11.0),
                    Color32::from_rgb(190, 190, 190),
                );
            } else {
                ui.painter().text(avail.center(), Align2::CENTER_CENTER, "解碼中…", FontId::proportional(13.0), Color32::from_rgb(170, 170, 170));
            }

            // 底部條：預設完全隱藏；指標落到大圖底端或畫面底緣才半透明浮出。
            // 浮出前不登記_cancel/_save 的命中，避免看不見的按鈕吃掉點擊。
            let ptr = ctx.input(|i| i.pointer.hover_pos());
            let near_img_bottom = |p: Pos2| {
                img_rect.map(|r| {
                    p.x >= r.min.x && p.x <= r.max.x
                        && p.y >= r.max.y - 56.0 && p.y <= r.max.y + 8.0
                }).unwrap_or(false)
            };
            let reveal = ptr.map(|p| {
                near_img_bottom(p) || p.y >= screen.height() - 80.0
            }).unwrap_or(false);

            if reveal {
                let by = img_bottom_bar_y;
                let translucent = |c: Color32, a: u8| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a);
                ui.painter().rect_filled(
                    Rect::from_min_max(Pos2::new(0.0, by), Pos2::new(screen.width(), screen.height())),
                    0.0, translucent(Color32::from_rgb(30, 30, 30), 150));
                ui.painter().rect_filled(
                    Rect::from_min_size(Pos2::new(14.0, by + 16.0), Vec2::new(4.0, 22.0)),
                    1.0, translucent(Color32::from_rgb(58, 148, 158), 190));
                let lutn = app.lut.sel.clone().and_then(|k| app.lut.lib.item(&k).cloned()).map(|i| i.name).unwrap_or_else(|| "（未選 LUT）".into());
                ui.painter().text(Pos2::new(28.0, by + 14.0), Align2::LEFT_TOP,
                    format!("LUT 編輯中：{}", lutn), FontId::proportional(13.0),
                    translucent(Color32::from_rgb(238, 238, 238), 215));
                ui.painter().text(
                    Pos2::new(28.0, by + 36.0), Align2::LEFT_TOP,
                    "不按「保存」就離開：自動撤銷，原檔不受影響；保存＝另存新檔",
                    FontId::proportional(10.5), translucent(Color32::from_rgb(172, 172, 172), 185));

                // 保存 / 取消（只在浮出時可點）
                let cancel = Rect::from_min_size(Pos2::new(screen.width() - 300.0, by + 16.0), Vec2::new(110.0, 36.0));
                let save = Rect::from_min_size(Pos2::new(screen.width() - 176.0, by + 16.0), Vec2::new(136.0, 36.0));
                let cr = ui.interact(cancel, egui::Id::new("lut_edit_cancel"), Sense::click());
                ui.painter().rect_filled(cancel, 4.0,
                    translucent(if cr.hovered() { Color32::from_rgb(70, 70, 70) } else { Color32::from_rgb(54, 54, 54) }, 205));
                ui.painter().rect_stroke(cancel, 4.0,
                    Stroke::new(1.0_f32, translucent(Color32::from_rgb(110, 110, 110), 205)));
                ui.painter().text(cancel.center(), Align2::CENTER_CENTER, "取消", FontId::proportional(12.0),
                    translucent(Color32::from_rgb(220, 220, 220), 230));
                let sr = ui.interact(save, egui::Id::new("lut_edit_save"), Sense::click());
                ui.painter().rect_filled(save, 4.0,
                    translucent(if sr.hovered() { Color32::from_rgb(58, 124, 186) } else { Color32::from_rgb(46, 108, 166) }, 220));
                ui.painter().rect_stroke(save, 4.0,
                    Stroke::new(1.0_f32, translucent(Color32::from_rgb(120, 170, 220), 220)));
                ui.painter().text(save.center(), Align2::CENTER_CENTER, "保存", FontId::proportional(13.0),
                    translucent(Color32::WHITE, 240));

                if cr.clicked() {
                    app.lut.edit = None;
                    app.lut.big = None;
                    app.lut.big_tex = None;
                    app.lut.edit_lut = None;
                    app.lut.hover = None;
                }
                if sr.clicked() {
                    let src = app.lut.big.as_ref().map(|(_, i)| i.clone());
                    if let (Some(key), Some(src)) = (app.lut.sel.clone(), src) {
                        if let Some(item) = app.lut.lib.item(&key).cloned() {
                            if let Some(l) = lut_cached(app, &item) {
                                let out = crate::lut::apply(&src, l);
                                if let Some(dst) = crate::lut::save_result(&out, &photo) {
                                    lut_msg(app, &format!("已另存：{}", dst.file_name().and_then(|s| s.to_str()).unwrap_or("")), time);
                                } else {
                                    lut_msg(app, "保存失敗（格式或權限）", time);
                                }
                                app.lut.edit = None;
                                app.lut.big = None;
                                app.lut.big_tex = None;
                                app.lut.edit_lut = None;
                                app.lut.hover = None;
                            }
                        }
                    } else {
                        lut_msg(app, "沒有可保存的效果", time);
                    }
                }
            }
            let _ = bg;
        });
}
