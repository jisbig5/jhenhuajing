use eframe::egui;
use typeswap::app::App;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([980.0, 660.0])
            .with_title("TypeSwap — 自定義替換")
            .with_icon(typeswap::assets::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "TypeSwap",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)) as Box<dyn eframe::App>)),
    )
}
