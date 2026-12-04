//! 应用状态与界面（Office 2007 Ribbon 风格自绘）。

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Vec2};

use crate::engine;
use crate::table::{escape_field, ReplaceTable};

/// TextPro6 允许 50 张表，这里保持同样的槽位数。
const TABLE_SLOTS: usize = 50;

// —— Office 2007 蓝的取色（对着截图取的，不是随手调）——
/// 字形清單裡的選中色（字頭與字形都只換顏色，不位移）
/// 字形清單的斑馬紋底色與滑過去的底色
/// 字形窗的卡片底色與邊線

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Replace,
    Convert,
    Parts,
}

impl Tab {
    fn label(&self) -> &'static str {
        match self {
            Tab::Replace => "替換",
            Tab::Convert => "簡繁",
            Tab::Parts => "部件",
        }
    }
    fn all() -> [Tab; 3] {
        [Tab::Replace, Tab::Convert, Tab::Parts]
    }
}

/// 一個保存好的字形替換方案：選了哪些字的哪個字形 + 自訂補充。
/// 用戶選好一組之後命名存起來，下次直接套用。
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct GlyphProfile {
    name: String,
    /// 每一項是 `來源字\t目標字形`
    #[serde(default)]
    sel: Vec<String>,
    #[serde(default)]
    custom: String,
}

#[derive(Clone, Debug)]
enum Action {
    Open,
    Save,
    SaveAs,
    ManageTables,
    ApplyTable(usize),
    /// 执行第 n 个 OpenCC 转换标准（索引指向 opencc::CONFIGS）
    Convert(usize),
    /// 只套字形表，不做转换
    ApplyGlyph,
    /// 打开字形表窗口（点选 + 检索）
    PickGlyphTable,
    /// 批量部件替换：第 n 組部件（`彔⇄录`），forward=true 走左→右
    PartSwap(usize, bool),
    /// 新建一张表：跳到第一个空槽
    NewTable,
    Undo,
}

/// 正文可以換的三種字體：黑體（介面同一支）、楷體、宋體。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorFont {
    Hei,
    Kai,
    Song,
}

impl EditorFont {
    pub const ALL: [EditorFont; 3] = [EditorFont::Hei, EditorFont::Kai, EditorFont::Song];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hei => "黑體",
            Self::Kai => "楷體",
            Self::Song => "宋體",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Hei => "hei",
            Self::Kai => "kai",
            Self::Song => "song",
        }
    }

    fn from_key(k: &str) -> Self {
        match k {
            "kai" => Self::Kai,
            "song" => Self::Song,
            _ => Self::Hei,
        }
    }

    fn family(self) -> egui::FontFamily {
        match self {
            Self::Hei => egui::FontFamily::Proportional,
            Self::Kai => egui::FontFamily::Name("ed-kai".into()),
            Self::Song => egui::FontFamily::Name("ed-song".into()),
        }
    }
}

pub struct App {
    text: String,
    file_path: Option<PathBuf>,
    tables: Vec<ReplaceTable>,
    tab: Tab,
    font_size: f32,
    /// 正文用哪種字體（黑體／楷體／宋體），連同字號一起落盤
    editor_font: EditorFont,
    /// 狀態列訊息（配色固定出廠亮色，不提供換膚）
    status: String,

    // 替换表管理窗口
    show_manager: bool,
    editing_index: usize,
    editing_text: String,
    editing_name: String,
    editing_filter: String,
    editing_regex: bool,
    editing_whole_word: bool,
    editing_escape: bool,
    editing_ignore_case: bool,
    manager_dirty: bool,

    /// 只记「整体性操作」（替换、打开、批量替换）之前的全文快照。
    /// 逐字输入由 egui 的 TextEdit 自己管，不在这里掺和。
    undo_stack: Vec<String>,

    /// 大文本替换丢到后台线程，避免把界面卡死
    bg: Option<std::sync::mpsc::Receiver<Result<(String, usize), String>>>,
    bg_snapshot: String,

    /// 字形替换：清单里逐个点选的字形。每一项是 `来源字\t目标字形`，
    /// 同一個字只保留一個選中的字形。外加一段可选的自订补充。
    glyph_sel: std::collections::BTreeSet<String>,
    /// 在字形替換表裡按行刪掉的字頭（按行點 ✕ 就進這裡，落盤保存，可整體還原）
    glyph_hidden: std::collections::BTreeSet<String>,
    glyph_custom: String,
    /// 字形窗内的检索词
    glyph_filter: String,
    /// 保存好的方案（命名的勾选组合），可再次载入
    glyph_profiles: Vec<GlyphProfile>,
    /// 当前套用的方案下标
    glyph_profile_cur: Option<usize>,
    /// 「保存为方案」输入的名字
    glyph_profile_name: String,
    show_glyph_picker: bool,

    /// Ribbon 收起状态。Office 里双击选项卡、或按 Ctrl+F1 可以把功能区收起来，
    /// 只留一条选项卡；收起后点任一选项卡即展开。
    ribbon_collapsed: bool,

