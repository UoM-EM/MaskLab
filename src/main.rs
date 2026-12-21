// No console window behind the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod ebeam;
mod formats;
mod geometry;
mod model;
mod settings;

// Short paths used throughout the code (crate::gds, crate::geom, …)
pub use ebeam::{drc, font, generators, raith, trace};
pub use formats::{cif, dxf, gds, oasis, svg};
pub use geometry::{boolean, geom};

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("MaskLab")
            .with_drag_and_drop(true)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native("MaskLab", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

fn app_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icons/icon_256.png")).map(|i| i.to_rgba8());
    match img {
        Ok(i) => egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() },
        Err(_) => egui::IconData::default(),
    }
}
