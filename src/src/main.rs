#![cfg_attr(windows, windows_subsystem = "windows")]

/// 圖片主程式入口：單一 bin，只啟動圖片模式（文件模式已拆成獨立 exe）。
fn main() -> eframe::Result<()> {
    jhenhuajing::run_app(jhenhuajing::EntryMode::Image)
}