    /// 左上角的樱花圆章：纯装饰，贴图只在启动时上传一次
    start_btn_tex: Option<egui::TextureHandle>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::migrate_state_dir();
        install_fonts(&cc.egui_ctx);
        // 配色固定出廠亮色（換膚已移除），套用一次即可。
        cc.egui_ctx.set_visuals(visuals_for(pal()));
        let mut app = Self {
            text: "　　TypeSwap 的自定義替換表，本質是一張「源串=目標串」的文本表。\n　　這裡已經接上 Rust 的匹配引擎：字面模式走最長優先單次掃描，正則模式逐條鏈式應用。\n\n　　試試在「替換」選項卡里裝載一張表：\n　　　中=zhong1\n　　　國=guo2\n　　　人=ren2\n\n　　然後點「自定義替換」。".to_string(),
            file_path: None,
            tables: vec![ReplaceTable::default(); TABLE_SLOTS],
            tab: Tab::Replace,
            font_size: 15.0,
            editor_font: EditorFont::Hei,
            status: "就緒".to_string(),
            show_manager: false,
            editing_index: 0,
            editing_text: String::new(),
            editing_name: String::new(),
            editing_filter: String::new(),
            editing_regex: false,
            editing_whole_word: false,
            editing_escape: false,
            editing_ignore_case: false,
            manager_dirty: false,
            undo_stack: Vec::new(),
            bg: None,
            bg_snapshot: String::new(),
            glyph_sel: std::collections::BTreeSet::new(),
            glyph_hidden: std::collections::BTreeSet::new(),
            glyph_custom: String::new(),
            glyph_filter: String::new(),
            glyph_profiles: Vec::new(),
            glyph_profile_cur: None,
            glyph_profile_name: String::new(),
            show_glyph_picker: false,
            ribbon_collapsed: false,
            // 贴图在这里一次性上传，不放进绘制循环里反复 load
            start_btn_tex: Some(cc.egui_ctx.load_texture(
                "textpro_start_btn",
                crate::assets::start_button_image(),
                egui::TextureOptions::LINEAR,
            )),
        };
        app.load_config();
        app.load_ui_prefs();
        app.load_glyph();
        app.load_profiles();
        app
    }

    /// 舊目錄 `textpro-rs` → 新目錄 `typeswap`：新目錄不存在時把四份 json 拷過去。
    /// 舊目錄原樣留著，不刪；新目錄已存在就什麼都不做（避免覆蓋使用者新寫的設定）。
    fn migrate_state_dir() {
        let Some(base) = state_base() else { return };
        let new = base.join(STATE_DIR);
        let old = base.join(STATE_DIR_OLD);
        if new.exists() || !old.exists() {
            return;
        }
        if std::fs::create_dir_all(&new).is_err() {
            return;
        }
        for f in ["tables.json", "ui.json", "glyph.json", "glyph_profiles.json"] {
            let src = old.join(f);
            if src.exists() {
                let _ = std::fs::copy(&src, new.join(f));
            }
        }
    }

    fn config_path() -> Option<PathBuf> {
        let base = state_base()?;
        Some(base.join(STATE_DIR).join("tables.json"))
    }

    /// 正文的字體／字號單獨落在 ui.json，不跟替換表混在一起

    fn ui_prefs_path() -> Option<PathBuf> {
        let base = state_base()?;
        Some(base.join(STATE_DIR).join("ui.json"))
    }

    fn save_ui_prefs(&self) {
        let Some(p) = Self::ui_prefs_path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        #[derive(serde::Serialize)]
        struct UiCfg<'a> {
            font: &'a str,
            size: f32,
        }
        let cfg = UiCfg {
            font: self.editor_font.key(),
            size: self.font_size,
        };
        if let Ok(s) = serde_json::to_string_pretty(&cfg) {
            let _ = std::fs::write(p, s);
        }
    }

    fn load_ui_prefs(&mut self) {
        let Some(p) = Self::ui_prefs_path() else { return };
        let Ok(raw) = std::fs::read_to_string(&p) else { return };
        #[derive(serde::Deserialize)]
        struct UiCfg {
            #[serde(default)]
            font: String,
            #[serde(default)]
            size: f32,
        }
        let Ok(cfg) = serde_json::from_str::<UiCfg>(&raw) else {
            return;
        };
        self.editor_font = EditorFont::from_key(&cfg.font);
        if (10.0..=36.0).contains(&cfg.size) {
            self.font_size = cfg.size;
        }
    }

    /// 字形替换的勾选状态落盘位置，跟 50 个替换槽分开存
    fn glyph_path() -> Option<PathBuf> {
        let base = state_base()?;
        Some(base.join(STATE_DIR).join("glyph.json"))
    }

    fn save_glyph(&self) {
        let Some(p) = Self::glyph_path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        #[derive(serde::Serialize)]
        struct GlyphCfg<'a> {
            sel: Vec<&'a str>,
            hidden: Vec<&'a str>,
            custom: &'a str,
        }
        let cfg = GlyphCfg {
            sel: self.glyph_sel.iter().map(|s| s.as_str()).collect(),
            hidden: self.glyph_hidden.iter().map(|s| s.as_str()).collect(),
            custom: &self.glyph_custom,
        };
        if let Ok(s) = serde_json::to_string_pretty(&cfg) {
            let _ = std::fs::write(p, s);
        }
    }

    fn load_glyph(&mut self) {
        let Some(p) = Self::glyph_path() else { return };
        let Ok(bytes) = std::fs::read(&p) else { return };
        let text = crate::table::decode_text(&bytes);
        #[derive(serde::Deserialize)]
        struct GlyphCfg {
            #[serde(default)]
            sel: Vec<String>,
            #[serde(default)]
            hidden: Vec<String>,
            #[serde(default)]
            custom: String,
        }
        let Ok(cfg) = serde_json::from_str::<GlyphCfg>(&text) else {
            return;
        };
        // 只收清单里还存在的项，表改过之后不会留下幽灵条目
        self.glyph_sel = cfg
            .sel
            .into_iter()
            .filter(|k| match crate::glyph::split_key(k) {
                Some((s, t)) => crate::glyph::has_form(s, t),
                None => false,
            })
            .collect();
        // 刪掉的列：只留表裡真的還有的字頭，表改過之後不會留下幽靈條目
        self.glyph_hidden = cfg.hidden.into_iter().collect();
        self.glyph_custom = cfg.custom;
    }

    /// 已点选的字形 + 自订补充，合成一张字对表。
    /// 清单保证每个字只选一个字形，所以这里不会有同键冲突。
    fn glyph_pairs(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .glyph_sel
            .iter()
            .filter_map(|k| k.split_once('\t'))
            .map(|(s, t)| (s.to_string(), t.to_string()))
            // 字形替換只換單字：擋掉手改 glyph.json 塞進來的多字鍵。
            // 「保持原字形」的選擇（來源＝目標）只是記住已確認，不參與替換。
            .filter(|(s, t)| s.chars().count() == 1 && t.chars().count() == 1
                && s != t && !self.glyph_hidden.contains(s))
            .collect();
        // 自訂補充也要跳過已被整列刪掉的字頭，否則刪了還會生效
        out.extend(
            crate::glyph::parse_pairs(&self.glyph_custom)
                .into_iter()
                .filter(|(s, _)| !self.glyph_hidden.contains(s)),
        );

        let mut seen = std::collections::HashSet::new();
        let mut dedup = Vec::new();
        for (k, v) in out.into_iter().rev() {
            if seen.insert(k.clone()) {
                dedup.push((k, v));
            }
        }
        dedup.reverse();
        dedup
    }

    /// 交給替換引擎的表：字形對都是單字，按 `源=目標` 拼回去即可。
    /// 來源全是單字，最長匹配在这里不影響結果；引擎只跑一輪、不鏈式。
    fn glyph_table(&self) -> ReplaceTable {
        let mut raw = String::new();
        for (a, b) in self.glyph_pairs() {
            raw.push_str(&escape_field(&a));
            raw.push('=');
            raw.push_str(&escape_field(&b));
            raw.push('\n');
        }
        ReplaceTable::new(raw)
    }

    fn glyph_active(&self) -> bool {
        !self.glyph_sel.is_empty()
            || !crate::glyph::parse_pairs(&self.glyph_custom).is_empty()
    }

    /// 状态栏/按钮上的一句话摘要
    fn glyph_summary(&self) -> String {
        let n = self.glyph_pairs().len();
        let custom_n = crate::glyph::parse_pairs(&self.glyph_custom).len();
        let sel_n = self.glyph_sel.len();
        if sel_n == 0 && custom_n == 0 {
            "未啟用".to_string()
        } else if sel_n == 0 {
            format!("自訂 {custom_n} 字")
        } else {
            format!("{sel_n} 字（{n} 條）")
        }
    }

    /// 检索交给 glyph::matches：漢字比對字頭、字形與部件，字母比對拼音。

    fn profile_path() -> Option<PathBuf> {
        let base = state_base()?;
        Some(base.join(STATE_DIR).join("glyph_profiles.json"))
    }

    fn save_profiles(&self) {
        let Some(p) = Self::profile_path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.glyph_profiles) {
            let _ = std::fs::write(p, s);
        }
    }

    fn load_profiles(&mut self) {
        let Some(p) = Self::profile_path() else { return };
        let Ok(bytes) = std::fs::read(&p) else { return };
        let text = crate::table::decode_text(&bytes);
        let Ok(v) = serde_json::from_str::<Vec<GlyphProfile>>(&text) else {
            return;
        };
        self.glyph_profiles = v;
    }

    fn load_config(&mut self) {
        let Some(path) = Self::config_path() else { return };
        let Ok(raw) = std::fs::read_to_string(&path) else { return };
        let Ok(dto) = serde_json::from_str::<Vec<TableDto>>(&raw) else {
            return;
        };
        for (i, d) in dto.into_iter().enumerate().take(TABLE_SLOTS) {
            self.tables[i] = d.into_table();
        }
    }

    fn save_config(&mut self) {
        let Some(path) = Self::config_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let dto: Vec<TableDto> = self.tables.iter().map(TableDto::from_table).collect();
        match serde_json::to_string_pretty(&dto) {
            Ok(s) => {
                let _ = std::fs::write(&path, s);
            }
            Err(e) => self.status = format!("保存配置失敗：{e}"),
        }
    }

    fn sync_manager_from_table(&mut self) {
        let t = &self.tables[self.editing_index];
        self.editing_text = t.raw().to_string();
        self.editing_name = t.name.clone().unwrap_or_default();
        self.editing_filter = t.filter.clone().unwrap_or_default();
        self.editing_regex = t.regex_mode;
        self.editing_whole_word = t.whole_word;
        self.editing_escape = t.interpret_escape;
        self.editing_ignore_case = t.ignore_case;
        self.manager_dirty = false;
    }

    fn commit_manager(&mut self) {
        let i = self.editing_index;
        self.tables[i].set_raw(self.editing_text.clone());
        self.tables[i].name = if self.editing_name.trim().is_empty() {
            None
        } else {
            Some(self.editing_name.trim().to_string())
        };
        self.tables[i].filter = if self.editing_filter.trim().is_empty() {
            None
        } else {
            Some(self.editing_filter.trim().to_string())
        };
        self.tables[i].regex_mode = self.editing_regex;
        self.tables[i].whole_word = self.editing_whole_word;
        self.tables[i].interpret_escape = self.editing_escape;
        self.tables[i].ignore_case = self.editing_ignore_case;
        self.manager_dirty = false;
        // 改完就落盘，否则关掉程序下次全丢
        self.save_config();
    }

    fn push_undo(&mut self) {
        const MAX_UNDO: usize = 60;
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.text.clone());
    }

    fn undo(&mut self) {
        match self.undo_stack.pop() {
            Some(prev) => {
                self.text = prev;
                self.status = format!("已撤銷（還可再退 {} 步）", self.undo_stack.len());
            }
            None => self.status = "沒有可撤銷的操作".to_string(),
        }
    }

    fn apply_table(&mut self, idx: usize) {
        if idx >= TABLE_SLOTS {
            return;
        }
        let table = self.tables[idx].clone();
        if table.is_empty() {
            self.status = format!("第 {} 張表是空的", idx + 1);
            return;
        }
        if self.bg.is_some() {
            self.status = "上一個後臺替換還沒跑完".to_string();
            return;
        }

        // 大文本走后台：几 MB 文本在前台跑会让界面假死几秒到几十秒
        const BG_THRESHOLD: usize = 200_000;
        if self.text.len() > BG_THRESHOLD {
            let text = self.text.clone();
            let t = table.clone();
            let tables = self.tables.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            self.bg_snapshot = self.text.clone();
            self.bg = Some(rx);
            self.status = format!("{}：正在後臺替換…", table.display_name(idx + 1));
            std::thread::spawn(move || {
                let hits = engine::count_hits(&text, &t);
                let r = engine::apply_table(&text, &t, &tables, 0)
                    .map(|out| (out, hits))
                    .map_err(|e| e.to_string());
                let _ = tx.send(r);
            });
            return;
        }

        let hits = engine::count_hits(&self.text, &table);
        match engine::apply_table(&self.text, &table, &self.tables, 0) {
            Ok(new_text) => {
                self.push_undo();
                self.text = new_text;
                self.status = format!("{}：已替換 {} 處", table.display_name(idx + 1), hits);
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    /// 跑一个 OpenCC 转换标准；若已设定字形表，紧接着套用字形表。
    /// 顺序固定为「先转换、再字形」，所以字形表的结果最终生效。
    fn apply_opencc(&mut self, idx: usize) {
        let Some(cfg) = crate::opencc::CONFIGS.get(idx) else {
            return;
        };
        if self.bg.is_some() {
            self.status = "上一個後臺替換還沒跑完".to_string();
            return;
        }
        self.push_undo();
        let (mut out, segs) = crate::opencc::convert(&self.text, cfg);

        let mut glyph_hits = 0usize;
        let mut glyph_name = None;
        if self.glyph_active() {
            let gtable = self.glyph_table();
            glyph_hits = engine::count_hits(&out, &gtable);
            if let Ok(v) = engine::apply_table(&out, &gtable, &[], 0) {
                out = v;
                glyph_name = Some(self.glyph_summary());
            }
        }
        self.text = out;
        self.status = match (&glyph_name, glyph_hits) {
            (Some(name), 0) => format!("{}：轉換 {} 段（字形表 {} 無命中）", cfg.title, segs, name),
            (Some(name), n) => format!("{}：轉換 {} 段，{} 校正字形 {} 處", cfg.title, segs, name, n),
            (None, _) => format!("{}：轉換 {} 段", cfg.title, segs),
        };
    }

    /// 只做字形替换，不跑转换标准。
    fn apply_glyph_only(&mut self) {
        if !self.glyph_active() {
            self.status = "字形替換還沒勾選任何表".to_string();
            self.show_glyph_picker = true;
            return;
        }
        let gtable = self.glyph_table();
        let hits = engine::count_hits(&self.text, &gtable);
        match engine::apply_table(&self.text, &gtable, &[], 0) {
            Ok(out) => {
                self.push_undo();
                self.text = out;
                self.status = format!(
                    "字形替換（{}）：已替換 {} 處",
                    self.glyph_summary(),
                    hits
                );
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    /// 批量部件替换：把正文里所有含该部件的字换成另一种写法。
    /// 例：`彔⇄录` 走左→右，`錄`→`録`、`綠`→`緑`，一次改完。
    fn apply_part_swap(&mut self, gi: usize, forward: bool) {
        let groups = crate::glyph::part_swaps();
        let Some(g) = groups.get(gi) else {
            self.status = "部件組不存在".to_string();
            return;
        };
        let pairs: Vec<(String, String)> = if forward {
            g.fwd.clone()
        } else {
            g.bwd.clone()
        };
        if pairs.is_empty() {
            self.status = format!("{}：沒有可換的字", g.key);
            return;
        }
        let mut raw = String::new();
        for (a, b) in &pairs {
            raw.push_str(&escape_field(a));
            raw.push('=');
            raw.push_str(&escape_field(b));
            raw.push('\n');
        }
        let t = ReplaceTable::new(raw);
        let hits = engine::count_hits(&self.text, &t);
        let arrow = if forward {
            format!("{}→{}", g.left, g.right)
        } else {
            format!("{}→{}", g.right, g.left)
        };
        if hits == 0 {
            self.status = format!(
                "批量部件 {arrow}：正文裡沒有可換的字（共 {} 對）",
                pairs.len()
            );
            return;
        }
        match engine::apply_table(&self.text, &t, &[], 0) {
            Ok(out) => {
                self.push_undo();
                self.text = out;
                self.status = format!("批量部件 {arrow}：已替換 {hits} 處（共 {} 對）", pairs.len());
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn handle(&mut self, action: Action) {
        // 后台替换跑着的时候别让「打开/替换/撤销」把正文换掉，否则结果回来会覆盖
        if self.bg.is_some()
            && matches!(
                &action,
                Action::Open
                    | Action::ApplyTable(_)
                    | Action::Convert(_)
                    |                 Action::ApplyGlyph
                    | Action::Undo
            )
        {
            self.status = "後臺替換進行中，請稍候".to_string();
            return;
        }
        match action {
            Action::Open => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("文本", &["txt", "htm", "html", "md", "csv"])
                    .pick_file()
                {
                    match std::fs::read(&p) {
                        Ok(bytes) => {
                            self.push_undo();
                            self.text = crate::table::decode_text(&bytes);
                            self.file_path = Some(p.clone());
                            self.status = format!("已打開 {}", p.display());
                        }
                        Err(e) => self.status = format!("打開失敗：{e}"),
                    }
                }
            }
            Action::Save => {
                if let Some(p) = self.file_path.clone() {
                    match std::fs::write(&p, self.text.as_bytes()) {
                        Ok(_) => self.status = format!("已保存 {}", p.display()),
                        Err(e) => self.status = format!("保存失敗：{e}"),
                    }
                } else {
                    self.handle(Action::SaveAs);
                }
            }
            Action::SaveAs => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("文本", &["txt"])
                    .save_file()
                {
                    match std::fs::write(&p, self.text.as_bytes()) {
                        Ok(_) => {
                            self.file_path = Some(p.clone());
                            self.status = format!("已另存為 {}", p.display());
                        }
                        Err(e) => self.status = format!("另存失敗：{e}"),
                    }
                }
            }
            Action::ManageTables => {
                self.show_manager = true;
                self.status = "已打開「設置自定義替換表」".to_string();
                self.sync_manager_from_table();
            }
            Action::ApplyTable(i) => self.apply_table(i),
            Action::Convert(i) => self.apply_opencc(i),
            Action::ApplyGlyph => self.apply_glyph_only(),
            Action::PickGlyphTable => {
                self.show_glyph_picker = true;
                self.status = "已打開「字形替代表」".to_string();
            }
            Action::PartSwap(gi, forward) => self.apply_part_swap(gi, forward),
            Action::NewTable => {
                let empty = (0..TABLE_SLOTS).find(|i| self.tables[*i].is_empty());
                match empty {
                    Some(i) => {
                        if self.manager_dirty {
                            self.commit_manager();
                        }
                        self.editing_index = i;
                        self.editing_text.clear();
                        self.editing_name.clear();
                        self.editing_filter.clear();
                        self.manager_dirty = false;
                        self.show_manager = true;
                        self.status = format!("已新建第 {} 張表，寫好內容按「應用並關閉」", i + 1);
                    }
                    None => self.status = "50 個槽位都裝滿了，請先在設置裡清空一張".to_string(),
                }
            }
            Action::Undo => self.undo(),
        }
    }

    fn loaded_tables(&self) -> Vec<usize> {
        self.tables
            .iter()
            .enumerate()
            // 只有名字、还没写条目的表也要列出来，不然刚新建的那张在替换页找不到
            .filter(|(_, t)| !t.is_empty() || t.name.is_some())
            .map(|(i, _)| i)
            .collect()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut pending: Option<Action> = None;

        // ---- 收后台替换的结果 ----
        let mut bg_result: Option<Result<(String, usize), String>> = None;
        if let Some(rx) = self.bg.as_ref() {
            match rx.try_recv() {
                Ok(r) => bg_result = Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    bg_result = Some(Err("後臺線程異常結束".to_string()))
                }
            }
        }
        if let Some(r) = bg_result {
            self.bg = None;
            match r {
                Ok((new_text, hits)) => {
                    // 快照是替换前的内容，直接入栈（顺序与同步路径一致）
                    let snap = std::mem::take(&mut self.bg_snapshot);
                    if self.undo_stack.len() >= 60 {
                        self.undo_stack.remove(0);
                    }
                    self.undo_stack.push(snap);
                    self.text = new_text;
                    self.status = format!("已替換 {hits} 處（後臺）");
                }
                Err(e) => self.status = e,
            }
        }

        // ---- 快捷键 ----
        // Ctrl+Z 只在「有整体操作快照」时接管，其余情况留给 TextEdit 自己的 undo
        if !self.undo_stack.is_empty()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
        {
            self.handle(Action::Undo);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.handle(Action::Open);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.handle(Action::Save);
        }
        // Ctrl+F1 收合/展开功能区，和 Office 一致
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F1)) {
            self.ribbon_collapsed = !self.ribbon_collapsed;
        }

        // ---- 拖一个文本文件进窗口就打开 ----
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(p) = dropped.first() {
            if let Ok(bytes) = std::fs::read(p) {
                self.push_undo();
                self.text = crate::table::decode_text(&bytes);
                self.file_path = Some(p.clone());
                self.status = format!("拖入並打開 {}", p.display());
            }
            ctx.input_mut(|i| i.raw.dropped_files.clear());
        }

        let ribbon_h = if self.ribbon_collapsed { 30.0 } else { 120.0 };
        egui::Panel::top("ribbon")
            .default_size(ribbon_h)
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| {
                pending = self.draw_ribbon(ui);
            });

        egui::Panel::bottom("status")
            .default_size(22.0)
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| {
                let (rect, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                vgrad(ui.painter(), rect, c_status_top(), c_status_bot());
                ui.painter().text(
                    rect.left_center() + Vec2::new(10.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    &self.status,
                    FontId::proportional(12.0),
                    c_text_dim(),
                );
                let right = format!(
                    "{} 字符   {} 張表   字形替換 {}",
                    self.text.chars().count(),
                    self.loaded_tables().len(),
                    self.glyph_summary()
                );
                ui.painter().text(
                    rect.right_center() - Vec2::new(10.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    right,
                    FontId::proportional(12.0),
                    c_text_dim(),
                );
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(c_card())
                    .inner_margin(egui::Margin::same(6)),
            )
            .show(ui, |ui| {
                let busy = self.bg.is_some();
                // 正文上方的字體條：換字體、挑字號，長文讀起來舒服
                let mut pick = self.editor_font;
                let mut size = self.font_size;
                let mut reset = false;
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("字體").size(12.0).color(c_text_dim()));
                        egui::ComboBox::from_id_salt("editor_font_pick")
                            .width(68.0)
                            .selected_text(pick.label())
                            .show_ui(ui, |ui| {
                                for f in EditorFont::ALL {
                                    ui.selectable_value(&mut pick, f, f.label());
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("字號").size(12.0).color(c_text_dim()));
                        egui::ComboBox::from_id_salt("editor_size_pick")
                            .width(60.0)
                            .selected_text(format!("{:.0}", size))
                            .show_ui(ui, |ui| {
                                for n in [
                                    10.0_f32, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0,
                                    24.0, 28.0, 32.0, 36.0,
                                ] {
                                    if ui
                                        .selectable_label((size - n).abs() < 0.5, format!("{n:.0}"))
                                        .clicked()
                                    {
                                        size = n;
                                    }
                                }
                            });
                        if ui.button("重設").clicked() {
                            reset = true;
                        }
                        ui.label(
                            egui::RichText::new(format!("{} · {:.0}", pick.label(), size))
                                .size(12.0)
                                .color(c_text_dim()),
                        );
                        ui.add_space(10.0);
                    });
                });
                if reset {
                    pick = EditorFont::Hei;
                    size = 15.0;
                }
                if pick != self.editor_font || (size - self.font_size).abs() > f32::EPSILON {
                    self.editor_font = pick;
                    self.font_size = size;
                    self.save_ui_prefs();
                    self.status = format!("正文字體：{} 字號 {:.0}", pick.label(), size);
                }
                hair_line(ui);
                ui.add_enabled_ui(!busy, |ui| {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let editor = egui::TextEdit::multiline(&mut self.text)
                                .id(egui::Id::unique(EDITOR_ID))
                                .font(FontId::new(self.font_size, self.editor_font.family()))
                                .desired_width(f32::INFINITY)
                                .lock_focus(true);
                            ui.add_sized(
                                Vec2::new(ui.available_width(), ui.available_height()),
                                editor,
                            );
                        });
                });
            });

        if self.show_manager {
            self.manager_window(&ctx);
        }
        if self.show_glyph_picker {
            self.glyph_window(&ctx);
        }

        if let Some(a) = pending {
            self.handle(a);
            // 点击当帧 Window 还没轮到绘制，必须再要一帧，否则弹窗不出来
            ctx.request_repaint();
        }
    }
}

