//! 和色（日本傳統色）全表 465 色，附磁貼色／標籤色定案。
//!
//! 資料源：`Japanese_Traditionall.aco`（Adobe Color Book v2，465 個具名色）。
//! 本模塊只放純資料與取色函數：不接 UI、不畫任何東西、不寫死到調用端。
//! 調用端一律經 `wairo::` 取色，禁止在別處再寫裸 RGB 常量。
//!
//! - `TABLE`：465 色全表（漢字名 / 讀音 / sRGB），`find` 可按名或讀音查。
//! - `TILE_TINT_RGB`：磁貼 6 色（低飽和 s≈0.25–0.31，供封面壓暗 40pct 後疊色）。
//! - `TAG_RGB`：標籤 12 色（12 色相環繞、s≈0.40–0.65，8px 色點可分辨）。
//! - `ACCENT_RGB`：和色強調色（僅備用，不覆蓋 `palette.rs` 的既有主題派生）。

#![allow(dead_code)]

use crate::colorlab::{Entry, Hit, rgb_to_lab, ciede2000};
use egui::Color32;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::Mutex;

/// 一色：漢字名 / 假名讀音 / sRGB 分量。
#[derive(Clone, Copy, Debug)]
pub struct Wairo {
    pub kanji: &'static str,
    pub kana: &'static str,
    pub rgb: [u8; 3],
}

impl Wairo {
    /// 轉 `egui::Color32`。
    pub fn color(&self) -> Color32 {
        Color32::from_rgb(self.rgb[0], self.rgb[1], self.rgb[2])
    }
}

/// 全表色數。
pub const N: usize = 465;

