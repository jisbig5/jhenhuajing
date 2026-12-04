// 和色（日本傳統色）取色表：只放原色，不改明度／彩度；用穩定雜湊挑色，同一收藏夾永遠同色。
#[cfg(test)]
pub const WAIRO: &[(&str, u32)] = &[
    ("撫子", 0xDC9FB4), ("紅梅", 0xE597B2), ("桜", 0xFEF4F4), ("躑躅", 0xE95295),
    ("紅", 0xD7003A), ("茜", 0xB03A54), ("臙脂", 0xB9404E), ("蘇芳", 0x9E3D50),
    ("朱", 0xE13F29), ("珊瑚", 0xF5804C), ("曙", 0xF2A170), ("柿", 0xEE7B1A),
    ("蜜柑", 0xF0A92D), ("山吹", 0xFBB034), ("黄", 0xF6C443), ("向日葵", 0xF2C825),
    ("若苗", 0xC7DC8E), ("若竹", 0x6BAF8D), ("青竹", 0x68BE8D), ("常磐", 0x2E5E4E),
    ("若緑", 0x8FD0A4), ("苔", 0x8A9A5B), ("松葉", 0x3B7960), ("青磁", 0x7BBFB7),
    ("浅葱", 0x33B0C8), ("甕", 0x00A3AF), ("水浅葱", 0x9EC5C5), ("缥", 0x99B7D4),
    ("群青", 0x4C6CB3), ("瑠璃", 0x1E50A2), ("藍", 0x2B4B6F), ("紺", 0x1C2E4A),
    ("藤", 0x8B7BBE), ("菫", 0x6E5B9A), ("葡萄", 0x5C3B58), ("紫", 0x884898),
    ("女郎花", 0xE6C34A), ("桔梗", 0x7C8BCB), ("桜鼠", 0xCBB1B1), ("灰桜", 0xD9C3C3),
    ("海松", 0x7A9E7E), ("柳", 0xB7C78B), ("木賊", 0x7E9E6D), ("若草", 0x9ACD32),
    ("東雲", 0xE9A1A1), ("紅葉", 0xC1552C), ("琥珀", 0xC0802A), ("玉蜀黍", 0xEEC34A),
    ("鳥の子", 0xE6D5B9), ("象牙", 0xF2E6D8), ("練", 0xF4F0E8), ("胡粉", 0xFBFAF1),
    ("利休鼠", 0x8B8E68), ("煤竹", 0x6D5A4B), ("白茶", 0xC8BBA9), ("桜灰", 0xB9A9A8),
];

#[cfg(test)]
fn h64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

#[cfg(test)]
/// 由字串（收藏夾絕對路徑／名稱）穩定取一個和色。
pub fn col_tint(key: &str) -> egui::Color32 {
    let i = (h64(key) % WAIRO.len() as u64) as usize;
    egui::Color32::from_rgb(((WAIRO[i].1 >> 16) & 0xff) as u8, ((WAIRO[i].1 >> 8) & 0xff) as u8, (WAIRO[i].1 & 0xff) as u8)
}

#[cfg(test)]
pub fn col_tint_path(p: &std::path::Path) -> egui::Color32 {
    col_tint(&p.to_string_lossy())
}