impl App {
    /// 画 Ribbon，返回本帧被点中的动作。
    fn draw_ribbon(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        // 自绘内容不占 Ui 空间，不先把高度占下来，Panel 会塌到最小高度
        let tab_h = 30.0;
        let row_h = 96.0;
        // 先把這一頁的分組算出來、逐組量寬，再決定 Ribbon 要幾列——
        // 「自動分配功能面板」就是這一步：一列排不下就往下一列放。
        let avail_w = ui.available_width();
        let groups: Vec<Group> = if self.ribbon_collapsed {
            Vec::new()
        } else {
            self.ribbon_groups()
        };
        let small = matches!(self.tab, Tab::Convert | Tab::Parts);
        let mut places: Vec<(usize, f32, f32)> = Vec::new();
        let mut row = 0usize;
        let mut gx_measure = 8.0f32;
        let max_w = (avail_w - 8.0).max(200.0);
        for g in &groups {
            let (gw, _, _) = self.group_metrics(g, small);
            if gx_measure + gw > max_w && gx_measure > 8.0 {
                row += 1;
                gx_measure = 8.0;
            }
            places.push((row, gx_measure, gw));
            gx_measure += gw + 6.0;
        }
        let rows = if places.is_empty() {
            0
        } else {
            places.iter().map(|p| p.0).max().unwrap_or(0) + 1
        };
        let h = if self.ribbon_collapsed {
            tab_h
        } else {
            tab_h + rows as f32 * row_h + 4.0
        };
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
        // 自绘内容一律裁到这条 Ribbon 里，避免组宽溢出时画到窗口边缘留下残影
        let painter = ui.painter().with_clip_rect(rect);
        let panel_rect = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + tab_h),
            rect.max,
        );
        let tab_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), tab_h));

        // 选项卡条
        vgrad(&painter, tab_rect, c_tabbar_top(), c_tabbar_bot());

        // 左上角的 Office 按钮：樱花圆章贴图 + 玻璃高光（高光压在贴图上，位置固定在左上）
        let ball_c = Pos2::new(tab_rect.left() + 24.0, tab_rect.center().y);
        let ball_r = 13.0;
        let ball_rect = Rect::from_center_size(ball_c, Vec2::splat(ball_r * 2.0));
        // 只做悬停观察：这颗球点下去容易连带触发 Ribbon 按钮，
        // 原版 TextPro 也不响应点击，就保持纯装饰
        let ball_resp = ui.interact(ball_rect, ui.make_persistent_id("office_ball"), Sense::hover());
        let hi = if ball_resp.hovered() { 1.35_f32 } else { 1.0_f32 };

        // 落影：让圆章从选项卡条上浮起来
        painter.circle_filled(
            ball_c + Vec2::new(0.0, 1.2),
            ball_r + 0.6,
            Color32::from_rgba_unmultiplied(0x1A, 0x22, 0x3A, 38),
        );
        match &self.start_btn_tex {
            Some(tex) => {
                painter.image(
                    tex.id(),
                    ball_rect,
                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => {
                // 贴图没上传成功时的退路，保持原样不至于开天窗
                painter.circle_filled(ball_c, ball_r, Color32::from_rgb(0x3F, 0x6E, 0xA8));
                painter.text(
                    ball_c,
                    egui::Align2::CENTER_CENTER,
                    "T",
                    FontId::proportional(14.0),
                    Color32::WHITE,
                );
            }
        }

        // 弧面柔光：大椭圆铺一层，再叠小的做高光核心，边界带渐变才是球面不是白片
        gloss_oval(
            &painter,
            ball_c + Vec2::new(-0.5, -ball_r * 0.44),
            ball_r * 0.86,
            ball_r * 0.52,
            (84.0 * hi).min(255.0) as u8,
        );
        gloss_oval(
            &painter,
            ball_c + Vec2::new(-1.8, -ball_r * 0.64),
            ball_r * 0.46,
            ball_r * 0.26,
            (72.0 * hi).min(255.0) as u8,
        );

        // 左上贴边的高光弧：这一道是「玻璃质感」的关键，hover 时更亮
        let arc_r = ball_r - 0.9;
        let mut arc = Vec::with_capacity(16);
        for k in 0..=14 {
            let t = k as f32 / 14.0;
            let a = -std::f32::consts::PI * (0.88 - 0.48 * t);
            arc.push(Pos2::new(ball_c.x + arc_r * a.cos(), ball_c.y + arc_r * a.sin()));
        }
        painter.add(egui::Shape::line(
            arc,
            egui::Stroke::new(1.3, Color32::from_rgba_unmultiplied(255, 255, 255, (185.0 * hi).min(255.0) as u8)),
        ));
        // 外圈细金线（贴图自带一圈，这里再加一道极淡的，圆章边缘更利）
        painter.circle_stroke(
            ball_c,
            ball_r + 0.2,
            egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xE7, 0xCE, 0x96, 90)),
        );
        if ball_resp.hovered() {
            painter.circle_stroke(
                ball_c,
                ball_r + 1.8,
                egui::Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)),
            );
        }

        let mut pending = None;
        let mut x = tab_rect.left() + 50.0;
        for tab in Tab::all() {
            let w = 78.0;
            let r = Rect::from_min_size(
                Pos2::new(x, tab_rect.top() + 3.0),
                Vec2::new(w, tab_h - 3.0),
            );
            let resp = ui.interact(r, ui.make_persistent_id(("tab", tab.label())), Sense::click());
            if tab == self.tab {
                // 选中页签：白底 + 顶部高光，与下方 Ribbon 连成一片
                vgrad(&painter, r, c_tab_sel_top(), c_tab_sel());
                painter.rect_filled(
                    Rect::from_min_size(r.left_top(), Vec2::new(w, 2.0)),
                    CornerRadius::ZERO,
                    c_icon(),
                );
            } else if resp.hovered() {
                painter.rect_filled(r, CornerRadius::same(2), c_group_edge());
            }
            let color = if tab == self.tab {
                c_text()
            } else {
                c_bar_text()
            };
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                tab.label(),
                FontId::proportional(13.5),
                color,
            );
            // Office 的行为：双击「当前已选中的」选项卡才收合功能区，
            // 免得切页时的第一次点击被误判成双击、把功能区收没了。
            if resp.double_clicked() && self.tab == tab {
                self.ribbon_collapsed = !self.ribbon_collapsed;
            } else if resp.clicked() {
                // 收起状态下点选项卡，先把功能区展开
                self.ribbon_collapsed = false;
                self.tab = tab;
                if tab == Tab::Replace {
                    // 切到替换页时，若还没编辑过，同步一次当前表
                    self.sync_manager_from_table();
                }
            }
            x += w;
        }

        // 右端的收合/展开按钮：比双击页签更好发现
        let tr = Rect::from_min_size(
            Pos2::new(tab_rect.right() - 30.0, tab_rect.top() + 3.0),
            Vec2::new(24.0, tab_h - 3.0),
        );
        let tresp = ui.interact(tr, ui.make_persistent_id("ribbon-toggle"), Sense::click());
        if tresp.hovered() {
            painter.rect_filled(tr, CornerRadius::same(2), c_group_edge());
        }
        {
            let cx = tr.center().x;
            let cy = tr.center().y;
            let d = if self.ribbon_collapsed { -1.0 } else { 1.0 };
            let st = egui::Stroke::new(2.0, c_bar_text());
            painter.line_segment([Pos2::new(cx - 5.0, cy - d * 2.0), Pos2::new(cx, cy + d * 2.0)], st);
            painter.line_segment([Pos2::new(cx, cy + d * 2.0), Pos2::new(cx + 5.0, cy - d * 2.0)], st);
        }
        if tresp.clicked() {
            self.ribbon_collapsed = !self.ribbon_collapsed;
        }

        if self.ribbon_collapsed {
            // 收起时只留选项卡条，底下压一条细边把编辑区分开
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.left(), rect.bottom() - 1.0),
                    Vec2::new(rect.width(), 1.0),
                ),
                CornerRadius::ZERO,
                c_group_edge(),
            );
            return None;
        }

        // Ribbon 底板
        vgrad(&painter, panel_rect, c_ribbon_top(), c_ribbon_bot());

        // 小按鈕排成「每列最多 3 個」的網格；其餘頁仍走大按鈕單列（Office 2007 觀感）。
        // 位置早在上面量好（places），這裡照著畫，不再自己算。
        for (gi, g) in groups.iter().enumerate() {
            let (row_i, gx, gw) = places[gi];
            let (_, cols, rows) = self.group_metrics(g, small);
            let grect = Rect::from_min_size(
                Pos2::new(
                    panel_rect.left() + gx,
                    panel_rect.top() + 5.0 + row_i as f32 * row_h,
                ),
                Vec2::new(gw, row_h - 11.0),
            );
            vgrad(&painter, grect, c_group_top(), c_group_bot());
            // 1px 边：先铺边色，再内缩覆盖
            painter.rect_filled(grect, CornerRadius::same(8), c_group_edge());
            vgrad(
                &painter,
                grect.shrink(1.0),
                c_group_top(),
                c_group_bot(),
            );

            let btn_area = Rect::from_min_max(
                Pos2::new(grect.left() + 5.0, grect.top() + 5.0),
                Pos2::new(grect.right() - 5.0, grect.bottom() - 17.0),
            );
            let cw = btn_area.width() / cols as f32;
            let bh = btn_area.height() / rows as f32;
            for (bi, (label, action)) in g.buttons.iter().enumerate() {
                let c = bi / rows;
                let rrow = (bi % rows) as f32;
                let r = Rect::from_min_size(
                    Pos2::new(
                        btn_area.left() + c as f32 * cw,
                        btn_area.top() + rrow * bh,
                    ),
                    Vec2::new(cw - 2.0, bh - 2.0),
                );
                let bid = ui.make_persistent_id(("rb", gi, bi));
                let hit = if self.tab == Tab::Parts {
                    part_button(&painter, ui, r, label, bid, part_palette(gi))
                } else if small {
                    small_button(&painter, ui, r, label, bid)
                } else {
                    big_button(&painter, ui, r, label, bid)
                };
                if hit {
                    pending = Some(action.clone());
                }
            }
            painter.text(
                Pos2::new(grect.center().x, grect.bottom() - 9.0),
                egui::Align2::CENTER_CENTER,
                g.title,
                FontId::proportional(11.0),
                c_text_dim(),
            );
        }

        pending
    }

    /// 一組按鈕要佔多寬、排幾列；Ribbon 佈局與實際繪製共用這一份算法，
    /// 免得算位置跟畫出來的尺寸對不上。
    fn group_metrics(&self, g: &Group, small: bool) -> (f32, usize, usize) {
        let n = g.buttons.len().max(1);
        // 部件頁按鈕只放「A→B」兩個字，窄一點；其他頁統一 62，
        // 免得同一條 Ribbon 上按鈕忽寬忽窄
        let bw = if self.tab == Tab::Parts { 54.0 } else { 62.0 };
        // 每組最多兩列：三列會把按鈕壓成 17px 高，點起來容易誤觸旁邊
        let rows = if small { n.min(2).max(1) } else { 1 };
        let cols = if small { ((n + rows - 1) / rows).max(1) } else { n };
        (10.0 + cols as f32 * bw + 10.0, cols, rows)
    }


    fn ribbon_groups(&self) -> Vec<Group> {
        match self.tab {
            Tab::Replace => {
                let loaded = self.loaded_tables();
                let mut groups: Vec<Group> = Vec::new();
                if loaded.is_empty() {
                    groups.push(Group {
                        title: "自定義替換",
                        buttons: vec![("未裝載".into(), Action::ManageTables)],
                    });
                } else {
                    const PAGE_TITLES: [&str; 3] = ["自定義替換", "自定義替換Ⅱ", "自定義替換Ⅲ"];
                    for (k, chunk) in loaded.chunks(4).enumerate() {
                        let title = PAGE_TITLES.get(k).copied().unwrap_or("自定義替換Ⅳ");
                        let mut btns = Vec::new();
                        for i in chunk {
                            let name = self.tables[*i].display_name(*i + 1);
                            btns.push((name, Action::ApplyTable(*i)));
                        }
                        groups.push(Group { title, buttons: btns });
                    }
                }
                let g2 = Group {
                    title: "替換表",
                    buttons: vec![
                        ("設置替換表".into(), Action::ManageTables),
                        ("新增表".into(), Action::NewTable),
                    ],
                };
                groups.push(g2);
                groups
            }
            // 簡繁頁：繁簡 / 臺灣 / 香港三組，另掛字形替換（最高優先）。
            // 一列放得下，Ribbon 只佔一行，正文區留得大。
            Tab::Convert => {
                let mut groups: Vec<Group> = Vec::new();
                for (i, cfg) in crate::opencc::CONFIGS.iter().enumerate() {
                    if !matches!(cfg.group, "簡繁" | "臺灣" | "香港") {
                        continue;
                    }
                    match groups.last_mut() {
                        Some(g) if g.title == cfg.group => {
                            g.buttons.push((cfg.label.to_string(), Action::Convert(i)))
                        }
                        _ => groups.push(Group {
                            title: cfg.group,
                            buttons: vec![(cfg.label.to_string(), Action::Convert(i))],
                        }),
                    }
                }
                // 字形替換：優先級高於 OpenCC，只替換單字、不改詞彙；
                // 每個轉換標準跑完會自動再套一遍，所以它最終生效。
                // 異體/日本/小篆/古籍頁已砍，入口挪到這裡。
                let glyph_title = if self.glyph_active() {
                    "字形表".to_string()
                } else {
                    "選字形表".to_string()
                };
                groups.push(Group {
                    title: "字形替換",
                    buttons: vec![
                        ("套字形".into(), Action::ApplyGlyph),
                        (glyph_title, Action::PickGlyphTable),
                    ],
                });
                groups
            }
            Tab::Parts => crate::glyph::part_swaps()
                .iter()
                .enumerate()
                .map(|(i, g)| Group {
                    title: g.key_static,
                    buttons: vec![
                        (format!("{}→{}", g.left, g.right), Action::PartSwap(i, true)),
                        (format!("{}→{}", g.right, g.left), Action::PartSwap(i, false)),
                    ],
                })
                .collect(),
        }
    }

    fn glyph_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_glyph_picker;
        let mut on = self.glyph_sel.clone();
        let mut hidden = self.glyph_hidden.clone();
        let mut del_msg: Option<String> = None;
        let groups = crate::glyph::groups();
        let mut custom = self.glyph_custom.clone();
        let mut filter = self.glyph_filter.clone();
        let mut do_apply = false;
        let mut do_clear = false;
        let mut changed = false;
        let mut close_btn = false;
        let mut profiles = self.glyph_profiles.clone();
        let mut profile_name = self.glyph_profile_name.clone();
        let mut profile_cur = self.glyph_profile_cur;
        let mut load_profile: Option<usize> = None;
        let mut do_save_profile = false;
        let mut do_del_profile = false;
        let mut profiles_changed = false;

        egui::Window::new("字形替換表")
            .open(&mut open)
            .resizable(true)
            .default_pos(Pos2::new(150.0, 130.0))
            .default_size(Vec2::new(560.0, 700.0))
            .show(ctx, |ui| {
                // 說明卡片：左邊一條豎線做色標，右邊一句話講清優先級
                let card_h = 44.0;
                let card = Rect::from_min_size(
                    ui.cursor().min,
                    Vec2::new(ui.available_width(), card_h),
                );
                ui.painter()
                    .rect_filled(card, CornerRadius::same(8), c_card());
                ui.painter().rect_filled(
                    Rect::from_min_size(card.left_top(), Vec2::new(3.0, card_h)),
                    CornerRadius::ZERO,
                    c_icon(),
                );
                ui.horizontal(|ui| {
                    ui.add_space(11.0);
                    ui.add_space(0.0);
                    ui.label(
                        egui::RichText::new(
                            "優先級高於 OpenCC：只替換單字、不改詞彙。\n每個轉換標準跑完會自動再套一遍，所以它的結果最終生效。",
                        )
                        .size(11.0)
                        .color(c_text_dim()),
                    );
                });
                ui.add_space(4.0);

                // ---- 方案：选好的组合存起来，下次直接点 ----
                ui.horizontal(|ui| {
                    ui.label("方案");
                    let cur_text = match profile_cur {
                        Some(i) => profiles
                            .get(i)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| "（不使用）".to_string()),
                        None => "（不使用）".to_string(),
                    };
                    egui::ComboBox::from_id_salt("glyph_profile_combo")
                        .width(170.0)
                        .selected_text(cur_text)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(profile_cur.is_none(), "（不使用）")
                                .clicked()
                            {
                                load_profile = Some(usize::MAX);
                            }
                            for (i, p) in profiles.iter().enumerate() {
                                if ui
                                    .selectable_label(profile_cur == Some(i), &p.name)
                                    .clicked()
                                {
                                    load_profile = Some(i);
                                }
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut profile_name)
                            .desired_width(110.0)
                            .hint_text("方案名"),
                    );
                    if mark_button(ui, Mark::Save, "保存").clicked() {
                        do_save_profile = true;
                    }
                    if profile_cur.is_some() && mark_button(ui, Mark::Trash, "刪除").clicked() {
                        do_del_profile = true;
                    }
                });
                hair_line(ui);

                // ---- 檢索：漢字查字頭與字形、字母查拼音、單字也能當部件查 ----
                ui.horizontal(|ui| {
                    let at = ui.cursor().min;
                    paint_mark(
                        ui.painter(),
                        Rect::from_min_size(Pos2::new(at.x, at.y + 3.0), Vec2::splat(16.0)),
                        Mark::Search,
                        c_icon(),
                    );
                    ui.add_space(21.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut filter)
                            .desired_width(206.0)
                            .hint_text("字／全拼／雙拼／注音／部件，如 澀、lv、uo、gji、彔"),
                    );
                    if r.changed() {
                        ctx.request_repaint();
                    }
                    if !filter.trim().is_empty() && ui.small_button("清").clicked() {
                        filter.clear();
                    }
                    ui.add_space(4.0);
                    let count = if filter.trim().is_empty() {
                        format!("{} 字 · 臺灣常用字序", crate::glyph::char_count())
                    } else {
                        String::new()
                    };
                    if !count.is_empty() {
                        ui.label(egui::RichText::new(count).size(11.0).color(c_text_dim()));
                    }
                });

                // 不再按部件分組：所有字頭排成一列，按台灣常用字序，命中多少就畫多少行
                // Query 會把簡體查詢折成繁體再試一次，表裡的字不受影響
                let query = crate::glyph::Query::new(&filter);
                let hits: Vec<(usize, usize)> = crate::glyph::rows_in_order()
                    .iter()
                    .copied()
                    .filter(|(gi, ri)| {
                        let r = &groups[*gi].rows[*ri];
                        !hidden.contains(&r.src) && query.hit(r)
                    })
                    .collect();
                if !query.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("命中 {} 字", hits.len()))
                            .size(11.0)
                            .color(c_text_dim()),
                    );
                }

                hair_line(ui);
                // 行高必须和实际画出来的高度一致，否则虚拟滚动会把下一行顶上来串字
                let row_h = 30.0;
                // 清單跟著窗高走：拉大視窗能多看到字，而不是留一片空白
                let list_h = (ui.available_height() - 128.0).max(150.0);
                egui::ScrollArea::vertical()
                    .id_salt("glyph_row_list")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show_rows(ui, row_h, hits.len(), |ui, range| {
                        for k in range {
                            let (gi, ri) = hits[k];
                            let r = &groups[gi].rows[ri];
                            // 整行先铺底色再放字，斑马纹与 hover 才不会被字盖住
                            let row_rect = Rect::from_min_size(
                                ui.cursor().min,
                                Vec2::new(ui.available_width(), row_h),
                            );
                            if k % 2 == 1 {
                                ui.painter()
                                    .rect_filled(row_rect, CornerRadius::ZERO, c_row_alt());
                            }
                            if ui.rect_contains_pointer(row_rect) {
                                ui.painter()
                                    .rect_filled(row_rect, CornerRadius::same(4), c_row_hover());
                            }
                            // 台灣常用字序的位次；表外的字顯示 —
                            let ord = crate::glyph::order_key(r.src.chars().next().unwrap_or(' '));
                            let ord_txt = if ord == u32::MAX {
                                "—".to_string()
                            } else {
                                ord.to_string()
                            };
                            ui.horizontal(|ui| {
                                ui.set_min_height(row_h);
                                ui.add_space(4.0);
                                let ord_resp = ui.add_sized(
                                    [32.0, 20.0],
                                    egui::Label::new(
                                        egui::RichText::new(ord_txt).size(10.0).color(c_text_dim()),
                                    )
                                    .selectable(false),
                                );
                                if ord != u32::MAX {
                                    ord_resp.on_hover_text(format!("臺灣常用字第 {ord} 位"));
                                }
                                // 來源字本身也做成可點選項：點它＝這組保持原字形
                                let keep_key = format!("{}\t{}", r.src, r.src);
                                let keep_on = on.contains(&keep_key);
                                // 選中只換文字顏色，不加勾、不位移
                                let keep_color = if keep_on { c_group_key() } else { c_text() };
                                if ui
                                    .add_sized(
                                        [44.0, 24.0],
                                        egui::Button::new(
                                            egui::RichText::new(&r.src)
                                                .strong()
                                                .size(16.0)
                                                .color(keep_color),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    if keep_on {
                                        on.remove(&keep_key);
                                    } else {
                                        let prefix = format!("{}\t", r.src);
                                        let old: Vec<String> = on
                                            .iter()
                                            .filter(|s| s.starts_with(&prefix))
                                            .cloned()
                                            .collect();
                                        for o in old {
                                            on.remove(&o);
                                        }
                                        on.insert(keep_key.clone());
                                    }
                                    changed = true;
                                }
                                // 箭頭用線描圖標，跟字頭、字形一起對齊
                                let at = ui.cursor().min;
                                paint_mark(
                                    ui.painter(),
                                    Rect::from_min_size(
                                        Pos2::new(at.x + 2.0, at.y + 5.0),
                                        Vec2::splat(13.0),
                                    ),
                                    Mark::Arrow,
                                    c_text_dim(),
                                );
                                ui.add_space(19.0);
                                for f in &r.forms {
                                    let key = crate::glyph::key_of(&r.src, f);
                                    let picked = on.contains(&key);
                                    // 與字頭一致：選中只換顏色，不加勾、不位移
                                    let f_color = if picked { c_group_key() } else { c_text() };
                                    if ui
                                        .add_sized(
                                            [30.0, 24.0],
                                            egui::Button::new(
                                                egui::RichText::new(f).size(16.0).color(f_color),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        if picked {
                                            on.remove(&key);
                                        } else {
                                            // 同一個字只留一個字形
                                            let prefix = format!("{}\t", r.src);
                                            let old: Vec<String> = on
                                                .iter()
                                                .filter(|s| s.starts_with(&prefix))
                                                .cloned()
                                                .collect();
                                            for o in old {
                                                on.remove(&o);
                                            }
                                            on.insert(key);
                                        }
                                        changed = true;
                                    }
                                }
                            });
                            // 每行右緣一顆 ✕：點它就刪掉這一列（寫進刪除清單，可整體還原）
                            let x_rect = Rect::from_min_size(
                                Pos2::new(row_rect.right() - 25.0, row_rect.top() + 3.0),
                                Vec2::new(21.0, row_h - 6.0),
                            );
                            let x_resp = ui.interact(
                                x_rect,
                                egui::Id::unique(("glyph_row_del", gi, ri)),
                                egui::Sense::click(),
                            );
                            let x_hot = x_resp.hovered() || x_resp.has_focus();
                            if x_hot {
                                ui.painter().rect_filled(
                                    x_rect.shrink(1.0),
                                    CornerRadius::same(4),
                                    c_btn_hover(),
                                );
                            }
                            paint_mark(
                                ui.painter(),
                                x_rect.shrink(4.0),
                                Mark::Close,
                                if x_hot { c_del_ink() } else { c_text_dim() },
                            );
                            let tip = format!("刪除「{}」這一列", r.src);
                            if x_resp.on_hover_text(tip).clicked() {
                                hidden.insert(r.src.clone());
                                let prefix = format!("{}\t", r.src);
                                let old_keys: Vec<String> = on
                                    .iter()
                                    .filter(|k| k.starts_with(&prefix))
                                    .cloned()
                                    .collect();
                                for k in old_keys {
                                    on.remove(&k);
                                }
                                del_msg = Some(format!(
                                    "已刪除「{}」一列，共刪 {} 列（可按「還原已刪」復原）",
                                    r.src,
                                    hidden.len()
                                ));
                                changed = true;
                            }
                        }
                    });

                hair_line(ui);
                // ---- 自订补充（折叠，平时不用）----
                egui::CollapsingHeader::new("自訂補充（一行一對：舊>新）")
                    .id_salt("glyph_custom_header")
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("glyph_custom_area")
                            .max_height(110.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut custom)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(4)
                                        .code_editor()
                                        .hint_text("青>靑"),
                                );
                            });
                    });

                hair_line(ui);
                let mut summary = if !on.is_empty() {
                    format!("已選 {} 個字", on.len())
                } else {
                    "還沒點選任何字形".to_string()
                };
                if !hidden.is_empty() {
                    summary.push_str(&format!(" · 已刪 {} 列", hidden.len()));
                }
                ui.label(egui::RichText::new(summary).size(11.0).color(c_text_dim()));
                ui.horizontal(|ui| {
                    if mark_button(ui, Mark::Check, "套用到正文").clicked() {
                        do_apply = true;
                    }
                    if mark_button(ui, Mark::Trash, "全部取消").clicked() {
                        do_clear = true;
                    }
                    if !hidden.is_empty() && ui.small_button("還原已刪").clicked() {
                        hidden.clear();
                        changed = true;
                        del_msg = Some("已還原被刪掉的列".to_string());
                    }
                    if mark_button(ui, Mark::Close, "關閉").clicked() {
                        close_btn = true;
                    }
                });
            });

        if do_clear {
            on.clear();
            custom.clear();
            changed = true;
            profile_cur = None;
        }
        // 保存为方案：同名覆盖，否则新增
        if do_save_profile {
            let nm = if profile_name.trim().is_empty() {
                format!("方案 {}", profiles.len() + 1)
            } else {
                profile_name.trim().to_string()
            };
            let sel_vec: Vec<String> = on.iter().cloned().collect();
            if let Some(p) = profiles.iter_mut().find(|p| p.name == nm) {
                p.sel = sel_vec;
                p.custom = custom.clone();
            } else {
                profiles.push(GlyphProfile {
                    name: nm.clone(),
                    sel: sel_vec,
                    custom: custom.clone(),
                });
            }
            profile_cur = profiles.iter().position(|p| p.name == nm);
            profile_name = nm;
            profiles_changed = true;
        }
        if do_del_profile {
            if let Some(i) = profile_cur {
                if i < profiles.len() {
                    profiles.remove(i);
                }
                profile_cur = None;
                profiles_changed = true;
            }
        }
        // 载入方案：把那份选择整组灌进来
        if let Some(i) = load_profile {
            if i == usize::MAX {
                profile_cur = None;
            } else if let Some(p) = profiles.get(i).cloned() {
                on = p.sel.iter().cloned().collect();
                custom = p.custom.clone();
                profile_cur = Some(i);
                profile_name = p.name.clone();
            }
            changed = true;
        }
        self.glyph_sel = on;
        self.glyph_hidden = hidden;
        self.glyph_custom = custom;
        if let Some(m) = del_msg {
            self.status = m;
        }
        self.glyph_filter = filter;
        self.glyph_profiles = profiles;
        self.glyph_profile_cur = profile_cur;
        self.glyph_profile_name = profile_name;
        if profiles_changed {
            self.save_profiles();
        }
        if changed || do_apply {
            self.save_glyph();
        }
        if do_apply {
            self.apply_glyph_only();
        }
        if close_btn {
            open = false;
        }
        self.show_glyph_picker = open;
    }



    fn manager_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_manager;
        let mut close = false;
        egui::Window::new("設置自定義替換表")
            .open(&mut open)
            .resizable(true)
            .default_size(Vec2::new(1000.0, 660.0))
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    // 左侧 50 槽一览：一眼看出哪些槽装了表、装了多少条
                    ui.allocate_ui_with_layout(
                        egui::Vec2::new(200.0, 552.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.label(
                                egui::RichText::new("替換表槽位")
                                    .size(12.0)
                                    .color(c_text_dim()),
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("slot_list")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for i in 0..TABLE_SLOTS {
                                        let name = self.tables[i].display_name(i + 1);
                                        let n = self.tables[i].entry_count();
                                        let label = if n == 0 {
                                            format!("{:>2}. {}  · 空", i + 1, name)
                                        } else {
                                            format!("{:>2}. {}  · {} 條", i + 1, name, n)
                                        };
                                        if ui
                                            .selectable_label(self.editing_index == i, label)
                                            .clicked()
                                        {
                                            if self.manager_dirty {
                                                self.commit_manager();
                                            }
                                            self.editing_index = i;
                                            self.sync_manager_from_table();
                                        }
                                    }
                                });
                        },
                    );

                    ui.separator();

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if ui.button("載入…").clicked() {
                                if let Some(p) = rfd::FileDialog::new()
                                    .add_filter("替換表", &["txt", "tbl", "ini"])
                                    .pick_file()
                                {
                                    match ReplaceTable::load_from_path(&p, self.editing_index + 1)
                                    {
                                        Ok(t) => {
                                            self.tables[self.editing_index] = t;
                                            self.sync_manager_from_table();
                                            self.manager_dirty = true;
                                            self.status = format!("已載入 {}", p.display());
                                        }
                                        Err(e) => self.status = format!("載入失敗：{e}"),
                                    }
                                }
                            }
                            if ui.button("另存為…").clicked() {
                                if let Some(p) = rfd::FileDialog::new()
                                    .add_filter("替換表", &["txt"])
                                    .set_file_name("replace_table.txt")
                                    .save_file()
                                {
                                    let _ = std::fs::write(&p, self.editing_text.as_bytes());
                                }
                            }
                            if ui.button("清空").clicked() {
                                self.editing_text.clear();
                                self.editing_name.clear();
                                self.editing_filter.clear();
                                self.manager_dirty = true;
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.label("名稱：");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.editing_name)
                                        .desired_width(200.0),
                                )
                                .changed()
                            {
                                self.manager_dirty = true;
                            }
                            ui.label("過濾：");
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.editing_filter)
                                        .hint_text("如 (\\a+)(\\d?)")
                                        .desired_width(180.0),
                                )
                                .changed()
                            {
                                self.manager_dirty = true;
                            }
                        });

                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut self.editing_regex, "整表按正則表達式").changed() {
                                self.manager_dirty = true;
                            }
                            if ui.checkbox(&mut self.editing_whole_word, "整詞").changed() {
                                self.manager_dirty = true;
                            }
                            if ui.checkbox(&mut self.editing_escape, "解釋轉義符").changed() {
                                self.manager_dirty = true;
                            }
                            if ui.checkbox(&mut self.editing_ignore_case, "忽略大小寫").changed() {
                                self.manager_dirty = true;
                            }
                        });

                        ui.label(
                            egui::RichText::new(
                                "每行「源串=目標串」。要含「=」寫 \\=，要含「\\」寫 \\\\。行首 # 或 % 為註釋。",
                            )
                            .size(12.0)
                            .color(c_text_dim()),
                        );

                        egui::ScrollArea::vertical()
                            .id_salt("table_body")
                            .auto_shrink([false, false])
                            .max_height(440.0)
                            .show(ui, |ui| {
                                let resp = ui.add(
                                    egui::TextEdit::multiline(&mut self.editing_text)
                                        .font(FontId::monospace(14.0))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(22),
                                );
                                if resp.changed() {
                                    self.manager_dirty = true;
                                }
                            });

                        ui.horizontal(|ui| {
                            let count = crate::table::parse_entries(&self.editing_text).len();
                            ui.label(format!("有效條目：{count} 條"));
                            ui.separator();
                            if ui.button("應用並關閉").clicked() {
                                self.commit_manager();
                                close = true;
                            }
                            if ui.button("取消").clicked() {
                                self.sync_manager_from_table();
                                close = true;
                            }
                        });
                    });
                });
            });
        // 闭包内改 self.show_manager 会被下面这行覆盖回 true，必须用独立标志
        if close {
            open = false;
        }
        self.show_manager = open;
    }
}