/// 465 色全表（順序即 ACO 原檔順序）。
pub const TABLE: [Wairo; N] = [
    Wairo { kanji: "桜色", kana: "さくらいろ", rgb: [254, 244, 244] },
    Wairo { kanji: "薄桜", kana: "うすざくら", rgb: [253, 239, 242] },
    Wairo { kanji: "桜鼠", kana: "さくらねず", rgb: [233, 223, 229] },
    Wairo { kanji: "鴇鼠", kana: "ときねず", rgb: [228, 210, 216] },
    Wairo { kanji: "虹色", kana: "にじいろ", rgb: [246, 191, 188] },
    Wairo { kanji: "珊瑚色", kana: "さんごいろ", rgb: [245, 177, 170] },
    Wairo { kanji: "一斤染", kana: "いっこんぞめ", rgb: [245, 177, 153] },
    Wairo { kanji: "宍色", kana: "ししいろ", rgb: [239, 171, 147] },
    Wairo { kanji: "紅梅色", kana: "こうばいいろ", rgb: [242, 160, 161] },
    Wairo { kanji: "薄紅", kana: "うすべに", rgb: [240, 144, 141] },
    Wairo { kanji: "甚三紅", kana: "じんざもみ", rgb: [238, 130, 124] },
    Wairo { kanji: "桃色", kana: "ももいろ", rgb: [240, 145, 153] },
    Wairo { kanji: "鴇色", kana: "ときいろ", rgb: [244, 179, 194] },
    Wairo { kanji: "撫子色", kana: "なでしこいろ", rgb: [238, 187, 203] },
    Wairo { kanji: "灰梅", kana: "はいうめ", rgb: [232, 211, 199] },
    Wairo { kanji: "灰桜", kana: "はいざくら", rgb: [232, 211, 209] },
    Wairo { kanji: "淡紅藤", kana: "あわべにふじ", rgb: [230, 205, 227] },
    Wairo { kanji: "石竹色", kana: "せきちくいろ", rgb: [229, 171, 190] },
    Wairo { kanji: "薄紅梅", kana: "うすこうばい", rgb: [229, 151, 178] },
    Wairo { kanji: "桃花色", kana: "ももはないろ", rgb: [225, 152, 180] },
    Wairo { kanji: "水柿", kana: "みずがき", rgb: [228, 171, 155] },
    Wairo { kanji: "ときがら茶", kana: "ときがらちゃ", rgb: [224, 158, 135] },
    Wairo { kanji: "退紅", kana: "あらぞめ", rgb: [214, 144, 144] },
    Wairo { kanji: "薄柿", kana: "うすがき", rgb: [212, 172, 173] },
    Wairo { kanji: "長春色", kana: "ちょうしゅんいろ", rgb: [201, 117, 134] },
    Wairo { kanji: "梅鼠", kana: "うめねず", rgb: [192, 153, 160] },
    Wairo { kanji: "鴇浅葱", kana: "ときあさぎ", rgb: [184, 136, 132] },
    Wairo { kanji: "梅染", kana: "うめぞめ", rgb: [180, 138, 118] },
    Wairo { kanji: "蘇芳香", kana: "すおうこう", rgb: [168, 105, 101] },
    Wairo { kanji: "浅蘇芳", kana: "あさすおう", rgb: [162, 87, 104] },
    Wairo { kanji: "真朱", kana: "まそお", rgb: [236, 109, 113] },
    Wairo { kanji: "赤紫", kana: "あかむらさき", rgb: [235, 110, 165] },
    Wairo { kanji: "躑躅色", kana: "つつじいろ", rgb: [233, 82, 149] },
    Wairo { kanji: "牡丹色", kana: "ぼたんいろ", rgb: [231, 96, 158] },
    Wairo { kanji: "今様色", kana: "いまよういろ", rgb: [208, 87, 107] },
    Wairo { kanji: "中紅", kana: "なかべに", rgb: [200, 81, 121] },
    Wairo { kanji: "薔薇色", kana: "ばらいろ", rgb: [233, 84, 107] },
    Wairo { kanji: "韓紅", kana: "からくれない", rgb: [233, 84, 100] },
    Wairo { kanji: "銀朱", kana: "ぎんしゅ", rgb: [200, 85, 84] },
    Wairo { kanji: "赤紅", kana: "あかべに", rgb: [197, 61, 67] },
    Wairo { kanji: "紅緋", kana: "べにひ", rgb: [232, 57, 41] },
    Wairo { kanji: "赤", kana: "あか", rgb: [230, 0, 51] },
    Wairo { kanji: "猩々緋", kana: "しょうじょうひ", rgb: [226, 4, 27] },
    Wairo { kanji: "紅", kana: "くれない", rgb: [215, 0, 58] },
    Wairo { kanji: "深緋", kana: "こきひ", rgb: [201, 23, 30] },
    Wairo { kanji: "緋色", kana: "ひいろ", rgb: [211, 56, 28] },
    Wairo { kanji: "赤丹", kana: "あかに", rgb: [206, 82, 66] },
    Wairo { kanji: "紅赤", kana: "べにあか", rgb: [217, 51, 63] },
    Wairo { kanji: "臙脂", kana: "えんじ", rgb: [185, 64, 71] },
    Wairo { kanji: "朱・緋", kana: "あけ", rgb: [186, 38, 54] },
    Wairo { kanji: "茜色", kana: "あかねいろ", rgb: [183, 40, 46] },
    Wairo { kanji: "紅海老茶", kana: "べにえびちゃ", rgb: [167, 56, 54] },
    Wairo { kanji: "蘇芳", kana: "すおう", rgb: [158, 61, 63] },
    Wairo { kanji: "真紅", kana: "しんく", rgb: [162, 32, 65] },
    Wairo { kanji: "濃紅", kana: "こいくれない", rgb: [162, 32, 65] },
    Wairo { kanji: "象牙色", kana: "ぞうげいろ", rgb: [248, 244, 230] },
    Wairo { kanji: "練色", kana: "ねりいろ", rgb: [237, 228, 205] },
    Wairo { kanji: "灰白色", kana: "かいはくしょく", rgb: [233, 228, 212] },
    Wairo { kanji: "蒸栗色", kana: "むしぐりいろ", rgb: [235, 225, 169] },
    Wairo { kanji: "女郎花", kana: "おみなえし", rgb: [242, 242, 176] },
    Wairo { kanji: "枯草色", kana: "かれくさいろ", rgb: [228, 220, 138] },
    Wairo { kanji: "淡黄", kana: "たんこう", rgb: [248, 229, 140] },
    Wairo { kanji: "白茶", kana: "しらちゃ", rgb: [221, 187, 153] },
    Wairo { kanji: "赤白橡", kana: "あかしろつるばみ", rgb: [215, 169, 140] },
    Wairo { kanji: "洗柿", kana: "あらいがき", rgb: [242, 201, 172] },
    Wairo { kanji: "鳥の子色", kana: "とりのこいろ", rgb: [255, 241, 207] },
    Wairo { kanji: "蜂蜜色", kana: "はちみついろ", rgb: [253, 222, 165] },
    Wairo { kanji: "肌色", kana: "はだいろ", rgb: [252, 226, 196] },
    Wairo { kanji: "薄卵色", kana: "うすたまごいろ", rgb: [253, 232, 208] },
    Wairo { kanji: "雄黄", kana: "ゆうおう", rgb: [249, 200, 155] },
    Wairo { kanji: "洒落柿", kana: "しゃれがき", rgb: [247, 189, 143] },
    Wairo { kanji: "赤香", kana: "あかこう", rgb: [246, 184, 148] },
    Wairo { kanji: "砥粉色", kana: "とのこいろ", rgb: [244, 221, 165] },
    Wairo { kanji: "肉色", kana: "にくいろ", rgb: [241, 191, 153] },
    Wairo { kanji: "人色", kana: "ひといろ", rgb: [241, 191, 153] },
    Wairo { kanji: "丁子色", kana: "ちょうじいろ", rgb: [239, 205, 154] },
    Wairo { kanji: "香色", kana: "こういろ", rgb: [239, 205, 154] },
    Wairo { kanji: "薄香", kana: "うすこう", rgb: [240, 207, 160] },
    Wairo { kanji: "浅黄", kana: "うすき", rgb: [237, 211, 161] },
    Wairo { kanji: "枯色", kana: "かれいろ", rgb: [224, 195, 140] },
    Wairo { kanji: "淡香", kana: "うすこう", rgb: [243, 191, 136] },
    Wairo { kanji: "杏色", kana: "あんずいろ", rgb: [247, 185, 119] },
    Wairo { kanji: "東雲色", kana: "しののめいろ", rgb: [241, 144, 114] },
    Wairo { kanji: "曙色", kana: "あけぼのいろ", rgb: [241, 144, 114] },
    Wairo { kanji: "珊瑚朱色", kana: "さんごしゅいろ", rgb: [238, 131, 111] },
    Wairo { kanji: "深支子", kana: "こきくちなし", rgb: [235, 155, 111] },
    Wairo { kanji: "纁", kana: "そひ", rgb: [224, 129, 94] },
    Wairo { kanji: "浅緋", kana: "うすきひ", rgb: [223, 113, 99] },
    Wairo { kanji: "真赭", kana: "まそほ", rgb: [213, 124, 107] },
    Wairo { kanji: "洗朱", kana: "あらいしゅ", rgb: [208, 130, 108] },
    Wairo { kanji: "遠州茶", kana: "えんしゅうちゃ", rgb: [202, 130, 105] },
    Wairo { kanji: "紅樺色", kana: "べにかばいろ", rgb: [187, 85, 72] },
    Wairo { kanji: "赭", kana: "そほ", rgb: [171, 105, 83] },
    Wairo { kanji: "小豆色", kana: "あずきいろ", rgb: [150, 81, 77] },
    Wairo { kanji: "枯茶", kana: "からちゃ", rgb: [141, 100, 73] },
    Wairo { kanji: "飴色", kana: "あめいろ", rgb: [222, 176, 104] },
    Wairo { kanji: "駱駝色", kana: "らくだいろ", rgb: [191, 121, 78] },
    Wairo { kanji: "土色", kana: "つちいろ", rgb: [188, 118, 60] },
    Wairo { kanji: "黄唐茶", kana: "きがらちゃ", rgb: [185, 140, 70] },
    Wairo { kanji: "桑染", kana: "くわぞめ", rgb: [183, 155, 91] },
    Wairo { kanji: "櫨色", kana: "はじいろ", rgb: [183, 123, 87] },
    Wairo { kanji: "黄橡", kana: "きつるばみ", rgb: [182, 141, 76] },
    Wairo { kanji: "丁字染", kana: "ちょうじぞめ", rgb: [173, 125, 76] },
    Wairo { kanji: "香染", kana: "こうぞめ", rgb: [173, 125, 76] },
    Wairo { kanji: "枇杷茶", kana: "びわちゃ", rgb: [174, 124, 79] },
    Wairo { kanji: "芝翫茶", kana: "しかんちゃ", rgb: [173, 126, 78] },
    Wairo { kanji: "焦香", kana: "こがれこう", rgb: [174, 124, 88] },
    Wairo { kanji: "胡桃色", kana: "くるみいろ", rgb: [168, 111, 76] },
    Wairo { kanji: "渋紙色", kana: "しぶかみいろ", rgb: [148, 98, 67] },
    Wairo { kanji: "朽葉色", kana: "くちばいろ", rgb: [145, 115, 71] },
    Wairo { kanji: "桑茶", kana: "くわちゃ", rgb: [149, 111, 41] },
    Wairo { kanji: "路考茶", kana: "ろこうちゃ", rgb: [140, 112, 66] },
    Wairo { kanji: "国防色", kana: "こくぼうしょく", rgb: [123, 108, 62] },
    Wairo { kanji: "伽羅色", kana: "きゃらいろ", rgb: [216, 163, 115] },
    Wairo { kanji: "江戸茶", kana: "えどちゃ", rgb: [205, 140, 92] },
    Wairo { kanji: "樺色", kana: "かばいろ", rgb: [205, 94, 60] },
    Wairo { kanji: "紅鬱金", kana: "べにうこん", rgb: [203, 131, 71] },
    Wairo { kanji: "土器色", kana: "かわらけいろ", rgb: [195, 120, 84] },
    Wairo { kanji: "狐色", kana: "きつねいろ", rgb: [195, 135, 67] },
    Wairo { kanji: "黄土色", kana: "おうどいろ", rgb: [195, 145, 67] },
    Wairo { kanji: "琥珀色", kana: "こはくいろ", rgb: [191, 120, 58] },
    Wairo { kanji: "赤茶", kana: "あかちゃ", rgb: [187, 85, 53] },
    Wairo { kanji: "代赭", kana: "たいしゃ", rgb: [187, 85, 32] },
    Wairo { kanji: "煉瓦色", kana: "れんがいろ", rgb: [181, 82, 51] },
    Wairo { kanji: "雀茶", kana: "すずめちゃ", rgb: [170, 79, 55] },
    Wairo { kanji: "団十郎茶", kana: "だんじゅうろうちゃ", rgb: [159, 86, 58] },
    Wairo { kanji: "柿渋色", kana: "かきしぶいろ", rgb: [159, 86, 58] },
    Wairo { kanji: "紅鳶", kana: "べにとび", rgb: [154, 73, 63] },
    Wairo { kanji: "灰茶", kana: "はいちゃ", rgb: [152, 98, 60] },
    Wairo { kanji: "茶色", kana: "ちゃいろ", rgb: [150, 80, 66] },
    Wairo { kanji: "檜皮色", kana: "ひわだいろ", rgb: [150, 80, 54] },
    Wairo { kanji: "鳶色", kana: "とびいろ", rgb: [149, 72, 63] },
    Wairo { kanji: "柿茶", kana: "かきちゃ", rgb: [149, 78, 42] },
    Wairo { kanji: "弁柄色", kana: "べんがらいろ", rgb: [143, 46, 20] },
    Wairo { kanji: "赤錆色", kana: "あかさびいろ", rgb: [138, 51, 25] },
    Wairo { kanji: "褐色", kana: "かっしょく", rgb: [138, 59, 0] },
    Wairo { kanji: "栗梅", kana: "くりうめ", rgb: [133, 46, 25] },
    Wairo { kanji: "紅檜皮", kana: "べにひはだ", rgb: [123, 71, 65] },
    Wairo { kanji: "海老茶", kana: "えびちゃ", rgb: [119, 60, 48] },
    Wairo { kanji: "唐茶", kana: "からちゃ", rgb: [120, 60, 29] },
    Wairo { kanji: "栗色", kana: "くりいろ", rgb: [118, 47, 7] },
    Wairo { kanji: "赤銅色", kana: "しゃくどういろ", rgb: [117, 33, 0] },
    Wairo { kanji: "錆色", kana: "さびいろ", rgb: [108, 53, 36] },
    Wairo { kanji: "赤褐色", kana: "せっかっしょく", rgb: [104, 63, 54] },
    Wairo { kanji: "茶褐色", kana: "ちゃかっしょく", rgb: [102, 64, 50] },
    Wairo { kanji: "栗皮茶", kana: "くりかわちゃ", rgb: [109, 60, 50] },
    Wairo { kanji: "黒茶", kana: "くろちゃ", rgb: [88, 56, 34] },
    Wairo { kanji: "葡萄茶", kana: "えびちゃ", rgb: [108, 44, 47] },
    Wairo { kanji: "葡萄色", kana: "えびいろ", rgb: [100, 1, 37] },
    Wairo { kanji: "萱草色", kana: "かんぞういろ", rgb: [248, 184, 98] },
    Wairo { kanji: "柑子色", kana: "こうじいろ", rgb: [246, 173, 73] },
    Wairo { kanji: "金茶", kana: "きんちゃ", rgb: [243, 152, 0] },
    Wairo { kanji: "蜜柑色", kana: "みかんいろ", rgb: [240, 131, 0] },
    Wairo { kanji: "鉛丹色", kana: "えんたんいろ", rgb: [236, 109, 81] },
    Wairo { kanji: "黄丹", kana: "おうに", rgb: [238, 121, 72] },
    Wairo { kanji: "柿色", kana: "かきいろ", rgb: [237, 109, 61] },
    Wairo { kanji: "黄赤", kana: "きあか", rgb: [236, 104, 0] },
    Wairo { kanji: "人参色", kana: "にんじんいろ", rgb: [236, 104, 0] },
    Wairo { kanji: "橙色", kana: "だいだいいろ", rgb: [238, 120, 0] },
    Wairo { kanji: "照柿", kana: "てりがき", rgb: [235, 98, 56] },
    Wairo { kanji: "赤橙", kana: "あかだいだい", rgb: [234, 85, 6] },
    Wairo { kanji: "金赤", kana: "きんあか", rgb: [234, 85, 6] },
    Wairo { kanji: "朱色", kana: "しゅいろ", rgb: [235, 97, 1] },
    Wairo { kanji: "小麦色", kana: "こむぎいろ", rgb: [228, 158, 97] },
    Wairo { kanji: "丹色", kana: "にいろ", rgb: [228, 94, 50] },
    Wairo { kanji: "黄茶", kana: "きちゃ", rgb: [225, 123, 52] },
    Wairo { kanji: "肉桂色", kana: "にっけいいろ", rgb: [221, 122, 86] },
    Wairo { kanji: "赤朽葉色", kana: "あかくちばいろ", rgb: [219, 132, 73] },
    Wairo { kanji: "黄櫨染", kana: "こうろぜん", rgb: [214, 106, 53] },
    Wairo { kanji: "蒲公英色", kana: "たんぽぽいろ", rgb: [255, 217, 0] },
    Wairo { kanji: "黄色", kana: "きいろ", rgb: [255, 217, 0] },
    Wairo { kanji: "中黄", kana: "ちゅうき", rgb: [255, 234, 0] },
    Wairo { kanji: "菜の花色", kana: "なのはないろ", rgb: [255, 236, 71] },
    Wairo { kanji: "黄檗色", kana: "きはだいろ", rgb: [254, 242, 99] },
    Wairo { kanji: "卵色", kana: "たまごいろ", rgb: [252, 213, 117] },
    Wairo { kanji: "花葉色", kana: "はなばいろ", rgb: [251, 210, 107] },
    Wairo { kanji: "刈安色", kana: "かりやすいろ", rgb: [245, 229, 107] },
    Wairo { kanji: "玉蜀黍色", kana: "とうもろこしいろ", rgb: [238, 195, 98] },
    Wairo { kanji: "金糸雀色", kana: "かなりあいろ", rgb: [235, 216, 66] },
    Wairo { kanji: "黄支子色", kana: "きくちなしいろ", rgb: [255, 219, 79] },
    Wairo { kanji: "支子色", kana: "くちなしいろ", rgb: [251, 202, 77] },
    Wairo { kanji: "向日葵色", kana: "ひまわりいろ", rgb: [252, 200, 0] },
    Wairo { kanji: "山吹色", kana: "やまぶきいろ", rgb: [248, 181, 0] },
    Wairo { kanji: "鬱金色", kana: "うこんいろ", rgb: [250, 191, 20] },
    Wairo { kanji: "藤黄", kana: "とうおう", rgb: [247, 193, 20] },
    Wairo { kanji: "金色", kana: "こんじき", rgb: [230, 180, 34] },
    Wairo { kanji: "黄金", kana: "こがね", rgb: [230, 180, 34] },
    Wairo { kanji: "櫨染", kana: "はじぞめ", rgb: [217, 166, 46] },
    Wairo { kanji: "黄朽葉色", kana: "きくちばいろ", rgb: [211, 162, 67] },
    Wairo { kanji: "山吹茶", kana: "やまぶきちゃ", rgb: [200, 153, 50] },
    Wairo { kanji: "芥子色", kana: "からしいろ", rgb: [208, 175, 76] },
    Wairo { kanji: "豆がら茶", kana: "まめがらちゃ", rgb: [139, 150, 141] },
    Wairo { kanji: "麹塵", kana: "きくじん", rgb: [110, 121, 85] },
    Wairo { kanji: "山鳩色", kana: "やまばといろ", rgb: [118, 124, 107] },
    Wairo { kanji: "利休鼠", kana: "りきゅうねずみ", rgb: [136, 142, 126] },
    Wairo { kanji: "海松茶", kana: "みるちゃ", rgb: [90, 84, 75] },
    Wairo { kanji: "藍海松茶", kana: "あいみるちゃ", rgb: [86, 86, 75] },
    Wairo { kanji: "藍媚茶", kana: "あいこびちゃ", rgb: [85, 86, 71] },
    Wairo { kanji: "千歳茶", kana: "せんさいちゃ", rgb: [73, 74, 65] },
    Wairo { kanji: "岩井茶", kana: "いわいちゃ", rgb: [107, 111, 89] },
    Wairo { kanji: "仙斎茶", kana: "せんさいちゃ", rgb: [71, 75, 66] },
    Wairo { kanji: "黒緑", kana: "くろみどり", rgb: [51, 54, 49] },
    Wairo { kanji: "柳煤竹", kana: "やなぎすすたけ", rgb: [91, 99, 86] },
    Wairo { kanji: "樺茶色", kana: "かばちゃいろ", rgb: [114, 98, 80] },
    Wairo { kanji: "空五倍子色", kana: "うつぶしいろ", rgb: [157, 137, 108] },
    Wairo { kanji: "生壁色", kana: "なまかべいろ", rgb: [148, 132, 106] },
    Wairo { kanji: "肥後煤竹", kana: "ひごすすたけ", rgb: [137, 120, 88] },
    Wairo { kanji: "媚茶", kana: "こびちゃ", rgb: [113, 98, 70] },
    Wairo { kanji: "白橡", kana: "しろつるばみ", rgb: [203, 185, 148] },
    Wairo { kanji: "亜麻色", kana: "あまいろ", rgb: [214, 198, 175] },
    Wairo { kanji: "榛色", kana: "はしばみいろ", rgb: [191, 164, 111] },
    Wairo { kanji: "灰汁色", kana: "あくいろ", rgb: [158, 148, 120] },
    Wairo { kanji: "利休茶", kana: "りきゅうちゃ", rgb: [165, 149, 100] },
    Wairo { kanji: "鶯茶", kana: "うぐいすちゃ", rgb: [113, 92, 31] },
    Wairo { kanji: "木蘭色", kana: "もくらんじき", rgb: [199, 179, 112] },
    Wairo { kanji: "砂色", kana: "すないろ", rgb: [220, 211, 178] },
    Wairo { kanji: "油色", kana: "あぶらいろ", rgb: [161, 147, 97] },
    Wairo { kanji: "利休色", kana: "りきゅういろ", rgb: [143, 134, 103] },
    Wairo { kanji: "梅幸茶", kana: "ばいこうちゃ", rgb: [136, 121, 56] },
    Wairo { kanji: "璃寛茶", kana: "りかんちゃ", rgb: [106, 93, 33] },
    Wairo { kanji: "黄海松茶", kana: "きみるちゃ", rgb: [145, 135, 84] },
    Wairo { kanji: "菜種油色", kana: "なたねゆいろ", rgb: [166, 148, 37] },
    Wairo { kanji: "青朽葉", kana: "あおくちば", rgb: [173, 162, 80] },
    Wairo { kanji: "根岸色", kana: "ねぎしいろ", rgb: [147, 139, 75] },
    Wairo { kanji: "鶸茶", kana: "ひわちゃ", rgb: [140, 136, 97] },
    Wairo { kanji: "柳茶", kana: "やなぎちゃ", rgb: [161, 164, 109] },
    Wairo { kanji: "海松色", kana: "みるいろ", rgb: [114, 109, 64] },
    Wairo { kanji: "鶯色", kana: "うぐいすいろ", rgb: [146, 140, 54] },
    Wairo { kanji: "緑黄色", kana: "りょくおうしょく", rgb: [220, 203, 24] },
    Wairo { kanji: "鶸色", kana: "ひわいろ", rgb: [215, 207, 58] },
    Wairo { kanji: "抹茶色", kana: "まっちゃいろ", rgb: [197, 197, 106] },
    Wairo { kanji: "若草色", kana: "わかくさいろ", rgb: [195, 216, 37] },
    Wairo { kanji: "黄緑", kana: "きみどり", rgb: [184, 210, 0] },
    Wairo { kanji: "若芽色", kana: "わかめいろ", rgb: [224, 235, 175] },
    Wairo { kanji: "若菜色", kana: "わかないろ", rgb: [216, 230, 152] },
    Wairo { kanji: "若苗色", kana: "わかなえいろ", rgb: [199, 220, 104] },
    Wairo { kanji: "青丹", kana: "あおに", rgb: [153, 171, 78] },
    Wairo { kanji: "草色", kana: "くさいろ", rgb: [123, 141, 66] },
    Wairo { kanji: "苔色", kana: "こけいろ", rgb: [105, 130, 27] },
    Wairo { kanji: "萌黄", kana: "もえぎ", rgb: [170, 207, 83] },
    Wairo { kanji: "苗色", kana: "なえいろ", rgb: [176, 202, 113] },
    Wairo { kanji: "若葉色", kana: "わかばいろ", rgb: [185, 208, 139] },
    Wairo { kanji: "松葉色", kana: "まつばいろ", rgb: [131, 155, 92] },
    Wairo { kanji: "夏虫色", kana: "なつむしいろ", rgb: [206, 228, 174] },
    Wairo { kanji: "鶸萌黄", kana: "ひわもえぎ", rgb: [130, 174, 70] },
    Wairo { kanji: "柳色", kana: "やなぎいろ", rgb: [168, 201, 127] },
    Wairo { kanji: "青白橡", kana: "あおしろつるばみ", rgb: [155, 168, 141] },
    Wairo { kanji: "柳鼠", kana: "やなぎねず", rgb: [200, 213, 187] },
    Wairo { kanji: "裏葉柳", kana: "うらはやなぎ", rgb: [193, 216, 172] },
    Wairo { kanji: "山葵色", kana: "わさびいろ", rgb: [168, 191, 147] },
    Wairo { kanji: "老竹色", kana: "おいたけいろ", rgb: [118, 145, 100] },
    Wairo { kanji: "白緑", kana: "びゃくろく", rgb: [214, 233, 202] },
    Wairo { kanji: "淡萌黄", kana: "うすもえぎ", rgb: [147, 202, 118] },
    Wairo { kanji: "柳染", kana: "やなぎぞめ", rgb: [147, 184, 129] },
    Wairo { kanji: "薄萌葱", kana: "うすもえぎ", rgb: [186, 220, 173] },
    Wairo { kanji: "深川鼠", kana: "ふかがわねずみ", rgb: [151, 167, 145] },
    Wairo { kanji: "若緑", kana: "わかみどり", rgb: [152, 217, 142] },
    Wairo { kanji: "浅緑", kana: "あさみどり", rgb: [136, 203, 127] },
    Wairo { kanji: "薄緑", kana: "うすみどり", rgb: [105, 176, 118] },
    Wairo { kanji: "青鈍", kana: "あおにび", rgb: [107, 123, 110] },
    Wairo { kanji: "青磁鼠", kana: "せいじねず", rgb: [190, 210, 195] },
    Wairo { kanji: "薄青", kana: "うすあお", rgb: [147, 182, 156] },
    Wairo { kanji: "錆青磁", kana: "さびせいじ", rgb: [166, 200, 178] },
    Wairo { kanji: "緑青色", kana: "りょくしょういろ", rgb: [71, 136, 94] },
    Wairo { kanji: "千歳緑", kana: "ちとせみどり", rgb: [49, 103, 69] },
    Wairo { kanji: "若竹色", kana: "わかたけいろ", rgb: [104, 190, 141] },
    Wairo { kanji: "緑", kana: "みどり", rgb: [62, 179, 112] },
    Wairo { kanji: "常磐色", kana: "ときわいろ", rgb: [0, 123, 67] },
    Wairo { kanji: "千草鼠", kana: "ちぐさねず", rgb: [190, 211, 202] },
    Wairo { kanji: "千草色", kana: "ちぐさいろ", rgb: [146, 181, 169] },
    Wairo { kanji: "青磁色", kana: "せいじいろ", rgb: [126, 190, 165] },
    Wairo { kanji: "青竹色", kana: "あおたけいろ", rgb: [126, 190, 171] },
    Wairo { kanji: "常磐緑", kana: "ときわみどり", rgb: [2, 135, 96] },
    Wairo { kanji: "木賊色", kana: "とくさいろ", rgb: [59, 121, 96] },
    Wairo { kanji: "天鵞絨", kana: "びろうど", rgb: [47, 93, 80] },
    Wairo { kanji: "虫襖", kana: "むしあお", rgb: [58, 91, 82] },
    Wairo { kanji: "革色", kana: "かわいろ", rgb: [71, 89, 80] },
    Wairo { kanji: "深緑", kana: "ふかみどり", rgb: [0, 85, 46] },
    Wairo { kanji: "鉄色", kana: "てついろ", rgb: [0, 82, 67] },
    Wairo { kanji: "萌葱色", kana: "もえぎいろ", rgb: [0, 110, 84] },
    Wairo { kanji: "花緑青", kana: "はなろくしょう", rgb: [0, 163, 129] },
    Wairo { kanji: "翡翠色", kana: "ひすいいろ", rgb: [56, 180, 139] },
    Wairo { kanji: "青緑", kana: "あおみどり", rgb: [0, 164, 151] },
    Wairo { kanji: "水浅葱", kana: "みずあさぎ", rgb: [128, 171, 169] },
    Wairo { kanji: "錆浅葱", kana: "さびあさぎ", rgb: [92, 146, 145] },
    Wairo { kanji: "青碧", kana: "せいへき", rgb: [71, 131, 132] },
    Wairo { kanji: "御召茶", kana: "おめしちゃ", rgb: [67, 103, 107] },
    Wairo { kanji: "湊鼠", kana: "みなとねずみ", rgb: [128, 152, 155] },
    Wairo { kanji: "高麗納戸", kana: "こうらいなんど", rgb: [44, 79, 84] },
    Wairo { kanji: "百入茶", kana: "ももしおちゃ", rgb: [31, 49, 52] },
    Wairo { kanji: "錆鼠", kana: "さびねず", rgb: [71, 88, 92] },
    Wairo { kanji: "錆鉄御納戸", kana: "さびてつおなんど", rgb: [72, 88, 89] },
    Wairo { kanji: "藍鼠", kana: "あいねず", rgb: [108, 132, 141] },
    Wairo { kanji: "錆御納戸", kana: "さびおなんど", rgb: [83, 114, 125] },
    Wairo { kanji: "舛花色", kana: "ますはないろ", rgb: [91, 126, 145] },
    Wairo { kanji: "熨斗目花色", kana: "のしめはないろ", rgb: [66, 101, 121] },
    Wairo { kanji: "御召御納戸", kana: "おめしおなんど", rgb: [76, 100, 115] },
    Wairo { kanji: "鉄御納戸", kana: "てつおなんど", rgb: [69, 87, 101] },
    Wairo { kanji: "紺鼠", kana: "こんねず", rgb: [68, 97, 123] },
    Wairo { kanji: "藍鉄", kana: "あいてつ", rgb: [57, 63, 76] },
    Wairo { kanji: "青褐", kana: "あおかち", rgb: [57, 62, 79] },
    Wairo { kanji: "褐返", kana: "かちかえし", rgb: [32, 55, 68] },
    Wairo { kanji: "褐色", kana: "かちいろ", rgb: [77, 76, 97] },
    Wairo { kanji: "月白", kana: "げっぱく", rgb: [234, 244, 252] },
    Wairo { kanji: "白菫色", kana: "しろすみれいろ", rgb: [234, 237, 247] },
    Wairo { kanji: "白花色", kana: "しらはないろ", rgb: [232, 236, 239] },
    Wairo { kanji: "藍白", kana: "あいじろ", rgb: [235, 246, 247] },
    Wairo { kanji: "白藍", kana: "しらあい", rgb: [193, 228, 233] },
    Wairo { kanji: "水色", kana: "みずいろ", rgb: [188, 226, 232] },
    Wairo { kanji: "瓶覗", kana: "かめのぞき", rgb: [162, 215, 221] },
    Wairo { kanji: "秘色色", kana: "ひそくいろ", rgb: [171, 206, 216] },
    Wairo { kanji: "空色", kana: "そらいろ", rgb: [160, 216, 239] },
    Wairo { kanji: "勿忘草色", kana: "わすれなぐさいろ", rgb: [137, 195, 235] },
    Wairo { kanji: "青藤色", kana: "あおふじいろ", rgb: [132, 162, 212] },
    Wairo { kanji: "白群", kana: "びゃくぐん", rgb: [131, 204, 210] },
    Wairo { kanji: "浅縹", kana: "あさはなだ", rgb: [132, 185, 203] },
    Wairo { kanji: "薄花色", kana: "うすはないろ", rgb: [105, 138, 171] },
    Wairo { kanji: "納戸色", kana: "なんどいろ", rgb: [0, 136, 153] },
    Wairo { kanji: "浅葱色", kana: "あさぎいろ", rgb: [0, 163, 175] },
    Wairo { kanji: "花浅葱", kana: "はなあさぎ", rgb: [42, 131, 162] },
    Wairo { kanji: "新橋色", kana: "しんばしいろ", rgb: [89, 185, 198] },
    Wairo { kanji: "天色", kana: "あまいろ", rgb: [44, 169, 225] },
    Wairo { kanji: "露草色", kana: "つゆくさいろ", rgb: [56, 161, 219] },
    Wairo { kanji: "青", kana: "あお", rgb: [0, 149, 217] },
    Wairo { kanji: "薄藍", kana: "うすあい", rgb: [0, 148, 200] },
    Wairo { kanji: "縹色", kana: "はなだいろ", rgb: [39, 146, 195] },
    Wairo { kanji: "紺碧", kana: "こんぺき", rgb: [0, 123, 187] },
    Wairo { kanji: "薄群青", kana: "うすぐんじょう", rgb: [83, 131, 195] },
    Wairo { kanji: "薄花桜", kana: "うすはなざくら", rgb: [90, 121, 186] },
    Wairo { kanji: "群青色", kana: "ぐんじょういろ", rgb: [76, 108, 179] },
    Wairo { kanji: "杜若色", kana: "かきつばたいろ", rgb: [62, 98, 173] },
    Wairo { kanji: "瑠璃色", kana: "るりいろ", rgb: [30, 80, 162] },
    Wairo { kanji: "薄縹", kana: "うすはなだ", rgb: [80, 126, 164] },
    Wairo { kanji: "瑠璃紺", kana: "るりこん", rgb: [25, 68, 142] },
    Wairo { kanji: "紺瑠璃", kana: "こんるり", rgb: [22, 74, 132] },
    Wairo { kanji: "藍色", kana: "あいいろ", rgb: [22, 94, 131] },
    Wairo { kanji: "青藍", kana: "せいらん", rgb: [39, 74, 120] },
    Wairo { kanji: "深縹", kana: "こきはなだ", rgb: [42, 64, 115] },
    Wairo { kanji: "紺色", kana: "こんいろ", rgb: [34, 58, 112] },
    Wairo { kanji: "紺青", kana: "こんじょう", rgb: [25, 47, 96] },
    Wairo { kanji: "留紺", kana: "とめこん", rgb: [28, 48, 92] },
    Wairo { kanji: "濃藍", kana: "こいあい", rgb: [15, 35, 80] },
    Wairo { kanji: "鉄紺", kana: "てつこん", rgb: [23, 24, 75] },
    Wairo { kanji: "漆黒", kana: "しっこく", rgb: [13, 0, 21] },
    Wairo { kanji: "淡藤色", kana: "あわふじいろ", rgb: [187, 200, 230] },
    Wairo { kanji: "藤色", kana: "ふじいろ", rgb: [187, 188, 222] },
    Wairo { kanji: "紅掛空色", kana: "べにかけそらいろ", rgb: [132, 145, 195] },
    Wairo { kanji: "紅碧", kana: "べにみどり", rgb: [132, 145, 195] },
    Wairo { kanji: "紺桔梗", kana: "こんききょう", rgb: [77, 90, 175] },
    Wairo { kanji: "花色", kana: "はないろ", rgb: [77, 90, 175] },
    Wairo { kanji: "紺藍", kana: "こんあい", rgb: [74, 72, 142] },
    Wairo { kanji: "紅桔梗", kana: "べにききょう", rgb: [77, 67, 152] },
    Wairo { kanji: "桔梗色", kana: "ききょういろ", rgb: [86, 84, 162] },
    Wairo { kanji: "藤納戸", kana: "ふじなんど", rgb: [112, 108, 170] },
    Wairo { kanji: "紅掛花色", kana: "べにかけはないろ", rgb: [104, 105, 155] },
    Wairo { kanji: "紫苑色", kana: "しおんいろ", rgb: [134, 123, 169] },
    Wairo { kanji: "白藤色", kana: "しらふじいろ", rgb: [219, 208, 230] },
    Wairo { kanji: "藤紫", kana: "ふじむらさき", rgb: [165, 154, 202] },
    Wairo { kanji: "菫色", kana: "すみれいろ", rgb: [112, 88, 163] },
    Wairo { kanji: "青紫", kana: "あおむらさき", rgb: [103, 69, 152] },
    Wairo { kanji: "菖蒲色", kana: "しょうぶいろ", rgb: [103, 65, 150] },
    Wairo { kanji: "竜胆色", kana: "りんどういろ", rgb: [144, 121, 173] },
    Wairo { kanji: "江戸紫", kana: "えどむらさき", rgb: [116, 83, 153] },
    Wairo { kanji: "本紫", kana: "ほんむらさき", rgb: [101, 49, 142] },
    Wairo { kanji: "葡萄色", kana: "ぶどういろ", rgb: [82, 47, 96] },
    Wairo { kanji: "深紫", kana: "ふかむらさき", rgb: [73, 55, 89] },
    Wairo { kanji: "紫黒", kana: "しこく", rgb: [46, 41, 48] },
    Wairo { kanji: "紫", kana: "むらさき", rgb: [136, 72, 152] },
    Wairo { kanji: "薄葡萄", kana: "うすぶどう", rgb: [192, 162, 199] },
    Wairo { kanji: "紫紺", kana: "しこん", rgb: [70, 14, 68] },
    Wairo { kanji: "暗紅色", kana: "あんこうしょく", rgb: [116, 50, 92] },
    Wairo { kanji: "桑の実色", kana: "くわのみいろ", rgb: [85, 41, 91] },
    Wairo { kanji: "古代紫", kana: "こだいむらさき", rgb: [137, 91, 138] },
    Wairo { kanji: "茄子紺", kana: "なすこん", rgb: [130, 72, 128] },
    Wairo { kanji: "二藍", kana: "ふたあい", rgb: [145, 92, 139] },
    Wairo { kanji: "京紫", kana: "きょうむらさき", rgb: [157, 91, 139] },
    Wairo { kanji: "蒲葡", kana: "えびぞめ", rgb: [122, 65, 113] },
    Wairo { kanji: "若紫", kana: "わかむらさき", rgb: [188, 100, 164] },
    Wairo { kanji: "紅紫", kana: "べにむらさき", rgb: [180, 76, 151] },
    Wairo { kanji: "梅紫", kana: "うめむらさき", rgb: [170, 76, 143] },
    Wairo { kanji: "菖蒲色", kana: "あやめいろ", rgb: [204, 126, 177] },
    Wairo { kanji: "紅藤色", kana: "べにふじいろ", rgb: [204, 166, 191] },
    Wairo { kanji: "浅紫", kana: "あさむらさき", rgb: [196, 163, 191] },
    Wairo { kanji: "紫水晶", kana: "むらさきすいしょう", rgb: [231, 231, 235] },
    Wairo { kanji: "薄梅鼠", kana: "うすうめねず", rgb: [220, 214, 217] },
    Wairo { kanji: "暁鼠", kana: "あかつきねず", rgb: [211, 207, 217] },
    Wairo { kanji: "牡丹鼠", kana: "ぼたんねず", rgb: [211, 204, 214] },
    Wairo { kanji: "霞色", kana: "かすみいろ", rgb: [200, 194, 198] },
    Wairo { kanji: "藤鼠", kana: "ふじねず", rgb: [166, 165, 196] },
    Wairo { kanji: "半色", kana: "はしたいろ", rgb: [166, 154, 189] },
    Wairo { kanji: "薄色", kana: "うすいろ", rgb: [168, 157, 172] },
    Wairo { kanji: "薄鼠", kana: "うすねず", rgb: [151, 144, 164] },
    Wairo { kanji: "鳩羽鼠", kana: "はとばねずみ", rgb: [158, 139, 142] },
    Wairo { kanji: "鳩羽色", kana: "はとばいろ", rgb: [149, 133, 156] },
    Wairo { kanji: "桔梗鼠", kana: "ききょうねず", rgb: [149, 148, 154] },
    Wairo { kanji: "紫鼠", kana: "むらさきねず", rgb: [113, 104, 108] },
    Wairo { kanji: "葡萄鼠", kana: "ぶどうねずみ", rgb: [112, 91, 103] },
    Wairo { kanji: "濃色", kana: "こきいろ", rgb: [99, 73, 80] },
    Wairo { kanji: "紫鳶", kana: "むらさきとび", rgb: [95, 65, 75] },
    Wairo { kanji: "濃鼠", kana: "こいねず", rgb: [79, 69, 92] },
    Wairo { kanji: "藤煤竹", kana: "ふじすすたけ", rgb: [90, 83, 89] },
    Wairo { kanji: "滅紫", kana: "けしむらさき", rgb: [89, 66, 85] },
    Wairo { kanji: "紅消鼠", kana: "べにけしねずみ", rgb: [82, 71, 72] },
    Wairo { kanji: "似せ紫", kana: "にせむらさき", rgb: [81, 55, 67] },
    Wairo { kanji: "灰黄緑", kana: "はいきみどり", rgb: [230, 234, 227] },
    Wairo { kanji: "蕎麦切色", kana: "そばきりいろ", rgb: [212, 220, 214] },
    Wairo { kanji: "薄雲鼠", kana: "うすくもねず", rgb: [212, 220, 218] },
    Wairo { kanji: "枯野色", kana: "かれのいろ", rgb: [211, 203, 198] },
    Wairo { kanji: "潤色", kana: "うるみいろ", rgb: [200, 194, 190] },
    Wairo { kanji: "利休白茶", kana: "りきゅうしろちゃ", rgb: [179, 173, 160] },
    Wairo { kanji: "茶鼠", kana: "ちゃねずみ", rgb: [169, 158, 147] },
    Wairo { kanji: "胡桃染", kana: "くるみぞめ", rgb: [165, 143, 134] },
    Wairo { kanji: "江戸鼠", kana: "えどねず", rgb: [146, 129, 120] },
    Wairo { kanji: "煤色", kana: "すすいろ", rgb: [136, 127, 122] },
    Wairo { kanji: "丁子茶", kana: "ちょうじちゃ", rgb: [180, 134, 107] },
    Wairo { kanji: "柴染", kana: "ふしぞめ", rgb: [178, 140, 110] },
    Wairo { kanji: "宗伝唐茶", kana: "そうでんからちゃ", rgb: [161, 109, 93] },
    Wairo { kanji: "砺茶", kana: "とのちゃ", rgb: [159, 111, 85] },
    Wairo { kanji: "煎茶色", kana: "せんちゃいろ", rgb: [140, 100, 80] },
    Wairo { kanji: "銀煤竹", kana: "ぎんすすだけ", rgb: [133, 104, 89] },
    Wairo { kanji: "黄枯茶", kana: "きがらちゃ", rgb: [118, 92, 71] },
    Wairo { kanji: "煤竹色", kana: "すすたけいろ", rgb: [111, 81, 76] },
    Wairo { kanji: "焦茶", kana: "こげちゃ", rgb: [111, 75, 62] },
    Wairo { kanji: "黒橡", kana: "くろつるばみ", rgb: [84, 74, 71] },
    Wairo { kanji: "憲法色", kana: "けんぽういろ", rgb: [84, 63, 50] },
    Wairo { kanji: "涅色", kana: "くりいろ", rgb: [85, 71, 56] },
    Wairo { kanji: "檳榔子染", kana: "びんろうじぞめ", rgb: [67, 61, 60] },
    Wairo { kanji: "黒鳶", kana: "くろとび", rgb: [67, 47, 47] },
    Wairo { kanji: "赤墨", kana: "あかすみ", rgb: [63, 49, 43] },
    Wairo { kanji: "黒紅", kana: "くろべに", rgb: [48, 40, 51] },
    Wairo { kanji: "白", kana: "しろ", rgb: [255, 255, 255] },
    Wairo { kanji: "胡粉色", kana: "ごふんいろ", rgb: [255, 255, 252] },
    Wairo { kanji: "卯の花色", kana: "うのはないろ", rgb: [247, 252, 254] },
    Wairo { kanji: "白磁", kana: "はくじ", rgb: [248, 251, 248] },
    Wairo { kanji: "生成り色", kana: "きなりいろ", rgb: [251, 250, 245] },
    Wairo { kanji: "乳白色", kana: "にゅうはくしょく", rgb: [243, 243, 243] },
    Wairo { kanji: "白練", kana: "しろねり", rgb: [243, 243, 242] },
    Wairo { kanji: "素色", kana: "そしょく", rgb: [234, 229, 227] },
    Wairo { kanji: "白梅鼠", kana: "しらうめねず", rgb: [229, 228, 230] },
    Wairo { kanji: "白鼠", kana: "しろねず", rgb: [220, 221, 221] },
    Wairo { kanji: "絹鼠", kana: "きぬねず", rgb: [221, 220, 214] },
    Wairo { kanji: "灰青", kana: "はいあお", rgb: [192, 198, 201] },
    Wairo { kanji: "銀鼠", kana: "ぎんねず", rgb: [175, 175, 176] },
    Wairo { kanji: "薄鈍", kana: "うすにび", rgb: [173, 173, 173] },
    Wairo { kanji: "薄墨色", kana: "うすずみいろ", rgb: [163, 163, 162] },
    Wairo { kanji: "錫色", kana: "すずいろ", rgb: [158, 161, 163] },
    Wairo { kanji: "素鼠", kana: "すねずみ", rgb: [159, 160, 160] },
    Wairo { kanji: "鼠色", kana: "ねずみいろ", rgb: [148, 148, 149] },
    Wairo { kanji: "源氏鼠", kana: "げんじねず", rgb: [136, 128, 132] },
    Wairo { kanji: "灰色", kana: "はいいろ", rgb: [125, 125, 125] },
    Wairo { kanji: "鉛色", kana: "なまりいろ", rgb: [123, 124, 125] },
    Wairo { kanji: "鈍色", kana: "にびいろ", rgb: [114, 113, 113] },
    Wairo { kanji: "墨", kana: "すみ", rgb: [89, 88, 87] },
    Wairo { kanji: "丼鼠", kana: "どぶねずみ", rgb: [89, 84, 85] },
    Wairo { kanji: "消炭色", kana: "けしずみいろ", rgb: [82, 78, 77] },
    Wairo { kanji: "藍墨茶", kana: "あいすみちゃ", rgb: [71, 74, 77] },
    Wairo { kanji: "羊羹色", kana: "ようかんいろ", rgb: [56, 60, 60] },
    Wairo { kanji: "蝋色", kana: "ろういろ", rgb: [43, 43, 43] },
    Wairo { kanji: "黒", kana: "くろ", rgb: [43, 43, 43] },
    Wairo { kanji: "烏羽色", kana: "からすばいろ", rgb: [24, 6, 20] },
    Wairo { kanji: "鉄黒", kana: "てつぐろ", rgb: [40, 26, 20] },
    Wairo { kanji: "濡羽色", kana: "ぬればいろ", rgb: [0, 11, 0] },
    Wairo { kanji: "黒壇", kana: "こくたん", rgb: [37, 13, 0] },
    Wairo { kanji: "憲法黒茶", kana: "けんぽうくろちゃ", rgb: [36, 26, 8] },
    Wairo { kanji: "暗黒色", kana: "あんこくしょく", rgb: [22, 22, 14] },
];

