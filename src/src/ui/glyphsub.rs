// ═══════════ 字形替換表（主程序自有視窗）═══════════
//
// 2026-12-02 用戶定案：把 TypeSwap 的「字形替換」搬進主程序，窗口歸主程序調用；
// 替換結果最後套用，擁有最高權限，能蓋掉 OpenCC 的預設字形。
// TypeSwap 本身仍由主程序工具頁「漢」啟動，兩者互不拆資料、互不干涉。

/// 視窗草稿：開窗時從 cfg 複一份，按「保存」才寫回 cfg 並立即生效；「取消」原樣丟掉。
#[derive(Clone)]
struct GlyphDraft {
    filter: String,
    /// 0＝全部；1＝只顯示已選；2＝只顯示自訂；3＝只看排除。
    filter_mode: u8,
    /// 導入／導出：貼路徑（不引 rfd），與會話導入導出同構。
    io_path: String,
    io_note: String,
    /// 破壞性操作一次確認：0＝無；1＝清空全部；2＝還原排除。
    pending_confirm: u8,
    /// 當前條目（字頭），給「刪除當前條目」用。
    current: String,
    new_src: String,
    new_dst: String,
    /// 新增條目的即時提示（例如「一次只能換一個字」）。
    note: String,
    sel: Vec<String>,
    custom: String,
    hidden: Vec<String>,
}

impl GlyphDraft {
    fn from_cfg(cfg: &crate::app::Config) -> Self {
        Self {
            filter: String::new(), filter_mode: 0, current: String::new(),
            new_src: String::new(), new_dst: String::new(), note: String::new(),
            io_path: String::new(), io_note: String::new(), pending_confirm: 0,
            sel: cfg.glyph_sel.clone(), custom: cfg.glyph_custom.clone(),
            hidden: cfg.glyph_hidden.clone(),
        }
    }
    /// 某字頭目前已選的字形（`原`＝保持原字形，不算替換）。
    fn picked(&self, src: &str) -> Option<&str> {
        self.sel.iter()
            .find_map(|k| k.split_once('\t').filter(|(s, _)| *s == src).map(|(_, f)| f))
    }
    fn pick(&mut self, src: &str, form: &str) {
        self.sel.retain(|k| k.split_once('\t').map(|(s, _)| s != src).unwrap_or(true));
        self.sel.push(format!("{}\t{}", src, form));
    }
    fn unpick(&mut self, src: &str) {
        self.sel.retain(|k| k.split_once('\t').map(|(s, _)| s != src).unwrap_or(true));
    }
    /// 自訂補充裡是否有這個字頭。
    fn has_custom(&self, src: &str) -> bool {
        self.custom.lines().any(|l| {
            crate::glyphsub::parse_pairs(l).iter().any(|(s, _)| s == src)
        })
    }
    /// 新增一條自訂字對（來源=目標），後寫蓋過先寫。
    /// 字形替換只換單字：來源、目標都必須恰好一個字，詞彙不收。
    fn add_new(&mut self) {
        let s = self.new_src.trim().to_string();
        let d = self.new_dst.trim().to_string();
        if s.is_empty() || d.is_empty() { return; }
        if !crate::glyphsub::is_single_char(&s) || !crate::glyphsub::is_single_char(&d) {
            self.note = "一次只能換一個字；詞彙請交給 OpenCC".to_string();
            return;
        }
        if s == d {
            self.note = "來源和目標一樣，不用換".to_string();
            return;
        }
        if !self.custom.is_empty() && !self.custom.ends_with('\n') { self.custom.push('\n'); }
        self.custom.push_str(&format!("{}={}\n", s, d));
        self.new_src.clear();
        self.new_dst.clear();
        self.current = s;
        self.note.clear();
    }
    /// 導出字對表到貼入的路徑；空路徑落到設定目錄 glyph-pairs-export.txt。
    fn export_to(&mut self) {
        let path = if self.io_path.trim().is_empty() {
            crate::app::config_dir().join("glyph-pairs-export.txt")
        } else {
            std::path::PathBuf::from(self.io_path.trim())
        };
        let text = crate::glyphsub::export_pairs(&self.sel, &self.custom, &self.hidden);
        match std::fs::write(&path, text) {
            Ok(_) => self.io_note = format!("已導出：{}", path.display()),
            Err(e) => self.io_note = format!("導出失敗：{}", e),
        }
    }
    /// 從貼入的路徑導入字對表；只收單字行，多字／壞行計入跳過。
    fn import_from(&mut self) {
        let path = std::path::PathBuf::from(self.io_path.trim());
        if self.io_path.trim().is_empty() {
            self.io_note = "請先貼入檔案路徑".to_string();
            return;
        }
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => { self.io_note = format!("讀取失敗：{}", e); return; }
        };
        match crate::glyphsub::import_pairs(&raw) {
            Ok((custom, hidden, skipped)) => {
                self.custom = custom;
                for h in hidden {
                    if !self.hidden.iter().any(|x| x == &h) { self.hidden.push(h); }
                }
                self.io_note = format!("已導入，略過 {} 列多字／無效資料（按保存才生效）", skipped);
            }
            Err(e) => self.io_note = format!("導入失敗：{}", e),
        }
    }
    /// 刪除當前條目：清掉勾選與自訂裡同一字頭的那一筆；排除清單（✕）另算，不誤刪。
    fn delete_current(&mut self) {
        let cur = self.current.clone();
        if cur.is_empty() { return; }
        self.unpick(&cur);
        self.custom = self.custom.lines()
            .filter(|l| !crate::glyphsub::parse_pairs(l).iter().any(|(s, _)| s == &cur))
            .collect::<Vec<_>>().join("\n");
        self.current.clear();
    }
}