/// 正文编辑器的固定 id
const EDITOR_ID: &str = "textpro_editor";



/// 橢圓漸變高光：中心白、邊緣透明，用三角形扇拼出來。
/// 只為「開始」圓鈕的玻璃質感服務，所以不上作通用工具。
fn gloss_oval(painter: &egui::Painter, c: Pos2, rx: f32, ry: f32, alpha: u8) {
    let mut m = egui::Mesh::default();
    let ci = m.vertices.len() as u32;
    m.colored_vertex(c, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
    let seg = 28;
    for k in 0..=seg {
        let t = k as f32 / seg as f32 * std::f32::consts::TAU;
        m.colored_vertex(
            Pos2::new(c.x + rx * t.cos(), c.y + ry * t.sin()),
            Color32::from_rgba_unmultiplied(255, 255, 255, 0),
        );
    }
    for k in 0..seg {
        m.add_triangle(ci, ci + 1 + k, ci + 2 + k);
    }
    painter.add(egui::Shape::mesh(m));
}

/// 一條細發絲線，替代系統分隔線：字形窗裡的分段用它，比 egui 自帶的輕。
fn hair_line(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), egui::Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), y),
            Pos2::new(rect.right(), y),
        ],
        egui::Stroke::new(1.0, c_card_edge()),
    );
}