/// 第 `i` 色（越界回退到第 0 色）。
pub fn color(i: usize) -> Color32 {
    TABLE.get(i).copied().unwrap_or(TABLE[0]).color()
}

/// 按漢字名或讀音查色：先精確、再包含。日文漢字同名不同色者返回第一個。
pub fn find(q: &str) -> Option<(usize, &'static Wairo)> {
    let t = q.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(i) = TABLE.iter().position(|w| w.kanji == t) {
        return Some((i, &TABLE[i]));
    }
    if let Some(i) = TABLE.iter().position(|w| w.kana == t) {
        return Some((i, &TABLE[i]));
    }
    TABLE.iter().enumerate().find(|(_, w)| w.kanji.contains(t) || w.kana.contains(t))
}

// ── 色表入口（供 `tradcolor` 分發；仍只查本表，不合池）───────────────
static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
static LABS: OnceLock<Vec<[f32; 3]>> = OnceLock::new();

/// 以 `colorlab::Entry` 形式暴露本表（懶建，只建一次）。
pub fn entries() -> &'static [Entry] {
    ENTRIES.get_or_init(|| {
        TABLE
            .iter()
            .map(|w| Entry { name: w.kanji, en: "", tname: w.kanji, rgb: w.rgb })
            .collect()
    })
}

