#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod elevation;
mod game;
mod launcher;
mod perf;
mod ui;

fn main() -> eframe::Result {
    std::panic::set_hook(Box::new(|info| {
        log_line(&format!("panic: {info}"));
    }));

    if !acquire_single_instance() {
        log_line("another instance is running");
        return Ok(());
    }
    log_line("start");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_inner_size([ui::W, ui::H_HUD]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "ovl",
        options,
        Box::new(|cc| Ok(Box::new(app::Overlay::new(cc)))),
    )
}

pub fn acquire_single_instance() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    for _ in 0..15 {
        unsafe {
            match CreateMutexW(None, true, w!("Local\\ovl_single_instance")) {
                Ok(handle) => {
                    if GetLastError() == ERROR_ALREADY_EXISTS {
                        let _ = CloseHandle(handle);
                    } else {
                        // Held for the lifetime of the process.
                        std::mem::forget(handle);
                        return true;
                    }
                }
                Err(_) => return true,
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    false
}

pub fn log_line(message: &str) {
    use std::io::Write;

    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = std::path::PathBuf::from(base).join("ovl");
    let _ = std::fs::create_dir_all(&dir);
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("ovl.log"))
    {
        let _ = writeln!(file, "[{seconds}] {message}");
    }
}