/// 字形窗按鈕上的單色線描圖標。只畫線條，底色交給按鈕，所以不會出現兩層方塊。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Save,
    Trash,
    Check,
    Arrow,
    Close,
    Search,
}

fn paint_mark(p: &egui::Painter, r: Rect, kind: Mark, color: Color32) {
    let u = r.width().min(r.height()) / 16.0;
    let c = r.center();
    let s = egui::Stroke::new(1.5 * u, color);
    let l = |x1: f32, y1: f32, x2: f32, y2: f32| {
        p.line_segment(
            [
                Pos2::new(r.left() + x1 * u, r.top() + y1 * u),
                Pos2::new(r.left() + x2 * u, r.top() + y2 * u),
            ],
            s,
        );
    };
    match kind {
        // 軟碟：外框 + 上面拉門 + 下面標籤
        Mark::Save => {
            l(2.5, 1.5, 13.5, 1.5);
            l(13.5, 1.5, 13.5, 14.5);
            l(13.5, 14.5, 2.5, 14.5);
            l(2.5, 14.5, 2.5, 1.5);
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left() + 5.5 * u, r.top() + 1.8 * u),
                    Vec2::new(5.0 * u, 3.6 * u),
                ),
                CornerRadius::ZERO,
                color,
            );
            l(5.0, 9.0, 11.0, 9.0);
            l(11.0, 9.0, 11.0, 14.2);
            l(11.0, 14.2, 5.0, 14.2);
            l(5.0, 14.2, 5.0, 9.0);
        }
        // 垃圾桶：頂條 + 把手 + 桶身
        Mark::Trash => {
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left() + 2.5 * u, r.top() + 3.5 * u),
                    Vec2::new(11.0 * u, 1.6 * u),
                ),
                CornerRadius::ZERO,
                color,
            );
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(c.x - 1.7 * u, r.top() + 1.6 * u),
                    Vec2::new(3.4 * u, 1.8 * u),
                ),
                CornerRadius::ZERO,
                color,
            );
            l(3.6, 6.0, 4.8, 14.5);
            l(4.8, 14.5, 11.2, 14.5);
            l(11.2, 14.5, 12.4, 6.0);
            l(6.4, 6.0, 6.6, 14.5);
            l(9.6, 6.0, 9.4, 14.5);
        }
        // 勾：確認／套用
        Mark::Check => {
            l(3.0, 8.6, 6.8, 12.4);
            l(6.8, 12.4, 13.2, 4.0);
        }
        // 箭頭：套字形
        Mark::Arrow => {
            l(2.0, 8.0, 13.0, 8.0);
            l(13.0, 8.0, 9.0, 4.2);
            l(13.0, 8.0, 9.0, 11.8);
        }
        // 叉：取消／關閉
        Mark::Close => {
            l(4.0, 4.0, 12.0, 12.0);
            l(12.0, 4.0, 4.0, 12.0);
        }
        // 放大鏡：檢索
        Mark::Search => {
            p.circle_stroke(Pos2::new(c.x - 1.2 * u, c.y - 1.2 * u), 5.2 * u, s);
            l(8.6, 9.6, 13.0, 14.0);
        }
    }
}