/// 照片主色 → 和色最近鄰（只查本表）。
pub fn match6(pal: &[[u8; 4]]) -> Vec<Hit> {
    crate::colorlab::match6(entries(), &LABS, pal)
}

// ── 磁貼 6 色 ──────────────────────────────────────────────────────────
// 低飽和（s 0.25–0.31）、v 0.45–0.68：疊在壓暗封面上一眼是「夾子的顏色」而不搶圖。
pub const TILE_TINT_NAMES: [&str; 6] = [    "鴇浅葱", "空五倍子色", "老竹色", "水浅葱", "御召御納戸", "竜胆色",
];
pub const TILE_TINT_RGB: [[u8; 3]; 6] = [
    [184, 136, 132], // 鴇浅葱 ときあさぎ
    [157, 137, 108], // 空五倍子色 うつぶしいろ
    [118, 145, 100], // 老竹色 おいたけいろ
    [128, 171, 169], // 水浅葱 みずあさぎ
    [76, 100, 115], // 御召御納戸 おめしおなんど
    [144, 121, 173], // 竜胆色 りんどういろ
];
/// 磁貼色數量。
pub const TILE_TINT_N: usize = TILE_TINT_RGB.len();

/// 按收藏夾 id 穩定取磁貼色（同一夾永遠同色；改號才會換）。
pub fn tile_tint(id: u64) -> Color32 {
    let c = TILE_TINT_RGB[(id % TILE_TINT_N as u64) as usize];
    Color32::from_rgb(c[0], c[1], c[2])
}

