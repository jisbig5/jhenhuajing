//! 图像资源：程序图标与「开始」圆钮贴图。
//!
//! 两张图都以裸 RGBA 字节嵌进可执行文件（不引 png 解码依赖），
//! 运行期只做一次像素拷贝，尺寸固定，避免高 DPI 下重新缩放。

use eframe::egui::{ColorImage, IconData};

/// 圆钮贴图边长（像素）
const START_BTN_SIDE: usize = 128;
/// 窗口图标边长（像素）
pub const ICON_SIDE: usize = 256;

const START_BTN_RAW: &[u8] = include_bytes!("../assets/start_btn.rgba");
const ICON_RAW: &[u8] = include_bytes!("../assets/app_icon.rgba");

/// 「开始」前面的圆钮：樱花圆章，圆外已抠成透明
pub fn start_button_image() -> ColorImage {
    debug_assert_eq!(START_BTN_RAW.len(), START_BTN_SIDE * START_BTN_SIDE * 4);
    ColorImage::from_rgba_unmultiplied([START_BTN_SIDE, START_BTN_SIDE], START_BTN_RAW)
}

/// 窗口/任务栏图标：圆角紫底白樱
pub fn app_icon() -> IconData {
    debug_assert_eq!(ICON_RAW.len(), ICON_SIDE * ICON_SIDE * 4);
    IconData {
        rgba: ICON_RAW.to_vec(),
        width: ICON_SIDE as u32,
        height: ICON_SIDE as u32,
    }
}
