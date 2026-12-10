#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod storage;
mod theme;
mod update;
mod widgets;

use eframe::egui;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn main() -> eframe::Result<()> {
    let log_path = startup_log_path();
    install_panic_hook(log_path.clone());
    write_startup_log(&log_path, "Super Debate starter.");

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    write_startup_log(&log_path, "Logger initialiseret. Indlæser app-ikon.");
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

    write_startup_log(&log_path, "Starter vinduet via eframe.");
    let result = eframe::run_native(
        "Super Debate",
        options,
        Box::new(|creation_context| Ok(Box::new(app::SuperDebateApp::new(creation_context)))),
    );

    match &result {
        Ok(()) => write_startup_log(&log_path, "Appen blev lukket normalt."),
        Err(error) => {
            let message = format!(
                "Super Debate kunne ikke starte:\n{error}\n\nLogfil: {}",
                log_path.display()
            );
            write_startup_log(&log_path, &format!("STARTFEJL: {error}"));
            show_error_dialog(&message);
        }
    }

    result
}

fn startup_log_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Super Debate").join("startup.log")
}

fn write_startup_log(path: &PathBuf, message: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(file, "[{timestamp}] {message}");
    }
}

fn install_panic_hook(log_path: PathBuf) {
    std::panic::set_hook(Box::new(move |panic| {
        let details = panic.to_string();
        write_startup_log(&log_path, &format!("PANIK: {details}"));
        show_error_dialog(&format!(
            "Super Debate stødte på en fejl og måtte lukke.\n\n{details}\n\nLogfil: {}",
            log_path.display()
        ));
    }));
}

#[cfg(windows)]
fn show_error_dialog(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONERROR, MB_OK,
    };

    let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "Super Debate - opstartsfejl"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn show_error_dialog(_message: &str) {}