// ── 標籤 12 色 ─────────────────────────────────────────────────────────
// 12 色相環繞（h ≈ 1/30/60/85/131/187/214/242/265/288/317/332）、s 0.40–0.65。
pub const TAG_NAMES: [&str; 12] = [
    "銀朱", "丁字染", "抹茶色", "鶸萌黄", "薄緑", "新橋色", "薄群青", "桔梗色", "青紫", "紫", "紅紫", "牡丹色",
];
pub const TAG_RGB: [[u8; 3]; 12] = [
    [200, 85, 84], // 銀朱 ぎんしゅ
    [173, 125, 76], // 丁字染 ちょうじぞめ
    [197, 197, 106], // 抹茶色 まっちゃいろ
    [130, 174, 70], // 鶸萌黄 ひわもえぎ
    [105, 176, 118], // 薄緑 うすみどり
    [89, 185, 198], // 新橋色 しんばしいろ
    [83, 131, 195], // 薄群青 うすぐんじょう
    [86, 84, 162], // 桔梗色 ききょういろ
    [103, 69, 152], // 青紫 あおむらさき
    [136, 72, 152], // 紫 むらさき
    [180, 76, 151], // 紅紫 べにむらさき
    [231, 96, 158], // 牡丹色 ぼたんいろ
];
/// 標籤色數。
pub const TAG_N: usize = TAG_RGB.len();

/// 第 `i` 個標籤色（按標籤 id 取模，穩定）。
pub fn tag_color(i: usize) -> Color32 {
    let c = TAG_RGB[i % TAG_N];
    Color32::from_rgb(c[0], c[1], c[2])
}

/// 全表 LAB 預算快取（一次算好，最近鄰比對復用）。
static TABLE_LAB: OnceLock<Vec<[f32; 3]>> = OnceLock::new();

/// 給定參考色（如封面主色），回傳全表中 CIEDE2000 色差最小的傳統色原色。
/// 只認板上既有色，不改色相／明度／飽和度；參考色取不到時回表內兜底藍。
pub fn nearest(src: Option<[u8; 3]>) -> Color32 {
    let c = nearest_rgb(src);
    Color32::from_rgb(c[0], c[1], c[2])
}

/// 同 `nearest`，回傳 sRGB 分量。
pub fn nearest_rgb(src: Option<[u8; 3]>) -> [u8; 3] {
    let Some(src) = src else { return [76, 100, 115] }; // 御召御納戸（板內兜底藍）
    let labs = TABLE_LAB.get_or_init(|| TABLE.iter().map(|w| rgb_to_lab(w.rgb)).collect());
    let lab = rgb_to_lab(src);
    let mut best = 0usize;
    let mut bd = f32::MAX;
    for (i, l) in labs.iter().enumerate() {
        let de = ciede2000(lab, *l);
        if de < bd { bd = de; best = i; }
    }
    TABLE[best].rgb
}

// ── 層級配色分配（會話級，每次啟動隨機）──────────────────────────────
// 配色規則鎖死：只取 TABLE 板上既有原色，不改色相／明度／飽和度／純度。
// ・頂層（無父）節點：從板上隨機挑一顆傳統色。
// ・子節點：繼承父色系——在與父色相鄰近的板色中挑一顆，與父不完全相同。
// ・同一層兄弟：色差拉開、不撞相近色。
// 結果在同一次啟動內快取穩定（不逐帧亂跳）；進程重啟後重新隨機。

static ALLOC: OnceLock<Mutex<HashMap<String, [u8; 3]>>> = OnceLock::new();
static ALLOC_SEED: OnceLock<u64> = OnceLock::new();

fn alloc_map() -> &'static Mutex<HashMap<String, [u8; 3]>> {
    ALLOC.get_or_init(|| Mutex::new(HashMap::new()))
}

fn session_seed() -> u64 {
    // 固定種子：同一路徑／關鍵字每次啟動拿到同一顆色，顏色不再每次重開就變一套。
    ALLOC_SEED.get_or_init(|| 0x2F6E_2B1C_9D3A_55A1)
        .to_owned()
}

fn fnv64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x1000_0000_01b3); }
    h
}

/// 簡易 xorshift 隨機數（會話內固定種子，按鍵加鹽）。
struct Rng(u64);
impl Rng {
    fn new(seed: u64, salt: u64) -> Self { Rng(seed.wrapping_add(salt) | 1) }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.0 = x; x
    }
    fn pick(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}

/// 給圖標字色用：單色 Lab、色相角、彩度、色相差（公開包裝）。
pub fn lab_of(rgb: [u8; 3]) -> [f32; 3] { rgb_to_lab(rgb) }
pub fn hue_of(lab: [f32; 3]) -> f32 { hue_deg(lab) }
pub fn chroma_of(lab: [f32; 3]) -> f32 { chroma(lab) }
pub fn hue_diff_pub(a: f32, b: f32) -> f32 { hue_diff(a, b) }

/// 給圖標字色挑選用：全表原色與其 Lab 值（唯讀）。
pub fn table_pub() -> &'static [Wairo] { &TABLE }
pub fn table_labs_pub() -> &'static Vec<[f32; 3]> { table_labs() }

fn table_labs() -> &'static Vec<[f32; 3]> {
    TABLE_LAB.get_or_init(|| TABLE.iter().map(|w| rgb_to_lab(w.rgb)).collect())
}

/// CIELAB 色相角（度，0–360）。
fn hue_deg(lab: [f32; 3]) -> f32 {
    lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0)
}

/// 兩色相角環形差值（度）。
fn hue_diff(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    d.min(360.0 - d)
}

fn cached(key: &str) -> Option<[u8; 3]> {
    alloc_map().lock().ok()?.get(key).copied()
}

fn store(key: &str, rgb: [u8; 3]) {
    if let Ok(mut m) = alloc_map().lock() { m.insert(key.to_string(), rgb); }
}

/// 色的彩度（CIELAB chroma）；低彩度色相角不具辨識力，色相約束時要排除。
fn chroma(lab: [f32; 3]) -> f32 {
    (lab[1] * lab[1] + lab[2] * lab[2]).sqrt()
}

