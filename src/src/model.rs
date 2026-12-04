use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColorLabel { #[default] None, Red, Orange, Yellow, Green, Blue, Purple }

impl ColorLabel {
    pub fn xmp(self) -> &'static str {
        match self { ColorLabel::None=>"", ColorLabel::Red=>"Red", ColorLabel::Orange=>"Orange",
            ColorLabel::Yellow=>"Yellow", ColorLabel::Green=>"Green", ColorLabel::Blue=>"Blue", ColorLabel::Purple=>"Purple" }
    }
    pub fn from_xmp(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "red"=>ColorLabel::Red, "orange"=>ColorLabel::Orange, "yellow"=>ColorLabel::Yellow,
            "green"=>ColorLabel::Green, "blue"=>ColorLabel::Blue, "purple"=>ColorLabel::Purple,
            _=>ColorLabel::None }
    }
    pub fn name_tw(self) -> &'static str {
        match self { ColorLabel::None=>"無", ColorLabel::Red=>"紅", ColorLabel::Orange=>"橙",
            ColorLabel::Yellow=>"黃", ColorLabel::Green=>"綠", ColorLabel::Blue=>"藍", ColorLabel::Purple=>"紫" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Flag { #[default] None, Pick, Reject }

impl Flag {
    pub fn xmp(self) -> &'static str { match self { Flag::None=>"", Flag::Pick=>"pick", Flag::Reject=>"reject" } }
    pub fn from_xmp(s: &str) -> Self { match s { "pick"=>Flag::Pick, "reject"=>Flag::Reject, _=>Flag::None } }
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub width: u32,
    pub height: u32,
    pub taken: Option<chrono::NaiveDateTime>,
    pub camera: String,
    pub lens: String,
    pub iso: Option<u32>,
    pub aperture: String,
    pub shutter: String,
    pub focal: String,
    pub orientation: u32,
    pub rating: i32,
    pub label: ColorLabel,
    pub flag: Flag,
    /// v30.230：圖片級的「珍藏」（愛心）。跟「我的最愛＝資料夾書籤」、
    /// 以及挑片用的 pick／reject 標記都是不同東西，互不影響。
    pub favorite: bool,
    pub keywords: Vec<String>,
    pub title: String,
    pub description: String,
    pub author: String,
    pub copyright: String,
    pub gps: Option<(f64, f64)>,
    pub color_space: String,
    pub software: String,
    pub flash: String,
    pub white_balance: String,
    pub metering: String,
    /// IPTC/XMP 的地點欄位（「群組 › 國家／地區／城市」用；沒有就留空）
    pub country: String,
    pub region: String,
    pub city: String,
}

impl Meta {
}

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub size: u64,
    pub mtime: chrono::NaiveDateTime,
    pub meta: Option<Meta>,
}

impl Item {
    pub fn when(&self) -> chrono::NaiveDateTime {
        self.meta.as_ref().and_then(|m| m.taken).unwrap_or(self.mtime)
    }
    pub fn width(&self) -> u32 { self.meta.as_ref().map(|m| m.width).unwrap_or(0) }
    pub fn height(&self) -> u32 { self.meta.as_ref().map(|m| m.height).unwrap_or(0) }
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub text: String,
    pub min_stars: u8,
    pub colors: Vec<ColorLabel>,
    pub flag: Option<Flag>,
    pub keywords: Vec<String>,
    /// 已選定關鍵字的比對邏輯（照 傳統介面「搜索標籤」的邏輯鈕）：
    /// 0＝全部（照片要同時有每一個）、1＝任意（有任一個就留）、2＝完全相同（標籤集合正好等於已選定）
    pub kw_logic: u8,
    pub exts: Vec<String>,
    pub untagged: bool,
    pub tagged: bool,
    pub unrated: bool,
    /// 0 不限 1 大（長邊 ≥3000）2 中（1500–2999）3 小（<1500）
    pub size_bucket: u8,
    /// 0 不限 1 >10MB 2 1–10MB 3 <1MB
    pub file_bucket: u8,
    /// 0 不限 1 今天 2 本週 3 本月 4 今年
    pub date_range: u8,
    /// v1.194 H7：最近 N 天（走共用 filter_pred）；0 不限，1＝7 天，2＝30 天。
    pub recent_days: u8,
    /// 所有評級（照 傳統介面 篩選：只要評過分就留下）
    pub rated: bool,
    /// 未指定標籤（照 傳統介面 篩選：沒有任何色彩標籤）
    pub no_color: bool,
    /// 未標記（照 傳統介面 篩選：沒有 pick／reject 標記）
    pub unflagged: bool,
    // ── 照 Serpent 的「維度範圍」：可輸入上下限、可勾排除 ──────────
    /// 寬（像素）上下限，0＝不限
    pub w_min: u32,
    pub w_max: u32,
    /// 高（像素）上下限
    pub h_min: u32,
    pub h_max: u32,
    /// 長邊（像素）上下限
    pub edge_min: u32,
    pub edge_max: u32,
    /// 寬高比上下限，0＝不限
    pub ar_min: f32,
    pub ar_max: f32,
    /// 檔案大小上下限（位元組），0＝不限
    pub bytes_min: u64,
    pub bytes_max: u64,
    /// 星等上限（0＝不限；配 ex_rating 可以「只要 3 星以下」）
    pub max_stars: u8,
    /// 排除條件（Serpent 每個維度都有 exclude）
    pub ex_color: bool,
    pub ex_rating: bool,
    pub ex_ext: bool,
    pub ex_size: bool,
    pub ex_dim: bool,
}

impl Filter {
    pub fn active(&self) -> bool {
        !self.text.trim().is_empty() || self.min_stars > 0 || !self.colors.is_empty()
            || self.flag.is_some() || !self.keywords.is_empty() || !self.exts.is_empty()
            || self.untagged || self.unrated
            || self.size_bucket > 0 || self.file_bucket > 0 || self.date_range > 0
            || self.recent_days > 0
            || self.rated || self.no_color || self.unflagged
            || self.w_min > 0 || self.w_max > 0 || self.h_min > 0 || self.h_max > 0
            || self.edge_min > 0 || self.edge_max > 0
            || self.ar_min > 0.0 || self.ar_max > 0.0
            || self.bytes_min > 0 || self.bytes_max > 0 || self.max_stars > 0
            || self.ex_color || self.ex_rating || self.ex_ext || self.ex_size || self.ex_dim
    }
}

pub const RAW_EXTS: [&str; 22] = ["cr2","cr3","nef","nrw","arw","srf","sr2","orf","rw2","raf","pef","dng","raw","3fr","erf","kdc","mef","mos","mrw","x3f","rwl","iiq"];
pub const IMG_EXTS: [&str; 22] = ["jpg","jpeg","jpe","png","gif","bmp","webp","tif","tiff","ico","tga","qoi","ppm","pgm","pbm","pnm","hdr","exr","dds","ff","avif","jxl"];

pub fn is_raw_ext(ext: &str) -> bool { RAW_EXTS.contains(&ext.to_ascii_lowercase().as_str()) }
pub fn is_img_ext(ext: &str) -> bool {
    IMG_EXTS.contains(&ext.to_ascii_lowercase().as_str()) || is_raw_ext(ext) || crate::xfmt::is_design_ext(ext)
}