/// 字形窗用的按鈕：左邊一個線描圖標，右邊文字，自繪底色，hover 才亮。
fn mark_button(ui: &mut egui::Ui, kind: Mark, label: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let tw = ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap(label.to_owned(), font.clone(), c_text())
            .size()
            .x
    });
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(17.0 + 6.0 + tw + 11.0, 26.0), egui::Sense::click());
    let bg = if resp.is_pointer_button_down_on() {
        c_btn_down()
    } else if resp.hovered() {
        c_btn_hover()
    } else {
        c_card()
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    let edge = if resp.hovered() { c_card_edge() } else { c_card_edge() };
    let s = egui::Stroke::new(1.0, edge);
    let r = rect.shrink(0.5);
    p.line_segment([r.left_top(), r.right_top()], s);
    p.line_segment([r.right_top(), r.right_bottom()], s);
    p.line_segment([r.right_bottom(), r.left_bottom()], s);
    p.line_segment([r.left_bottom(), r.left_top()], s);
    let mark = Rect::from_min_size(Pos2::new(rect.left() + 5.0, rect.center().y - 8.0), Vec2::splat(16.0));
    paint_mark(p, mark, kind, c_icon());
    p.text(
        Pos2::new(mark.right() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        c_text(),
    );
    resp
}

/// 按钮图标种类。按按钮文字判定，取代早前「方块 + 首字」的占位画法。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Doc,
    Save,
    SaveAs,
    Find,
    Undo,
    Plus,
    Minus,
    Gear,
    Glyph,
    Swap,
    Box,
}

fn icon_for(label: &str) -> Icon {
    if label.contains("另存") {
        Icon::SaveAs
    } else if label.contains("保存") {
        Icon::Save
    } else if label.contains("打開") {
        Icon::Doc
    } else if label.contains("查找") {
        Icon::Find
    } else if label.contains("撤銷") {
        Icon::Undo
    } else if label.contains("放大") {
        Icon::Plus
    } else if label.contains("縮小") {
        Icon::Minus
    } else if label.contains("設置") {
        Icon::Gear
    } else if label.contains("字形") {
        Icon::Glyph
    } else if label.contains('→') || label.contains("套") {
        Icon::Swap
    } else {
        Icon::Box
    }
}

/// 分组色标：转换页 22 个标准挤在一起时，靠左端竖条区分属于哪一组。
fn group_color(label: &str) -> Color32 {
    if label.contains('臺') {
        Color32::from_rgb(0x3F, 0x8F, 0x6E)
    } else if label.contains('港') {
        Color32::from_rgb(0xC0, 0x6A, 0x2E)
    } else if label.contains('篆') {
        Color32::from_rgb(0x7A, 0x5E, 0xA8)
    } else if label.contains('古') || label.contains("調和") {
        Color32::from_rgb(0x8A, 0x6A, 0x3C)
    } else if label.contains('形') {
        Color32::from_rgb(0x2E, 0x6B, 0x9E)
    } else if label.contains('日') {
        Color32::from_rgb(0x9C, 0x3B, 0x5A)
    } else {
        Color32::from_rgb(0x4A, 0x77, 0xB2)
    }
}