/// 字形替換列的穩定隨機色：只在藍／紅兩色相取色，色相固定、色階隨機。
/// 藍＝OpenCC 默認標準繁體（不用改），紅＝使用者已選的字形（已改），兩色明顯區分。
/// 按字頭 FNV hash 取色階：同一字每次顔色一致，相鄰列仍可能換階，方便掃視哪些改過。
/// 全部取自和色表原色，字色走 `kw_ink` 深和色，不自己調 RGB。
fn glyph_hue(key: &str, blue: bool) -> (Color32, Color32) {
    const BLUE: &[&str] = &["白藍", "水色", "瓶覗", "浅縹", "青藤色"];
    const RED: &[&str] = &["紅梅色", "薄紅", "桃色", "甚三紅", "退紅"];
    let (palette, fallback): (&[&str], [u8; 3]) = if blue {
        (BLUE, [188, 226, 232])
    } else {
        (RED, [240, 144, 141])
    };
    let mut h: u32 = 2166136261;
    for b in key.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    let name = palette[(h as usize) % palette.len()];
    let rgb = crate::wairo::find(name).map(|(_, w)| w.rgb).unwrap_or(fallback);
    (Color32::from_rgb(rgb[0], rgb[1], rgb[2]), crate::wairo::kw_ink(rgb))
}

