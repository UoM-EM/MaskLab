mod app;
mod cif;
mod font;
mod gds;
mod geom;
mod model;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("MaskLab")
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("MaskLab", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