fn paint_icon(p: &egui::Painter, icon: Rect, kind: Icon, label: &str) {
    // 圆角底板 + 顶部高光
    p.rect_filled(icon, CornerRadius::same(4), c_icon());
    p.rect_filled(
        Rect::from_min_size(
            icon.left_top() + Vec2::new(1.0, 1.0),
            Vec2::new(icon.width() - 2.0, 9.0),
        ),
        CornerRadius::same(3),
        c_icon_hi(),
    );

    let c = icon.center();
    let u = icon.width() / 28.0;
    let w = Color32::WHITE;
    let none = egui::Stroke::NONE;

    match kind {
        Icon::Doc => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 2.0 * u), Vec2::new(13.0 * u, 17.0 * u));
            p.rect_filled(r, CornerRadius::same(1), w);
            // 右上折角
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(r.right() - 5.0 * u, r.top()),
                    Pos2::new(r.right(), r.top() + 5.0 * u),
                    Pos2::new(r.right() - 5.0 * u, r.top() + 5.0 * u),
                ],
                c_icon(),
                none,
            ));
            for i in 0..3 {
                let y = r.top() + (8.0 + i as f32 * 3.2) * u;
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(r.left() + 2.0 * u, y), Vec2::new(8.0 * u, 1.2 * u)),
                    CornerRadius::ZERO,
                    c_icon(),
                );
            }
        }
        Icon::Save => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 2.0 * u), Vec2::new(16.0 * u, 16.0 * u));
            p.rect_filled(r, CornerRadius::same(1), w);
            p.rect_filled(r.shrink(2.5 * u), CornerRadius::ZERO, c_icon());
            p.rect_filled(
                Rect::from_min_size(Pos2::new(r.left() + 3.0 * u, r.top() + 2.0 * u), Vec2::new(6.0 * u, 4.0 * u)),
                CornerRadius::ZERO,
                w,
            );
        }
        Icon::SaveAs => {
            let r = Rect::from_center_size(c + Vec2::new(-2.0 * u, 1.0 * u), Vec2::new(13.0 * u, 13.0 * u));
            p.rect_filled(r, CornerRadius::same(1), w);
            p.rect_filled(r.shrink(2.0 * u), CornerRadius::ZERO, c_icon());
            p.rect_filled(
                Rect::from_min_size(Pos2::new(r.left() + 2.5 * u, r.top() + 1.5 * u), Vec2::new(5.0 * u, 3.0 * u)),
                CornerRadius::ZERO,
                w,
            );
            let plus = Pos2::new(icon.right() - 6.5 * u, icon.bottom() - 6.5 * u);
            p.rect_filled(Rect::from_center_size(plus, Vec2::new(7.0 * u, 1.8 * u)), CornerRadius::ZERO, w);
            p.rect_filled(Rect::from_center_size(plus, Vec2::new(1.8 * u, 7.0 * u)), CornerRadius::ZERO, w);
        }
        Icon::Find => {
            let lens = c + Vec2::new(-2.0 * u, -2.0 * u);
            p.circle_filled(lens, 6.5 * u, w);
            p.circle_filled(lens, 4.2 * u, c_icon());
            p.line_segment(
                [c + Vec2::new(2.6 * u, 2.6 * u), c + Vec2::new(7.2 * u, 7.2 * u)],
                egui::Stroke::new(2.8 * u, w),
            );
        }
        Icon::Undo => {
            let y = c.y + 1.0 * u;
            p.line_segment(
                [Pos2::new(c.x - 5.0 * u, y), Pos2::new(c.x + 4.0 * u, y)],
                egui::Stroke::new(2.4 * u, w),
            );
            p.line_segment(
                [Pos2::new(c.x - 5.0 * u, y), Pos2::new(c.x - 5.0 * u, y - 5.0 * u)],
                egui::Stroke::new(2.4 * u, w),
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 5.0 * u, y - 8.6 * u),
                    Pos2::new(c.x - 2.0 * u, y - 4.2 * u),
                    Pos2::new(c.x - 8.0 * u, y - 4.2 * u),
                ],
                w,
                none,
            ));
        }
        Icon::Plus => {
            p.rect_filled(Rect::from_center_size(c, Vec2::new(12.0 * u, 2.2 * u)), CornerRadius::ZERO, w);
            p.rect_filled(Rect::from_center_size(c, Vec2::new(2.2 * u, 12.0 * u)), CornerRadius::ZERO, w);
        }
        Icon::Minus => {
            p.rect_filled(Rect::from_center_size(c, Vec2::new(12.0 * u, 2.2 * u)), CornerRadius::ZERO, w);
        }
        Icon::Gear => {
            p.circle_filled(c, 6.6 * u, w);
            p.circle_filled(c, 3.0 * u, c_icon());
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::PI / 4.0;
                let pc = c + Vec2::new(a.cos(), a.sin()) * 7.6 * u;
                p.rect_filled(
                    Rect::from_center_size(pc, Vec2::new(2.8 * u, 2.8 * u)),
                    CornerRadius::same(1),
                    w,
                );
            }
        }
        Icon::Glyph => {
            // 「字」的意象：外框 + 中心点
            let r = Rect::from_center_size(c, Vec2::new(14.0 * u, 14.0 * u));
            p.rect_filled(r, CornerRadius::same(1), w);
            p.rect_filled(r.shrink(1.8 * u), CornerRadius::ZERO, c_icon());
            p.circle_filled(c, 3.0 * u, w);
        }
        Icon::Swap => {
            let y1 = c.y - 3.4 * u;
            let y2 = c.y + 3.4 * u;
            p.line_segment(
                [Pos2::new(c.x - 6.5 * u, y1), Pos2::new(c.x + 5.0 * u, y1)],
                egui::Stroke::new(2.0 * u, w),
            );
            p.line_segment(
                [Pos2::new(c.x + 6.5 * u, y2), Pos2::new(c.x - 5.0 * u, y2)],
                egui::Stroke::new(2.0 * u, w),
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + 7.2 * u, y1),
                    Pos2::new(c.x + 3.8 * u, y1 - 2.6 * u),
                    Pos2::new(c.x + 3.8 * u, y1 + 2.6 * u),
                ],
                w,
                none,
            ));
            p.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 7.2 * u, y2),
                    Pos2::new(c.x - 3.8 * u, y2 - 2.6 * u),
                    Pos2::new(c.x - 3.8 * u, y2 + 2.6 * u),
                ],
                w,
                none,
            ));
        }
        Icon::Box => {
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                label.chars().next().unwrap_or('·'),
                FontId::proportional(16.0),
                w,
            );
        }
    }
}

struct Group {
    title: &'static str,
    buttons: Vec<(String, Action)>,
}

/// 小按钮：只有文字，用于转换页那种密集排列的网格。
fn small_button(
    painter: &egui::Painter,
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    id: egui::Id,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let down = resp.is_pointer_button_down_on();
    let base = if down {
        c_btn_down()
    } else if resp.hovered() {
        c_btn_hover()
    } else {
        Color32::from_rgb(0xF4, 0xF8, 0xFD)
    };
    // 1px 边框：先铺边色再内缩覆盖，省掉 Stroke API 的版本差异
    painter.rect_filled(rect, CornerRadius::same(3), c_btn_edge());
    painter.rect_filled(rect.shrink(1.0), CornerRadius::same(2), base);
    // 左端一条分组色标：密集网格里靠它区分标准分组
    let accent = group_color(label);
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(rect.left() + 1.0, rect.top() + 2.0),
            Vec2::new(2.5, rect.height() - 4.0),
        ),
        CornerRadius::ZERO,
        accent,
    );
    painter.text(
        rect.center() + Vec2::new(1.5, 0.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.5),
        c_btn_ink(),
    );
    resp.clicked()
}

/// 部件页每组的色：十组各一色，密排时靠颜色区分，不至于整片蓝。
fn part_palette(i: usize) -> Color32 {
    const C: [Color32; 10] = [
        Color32::from_rgb(0x3F, 0x6E, 0xC0), // 藍
        Color32::from_rgb(0x2E, 0x8C, 0x7A), // 青
        Color32::from_rgb(0xC4, 0x74, 0x2C), // 橙
        Color32::from_rgb(0x6C, 0x5C, 0xA8), // 紫
        Color32::from_rgb(0xB2, 0x4A, 0x66), // 玫紅
        Color32::from_rgb(0x9A, 0x7A, 0x2E), // 金棕
        Color32::from_rgb(0x2F, 0x8A, 0xA8), // 湖藍
        Color32::from_rgb(0x4E, 0x7C, 0x3E), // 綠
        Color32::from_rgb(0x8A, 0x52, 0x38), // 赭
        Color32::from_rgb(0x4A, 0x6A, 0x8C), // 灰藍
    ];
    C[i % C.len()]
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        f(a.r(), b.r()),
        f(a.g(), b.g()),
        f(a.b(), b.b()),
    )
}

fn tint(c: Color32, t: f32) -> Color32 {
    lerp_color(c, Color32::from_rgb(255, 255, 255), t)
}

fn shade(c: Color32, t: f32) -> Color32 {
    lerp_color(c, Color32::from_rgb(0, 0, 0), t)
}

/// 糖果感的立体小块：落影 + 亮边 + 上亮下暗的渐变 + 顶部玻璃高光 + 内嵌白字。
/// 分层的顺序固定：影 → 外圈亮边 → 主体渐变 → 玻璃面 → 底部暗线 → 字。
fn glossy_chip(painter: &egui::Painter, rect: Rect, base: Color32, ch: char) {
    let r = CornerRadius::same((rect.height() * 0.30).max(3.0) as u8);
    // 落影：略微下移，让块从按钮面上浮起来
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 1.4)).expand(0.8),
        CornerRadius::same((rect.height() * 0.30) as u8 + 1),
        Color32::from_black_alpha(46),
    );
    // 外圈亮边：上缘更亮，下缘偏白，像磨过的塑料边
    painter.rect_filled(rect.expand(0.8), r, tint(base, 0.62));
    // 主体：纵向渐变，上亮下深
    vgrad(painter, rect, tint(base, 0.50), shade(base, 0.34));
    // 内白边：玻璃壳的厚度，颜色薄薄一层，不抢主体色
    painter.rect_filled(
        rect.shrink(1.0),
        CornerRadius::same((rect.height() * 0.26) as u8),
        Color32::from_rgba_unmultiplied(255, 255, 255, 30),
    );
    painter.rect_filled(
        rect.shrink(1.8),
        CornerRadius::same((rect.height() * 0.24) as u8),
        Color32::TRANSPARENT,
    );
    // 顶部玻璃面：一条比上缘略窄的椭圆柔光，左上再压一个小高光核心
    gloss_oval(
        painter,
        Pos2::new(rect.center().x - rect.width() * 0.06, rect.top() + rect.height() * 0.23),
        rect.width() * 0.46,
        rect.height() * 0.21,
        96,
    );
    gloss_oval(
        painter,
        Pos2::new(rect.center().x - rect.width() * 0.20, rect.top() + rect.height() * 0.15),
        rect.width() * 0.20,
        rect.height() * 0.10,
        150,
    );
    // 一点镜面星芒：左上角的小白点，玻璃感的关键
    painter.circle_filled(
        Pos2::new(rect.left() + rect.width() * 0.26, rect.top() + rect.height() * 0.16),
        (rect.height() * 0.045).max(0.8),
        Color32::from_rgba_unmultiplied(255, 255, 255, 205),
    );
    // 底部内阴影：压一条暗线收边
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.left() + 1.5, rect.bottom() - 2.2),
            Pos2::new(rect.right() - 1.5, rect.bottom() - 1.0),
        ),
        CornerRadius::same(1),
        shade(base, 0.55),
    );
    // 部件字：先落一层暗色当压印，再叠白字，读起来更有厚度
    let size = rect.height() * 0.50;
    painter.text(
        rect.center() + Vec2::new(0.0, 1.0),
        egui::Align2::CENTER_CENTER,
        ch,
        FontId::proportional(size),
        shade(base, 0.62),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        ch,
        FontId::proportional(size),
        Color32::WHITE,
    );
}

/// 部件页专用按钮：左边一块彩色小图标里放「部件」字形，右边才是箭头与目标字。
/// 只写「彔→录」这种纯文字时，一眼分不出哪个是部件，图形块更像图标。
fn part_button(
    painter: &egui::Painter,
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    id: egui::Id,
    color: Color32,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let down = resp.is_pointer_button_down_on();
    let base = if down {
        c_btn_down()
    } else if resp.hovered() {
        c_btn_hover()
    } else {
        Color32::from_rgb(0xF4, 0xF8, 0xFD)
    };
    painter.rect_filled(rect, CornerRadius::same(3), c_btn_edge());
    painter.rect_filled(rect.shrink(1.0), CornerRadius::same(2), base);

    // 部件块：方形、撑满按钮高度，彩色玻璃质感
    let side = (rect.height() - 4.0).clamp(12.0, 21.0);
    let icon = Rect::from_min_size(
        Pos2::new(rect.left() + 4.0, rect.center().y - side / 2.0),
        Vec2::splat(side),
    );
    glossy_chip(painter, icon, color, label.chars().next().unwrap_or('·'));

    // 右侧：箭头 + 目标字，颜色跟图标同色系，读起来是一组
    let rest: String = label.chars().skip(1).collect();
    painter.text(
        Pos2::new(icon.right() + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        rest,
        FontId::proportional(10.5),
        shade(color, 0.35),
    );
    resp.clicked()
}

fn big_button(
    painter: &egui::Painter,
    ui: &mut egui::Ui,
    rect: Rect,
    label: &str,
    id: egui::Id,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let down = resp.is_pointer_button_down_on();
    if down {
        painter.rect_filled(rect, CornerRadius::same(3), c_btn_down());
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(3), c_btn_edge());
        painter.rect_filled(rect.shrink(1.0), CornerRadius::same(2), c_btn_hover());
    }
    // 大按钮：28px 矢量图标 + 下方文字，Office 2007 的「上图标、下文字」结构
    let icon = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 17.0),
        Vec2::splat(28.0),
    );
    paint_icon(painter, icon, icon_for(label), label);
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 44.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        c_text(),
    );
    resp.clicked()
}

