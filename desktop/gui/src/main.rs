//! QuitLock's desktop app: see the phone, change its settings, approve
//! changes and set a phone up, with the same library as the `quitlock`
//! command line (docs/src/guide/desktop-app.md).

// No console window on Windows.
#![windows_subsystem = "windows"]

mod app;
mod approvals;
mod dialogs;
mod history;
mod jobs;
mod keymaker;
mod people;
mod phone;
mod settings;
mod setup;
mod task;
mod theme;

use std::sync::Arc;

use eframe::egui;

fn icon() -> Option<Arc<egui::IconData>> {
    let image = image::load_from_memory(include_bytes!("../assets/icon-256.png")).ok()?;
    let rgba = image.to_rgba8();
    Some(Arc::new(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }))
}

fn main() -> eframe::Result {
    quitlock_core::style::set_painter(theme::plain);
    // `quitlock-gui --page settings` opens on that page.
    let args: Vec<String> = std::env::args().collect();
    let start = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|name| app::Page::named(name));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("QuitLock")
        .with_app_id("org.quitlock.desktop")
        .with_inner_size([1080.0, 720.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "QuitLock",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx, start)))),
    )
}