/// 頂層節點分配：全表隨機；與同層兄弟既拉開色差、又拉開色相。
/// 使用者定案：根層級相鄰的檔案，色相必須有差異——先試 30°、退 20°，
/// 板色不足時才退回純色差約束，避免整批落空。
/// 全程式卡片統一淺色模式：資料夾、收藏夾、關鍵字都只取和色表淺色原色
/// （Lab L 76–94、仍保有可辨色相）；不改色值、不混色，近白／近黑／灰階不入池。
fn usable_light_tile(lab: [f32; 3]) -> bool {
    lab[0] >= 76.0 && lab[0] <= 94.0 && chroma(lab) >= 9.0
}

/// 通用磚（資料夾／收藏夾）候選池：中等明度（L 34–66）＋低彩度灰調（C 9–30），
/// 不進近白／近黑／高彩度亮色；關鍵字池另走 `usable_kw_tile`，不受此規則影響。
fn usable_tile(lab: [f32; 3]) -> bool {
    lab[0] >= 34.0 && lab[0] <= 66.0 && chroma(lab) >= 9.0 && chroma(lab) <= 30.0
}

/// 關鍵字候選池：與通用磚同為淺色規則，快取前綴隔開避免互相污染。
fn usable_kw_tile(lab: [f32; 3]) -> bool {
    usable_light_tile(lab)
}

/// 通用頂層分配：`prefix` 用來隔開關鍵字與一般磚的快取空間；
/// `usable` 只決定候選池，永遠只回 TABLE 原色。
fn alloc_top_impl(key: &str, siblings: &[[u8; 3]], usable: fn([f32; 3]) -> bool, prefix: &str) -> [u8; 3] {
    let ckey = format!("{prefix}{key}");
    if let Some(c) = cached(&ckey) { return c; }
    let labs = table_labs();
    let mut rng = Rng::new(session_seed(), fnv64(&ckey));
    let sib_labs: Vec<[f32; 3]> = siblings.iter().map(|s| rgb_to_lab(*s)).collect();
    let sib_hues: Vec<f32> = sib_labs.iter().map(|l| hue_deg(*l)).collect();
    let sib_chroma: Vec<f32> = sib_labs.iter().map(|l| chroma(*l)).collect();
    let mut chosen: Option<[u8; 3]> = None;
    // (色差下限, 色相角下限)：緊→鬆四檔兜底。
    for (min_de, min_hue) in [(18.0_f32, 30.0_f32), (18.0, 20.0), (18.0, 0.0), (8.0, 0.0)] {
        let mut order: Vec<usize> = (0..TABLE.len()).collect();
        for i in (1..order.len()).rev() { let j = rng.pick(i + 1); order.swap(i, j); }
        for &idx in &order {
            let rgb = TABLE[idx].rgb;
            let lab = labs[idx];
            if !usable(lab) { continue; }
            let mut ok = true;
            for (si, &_s) in siblings.iter().enumerate() {
                if ciede2000(lab, sib_labs[si]) < min_de { ok = false; break; }
                // 兩色都有彩度時才要求色相分開；灰調色不比色相。
                if min_hue > 0.0
                    && chroma(lab) >= 12.0 && sib_chroma[si] >= 12.0
                    && hue_diff(hue_deg(lab), sib_hues[si]) < min_hue { ok = false; break; }
            }
            if ok { chosen = Some(rgb); break; }
        }
        if chosen.is_some() { break; }
    }
    // 兜底也只在可用色裡挑，免得漏出近白／近黑／灰調。
    let rgb = chosen.unwrap_or_else(|| {
        let avail: Vec<usize> = (0..TABLE.len()).filter(|&i| usable(labs[i])).collect();
        TABLE[avail[rng.pick(avail.len())]].rgb
    });
    store(&ckey, rgb);
    rgb
}

/// 通用子節點分配：繼承父色系（同色相鄰近、明度相近），與父不同色，與同層兄弟拉開。
fn alloc_child_impl(key: &str, parent: [u8; 3], siblings: &[[u8; 3]], usable: fn([f32; 3]) -> bool, prefix: &str) -> [u8; 3] {
    let ckey = format!("{prefix}{key}");
    if let Some(c) = cached(&ckey) { return c; }
    let labs = table_labs();
    let plab = rgb_to_lab(parent);
    let phue = hue_deg(plab);
    // 先篩父鄰近色系候選：色相角近、明度近；排除與父完全相同。
    let mut cand: Vec<(usize, [f32; 3], [u8; 3])> = Vec::new();
    for (i, w) in TABLE.iter().enumerate() {
        if w.rgb == parent { continue; }
        let lab = labs[i];
        if !usable(lab) { continue; }
        if hue_diff(hue_deg(lab), phue) <= 34.0 && (lab[0] - plab[0]).abs() <= 20.0 {
            cand.push((i, lab, w.rgb));
        }
    }
    // 候選不足（父色偏冷門）→ 放寬色相角與明度。
    if cand.is_empty() {
        for (i, w) in TABLE.iter().enumerate() {
            if w.rgb == parent { continue; }
            let lab = labs[i];
            if !usable(lab) { continue; }
            if hue_diff(hue_deg(lab), phue) <= 55.0 { cand.push((i, lab, w.rgb)); }
        }
    }
    let mut rng = Rng::new(session_seed(), fnv64(&ckey));
    let mut chosen: Option<[u8; 3]> = None;
    if !cand.is_empty() {
        // 同層兄弟先要求色相角分開（≥24°）且亮度接近，不行再逐級退讓。
        for (min_hue, min_de, max_dl) in [
            (24.0_f32, 10.0_f32, 16.0_f32),
            (16.0, 8.0, 22.0),
            (8.0, 6.0, 30.0),
            (0.0, 4.0, f32::MAX),
        ] {
            let mut order: Vec<usize> = (0..cand.len()).collect();
            for i in (1..order.len()).rev() { let j = rng.pick(i + 1); order.swap(i, j); }
            for &oi in &order {
                let (_, lab, rgb) = cand[oi];
                let h = hue_deg(lab);
                let mut ok = true;
                for &s in siblings {
                    let sl = rgb_to_lab(s);
                    if ciede2000(lab, sl) < min_de { ok = false; break; }
                    if (lab[0] - sl[0]).abs() > max_dl { ok = false; break; }
                    if min_hue > 0.0 && chroma(lab) >= 12.0 && chroma(sl) >= 12.0
                        && hue_diff(h, hue_deg(sl)) < min_hue { ok = false; break; }
                }
                if ok { chosen = Some(rgb); break; }
            }
            if chosen.is_some() { break; }
        }
    }
    let rgb = chosen.unwrap_or_else(|| {
        cand.get(rng.pick(cand.len())).map(|(_, _, c)| *c)
            // 極端兜底：仍在候選池內挑，關鍵字不會漏出深色／近白。
            .unwrap_or_else(|| {
                let avail: Vec<usize> = (0..TABLE.len()).filter(|&i| usable(labs[i])).collect();
                TABLE[avail[rng.pick(avail.len())]].rgb
            })
    });
    store(&ckey, rgb);
    rgb
}

pub fn alloc_top(key: &str, siblings: &[[u8; 3]]) -> [u8; 3] {
    alloc_top_impl(key, siblings, usable_tile, "")
}

pub fn alloc_child(key: &str, parent: [u8; 3], siblings: &[[u8; 3]]) -> [u8; 3] {
    alloc_child_impl(key, parent, siblings, usable_tile, "")
}

/// 關鍵字頂層：只取淺色原色，與同帶兄弟仍拉開色差／色相。
pub fn alloc_kw_top(key: &str, siblings: &[[u8; 3]]) -> [u8; 3] {
    alloc_top_impl(key, siblings, usable_kw_tile, "kwlight:")
}

/// 關鍵字子層：父色系內挑淺色原色，延續層級配色但全帶都是淺色。
pub fn alloc_kw_child(key: &str, parent: [u8; 3], siblings: &[[u8; 3]]) -> [u8; 3] {
    alloc_child_impl(key, parent, siblings, usable_kw_tile, "kwlight:")
}

/// 讀取關鍵字淺色快取（給父層路径用；未分配回 None）。
pub fn assigned_kw(key: &str) -> Option<[u8; 3]> {
    cached(&format!("kwlight:{key}"))
}

/// 關鍵字統一入口：`parent=None` 走淺色頂層；`Some(p)` 走淺色子層。
pub fn alloc_kw_color(key: &str, parent: Option<[u8; 3]>, siblings: &[[u8; 3]]) -> [u8; 3] {
    match parent { Some(p) => alloc_kw_child(key, p, siblings), None => alloc_kw_top(key, siblings) }
}

/// 同色相鄰近色階（給雙色調圖標用）：在板上找一顆色相相同、明度差 10–30 的原色。
/// 只回板上既有原色，不改任何色板參數；找不到就回原色，絕不動用混色。
static SHADE_CACHE: OnceLock<Mutex<HashMap<[u8; 3], [u8; 3]>>> = OnceLock::new();

pub fn deeper_shade(rgb: [u8; 3]) -> [u8; 3] {
    let cache = SHADE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(m) = cache.lock() { if let Some(c) = m.get(&rgb) { return *c; } }
    let lab = rgb_to_lab(rgb);
    let hue = hue_deg(lab);
    let mut best = rgb;
    let mut best_score = f32::MAX;
    for (i, w) in TABLE.iter().enumerate() {
        if w.rgb == rgb { continue; }
        let l = table_labs()[i];
        let dl = l[0] - lab[0];
        // 要更深（dl < 0）；明度差落在 10–30 之間最穩，超出就加大罰分。
        if dl > -8.0 { continue; }
        let hd = hue_diff(hue_deg(l), hue);
        if hd > 26.0 { continue; }
        let score = (hd * 1.5).abs() + (-dl - 18.0).abs();
        if score < best_score { best_score = score; best = w.rgb; }
    }
    if let Ok(mut m) = cache.lock() { m.insert(rgb, best); }
    best
}

/// 同色相更深的一顆原色，但明度不得低於 `min_l`（避免底部山巒掉到近黑）。
/// 候選在地板以上選最深的一顆；找不到合格候選就回傳輸入色本身。候選只取板上原色。
pub fn deeper_shade_floor(rgb: [u8; 3], min_l: f32) -> [u8; 3] {
    let lab = rgb_to_lab(rgb);
    let hue = hue_deg(lab);
    let mut best = rgb;
    let mut best_score = f32::MIN;
    for (i, w) in TABLE.iter().enumerate() {
        if w.rgb == rgb { continue; }
        let l = table_labs()[i];
        if l[0] < min_l { continue; }
        let dl = l[0] - lab[0];
        if dl > -4.0 { continue; }
        let hd = hue_diff(hue_deg(l), hue);
        if hd > 26.0 { continue; }
        // 先求最深（-dl 最大），色相差次之；不再要求明度差落在 10–30。
        let score = hd * 1.5 - dl;
        if score > best_score { best_score = score; best = w.rgb; }
    }
    best
}