fn vgrad(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// 配置目录：Windows 走 %APPDATA%，Linux 走 XDG/HOME（云端无头测试要用）
/// 狀態目錄名（exe 叫 TypeSwap 之後跟著改；舊的 textpro-rs 會在啟動時搬過來）
const STATE_DIR: &str = "typeswap";
/// 舊目錄名，只給遷移讀
const STATE_DIR_OLD: &str = "textpro-rs";

fn state_base() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("APPDATA") {
        return Some(std::path::PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("XDG_DATA_HOME") {
        return Some(std::path::PathBuf::from(p));
    }
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local").join("share"))
}



#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    text: Color32,
    text_dim: Color32,
    tabbar_top: Color32,
    tabbar_bot: Color32,
    tab_sel: Color32,
    tab_sel_top: Color32,
    ribbon_top: Color32,
    ribbon_bot: Color32,
    group_top: Color32,
    group_bot: Color32,
    group_edge: Color32,
    btn_hover: Color32,
    btn_down: Color32,
    btn_edge: Color32,
    icon: Color32,
    icon_hi: Color32,
    status_top: Color32,
    status_bot: Color32,
    group_key: Color32,
    row_alt: Color32,
    row_hover: Color32,
    card: Color32,
    card_edge: Color32,
}



const AZURE: Palette = Palette {
    dark: false,
    text: Color32::from_rgb(0x1A, 0x26, 0x35),
    text_dim: Color32::from_rgb(0x5A, 0x6A, 0x7C),
    tabbar_top: Color32::from_rgb(0xA8, 0xBF, 0xDD),
    tabbar_bot: Color32::from_rgb(0x8A, 0xA6, 0xCB),
    tab_sel: Color32::from_rgb(0xE9, 0xF0, 0xF9),
    tab_sel_top: Color32::from_rgb(0xFB, 0xFD, 0xFF),
    ribbon_top: Color32::from_rgb(0xE4, 0xEC, 0xF7),
    ribbon_bot: Color32::from_rgb(0xC6, 0xD7, 0xEC),
    group_top: Color32::from_rgb(0xF7, 0xFA, 0xFD),
    group_bot: Color32::from_rgb(0xEC, 0xF3, 0xFB),
    group_edge: Color32::from_rgb(0xB1, 0xC6, 0xDE),
    btn_hover: Color32::from_rgb(0xDE, 0xEA, 0xF8),
    btn_down: Color32::from_rgb(0xBB, 0xD2, 0xEC),
    btn_edge: Color32::from_rgb(0xB8, 0xCC, 0xE2),
    icon: Color32::from_rgb(0x4A, 0x77, 0xB2),
    icon_hi: Color32::from_rgb(0x86, 0xAE, 0xD6),
    status_top: Color32::from_rgb(0xDD, 0xE7, 0xF3),
    status_bot: Color32::from_rgb(0xC2, 0xD2, 0xE7),
    group_key: Color32::from_rgb(0x1F, 0x5F, 0x8B),
    row_alt: Color32::from_rgb(0xF4, 0xF8, 0xFC),
    row_hover: Color32::from_rgb(0xE4, 0xEE, 0xFA),
    card: Color32::from_rgb(0xF7, 0xFA, 0xFD),
    card_edge: Color32::from_rgb(0xD2, 0xE0, 0xEF),
};



fn pal() -> Palette {
    AZURE
}

fn c_text() -> Color32 {
    pal().text
}
/// 淺色玻璃按鈕上固定的深墨色字（配色固定，不隨主題變）。
fn c_btn_ink() -> Color32 {
    Color32::from_rgb(0x23, 0x2B, 0x3A)
}
fn c_text_dim() -> Color32 {
    pal().text_dim
}
/// 選項卡條、狀態條上的字：隨出廠亮色配深墨；dark 分支是舊換膚留下的相容碼，現已不生效。
fn c_bar_text() -> Color32 {
    if pal().dark {
        Color32::from_rgb(0xF2, 0xF6, 0xFC)
    } else {
        Color32::from_rgb(0x1A, 0x26, 0x35)
    }
}
fn c_tabbar_top() -> Color32 {
    pal().tabbar_top
}
fn c_tabbar_bot() -> Color32 {
    pal().tabbar_bot
}
fn c_tab_sel() -> Color32 {
    pal().tab_sel
}
fn c_tab_sel_top() -> Color32 {
    pal().tab_sel_top
}
fn c_ribbon_top() -> Color32 {
    pal().ribbon_top
}
fn c_ribbon_bot() -> Color32 {
    pal().ribbon_bot
}
fn c_group_top() -> Color32 {
    pal().group_top
}
fn c_group_bot() -> Color32 {
    pal().group_bot
}
fn c_group_edge() -> Color32 {
    pal().group_edge
}
fn c_btn_hover() -> Color32 {
    pal().btn_hover
}
fn c_btn_down() -> Color32 {
    pal().btn_down
}
fn c_btn_edge() -> Color32 {
    pal().btn_edge
}
fn c_icon() -> Color32 {
    pal().icon
}
fn c_icon_hi() -> Color32 {
    pal().icon_hi
}
fn c_status_top() -> Color32 {
    pal().status_top
}
fn c_status_bot() -> Color32 {
    pal().status_bot
}
fn c_group_key() -> Color32 {
    pal().group_key
}
fn c_row_alt() -> Color32 {
    pal().row_alt
}
fn c_row_hover() -> Color32 {
    pal().row_hover
}
fn c_card() -> Color32 {
    pal().card
}
fn c_card_edge() -> Color32 {
    pal().card_edge
}

/// 刪除用的紅：出廠亮底用深紅；dark 分支是舊換膚相容碼，現已不生效。
fn c_del_ink() -> Color32 {
    if pal().dark {
        Color32::from_rgb(0xE8, 0x82, 0x78)
    } else {
        Color32::from_rgb(0xA8, 0x3A, 0x2E)
    }
}

/// 把調色盤翻成 egui 的 Visuals：面板、彈窗、下拉、選中色都跟著換
fn visuals_for(p: Palette) -> egui::Visuals {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.dark_mode = p.dark;
    v.override_text_color = Some(p.text);
    v.panel_fill = p.ribbon_top;
    v.window_fill = p.card;
    v.extreme_bg_color = p.tab_sel_top;
    v.faint_bg_color = p.row_alt;
    v.window_stroke = egui::Stroke::new(1.0, p.card_edge);
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(10);
    v.selection.bg_fill = p.group_key;
    v.selection.stroke = egui::Stroke::new(1.0, p.tab_sel_top);
    v.hyperlink_color = p.icon;
    for (w, bg, edge, fg) in [
        (&mut v.widgets.noninteractive, p.group_bot, p.group_edge, p.text),
        (&mut v.widgets.inactive, p.group_top, p.btn_edge, p.text),
        (&mut v.widgets.hovered, p.btn_hover, p.icon_hi, p.text),
        (&mut v.widgets.active, p.btn_down, p.icon, p.text),
        (&mut v.widgets.open, p.btn_hover, p.icon_hi, p.text),
    ] {
        w.bg_fill = bg;
        w.weak_bg_fill = bg;
        w.bg_stroke = egui::Stroke::new(1.0, edge);
        w.fg_stroke = egui::Stroke::new(1.0, fg);
        w.corner_radius = egui::CornerRadius::same(8);
    }
    v
}

/// 內嵌的兜底字體子集：只收圈字母 Ⓐ–ⓩ、括號字母 ⒜–ⓩ 這幾十個碼位。
/// 微軟正黑等中文字體不一定有 24B6 這一段，缺了就整排豆腐塊，
/// 所以自帶一份 21 KB 的子集，掛在字體鏈最後當兜底。
const SYM_FALLBACK: &[u8] = include_bytes!("../assets/sym_fallback.ttf");

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // 黑體（介面主字體）：介面預設繁體中文，優先微軟正黑體（msjh.ttc），再退回等線／黑體
    let hei = [
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msjhbd.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Black.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/SimHei.ttf",
    ];
    // 楷體、宋體：只給正文用，介面仍走黑體
    let kai = [
        r"C:\Windows\Fonts\simkai.ttf",
        r"C:\Windows\Fonts\kaiu.ttf",
        "/usr/share/fonts/truetype/arphic/ukai.ttc",
        "/usr/share/fonts/truetype/Kaiti.ttf",
        "/usr/share/fonts/truetype/arphic-bkai00mp/bkai00mp.ttf",
    ];
    let song = [
        r"C:\Windows\Fonts\simsun.ttc",
        "/usr/share/fonts/truetype/arphic/uming.ttc",
        "/usr/share/fonts/truetype/SimSun.ttf",
        "/usr/share/fonts/truetype/arphic-bsmi00lp/bsmi00lp.ttf",
    ];

    let mut hei_ok = false;
    for path in hei {
        let Ok(bytes) = std::fs::read(path) else { continue };
        fonts.font_data.insert(
            "ui-cjk".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "ui-cjk".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("ui-cjk".to_owned());
        hei_ok = true;
        break;
    }
    let _ = hei_ok;

    // 掃描順序：先把黑體鏈拿過來當底，再把自己的字體插到最前面，
    // 這樣缺字時仍會退回黑體，不會整段空白
    let base = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (data_key, family, cands) in [
        ("ed-kai", "ed-kai", &kai[..]),
        ("ed-song", "ed-song", &song[..]),
    ] {
        let mut loaded = false;
        for path in cands {
            let Ok(bytes) = std::fs::read(path) else { continue };
            fonts.font_data.insert(
                data_key.to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            loaded = true;
            break;
        }
        let mut chain = base.clone();
        if loaded {
            chain.insert(0, data_key.to_owned());
        }
        // 字體檔不存在時仍註冊這條 family（只是內容跟黑體一樣），
        // 免得 FontId 指向不存在的 family
        fonts
            .families
            .insert(egui::FontFamily::Name(family.into()), chain);
    }
    // 兜底字體排到每條字體鏈的最後面：只有前面全都沒有該字時才用它，
    // 不會搶走中文字的正常字形
    fonts.font_data.insert(
        "sym-fallback".to_owned(),
        Arc::new(egui::FontData::from_static(SYM_FALLBACK)),
    );
    for fam in [
        egui::FontFamily::Proportional,
        egui::FontFamily::Monospace,
        egui::FontFamily::Name("ed-kai".into()),
        egui::FontFamily::Name("ed-song".into()),
    ] {
        fonts
            .families
            .entry(fam)
            .or_default()
            .push("sym-fallback".to_owned());
    }
    ctx.set_fonts(fonts);
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct TableDto {
    name: Option<String>,
    raw: String,
    filter: Option<String>,
    #[serde(default)]
    regex_mode: bool,
    #[serde(default)]
    whole_word: bool,
    #[serde(default)]
    interpret_escape: bool,
    #[serde(default)]
    ignore_case: bool,
    source_path: Option<PathBuf>,
}

impl TableDto {
    fn from_table(t: &ReplaceTable) -> Self {
        Self {
            name: t.name.clone(),
            raw: t.raw().to_string(),
            filter: t.filter.clone(),
            regex_mode: t.regex_mode,
            whole_word: t.whole_word,
            interpret_escape: t.interpret_escape,
            ignore_case: t.ignore_case,
            source_path: t.source_path.clone(),
        }
    }

    fn into_table(self) -> ReplaceTable {
        let mut t = ReplaceTable::new(self.raw);
        t.name = self.name;
        t.filter = self.filter;
        t.regex_mode = self.regex_mode;
        t.whole_word = self.whole_word;
        t.interpret_escape = self.interpret_escape;
        t.ignore_case = self.ignore_case;
        t.source_path = self.source_path;
        t
    }
}