/// 畫字形替換表視窗。只由「設定 → 常規 → 介面 → 字形替換表」呼叫。
fn glyph_sub_window(ctx: &egui::Context, app: &mut App, p: &Pal, acts: &mut Vec<Act>) {
    let id = egui::Id::new("jhen_glyph_sub_draft");
    let mut draft = ctx.data(|d| d.get_temp::<GlyphDraft>(id))
        .unwrap_or_else(|| GlyphDraft::from_cfg(&app.cfg));
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;

    let scr = ctx.screen_rect();
    let size = Vec2::new(
        (820.0_f32).min(scr.width() - 56.0).max(560.0),
        (600.0_f32).min(scr.height() - 60.0).max(380.0),
    );
    egui::Window::new("字形替換表 · 優先於 OpenCC")
        .id(egui::Id::new("jhen_glyph_sub_win"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .current_pos(Pos2::new((scr.width() - size.x) * 0.5, (scr.height() - size.y) * 0.5))
        .default_size(size)
        .min_size(Vec2::new(560.0, 380.0))
        .constrain_to(scr.shrink(8.0))
        .frame(egui::Frame::none()
            .fill(crate::theme::popup_fill(p.panel))
            .rounding(egui::Rounding::same(crate::theme::R_WINDOW))
            .stroke(Stroke::new(1.0_f32, crate::theme::frame_line(p)))
            .inner_margin(egui::Margin::symmetric(14.0, 12.0))
            .shadow(crate::theme::pulse_frame_shadow()))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("字形替換表").size(16.0).strong().color(p.text));
                ui.label(RichText::new(
                    "最高優先：所有強制繁體轉完後才套這張表，能蓋掉 OpenCC 的預設字形。")
                    .size(11.0).color(p.weak));
                ui.add_space(4.0);
                // ── 顏色圖例：藍＝OpenCC 默認，紅＝我選的 ──
                ui.horizontal(|ui| {
                    let swatch = |ui: &mut egui::Ui, c: Color32| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 2.0, c);
                    };
                    swatch(ui, glyph_hue("opencc", true).0);
                    ui.label(RichText::new("藍＝OpenCC 默認標準繁體（不用改）").size(10.0).color(p.weak));
                    ui.add_space(10.0);
                    swatch(ui, glyph_hue("selected", false).0);
                    ui.label(RichText::new("紅＝我選的字形（已改）").size(10.0).color(p.weak));
                });
                ui.add_space(6.0);

                // ── 篩選：關鍵字 ＋ 只看已選／只看自訂 ──
                ui.horizontal(|ui| {
                    ui.label(RichText::new("查找").size(11.0).color(p.weak));
                    ui.add(egui::TextEdit::singleline(&mut draft.filter)
                        .hint_text("字頭／字形／拼音／部件")
                        .desired_width(210.0).font(FontId::proportional(12.0)));
                    egui::ComboBox::from_id_salt("jhen_glyph_mode")
                        .selected_text(match draft.filter_mode {
                            1 => "只顯示已選",
                            2 => "只顯示自訂",
                            3 => "只看排除",
                            _ => "全部",
                        })
                        .width(108.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.filter_mode, 0, "全部");
                            ui.selectable_value(&mut draft.filter_mode, 1, "只顯示已選");
                            ui.selectable_value(&mut draft.filter_mode, 2, "只顯示自訂");
                            ui.selectable_value(&mut draft.filter_mode, 3, "只看排除");
                        });
                });
                ui.add_space(4.0);

                let mut rows = crate::glyphsub::filter_rows(&draft.filter);
                if draft.filter_mode == 3 {
                    // 只看排除：直接由排除清單投影，不掃全表。
                    rows.retain(|r| draft.hidden.iter().any(|h| h == &r.src));
                } else if draft.filter_mode != 0 {
                    rows.retain(|r| match draft.filter_mode {
                        1 => draft.picked(&r.src).is_some() || draft.has_custom(&r.src),
                        2 => draft.has_custom(&r.src),
                        _ => true,
                    });
                }
                egui::ScrollArea::vertical().max_height((size.y - 248.0).max(80.0))
                    .id_salt("jhen_glyph_rows").show(ui, |ui| {
                        for row in rows {
                            // 「只看排除」要顯示被排除的字；其餘模式跳過。
                            if draft.filter_mode != 3 && draft.hidden.iter().any(|h| h == &row.src) { continue; }
                            let picked = draft.picked(&row.src).unwrap_or("").to_string();
                            // 最左側＝OpenCC 默認標準繁體字本身，藍底；右側候選選中則紅底。
                            let (def_bg, def_ink) = glyph_hue(&row.src, true);
                            let (sel_bg, sel_ink) = glyph_hue(&row.src, false);
                            ui.horizontal(|ui| {
                                let _is_cur = draft.current == row.src;
                                let head = egui::Button::new(
                                    RichText::new(&row.src).size(15.0).strong().color(def_ink))
                                    .fill(def_bg)
                                    .min_size(Vec2::new(36.0, 22.0));
                                if ui.add(head).on_hover_text("OpenCC 默認標準繁體，點選＝還原為預設並設為當前條目").clicked() {
                                    draft.unpick(&row.src);
                                    draft.current = row.src.clone();
                                }
                                let mut hit: Option<String> = None;
                                for f in &row.forms {
                                    let on = picked == *f;
                                    let b = egui::Button::new(
                                        RichText::new(f).size(13.0).strong()
                                            .color(if on { sel_ink } else { p.weak }))
                                        .fill(if on { sel_bg } else { p.panel })
                                        .min_size(Vec2::new(30.0, 22.0));
                                    if ui.add(b).on_hover_text(if on { "已選字形，再點取消改回默認" } else { "改用這個字形" }).clicked() {
                                        hit = Some(f.clone());
                                    }
                                }
                                if let Some(form) = hit {
                                    if picked == form { draft.unpick(&row.src); }
                                    else { draft.pick(&row.src, &form); }
                                }
                                if ui.add(egui::Button::new(RichText::new("✕").size(10.0).color(p.weak))
                                    .min_size(Vec2::new(20.0, 22.0)))
                                    .on_hover_text(if draft.hidden.iter().any(|h| h == &row.src) {
                                        "已排除，點此放回清單"
                                    } else { "整列排除，不再替換這個字" }).clicked()
                                {
                                    if draft.hidden.iter().any(|h| h == &row.src) {
                                        draft.hidden.retain(|x| x != &row.src);
                                    } else {
                                        draft.unpick(&row.src);
                                        draft.hidden.push(row.src.clone());
                                    }
                                }
                                // ④ 原字 → 現字 對照（唯讀，一眼看出改沒改）。
                                let excluded = draft.hidden.iter().any(|h| h == &row.src);
                                let shown = if excluded { "（已排除）".to_string() }
                                    else if picked.is_empty() { "原字".to_string() }
                                    else { picked.clone() };
                                ui.label(RichText::new(format!("{} → {}", row.src, shown))
                                    .size(11.0).color(if picked.is_empty() && !excluded { p.weak } else { p.accent }));
                            });
                        }
                    });

                ui.separator();
                // ── 新增條目：自訂字對，來源=目標 ──
                ui.horizontal(|ui| {
                    ui.label(RichText::new("新增條目").size(11.0).color(p.weak));
                    ui.add(egui::TextEdit::singleline(&mut draft.new_src)
                        .hint_text("來源").desired_width(100.0).font(FontId::proportional(12.0)));
                    ui.label(RichText::new("→").size(12.0).color(p.weak));
                    ui.add(egui::TextEdit::singleline(&mut draft.new_dst)
                        .hint_text("目標").desired_width(100.0).font(FontId::proportional(12.0)));
                    if ui.add(egui::Button::new(RichText::new("＋ 加入").size(12.0))
                        .min_size(Vec2::new(64.0, 24.0))).clicked() { draft.add_new(); }
                    ui.label(RichText::new("目前條目：").size(11.0).color(p.weak));
                    ui.label(RichText::new(if draft.current.is_empty() { "（未選）" } else { &draft.current })
                        .size(12.0).strong().color(p.text));
                });
                if !draft.note.is_empty() {
                    ui.label(RichText::new(&draft.note).size(11.0).color(p.accent));
                }
                ui.label(RichText::new("自訂補充（每行「單字=單字」，後寫蓋過上面勾選；也可直接改這裡）")
                    .size(11.0).color(p.weak));
                ui.add_sized([size.x - 30.0, 54.0], egui::TextEdit::multiline(&mut draft.custom)
                    .font(FontId::proportional(12.0)).hint_text("例如：霸=覇（一次一個字）"));

                // ⑤ 導入／導出：貼路徑、不引 rfd（與會話導入導出同構）。導入擋多字行。
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("導入／導出").size(11.0).color(p.weak));
                    ui.add(egui::TextEdit::singleline(&mut draft.io_path)
                        .hint_text("貼檔案路徑；留空導出到設定目錄").desired_width(360.0)
                        .font(FontId::proportional(12.0)));
                    if ui.add(egui::Button::new(RichText::new("導出").size(12.0))
                        .min_size(Vec2::new(56.0, 24.0))).clicked() { draft.export_to(); }
                    if ui.add(egui::Button::new(RichText::new("導入").size(12.0))
                        .min_size(Vec2::new(56.0, 24.0))).clicked() { draft.import_from(); }
                });
                if !draft.io_note.is_empty() {
                    ui.label(RichText::new(&draft.io_note).size(11.0).color(p.accent));
                }

                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("保存").size(12.0).strong())
                        .min_size(Vec2::new(76.0, 26.0)))
                        .on_hover_text("寫入設定並立即生效（最後套用，蓋過 OpenCC）").clicked() { apply = true; }
                    if ui.add(egui::Button::new(RichText::new("取消").size(12.0))
                        .min_size(Vec2::new(62.0, 26.0))).clicked() { cancel = true; }
                    let del = egui::Button::new(RichText::new("刪除當前條目").size(12.0));
                    if ui.add(del).on_hover_text("清掉目前選定字頭的勾選與自訂條目").clicked() { draft.delete_current(); }
                    // ⑥ 破壞性操作一次確認：第一次點掛起、第二次才執行，第三次／改別的動作取消。
                    let confirm_label = if draft.pending_confirm == 2 { "還原排除？再點確定" }
                        else if draft.pending_confirm == 1 { "清空全部？再點確定" }
                        else { "還原排除" };
                    if ui.add(egui::Button::new(RichText::new(confirm_label).size(12.0)))
                        .on_hover_text("把按 ✕ 整列排除的字頭放回清單；連點兩次才生效").clicked()
                    {
                        if draft.pending_confirm == 2 { draft.hidden.clear(); draft.pending_confirm = 0; }
                        else { draft.pending_confirm = 2; }
                    }
                    let clear_label = if draft.pending_confirm == 1 { "清空全部？再點確定" } else { "清空全部" };
                    if ui.add(egui::Button::new(RichText::new(clear_label).size(12.0)))
                        .on_hover_text("清掉勾選、自訂與排除清單，回到 OpenCC 原樣；連點兩次才生效").clicked()
                    {
                        if draft.pending_confirm == 1 {
                            draft.sel.clear(); draft.custom.clear(); draft.hidden.clear();
                            draft.current.clear(); draft.pending_confirm = 0;
                        } else { draft.pending_confirm = 1; }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("字形簿仍由工具葉「漢」啟動")
                            .size(10.0).color(p.weak));
                    });
                });
            });
        });

    ctx.data_mut(|d| d.insert_temp(id, draft.clone()));
    if apply {
        let cfg = &mut app.cfg;
        cfg.glyph_sel = draft.sel;
        cfg.glyph_custom = draft.custom;
        cfg.glyph_hidden = draft.hidden;
        crate::glyphsub::set_from_cfg(&cfg.glyph_sel, &cfg.glyph_custom, &cfg.glyph_hidden);
        app.mark_cfg_dirty();
        app.toast = Some((
            format!("字形替換已保存：{} 組（最後套用，蓋過 OpenCC）", crate::glyphsub::pairs_count()),
            ctx.input(|i| i.time),
        ));
        acts.push(Act::CloseDialog);
    } else if cancel || !open {
        acts.push(Act::CloseDialog);
    }
}
