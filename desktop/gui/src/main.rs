//! QuitLock's desktop app: see the phone, change its settings, approve
//! changes and set a phone up, with the same library as the `quitlock`
//! command line (docs/src/guide/desktop-app.md).

// No console window on Windows.
#![windows_subsystem = "windows"]

mod app;
mod approvals;
mod choose_apps;
#[cfg(any(test, debug_assertions))]
mod demo;
mod dialogs;
mod history;
mod jobs;
mod keymaker;
mod people;
mod phone;
mod services;
mod settings;
mod setup;
mod task;
mod theme;
mod update;
#[cfg(target_os = "linux")]
mod usb;
mod wifi;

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

/// The desktop app's log, in QuitLock's folder, replaced at each start.
pub const LOG_FILE: &str = "quitlock-gui.log";

/// Log to [`LOG_FILE`] at `info`, or the level `QUITLOCK_LOG` names, which
/// also logs to the terminal. The app has no console on Windows, so the
/// file is what a person can attach to an issue. Nothing secret is logged
/// (quitlock_core::logging). Returns the file's path, when it could be made.
fn start_logging() -> Option<std::path::PathBuf> {
    let asked = quitlock_core::logging::level_from_env();
    let level = asked.unwrap_or(tracing::Level::INFO);
    let path = quitlock_core::files::config_dir()?.join(LOG_FILE);
    let made = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::File::create(&path));
    match made {
        Ok(file) => {
            let terminal = asked.map(|_| std::io::stderr);
            quitlock_core::logging::init_with_file(level, file, terminal);
            Some(path)
        }
        Err(_) => {
            if let Some(level) = asked {
                quitlock_core::logging::init(level, std::io::stderr);
            }
            None
        }
    }
}

fn main() -> eframe::Result {
    let log_file = start_logging();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        log_file = log_file.is_some(),
        "quitlock-gui started"
    );
    quitlock_core::style::set_painter(theme::plain);
    // `quitlock-gui --page settings` opens on that page.
    let args: Vec<String> = std::env::args().collect();
    let start = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|name| app::Page::named(name));
    #[cfg(debug_assertions)]
    let demo = demo_phone(&args);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("QuitLock")
        .with_app_id("org.quitlock.desktop")
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "QuitLock",
        options,
        Box::new(move |cc| {
            #[allow(unused_mut)]
            let mut app = app::App::new(&cc.egui_ctx, start);
            #[cfg(debug_assertions)]
            if let Some(snap) = demo {
                app.show_demo(snap);
                // For screenshots of both looks: `--theme light` or `--theme dark`.
                match args
                    .iter()
                    .position(|a| a == "--theme")
                    .and_then(|i| args.get(i + 1))
                {
                    Some(t) if t == "light" => cc.egui_ctx.set_theme(egui::Theme::Light),
                    Some(t) if t == "dark" => cc.egui_ctx.set_theme(egui::Theme::Dark),
                    _ => {}
                }
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = &result {
        tracing::error!(error = %e, "the window could not open");
        cannot_start(e);
    }
    result
}

/// `--demo armed` and the like, in a debug build: a made-up phone to show.
#[cfg(debug_assertions)]
fn demo_phone(args: &[String]) -> Option<Box<quitlock_core::watch::Snapshot>> {
    let name = args
        .iter()
        .position(|a| a == "--demo")
        .and_then(|i| args.get(i + 1))?;
    let snap = demo::phone(name);
    if snap.is_none() {
        tracing::warn!(name, known = ?demo::STATES, "no such demo state");
    }
    snap
}

/// Say why the window could not open. On Windows the app has no console, so
/// without a message box nothing at all would be seen (a virtual machine,
/// Remote Desktop or the basic display driver may lack OpenGL 2).
#[cfg(windows)]
fn cannot_start(error: &eframe::Error) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let text = wide(&format!(
        "QuitLock's window could not open:\n\n{error}\n\nThis can happen in a virtual machine, over Remote Desktop, or without a graphics driver that offers OpenGL 2. Updating the graphics driver may help. Everything the app does can also be done with the command-line tool, quitlock.exe."
    ));
    let title = wide("QuitLock");
    // SAFETY: both strings are NUL-terminated UTF-16 and outlive the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Elsewhere the error returned from `main` is printed.
#[cfg(not(windows))]
fn cannot_start(_: &eframe::Error) {}