/// 山巒卡層級配色：
/// 天空與四層山各自取「跟主卡同色相鄰近」的板內原色；低彩度灰調，
/// 近白與近黑不入池；各層互不撞色。
/// 回傳 (天空, [m1..m4])，m1 為主卡基色，其餘由淺到深。
pub fn scene_palette(base: [u8; 3]) -> ([u8; 3], [[u8; 3]; 4]) {
    let labs = table_labs();
    let bl = rgb_to_lab(base);
    let bh = hue_deg(bl);
    // 低飽和灰調：彩度下限 9；天空 ≤30、山巒 ≤24（對齊收藏磚 TINT 灰調），高彩度亮色不入池。
    let sky_ok = |l: [f32; 3]| chroma(l) >= 9.0 && chroma(l) <= 30.0;
    let ridge_ok = |l: [f32; 3]| chroma(l) >= 9.0 && chroma(l) <= 24.0;
    // 天空候選：中等偏亮（L 55–72），不碰近白；山巒候選：中等明度（L 34–66），不碰近黑。
    let mut sky_c: Vec<(f32, f32, [u8; 3])> = Vec::new();
    let mut ridge_c: Vec<(f32, f32, [u8; 3])> = Vec::new();
    for (i, w) in TABLE.iter().enumerate() {
        if w.rgb == base { continue; }
        let l = labs[i];
        let hd = hue_diff(hue_deg(l), bh);
        if sky_ok(l) && hd <= 30.0 && l[0] >= 55.0 && l[0] <= 72.0 { sky_c.push((hd, l[0], w.rgb)); }
        if ridge_ok(l) && hd <= 24.0 && l[0] >= 34.0 && l[0] <= 66.0 { ridge_c.push((hd, l[0], w.rgb)); }
    }
    // 天空：先同色相最近，其次明度偏高。
    sky_c.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(b.1.partial_cmp(&a.1).unwrap()));
    let sky = sky_c.first().map(|(_, _, c)| *c).unwrap_or(base);
    // 山巒：剔除天空，明度由淺到深（遠山淺、近山深），均勻挑四顆。
    let mut ridge: Vec<(f32, [u8; 3])> = ridge_c.iter().copied()
        .filter(|(_, _, c)| *c != sky)
        .map(|(_, l, c)| (l, c))
        .collect();
    ridge.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let mut r: Vec<[u8; 3]> = if ridge.len() <= 3 {
        ridge.iter().map(|(_, c)| *c).collect()
    } else {
        (0..3).map(|k| ridge[(k * (ridge.len() - 1)) / 2].1).collect()
    };
    // 候選不足時，用同色相深／淺鄰近板色補齊，不重複塞基色、不撞天空。
    while r.len() < 3 {
        let alt = if r.len() % 2 == 0 { deeper_shade_floor(base, 32.0) } else { lighter_shade(base) };
        if alt == base || alt == sky || r.contains(&alt) { break; }
        r.push(alt);
    }
    while r.len() < 3 { r.push(base); }
    (sky, [base, r[0], r[1], r[2]])
}

/// 山巒卡天空用的米白原色：和色表「生成り色」。只取表內原色，不改色值。
pub const WASHI_RGB: [u8; 3] = [251, 250, 245];

/// 同色相「更淺」的一顆原色（給山巒卡天空用）；只回板上既有原色，不改色值。
/// 與 `deeper_shade` 對稱：找色相差 ≤26°、明度比底色高 8 以上的最合適一顆。
static LIGHT_CACHE: OnceLock<Mutex<HashMap<[u8; 3], [u8; 3]>>> = OnceLock::new();

pub fn lighter_shade(rgb: [u8; 3]) -> [u8; 3] {
    let cache = LIGHT_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(m) = cache.lock() { if let Some(c) = m.get(&rgb) { return *c; } }
    let lab = rgb_to_lab(rgb);
    let hue = hue_deg(lab);
    // 分級放寬：先要求同色相且明顯更亮，再逐級放寬色相／亮度差，
    // 避免偏亮的基色（如白藤色）因為找不到同色相候選而回原色、天空與山同色。
    let mut chosen: Option<[u8; 3]> = None;
    for (max_hue, min_dl) in [(26.0_f32, 8.0_f32), (40.0, 5.0), (70.0, 3.0), (180.0, 2.0)] {
        let mut best = rgb;
        let mut best_score = f32::MAX;
        for (i, w) in TABLE.iter().enumerate() {
            if w.rgb == rgb { continue; }
            let l = table_labs()[i];
            let dl = l[0] - lab[0];
            if dl < min_dl { continue; }
            let hd = hue_diff(hue_deg(l), hue);
            if hd > max_hue { continue; }
            let score = (hd * 1.5).abs() + (dl - 18.0).abs();
            if score < best_score { best_score = score; best = w.rgb; }
        }
        if best != rgb { chosen = Some(best); break; }
    }
    let best = chosen.unwrap_or(rgb);
    if let Ok(mut m) = cache.lock() { m.insert(rgb, best); }
    best
}

