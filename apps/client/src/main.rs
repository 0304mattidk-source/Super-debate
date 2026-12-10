#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod storage;
mod theme;
mod update;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let icon_image = image::load_from_memory(include_bytes!("../../../assets/super-debate.png"))
        .expect("embedded app icon is valid")
        .to_rgba8();
    let (icon_width, icon_height) = icon_image.dimensions();
    let icon = egui::IconData {
        rgba: icon_image.into_raw(),
        width: icon_width,
        height: icon_height,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Super Debate")
            .with_icon(icon)
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([860.0, 580.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Super Debate",
        options,
        Box::new(|creation_context| Ok(Box::new(app::SuperDebateApp::new(creation_context)))),
    )
}
