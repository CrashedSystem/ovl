#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod elevation;
mod game;
mod hook;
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
    show_overlay_window();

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

/// eframe keeps the window hidden until it has painted once; when the first paint never
/// reaches the compositor the overlay stays invisible, so show it explicitly.
fn show_overlay_window() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(600));
        show_window(true);
        log_line("window shown");
    });
}

static WINDOW_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shows or hides the winit window with Win32 directly; egui's Visible command is unreliable
/// for a window that start hidden, and repainting nothing leaves a stale image behind.
pub fn show_window(visible: bool) {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
        SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
        SW_SHOW,
    };

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let target_pid = lparam.0 as u32;
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != target_pid {
            return windows::core::BOOL(1);
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class);
        let class = String::from_utf16_lossy(&class[..len.max(0) as usize]);
        let mut rect = windows::Win32::Foundation::RECT::default();
        if class != "Window Class" || GetWindowRect(hwnd, &mut rect).is_err() {
            return windows::core::BOOL(1);
        }
        if rect.right - rect.left < 100 {
            return windows::core::BOOL(1);
        }
        if WINDOW_SHOWN.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = ShowWindow(hwnd, SW_SHOW);
            log_line(&format!("show hwnd={:?}", hwnd.0));
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        } else {
            let result = ShowWindow(hwnd, SW_HIDE);
            log_line(&format!(
                "hide hwnd={:?} changed={} visible={}",
                hwnd.0,
                result.as_bool(),
                IsWindowVisible(hwnd).as_bool()
            ));
        }
        windows::core::BOOL(1)
    }

    WINDOW_SHOWN.store(visible, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        let _ = EnumWindows(Some(callback), LPARAM(std::process::id() as isize));
    }
}

fn acquire_single_instance() -> bool {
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
