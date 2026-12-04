//! 中式傳統色（164 色，Picrand `color-db.json` source=中 官方資料原樣）。
//!
//! **獨立歸檔，不得與其他色表合池**：
//! - 中式＝漢語圈傳统色名；與日式漢字色不通用（同名不同值者極多）。
//! 本模塊只暴露這一張表與自己的匹配函數；呼叫端不得自行把多表串起來查。
//! 資料源：`assets/refs/picrand-color-db.json`（生成腳本 `tools/gen_color_db.py`）。

use crate::colorlab::{self, Entry, Hit};
use std::sync::OnceLock;

#[cfg(test)]
/// 中式傳統色色數。
pub const CN_N: usize = 164;

/// 中式傳統色全表（官方原序）。
pub const CN: &[Entry] = &[
    Entry { name: "赭石", en: "Ochre", tname: "赭石", rgb: [128, 84, 63] },
    Entry { name: "砖褐", en: "Brick Brown", tname: "砖褐", rgb: [113, 78, 55] },
    Entry { name: "褐色", en: "Brown", tname: "褐色", rgb: [108, 72, 56] },
    Entry { name: "枣褐", en: "Date Brown", tname: "棗褐", rgb: [80, 57, 53] },
    Entry { name: "鼠毛褐", en: "Mouse Fur Brown", tname: "鼠毛褐", rgb: [159, 143, 126] },
    Entry { name: "茶褐", en: "Tea Brown", tname: "茶褐", rgb: [117, 91, 54] },
    Entry { name: "黄褐", en: "Yellow Brown", tname: "黃褐", rgb: [96, 76, 60] },
    Entry { name: "浅褐", en: "Light Brown", tname: "淺褐", rgb: [195, 148, 136] },
    Entry { name: "荆褐", en: "Thorn Brown", tname: "荆褐", rgb: [175, 102, 100] },
    Entry { name: "棕灰", en: "Brown Gray", tname: "棕灰", rgb: [185, 162, 151] },
    Entry { name: "浅棕", en: "Light Brown", tname: "淺棕", rgb: [170, 125, 110] },
    Entry { name: "棕色", en: "Brown", tname: "棕色", rgb: [179, 118, 96] },
    Entry { name: "黄棕", en: "Yellow Brown", tname: "黃棕", rgb: [123, 95, 86] },
    Entry { name: "棕红", en: "Brown Red", tname: "棕紅", rgb: [107, 63, 56] },
    Entry { name: "棕黑", en: "Brown Black", tname: "棕黑", rgb: [82, 65, 59] },
    Entry { name: "粉白", en: "Powder White", tname: "粉白", rgb: [220, 201, 213] },
    Entry { name: "粉", en: "Pink", tname: "粉", rgb: [226, 190, 214] },
    Entry { name: "肉红", en: "Flesh Red", tname: "肉紅", rgb: [241, 200, 198] },
    Entry { name: "藕红", en: "Lotus Red", tname: "藕紅", rgb: [239, 189, 184] },
    Entry { name: "妃红", en: "Concubine Crimson", tname: "妃紅", rgb: [236, 177, 180] },
    Entry { name: "粉红", en: "Pink", tname: "粉紅", rgb: [230, 179, 190] },
    Entry { name: "粉胭脂", en: "Powder Rouge", tname: "粉胭脂", rgb: [237, 149, 144] },
    Entry { name: "荷花", en: "Lotus Pink", tname: "荷花", rgb: [216, 159, 197] },
    Entry { name: "银红", en: "Silver Red", tname: "銀紅", rgb: [193, 126, 142] },
    Entry { name: "桃红", en: "Peach Red", tname: "桃紅", rgb: [207, 112, 143] },
    Entry { name: "洋红", en: "Magenta", tname: "洋紅", rgb: [175, 89, 148] },
    Entry { name: "橙红", en: "Orange Red", tname: "橙紅", rgb: [218, 107, 99] },
    Entry { name: "红", en: "Red", tname: "紅", rgb: [211, 92, 99] },
    Entry { name: "石榴红", en: "Garnet Red", tname: "石榴紅", rgb: [213, 80, 73] },
    Entry { name: "朱红", en: "Vermilion", tname: "朱紅", rgb: [208, 82, 50] },
    Entry { name: "朱砂", en: "Cinnabar", tname: "朱砂", rgb: [181, 79, 75] },
    Entry { name: "海棠红", en: "Begonia Red", tname: "海棠紅", rgb: [189, 62, 77] },
    Entry { name: "茜红", en: "Madder Red", tname: "茜紅", rgb: [171, 75, 93] },
    Entry { name: "猩红", en: "Scarlet", tname: "猩紅", rgb: [182, 63, 71] },
    Entry { name: "朱(大红)", en: "Vermilion", tname: "朱(大紅)", rgb: [192, 53, 48] },
    Entry { name: "赭红", en: "Ochre Red", tname: "赭紅", rgb: [167, 67, 48] },
    Entry { name: "殷红", en: "Dark Crimson", tname: "殷紅", rgb: [154, 58, 55] },
    Entry { name: "枣红", en: "Date Red", tname: "棗紅", rgb: [157, 54, 48] },
    Entry { name: "深红", en: "Deep Red", tname: "深紅", rgb: [159, 47, 61] },
    Entry { name: "木红", en: "Wood Red", tname: "木紅", rgb: [145, 52, 53] },
    Entry { name: "莲红", en: "Lotus Red", tname: "蓮紅", rgb: [145, 49, 56] },
    Entry { name: "胭脂红", en: "Carmine", tname: "胭脂紅", rgb: [145, 48, 75] },
    Entry { name: "杏黄", en: "Apricot Yellow", tname: "杏黃", rgb: [255, 149, 75] },
    Entry { name: "桔黄", en: "Orange Yellow", tname: "桔黃", rgb: [255, 136, 73] },
    Entry { name: "柿黄", en: "Persimmon Yellow", tname: "柿黃", rgb: [229, 119, 90] },
    Entry { name: "雄黄", en: "Realgar", tname: "雄黃", rgb: [206, 121, 87] },
    Entry { name: "桔红", en: "Orange Red", tname: "桔紅", rgb: [237, 94, 40] },
    Entry { name: "牙色", en: "Ivory", tname: "牙色", rgb: [250, 227, 209] },
    Entry { name: "淡黄", en: "Pale Yellow", tname: "淡黃", rgb: [248, 229, 175] },
    Entry { name: "槐花", en: "Primrose Yellow", tname: "槐花", rgb: [242, 225, 206] },
    Entry { name: "米黄(米色)", en: "Beige", tname: "米黃(米色)", rgb: [233, 227, 212] },
    Entry { name: "嫩黄", en: "Tender Yellow", tname: "嫩黃", rgb: [247, 224, 128] },
    Entry { name: "蜜黄", en: "Honey Yellow", tname: "蜜黃", rgb: [254, 215, 148] },
    Entry { name: "黄", en: "Yellow", tname: "黃", rgb: [244, 194, 0] },
    Entry { name: "青黄", en: "Green Yellow", tname: "青黃", rgb: [226, 199, 0] },
    Entry { name: "柳黄", en: "Willow Yellow", tname: "柳黃", rgb: [206, 195, 143] },
    Entry { name: "石黄", en: "Stone Yellow", tname: "石黃", rgb: [243, 190, 136] },
    Entry { name: "鹅黄", en: "Goose Yellow", tname: "鵝黃", rgb: [255, 184, 82] },
    Entry { name: "明黄", en: "Bright Yellow", tname: "明黃", rgb: [249, 186, 44] },
    Entry { name: "赤黄", en: "Red Yellow", tname: "赤黃", rgb: [244, 179, 147] },
    Entry { name: "中黄", en: "Medium Yellow", tname: "中黃", rgb: [245, 182, 29] },
    Entry { name: "葵黄", en: "Sunflower Yellow", tname: "葵黃", rgb: [249, 154, 0] },
    Entry { name: "驼色", en: "Camel", tname: "驼色", rgb: [210, 163, 144] },
    Entry { name: "灰黄", en: "Gray Yellow", tname: "灰黃", rgb: [189, 157, 111] },
    Entry { name: "深黄", en: "Deep Yellow", tname: "深黃", rgb: [221, 138, 44] },
    Entry { name: "土黄", en: "Earth Yellow", tname: "土黃", rgb: [209, 141, 17] },
    Entry { name: "藤黄", en: "Gamboge", tname: "藤黃", rgb: [205, 145, 47] },
    Entry { name: "秋香色", en: "Olive Ochre", tname: "秋香色", rgb: [182, 138, 75] },
    Entry { name: "泥灰", en: "Mud Gray", tname: "泥灰", rgb: [151, 131, 111] },
    Entry { name: "姜黄", en: "Ginger Yellow", tname: "姜黃", rgb: [171, 122, 60] },
    Entry { name: "香黄", en: "Warm Amber", tname: "香黃", rgb: [129, 92, 53] },
    Entry { name: "枝绿", en: "Branch Green", tname: "枝綠", rgb: [173, 211, 184] },
    Entry { name: "嫩绿", en: "Tender Green", tname: "嫩綠", rgb: [189, 211, 106] },
    Entry { name: "玉色", en: "Jade", tname: "玉色", rgb: [188, 207, 166] },
    Entry { name: "鹦哥绿", en: "Parrot Green", tname: "鹦哥綠", rgb: [105, 207, 176] },
    Entry { name: "三绿", en: "Light Malachite", tname: "三綠", rgb: [139, 201, 160] },
    Entry { name: "浅草绿", en: "Light Grass Green", tname: "淺草綠", rgb: [182, 188, 19] },
    Entry { name: "柳绿", en: "Willow Green", tname: "柳綠", rgb: [153, 183, 117] },
    Entry { name: "明绿", en: "Mint Meadow", tname: "明綠", rgb: [129, 179, 69] },
    Entry { name: "石绿", en: "Stone Green", tname: "石綠", rgb: [116, 188, 156] },
    Entry { name: "碧绿", en: "Emerald Green", tname: "碧綠", rgb: [52, 179, 148] },
    Entry { name: "湖色", en: "Lake", tname: "湖色", rgb: [40, 178, 160] },
    Entry { name: "秋香绿", en: "Antique Moss", tname: "秋香綠", rgb: [172, 162, 61] },
    Entry { name: "葱根绿", en: "Scallion Root Green", tname: "蔥根綠", rgb: [137, 170, 91] },
    Entry { name: "豆绿", en: "Pea Green", tname: "豆綠", rgb: [142, 160, 118] },
    Entry { name: "灰绿", en: "Gray Green", tname: "灰綠", rgb: [136, 151, 144] },
    Entry { name: "沙绿", en: "Sand Green", tname: "沙綠", rgb: [109, 156, 137] },
    Entry { name: "艾绿", en: "Mugwort Green", tname: "艾綠", rgb: [87, 148, 108] },
    Entry { name: "果绿", en: "Fruit Green", tname: "果綠", rgb: [86, 148, 82] },
    Entry { name: "草绿", en: "Grass Green", tname: "草綠", rgb: [106, 143, 86] },
    Entry { name: "黄绿", en: "Yellow Green", tname: "黃綠", rgb: [141, 133, 82] },
    Entry { name: "青翠", en: "Verdant", tname: "青翠", rgb: [0, 152, 84] },
    Entry { name: "祖母绿", en: "Emerald", tname: "祖母綠", rgb: [0, 141, 99] },
    Entry { name: "中绿", en: "Medium Green", tname: "中綠", rgb: [70, 119, 65] },
    Entry { name: "官绿", en: "Official Green", tname: "官綠", rgb: [0, 121, 110] },
    Entry { name: "橄榄绿", en: "Olive Green", tname: "橄榄綠", rgb: [117, 102, 51] },
    Entry { name: "茶绿", en: "Tea Green", tname: "茶綠", rgb: [99, 98, 80] },
    Entry { name: "蘋婆绿", en: "Apple Green", tname: "蘋婆綠", rgb: [14, 105, 84] },
    Entry { name: "墨绿", en: "Dark Green", tname: "墨綠", rgb: [75, 96, 79] },
    Entry { name: "油绿", en: "Glossy Avocado", tname: "油綠", rgb: [72, 84, 74] },
    Entry { name: "赭绿", en: "Ochre Green", tname: "赭綠", rgb: [82, 80, 61] },
    Entry { name: "大绿", en: "Rich Malachite", tname: "大綠", rgb: [18, 89, 59] },
    Entry { name: "月白", en: "Moonlight Blue", tname: "月白", rgb: [204, 229, 226] },
    Entry { name: "蛋青", en: "Pale Celadon", tname: "蛋青", rgb: [203, 230, 229] },
    Entry { name: "豆青", en: "Bean Green", tname: "豆青", rgb: [187, 221, 227] },
    Entry { name: "二青", en: "Second Blue", tname: "二青", rgb: [110, 201, 208] },
    Entry { name: "深青", en: "Deep Cyan", tname: "深青", rgb: [109, 184, 214] },
    Entry { name: "青", en: "Blue", tname: "青", rgb: [99, 187, 200] },
    Entry { name: "天青", en: "Cerulean Blue", tname: "天青", rgb: [85, 172, 197] },
    Entry { name: "蟹青", en: "Muted Teal", tname: "蟹青", rgb: [103, 156, 163] },
    Entry { name: "竹根青", en: "Bamboo Root Cyan", tname: "竹根青", rgb: [101, 154, 166] },
    Entry { name: "虾青", en: "Slate Aqua", tname: "蝦青", rgb: [128, 151, 159] },
    Entry { name: "砖青", en: "Ash Gray-Blue", tname: "砖青", rgb: [115, 139, 149] },
    Entry { name: "黑青", en: "Midnight Cyan", tname: "黑青", rgb: [115, 137, 142] },
    Entry { name: "花青", en: "Flower Blue", tname: "花青", rgb: [85, 111, 145] },
    Entry { name: "湖蓝", en: "Cyanine Blue", tname: "湖藍", rgb: [156, 211, 206] },
    Entry { name: "浅蓝", en: "Light Blue", tname: "淺藍", rgb: [163, 213, 236] },
    Entry { name: "淡蓝", en: "Light Blue", tname: "淡藍", rgb: [157, 193, 220] },
    Entry { name: "天蓝", en: "Sky Blue", tname: "天藍", rgb: [134, 196, 235] },
    Entry { name: "石蓝", en: "Stone Blue", tname: "石藍", rgb: [68, 173, 215] },
    Entry { name: "蓝翠", en: "Mazarine Teal", tname: "藍翠", rgb: [0, 148, 191] },
    Entry { name: "海蓝", en: "Sea Blue", tname: "海藍", rgb: [0, 145, 199] },
    Entry { name: "钴蓝", en: "Cobalt Blue", tname: "鈷藍", rgb: [0, 104, 175] },
    Entry { name: "蓝灰", en: "Blue Gray", tname: "藍灰", rgb: [86, 109, 143] },
    Entry { name: "宝蓝", en: "Royal Blue", tname: "寶藍", rgb: [0, 111, 144] },
    Entry { name: "靛蓝", en: "Indigo", tname: "靛藍", rgb: [0, 87, 145] },
    Entry { name: "普蓝", en: "Prussian Blue", tname: "普藍", rgb: [33, 85, 136] },
    Entry { name: "深蓝", en: "Deep Blue", tname: "深藍", rgb: [16, 81, 109] },
    Entry { name: "藏蓝", en: "Navy Blue", tname: "藏藍", rgb: [28, 74, 92] },
    Entry { name: "蓝黑", en: "Blue Black", tname: "藍黑", rgb: [53, 56, 71] },
    Entry { name: "雪青", en: "Pale Wisteria", tname: "雪青", rgb: [176, 170, 193] },
    Entry { name: "丁香紫", en: "Lilac", tname: "丁香紫", rgb: [181, 168, 205] },
    Entry { name: "粉紫", en: "Pink Purple", tname: "粉紫", rgb: [156, 155, 207] },
    Entry { name: "淡紫", en: "Pale Purple", tname: "淡紫", rgb: [128, 150, 208] },
    Entry { name: "紫粉", en: "Purple Pink", tname: "紫粉", rgb: [156, 140, 190] },
    Entry { name: "青莲", en: "Royal Violet", tname: "青蓮", rgb: [142, 142, 199] },
    Entry { name: "藕褐", en: "Lotus Brown", tname: "藕褐", rgb: [139, 130, 150] },
    Entry { name: "莲灰", en: "Lotus Gray", tname: "蓮灰", rgb: [127, 125, 145] },
    Entry { name: "紫", en: "Purple", tname: "紫", rgb: [96, 93, 157] },
    Entry { name: "茄紫", en: "Eggplant Purple", tname: "茄紫", rgb: [82, 67, 90] },
    Entry { name: "深紫", en: "Deep Purple", tname: "深紫", rgb: [75, 63, 104] },
    Entry { name: "绛紫", en: "Dark Purple", tname: "絳紫", rgb: [133, 68, 117] },
    Entry { name: "红豆紫", en: "Red Bean Purple", tname: "紅豆紫", rgb: [140, 60, 84] },
    Entry { name: "紫红", en: "Purple Red", tname: "紫紅", rgb: [124, 60, 96] },
    Entry { name: "玫瑰紫", en: "Rose Purple", tname: "玫瑰紫", rgb: [106, 62, 104] },
    Entry { name: "葡萄紫", en: "Grape Purple", tname: "葡萄紫", rgb: [95, 63, 105] },
    Entry { name: "紫铜", en: "Purple Copper", tname: "紫铜", rgb: [104, 71, 80] },
    Entry { name: "大紫", en: "Deep Purple", tname: "大紫", rgb: [95, 57, 80] },
    Entry { name: "酱紫", en: "Deep Mulberry", tname: "醬紫", rgb: [105, 54, 63] },
    Entry { name: "紫檀", en: "Rosewood", tname: "紫檀", rgb: [91, 55, 61] },
    Entry { name: "紫黑", en: "Purple Black", tname: "紫黑", rgb: [70, 57, 74] },
    Entry { name: "金色", en: "Gold", tname: "金色", rgb: [226, 175, 87] },
    Entry { name: "金黄", en: "Golden Yellow", tname: "金黃", rgb: [228, 157, 74] },
    Entry { name: "白色", en: "White", tname: "白色", rgb: [227, 227, 227] },
    Entry { name: "黑色", en: "Black", tname: "黑色", rgb: [10, 10, 10] },
    Entry { name: "百草霜", en: "Soot Black", tname: "百草霜", rgb: [15, 15, 15] },
    Entry { name: "铁灰", en: "Iron Gray", tname: "鐵灰", rgb: [23, 23, 23] },
    Entry { name: "深灰", en: "Dark Gray", tname: "深灰", rgb: [38, 38, 38] },
    Entry { name: "鼠色", en: "Mouse", tname: "鼠色", rgb: [48, 48, 48] },
    Entry { name: "老灰", en: "Old Gray", tname: "老灰", rgb: [74, 74, 74] },
    Entry { name: "浅灰", en: "Light Gray", tname: "淺灰", rgb: [122, 122, 122] },
    Entry { name: "银色", en: "Silver", tname: "銀色", rgb: [187, 189, 188] },
    Entry { name: "银灰", en: "Silver Gray", tname: "銀灰", rgb: [153, 153, 153] },
    Entry { name: "银白", en: "Silver White", tname: "銀白", rgb: [194, 196, 197] },
];

/// 本表 LAB 預算快取。
static LABS: OnceLock<Vec<[f32; 3]>> = OnceLock::new();

/// 照片主色 → 本表最近鄰（只查本表）。
pub fn match6(pal: &[[u8; 4]]) -> Vec<Hit> {
    colorlab::match6(CN, &LABS, pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_len_matches() {
        assert_eq!(CN.len(), CN_N);
        assert_eq!(CN_N, 164);
    }

    #[test]
    fn zero_distance_hits_itself() {
        let c = CN[0].rgb;
        let pal = [[c[0], c[1], c[2], 255]];
        let hit = match6(&pal).pop().unwrap();
        assert!(hit.de < 1e-3, "de={}", hit.de);
        assert_eq!(hit.rgb, c);
    }
}