/// sRGB 相對亮度（WCAG），給字色對比挑選用；只讀不改色。
fn relative_luminance(rgb: [u8; 3]) -> f32 {
    fn lin(c: u8) -> f32 {
        let x = c as f32 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// 關鍵字磚字色：只從和色表挑深色（Lab L 18–45、非純黑／純白），
/// 依底色取對比最高的一顆。底色已被限制為淺色，因此字永遠是深和色。
pub fn kw_ink(bg: [u8; 3]) -> Color32 {
    let labs = table_labs();
    let bg_lum = relative_luminance(bg);
    let mut best: Option<([u8; 3], f32)> = None;
    for (i, w) in TABLE.iter().enumerate() {
        let lab = labs[i];
        if lab[0] < 18.0 || lab[0] > 45.0 { continue; }
        if chroma(lab) < 10.0 { continue; }
        let lum = relative_luminance(w.rgb);
        if lum >= bg_lum { continue; }
        let contrast = (bg_lum + 0.05) / (lum + 0.05);
        match best {
            Some((_, bc)) if bc >= contrast => {}
            _ => best = Some((w.rgb, contrast)),
        }
    }
    let rgb = best.map(|(c, _)| c).unwrap_or([43, 75, 111]); // 極端兜底：和色表「藍」，非黑白
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// 讀取某鍵已在本會話分配過的板色；尚未分配回 `None`。
pub fn assigned(key: &str) -> Option<[u8; 3]> {
    cached(key)
}

/// 統一入口：`parent` 為 `None`＝頂層隨機；`Some(p)`＝子節點繼承父色系。
pub fn alloc_color(key: &str, parent: Option<[u8; 3]>, siblings: &[[u8; 3]]) -> [u8; 3] {
    match parent { Some(p) => alloc_child(key, p, siblings), None => alloc_top(key, siblings) }
}

/// 同 `alloc_color`，回 `Color32`。
pub fn alloc_color32(key: &str, parent: Option<[u8; 3]>, siblings: &[[u8; 3]]) -> Color32 {
    let c = alloc_color(key, parent, siblings);
    Color32::from_rgb(c[0], c[1], c[2])
}

/// 雙視窗專用：同一 key 穩定取一顆和色表原色。
/// `warm=true` 只從暖色相（紅／橙／黄）挑，`false` 只從冷色相（青／藍／紫）挑。
/// 不混色、不改明度；session_seed 固定，重開不改色，同一欄每次同一顆。
///
/// 2026-12-04 作者定案「激活後過於鮮豔，換成日本傳統色」：
/// 激活欄直接用這顆底色，所以只能從和色表的**低彩度傳統色**（鼠色／茶色／淡色系）
/// 挑，不能再取高彩原色（真紅／鮮藍）。彩度上限 30、明度收在 42–78，
/// 取出來仍是 465 和色表原色，不自己調 RGB；色相依舊只跟欄不跟激活。
pub fn pane_pair_color(key: &str, warm: bool) -> [u8; 3] {
    let labs = table_labs();
    let mut pool: Vec<[u8; 3]> = Vec::new();
    for (i, w) in TABLE.iter().enumerate() {
        let lab = labs[i];
        let hue = hue_deg(lab);
        let l = lab[0];
        let c = chroma(lab);
        if l < 42.0 || l > 80.0 || c < 8.0 || c > 30.0 { continue; }
        let ok = if warm { hue <= 100.0 || hue >= 345.0 } else { (165.0..285.0).contains(&hue) };
        if ok { pool.push(w.rgb); }
    }
    if pool.is_empty() {
        // 備援也用和色表低彩原色（白橡／藍鼠），不再是高彩真紅／鮮藍。
        return if warm { [203, 185, 148] } else { [108, 132, 141] };
    }
    let h = fnv64(key) ^ session_seed();
    pool[(h % pool.len() as u64) as usize]
}

/// 瀏覽標籤專用（2026-12-03 效果圖定案）：冷暖只看「標籤所在欄」——
/// 左欄固定暖棕、右欄固定藍，**色相不跟激活狀態切換**（舊口徑「激活暖／未激活冷」已作廢）。
/// 激活只決定飽和度（由呼叫方的 doc_tab_pair 處理），換欄才換色系、切激活不換色。
/// 同一欄內各標籤在**該欄色系裡各自穩定隨機取色**，不圈定單一基準色、不要求彼此接近；
/// 底偏淺給 `kw_ink` 深和色字墊底，全部取自 465 和色表原色、不自己調 RGB。
/// key 含欄號＋標籤名（不含 active）：激活狀態一變只是飽和↔淡對調，不換色系、不重抽色。
pub fn pane_tab_color(key: &str, warm: bool, siblings: &[[u8; 3]]) -> [u8; 3] {
    if let Some(c) = cached(key) { return c; }
    let labs = table_labs();
    let in_family = |hue: f32| if warm { hue <= 100.0 || hue >= 345.0 } else { (165.0..285.0).contains(&hue) };
    let mut pool: Vec<([u8; 3], [f32; 3])> = Vec::new();
    // 淺底候選：kw_ink 只挑深和色，底色要夠淺字才讀得清。
    for (i, w) in TABLE.iter().enumerate() {
        let lab = labs[i];
        if lab[0] < 62.0 || lab[0] > 90.0 || chroma(lab) < 8.0 { continue; }
        if in_family(hue_deg(lab)) { pool.push((w.rgb, lab)); }
    }
    // 池太小再放寬彩度與明度，仍只收和色表內同色系色。
    if pool.len() < 4 {
        pool.clear();
        for (i, w) in TABLE.iter().enumerate() {
            let lab = labs[i];
            if lab[0] < 58.0 || lab[0] > 92.0 { continue; }
            if in_family(hue_deg(lab)) { pool.push((w.rgb, lab)); }
        }
    }
    // 兜底也只從和色表取，不裸寫 RGB。
    let fallback = TABLE.iter()
        .find(|w| w.kanji == if warm { "紅緋" } else { "藍" })
        .map(|w| w.rgb).unwrap_or(TABLE[0].rgb);
    if pool.is_empty() { store(key, fallback); return fallback; }

    let mut rng = Rng::new(session_seed(), fnv64(key));
    let mut order: Vec<usize> = (0..pool.len()).collect();
    for i in (1..order.len()).rev() { let j = rng.pick(i + 1); order.swap(i, j); }
    let mut chosen: Option<[u8; 3]> = None;
    // 同窗口標籤只避開「完全同一顆」，不要求色相接近——各取各的隨機色。
    for min_de in [12.0_f32, 8.0, 4.0, 0.0] {
        for &oi in &order {
            let (rgb, lab) = pool[oi];
            if siblings.iter().all(|s| ciede2000(lab, rgb_to_lab(*s)) >= min_de) {
                chosen = Some(rgb);
                break;
            }
        }
        if chosen.is_some() { break; }
    }
    let rgb = chosen.unwrap_or_else(|| pool[order[0]].0);
    store(key, rgb);
    rgb
}

/// 多欄瀏覽器斑馬線專用：從和色表挑「中性色」——低彩度、高明度、分量接近的灰階系
/// （鼠／灰／白系），不帶明顯色相。按 key 穩定取色，同一 session 固定不跳。
/// 只拿來鋪淡底，字色仍由 UI 原本的 text/accent 決定，不影響檔名辨識。
pub fn neutral_browse_color(key: &str) -> [u8; 3] {
    let labs = table_labs();
    let mut pool: Vec<[u8; 3]> = Vec::new();
    for (i, w) in TABLE.iter().enumerate() {
        let lab = labs[i];
        let l = lab[0];
        let c = chroma(lab);
        let rgb = w.rgb;
        let max = rgb[0].max(rgb[1]).max(rgb[2]) as i32;
        let min = rgb[0].min(rgb[1]).min(rgb[2]) as i32;
        if (70.0..=92.0).contains(&l) && c <= 12.0 && min >= 175 && max - min <= 28 {
            pool.push(rgb);
        }
    }
    if pool.is_empty() {
        // 放寬一階，仍只收和色表內的中性灰系，不用表外裸 RGB。
        for (i, w) in TABLE.iter().enumerate() {
            let lab = labs[i];
            let max = w.rgb[0].max(w.rgb[1]).max(w.rgb[2]) as i32;
            let min = w.rgb[0].min(w.rgb[1]).min(w.rgb[2]) as i32;
            if (60.0..=94.0).contains(&lab[0]) && chroma(lab) <= 18.0 && max - min <= 38 {
                pool.push(w.rgb);
            }
        }
    }
    let fallback = TABLE.iter().find(|w| w.kanji == "白鼠").map(|w| w.rgb).unwrap_or(TABLE[0].rgb);
    pool.get((fnv64(key) ^ session_seed()) as usize % pool.len().max(1))
        .copied()
        .unwrap_or(fallback)
}

// ── 和色強調（僅備用）──────────────────────────────────────────────────
pub const ACCENT_NAME: &str = "紅緋";
pub const ACCENT_RGB: [u8; 3] = [232, 57, 41];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_len_matches() {
        assert_eq!(TABLE.len(), N);
        assert_eq!(N, 465);
    }

    #[test]
    fn neutral_browse_color_stays_neutral() {
        for key in ["pb_path_zebra", "pb_kw_zebra"] {
            let rgb = neutral_browse_color(key);
            let max = rgb[0].max(rgb[1]).max(rgb[2]) as i32;
            let min = rgb[0].min(rgb[1]).min(rgb[2]) as i32;
            assert!(max - min <= 38, "zebra color must be neutral: {:?}", rgb);
            assert!(min >= 140, "zebra color must stay light: {:?}", rgb);
        }
    }

    #[test]
    fn pane_pair_color_uses_soft_traditional_palette() {
        // 激活欄直接用這顆底色：必須低彩度日本傳統色，不能有高彩真紅／鮮藍。
        for key in ["doc_pane_0", "doc_pane_1", "doc_pane_other"] {
            let warm = key == "doc_pane_0";
            let rgb = pane_pair_color(key, warm);
            let lab = rgb_to_lab(rgb);
            assert!(TABLE.iter().any(|w| w.rgb == rgb), "pair color not from 和色表: {:?}", rgb);
            assert!(chroma(lab) <= 30.0, "pair color too vivid: {:?} chroma={}", rgb, chroma(lab));
            assert!(lab[0] >= 42.0, "pair color too dark: {:?}", rgb);
            let h = hue_deg(lab);
            if warm { assert!(h <= 100.0 || h >= 345.0); }
            else { assert!((165.0..285.0).contains(&h)); }
        }
    }

    #[test]
    fn pane_tab_color_splits_warm_cold_from_table() {
        let in_table = |rgb: [u8; 3]| TABLE.iter().any(|w| w.rgb == rgb);
        let warm_hue = |rgb: [u8; 3]| { let h = hue_deg(rgb_to_lab(rgb)); h <= 100.0 || h >= 345.0 };
        let cold_hue = |rgb: [u8; 3]| { let h = hue_deg(rgb_to_lab(rgb)); (165.0..285.0).contains(&h) };
        let mut sib: Vec<[u8; 3]> = Vec::new();
        // 激活欄：整族暖色、全來自和色表、底色夠淺給深字。
        for i in 0..6 {
            let c = pane_tab_color(&format!("tab:w:{}", i), true, &sib);
            assert!(in_table(c), "tab warm not from table: {:?}", c);
            assert!(warm_hue(c), "tab warm hue out of family: {:?}", c);
            assert!(lab_of(c)[0] >= 58.0, "tab warm too dark for ink: {:?}", c);
            sib.push(c);
        }
        let mut sib: Vec<[u8; 3]> = Vec::new();
        // 未激活欄：整族冷（藍）色、全來自和色表。
        for i in 0..6 {
            let c = pane_tab_color(&format!("tab:c:{}", i), false, &sib);
            assert!(in_table(c), "tab cold not from table: {:?}", c);
            assert!(cold_hue(c), "tab cold hue out of family: {:?}", c);
            assert!(lab_of(c)[0] >= 58.0, "tab cold too dark for ink: {:?}", c);
            sib.push(c);
        }
    }

    #[test]
    fn scene_palette_is_primary_and_midtone() {
        let is_table = |rgb: [u8; 3]| TABLE.iter().any(|w| w.rgb == rgb);
        for base in TILE_TINT_RGB.iter().copied() {
            let (sky, m) = scene_palette(base);
            assert!(is_table(sky));
            assert_eq!(m[0], base);
            for c in m.iter() { assert!(is_table(*c)); }
            // 不進近白／近黑。
            for c in [sky].iter().chain(m.iter()) {
                let l = lab_of(*c)[0];
                assert!(l >= 28.0 && l <= 80.0, "L={:.1} {:?}", l, c);
            }
            // 天空與各山層互不撞色。
            let mut seen = vec![sky];
            for c in m.iter() {
                assert!(!seen.contains(c), "撞色 {:?}", c);
                seen.push(*c);
            }
        }
    }

    #[test]
    fn table_has_no_blank_names() {
        for w in TABLE.iter() {
            assert!(!w.kanji.is_empty());
            assert!(!w.kana.is_empty());
        }
    }

    #[test]
    fn find_by_kanji_and_kana() {
        assert_eq!(find("桜色").unwrap().1.rgb, [254, 244, 244]);
        assert_eq!(find("さくらいろ").unwrap().1.kanji, "桜色");
        assert!(find("").is_none());
        assert!(find("不存在的顏色").is_none());
    }

    #[test]
    fn tile_and_tag_wrap() {
        assert_eq!(tile_tint(0), tile_tint(6));
        assert_eq!(tag_color(0), tag_color(12));
        for c in TILE_TINT_RGB.iter() {
            let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
            let mx = r.max(g).max(b);
            let mn = r.min(g).min(b);
            assert!(mx > 0.0 && (mx - mn) / mx < 0.40);
        }
    }

    /// 山巒卡／關鍵字色階：深階必須更暗、淺階必須更亮，且兩者都必須是和色表原色。
    #[test]
    fn scene_shades_are_table_primaries() {
        let is_table = |rgb: [u8; 3]| TABLE.iter().any(|w| w.rgb == rgb);
        for base in [[183, 40, 46], [128, 171, 169], [92, 146, 145], [219, 208, 230]] {
            let d1 = deeper_shade(base);
            let d2 = deeper_shade(d1);
            let l1 = lighter_shade(base);
            assert!(is_table(d1), "深階必須來自和色表: {:?}", d1);
            assert!(is_table(d2), "深階二必須來自和色表: {:?}", d2);
            assert!(is_table(l1), "淺階必須來自和色表: {:?}", l1);
            assert!(rgb_to_lab(d1)[0] < rgb_to_lab(base)[0], "深階要比基色暗");
            assert!(rgb_to_lab(d2)[0] < rgb_to_lab(d1)[0], "第二深階要比第一深階暗");
            assert!(rgb_to_lab(l1)[0] > rgb_to_lab(base)[0], "淺階要比基色亮");
        }
    }

    /// 米白圓日必須是和色表原色「生成り色」。
    #[test]
    fn washi_sun_is_table_primary() {
        assert!(TABLE.iter().any(|w| w.rgb == WASHI_RGB));
        assert_eq!(WASHI_RGB, [251, 250, 245]);
    }

    /// 資料夾／收藏夾通用分配器也必須走同一套淺色原色。
    #[test]
    fn generic_palette_is_light_and_primary() {
        let labs = table_labs();
        let pool: Vec<[u8; 3]> = TABLE.iter().enumerate()
            .filter(|(i, _)| usable_tile(labs[*i]))
            .map(|(_, w)| w.rgb).collect();
        assert!(pool.len() >= 60, "淺色和色候選不足: {}", pool.len());
        for key in ["dir:D:\\photos", "col:12", "col:34"] {
            let rgb = alloc_top(key, &[]);
            assert!(pool.contains(&rgb), "通用底色必須是灰調和色原色: {:?}", rgb);
            assert!(usable_tile(rgb_to_lab(rgb)));
        }
        let parent = alloc_top("col:100", &[]);
        let child = alloc_child("col:101", parent, &[]);
        assert!(pool.contains(&child), "通用子層也必須是淺色原色: {:?}", child);
        assert_ne!(child, parent, "父子不能同色");
    }

    /// 關鍵字候選池必須足夠大，且分配結果永遠落在淺色原色上。
    #[test]
    fn kw_palette_is_light_and_primary() {
        let labs = table_labs();
        let pool: Vec<[u8; 3]> = TABLE.iter().enumerate()
            .filter(|(i, _)| usable_kw_tile(labs[*i]))
            .map(|(_, w)| w.rgb).collect();
        assert!(pool.len() >= 60, "淺色和色候選不足: {}", pool.len());
        for key in ["秋分", "晨曦", "薄霧", "海岸", "極光"] {
            let rgb = alloc_kw_top(key, &[]);
            assert!(pool.contains(&rgb), "關鍵字底色必須是淺色和色原色: {:?}", rgb);
            assert!(usable_kw_tile(rgb_to_lab(rgb)));
        }
        let parent = alloc_kw_top("tag:親", &[]);
        let child = alloc_kw_child("tag:子", parent, &[]);
        assert!(pool.contains(&child), "關鍵字子層也必須是淺色原色: {:?}", child);
        assert_ne!(child, parent, "父子不能同色");
    }

    /// 關鍵字字色必須是深和色，且不是純黑／純白。
    #[test]
    fn kw_ink_is_dark_non_black_white() {
        for bg in [[254, 244, 244], [245, 177, 170], [242, 242, 176], [230, 205, 227]] {
            let ink = kw_ink(bg);
            assert_ne!(ink, Color32::BLACK);
            assert_ne!(ink, Color32::WHITE);
            let rgb = [ink.r(), ink.g(), ink.b()];
            assert!(TABLE.iter().any(|w| w.rgb == rgb), "字色必須是和色表原色: {:?}", rgb);
            let lab = rgb_to_lab(rgb);
            assert!(lab[0] >= 18.0 && lab[0] <= 45.0, "字色必須是深色: {:?}", rgb);
            assert!(relative_luminance(rgb) < relative_luminance(bg), "字色對比底色要更深");
        }
    }
}


/// 面板頂部彩條：單一隨機日本傳統色（每次啟動挑一顆），上面跑一道白色高光帶做動畫。
static BAR_TINT: std::sync::OnceLock<[u8; 3]> = std::sync::OnceLock::new();
pub fn wairo_bar(pa: &egui::Painter, r: egui::Rect, t: f64, h: f32) {
    if r.width() <= 2.0 || h <= 0.0 { return; }
    let rgb = *BAR_TINT.get_or_init(|| {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        TAG_RGB[seed % TAG_RGB.len()]
    });
    let bar = egui::Rect::from_min_size(egui::Pos2::new(r.min.x, r.min.y), egui::Vec2::new(r.width(), h));
    let clip = bar.intersect(pa.clip_rect());
    if !clip.is_positive() { return; }
    let p2 = pa.with_clip_rect(clip);
    p2.rect_filled(bar, egui::Rounding::ZERO, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    let w = 56.0_f32;
    let span = bar.width() + w;
    let x = bar.min.x - w + (t as f32 * 90.0) % span;
    let shine = egui::Rect::from_min_max(
        egui::Pos2::new(x.max(bar.min.x), bar.min.y),
        egui::Pos2::new((x + w).min(bar.max.x), bar.max.y));
    if shine.is_positive() { p2.rect_filled(shine, egui::Rounding::ZERO, Color32::from_white_alpha(72)); }
}
