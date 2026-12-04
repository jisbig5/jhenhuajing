#![cfg_attr(windows, windows_subsystem = "windows")]

/// 文件模式獨立入口：進程、設定、收藏、落點表都與其他模式完全隔離。
fn main() -> eframe::Result<()> {
    jhenhuajing::run_app(jhenhuajing::EntryMode::Doc)
}
