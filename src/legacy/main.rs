//! Win32 + GDI 오버레이. egui 없이 단일 창에서 카드를 직접 그린다.

#![windows_subsystem = "windows"]
#![allow(dead_code)]

#[path = "../audio.rs"]
mod audio;
#[path = "../hook.rs"]
mod hook;
#[path = "../launcher.rs"]
mod launcher;
#[path = "../perf.rs"]
mod perf;

mod card;
mod dialog;
mod picker;
mod state;
mod theme;

use std::cell::RefCell;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use theme::Fonts;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC,
    DeleteObject, EndPaint, InvalidateRect, ScreenToClient, SelectObject, HBRUSH, PAINTSTRUCT,
    SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, KillTimer,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HCURSOR, HICON, HWND_TOPMOST,
    IDC_ARROW, MF_SEPARATOR, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SW_HIDE,
    SW_SHOWNOACTIVATE, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, WM_CLOSE, WM_CREATE, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("ovl.classic");
const BASE_W: f32 = 340.0;
const TIMER_ID: usize = 1;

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
        .open(dir.join("ovl-win32.log"))
    {
        let _ = writeln!(file, "[{seconds}] {message}");
    }
}

struct Shell {
    app: state::App,
    fonts: Fonts,
    scale: f32,
    drag: Option<audio::Flow>,
    pending: Option<state::Act>,
    _hotkeys: GlobalHotKeyManager,
    toggle: HotKey,
    visible: bool,
    tray: Option<TrayState>,
}

struct TrayState {
    _icon: tray_icon::TrayIcon,
    open: muda::MenuId,
    exit: muda::MenuId,
}

fn build_tray() -> Option<TrayState> {
    use muda::{Menu, MenuItem};

    let menu = Menu::new();
    let open = MenuItem::with_id("open", "열기", true, None);
    let exit = MenuItem::with_id("exit", "종료", true, None);
    let _ = menu.append(&open);
    let _ = menu.append(&exit);

    let icon = tray_icon::Icon::from_rgba(tray_icon_rgba(32), 32, 32).ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("ovl — Win+G 대체 오버레이")
        .with_icon(icon)
        .build()
        .ok()?;

    Some(TrayState {
        _icon: tray,
        open: open.id().clone(),
        exit: exit.id().clone(),
    })
}

fn tray_icon_rgba(size: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let center = (size as f32 - 1.0) / 2.0;
    let radius = size as f32 * 0.46;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= radius {
                data.extend_from_slice(&[0x00, 0x00, 0x80, 255]);
            } else if distance <= radius + 1.0 {
                data.extend_from_slice(&[0x80, 0x80, 0x80, 255]);
            } else {
                data.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    data
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        log_line(&format!("panic: {info}"));
    }));
    if !acquire_single_instance() {
        log_line("another instance is running");
        return;
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = match GetModuleHandleW(None) {
            Ok(module) => module,
            Err(_) => return,
        };
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or(HCURSOR(std::ptr::null_mut()));

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance.into(),
            hIcon: HICON(std::ptr::null_mut()),
            hCursor: cursor,
            hbrBackground: HBRUSH(std::ptr::null_mut()),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: CLASS_NAME,
        };
        if RegisterClassW(&wc) == 0 {
            log_line("RegisterClassW failed");
            return;
        }

        let width = BASE_W as i32;
        let hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS_NAME,
            w!("ovl"),
            WS_POPUP,
            0,
            0,
            width,
            60,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(_) => {
                log_line("CreateWindowExW failed");
                return;
            }
        };

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        let scale = dpi / 96.0;
        theme::install_icon_font();
        dialog::register_picker();

        let manager = match GlobalHotKeyManager::new() {
            Ok(manager) => manager,
            Err(_) => {
                log_line("hotkey manager failed");
                return;
            }
        };
        let (toggle, hotkey) = register_toggle(&manager);
        log_line(&format!("hotkey={hotkey}"));

        SHELL.with(|slot| {
            *slot.borrow_mut() = Some(Shell {
                app: state::App::new(hotkey),
                fonts: Fonts::new((scale * 12.0).round() as i32),
                scale,
                drag: None,
                pending: None,
                _hotkeys: manager,
                toggle,
                visible: true,
                tray: build_tray(),
            });
        });

        position_window(hwnd, scale, 60);
        theme::round_window(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), TIMER_ID, 500, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn register_toggle(manager: &GlobalHotKeyManager) -> (HotKey, String) {
    let win_g = HotKey::new(Some(Modifiers::META), Code::KeyG);
    if manager.register(win_g).is_ok() {
        return (win_g, "Win+G".to_string());
    }
    hook::install();
    log_line("win+g claimed by hook");
    (win_g, "Win+G".to_string())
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

fn position_window(hwnd: HWND, scale: f32, height: i32) {
    let width = (BASE_W * scale).round() as i32;
    let margin = (24.0 * scale).round() as i32;
    let x = unsafe { GetSystemMetrics(SM_CXSCREEN) } - width - margin;
    let y = margin;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE,
        );
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => LRESULT(0),
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            let mut repaint = false;
            let mut toggle = false;
            let mut quit = false;
            SHELL.with(|slot| {
                if let Ok(mut guard) = slot.try_borrow_mut() {
                    if let Some(shell) = guard.as_mut() {
                        while let Ok(event) = muda::MenuEvent::receiver().try_recv() {
                            if let Some(tray) = shell.tray.as_ref() {
                                if event.id == tray.exit {
                                    quit = true;
                                } else if event.id == tray.open {
                                    toggle = true;
                                }
                            }
                        }
                        while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                            if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
                                toggle = true;
                            }
                        }
                        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                            if event.id == shell.toggle.id() && event.state == HotKeyState::Pressed
                            {
                                toggle = true;
                            }
                        }
                        if hook::PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                            toggle = true;
                        }
                        let mut point = POINT::default();
                        if GetCursorPos(&mut point).is_ok() {
                            let _ = ScreenToClient(hwnd, &mut point);
                            let cursor = Some((point.x, point.y));
                            if shell.app.cursor != cursor {
                                shell.app.cursor = cursor;
                                repaint = true;
                            }
                        }
                        if shell.visible && shell.app.poll() {
                            repaint = true;
                        }
                    }
                }
            });
            if toggle {
                let visible = SHELL.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|shell| !shell.visible)
                        .unwrap_or(false)
                });
                set_visible(hwnd, visible);
            } else if quit {
                let _ = DestroyWindow(hwnd);
            } else if repaint {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if SHELL.with(|s| s.try_borrow_mut().is_err()) {
                return LRESULT(0);
            }
            let (x, y) = mouse_point(lparam);
            let mut level = None;
            let mut hover = false;
            SHELL.with(|slot| {
                if let Some(shell) = slot.borrow_mut().as_mut() {
                    if shell.app.cursor != Some((x, y)) {
                        shell.app.cursor = Some((x, y));
                        hover = true;
                    }
                    if let Some(flow) = shell.drag {
                        level = Some((flow, track_level(&shell.app, flow, x)));
                    }
                }
            });
            if let Some((flow, value)) = level {
                SHELL.with(|slot| {
                    if let Some(shell) = slot.borrow_mut().as_mut() {
                        shell.app.set_volume(flow, value);
                    }
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
            } else if hover {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if SHELL.with(|s| s.try_borrow_mut().is_err()) {
                return LRESULT(0);
            }
            let (x, y) = mouse_point(lparam);
            let mut hit: Option<(RECT, state::Act)> = None;
            let mut drag: Option<audio::Flow> = None;
            let mut level: Option<(audio::Flow, f32)> = None;
            SHELL.with(|slot| {
                if let Some(shell) = slot.borrow_mut().as_mut() {
                    for flow in [audio::Flow::Render, audio::Flow::Capture] {
                        let index = match flow {
                            audio::Flow::Render => 0,
                            audio::Flow::Capture => 1,
                        };
                        if let Some(track) = shell.app.track[index] {
                            if point_in(track, x, y) {
                                drag = Some(flow);
                                level = Some((flow, track_level(&shell.app, flow, x)));
                            }
                        }
                    }
                    if drag.is_none() {
                        hit = shell
                            .app
                            .hits
                            .iter()
                            .rev()
                            .find(|hit| point_in(hit.rect, x, y))
                            .map(|hit| (hit.rect, hit.act.clone()));
                    }
                }
            });

            if let Some((flow, value)) = level {
                SHELL.with(|slot| {
                    if let Some(shell) = slot.borrow_mut().as_mut() {
                        shell.app.set_volume(flow, value);
                        shell.drag = Some(flow);
                    }
                });
                unsafe {
                    SetCapture(hwnd);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            } else if let Some((rect, act)) = hit {
                SHELL.with(|slot| {
                    if let Some(shell) = slot.borrow_mut().as_mut() {
                        shell.pending = Some(act);
                        shell.app.pressed = Some(rect);
                    }
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if SHELL.with(|s| s.try_borrow_mut().is_err()) {
                return LRESULT(0);
            }
            let (x, y) = mouse_point(lparam);
            let tile = SHELL.with(|slot| {
                slot.borrow().as_ref().and_then(|shell| {
                    shell
                        .app
                        .tiles
                        .iter()
                        .rev()
                        .find(|(rect, _)| point_in(*rect, x, y))
                        .map(|(_, tile)| *tile)
                })
            });
            if let Some(tile) = tile {
                tile_menu(hwnd, x, y, tile);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if SHELL.with(|s| s.try_borrow_mut().is_err()) {
                return LRESULT(0);
            }
            let (x, y) = mouse_point(lparam);
            let act = SHELL.with(|slot| {
                if let Some(shell) = slot.borrow_mut().as_mut() {
                    shell.drag = None;
                    let pressed = shell.app.pressed.take();
                    if pressed.map(|rect| point_in(rect, x, y)).unwrap_or(false) {
                        shell.pending.take()
                    } else {
                        shell.pending = None;
                        None
                    }
                } else {
                    None
                }
            });
            if let Some(act) = act {
                if matches!(act, state::Act::Hide) {
                    set_visible(hwnd, false);
                } else {
                    apply_act(hwnd, act);
                }
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
            unsafe {
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if SHELL.with(|s| s.try_borrow_mut().is_err()) {
                return LRESULT(0);
            }
            let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mut point = POINT {
                x: (lparam.0 as i32 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 as i32 >> 16) & 0xFFFF) as i16 as i32,
            };
            unsafe {
                let _ = ScreenToClient(hwnd, &mut point);
            }
            let notches = delta as f32 / 120.0;
            let mut target: Option<(audio::Flow, f32)> = None;
            SHELL.with(|slot| {
                if let Some(shell) = slot.borrow().as_ref() {
                    for flow in [audio::Flow::Render, audio::Flow::Capture] {
                        let index = match flow {
                            audio::Flow::Render => 0,
                            audio::Flow::Capture => 1,
                        };
                        if let Some(track) = shell.app.track[index] {
                            let row = RECT {
                                top: track.top - 8,
                                bottom: track.bottom + 8,
                                ..track
                            };
                            if point_in(row, point.x, point.y) {
                                let current = match flow {
                                    audio::Flow::Render => shell.app.volume,
                                    audio::Flow::Capture => shell.app.mic_volume,
                                };
                                target = Some((flow, (current + notches * 0.02).clamp(0.0, 1.0)));
                            }
                        }
                    }
                }
            });
            if let Some((flow, value)) = target {
                SHELL.with(|slot| {
                    if let Some(shell) = slot.borrow_mut().as_mut() {
                        shell.app.set_volume(flow, value);
                    }
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            set_visible(hwnd, false);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            let scale = dpi / 96.0;
            SHELL.with(|slot| {
                if let Some(shell) = slot.borrow_mut().as_mut() {
                    shell.scale = scale;
                    shell.fonts = Fonts::new((scale * 12.0).round() as i32);
                    shell.app.card_h = 0;
                }
            });
            position_window(hwnd, scale, 60);
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_ID);
            }
            SHELL.with(|slot| *slot.borrow_mut() = None);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn shell_scale() -> f32 {
    SHELL.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|shell| shell.scale)
            .unwrap_or(1.0)
    })
}

pub fn shell_font() -> windows::Win32::Graphics::Gdi::HFONT {
    SHELL.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|shell| shell.fonts.body)
            .unwrap_or(windows::Win32::Graphics::Gdi::HFONT(std::ptr::null_mut()))
    })
}

fn open_form(hwnd: HWND, act: &state::Act) -> bool {
    let (preset, index) = match act {
        state::Act::AddEntry => (false, None),
        state::Act::AddPreset => (true, None),
        state::Act::EditEntry(index) => (false, Some(*index)),
        state::Act::EditPreset(index) => (true, Some(*index)),
        _ => return false,
    };
    log_line(&format!("open form preset={preset} index={index:?}"));
    let (scale, font) = SHELL.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|shell| (shell.scale, shell.fonts.body))
            .unwrap_or((
                1.0,
                windows::Win32::Graphics::Gdi::HFONT(std::ptr::null_mut()),
            ))
    });
    let changed = SHELL.with(|slot| {
        let Ok(mut guard) = slot.try_borrow_mut() else {
            log_line("form: shell busy");
            return false;
        };
        let Some(shell) = guard.as_mut() else {
            return false;
        };
        if preset {
            dialog::preset_dialog(hwnd, &mut shell.app, index, scale, font)
        } else {
            dialog::entry_dialog(hwnd, &mut shell.app, index, scale, font)
        }
    });
    if changed {
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }
    true
}

fn apply_act(hwnd: HWND, act: state::Act) {
    if open_form(hwnd, &act) {
        return;
    }
    SHELL.with(|slot| {
        if let Some(shell) = slot.borrow_mut().as_mut() {
            shell.app.apply(act);
        }
    });
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

fn tile_menu(hwnd: HWND, x: i32, y: i32, tile: state::Tile) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("수정…"));
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("삭제"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 3, w!("위로 이동"));
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("아래로 이동"));

        let mut point = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut point);
        let command = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = DestroyMenu(menu);

        let act = match (tile, command) {
            (state::Tile::Preset(index), 1) => state::Act::EditPreset(index),
            (state::Tile::Preset(index), 2) => state::Act::DeletePreset(index),
            (state::Tile::Preset(index), 3) => state::Act::MovePreset(index, -1),
            (state::Tile::Preset(index), 4) => state::Act::MovePreset(index, 1),
            (state::Tile::Entry(index), 1) => state::Act::EditEntry(index),
            (state::Tile::Entry(index), 2) => state::Act::DeleteEntry(index),
            (state::Tile::Entry(index), 3) => state::Act::MoveEntry(index, -1),
            (state::Tile::Entry(index), 4) => state::Act::MoveEntry(index, 1),
            _ => return,
        };
        apply_act(hwnd, act);
    }
}

fn set_visible(hwnd: HWND, visible: bool) {
    let (scale, height) = SHELL.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|shell| (shell.scale, shell.app.needed_h))
            .unwrap_or((1.0, 0))
    });
    SHELL.with(|slot| {
        if let Some(shell) = slot.borrow_mut().as_mut() {
            shell.visible = visible;
            shell.drag = None;
            shell.app.card_h = 0;
        }
    });
    unsafe {
        if visible {
            let height = height.max((60.0 * scale) as i32);
            position_window(hwnd, scale, height);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(hwnd), None, false);
        } else {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn track_level(app: &state::App, flow: audio::Flow, x: i32) -> f32 {
    let index = match flow {
        audio::Flow::Render => 0,
        audio::Flow::Capture => 1,
    };
    let Some(track) = app.track[index] else {
        return 0.0;
    };
    let span = (track.right - track.left) as f32;
    if span <= 0.0 {
        return 0.0;
    }
    ((x - track.left) as f32 / span).clamp(0.0, 1.0)
}

fn mouse_point(lparam: LPARAM) -> (i32, i32) {
    let raw = lparam.0 as u32;
    (
        (raw & 0xFFFF) as u16 as i16 as i32,
        ((raw >> 16) & 0xFFFF) as u16 as i16 as i32,
    )
}

fn point_in(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let w = client.right;
    let h = client.bottom;
    if w <= 0 || h <= 0 {
        let _ = unsafe { EndPaint(hwnd, &ps) };
        return;
    }

    let mem = unsafe { CreateCompatibleDC(Some(hdc)) };
    let bmp = unsafe { CreateCompatibleBitmap(hdc, w, h) };
    let old = unsafe { SelectObject(mem, bmp.into()) };

    let needed = SHELL.with(|slot| {
        let Ok(mut guard) = slot.try_borrow_mut() else {
            return None;
        };
        if let Some(shell) = guard.as_mut() {
            card::draw_and_record(mem, client, &mut shell.app, &shell.fonts, shell.scale);
            Some(shell.app.needed_h)
        } else {
            None
        }
    });

    if needed.is_none() {
        unsafe {
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            let _ = EndPaint(hwnd, &ps);
        }
        return;
    }

    unsafe {
        let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }

    if let Some(needed) = needed {
        let max_h = unsafe { GetSystemMetrics(SM_CYSCREEN) } - 48;
        let needed = needed.min(max_h);
        let (current, visible, scale) = SHELL.with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|shell| (shell.app.card_h, shell.visible, shell.scale))
                .unwrap_or((0, false, 1.0))
        });
        if visible && (needed - current).abs() > 2 {
            SHELL.with(|slot| {
                if let Some(shell) = slot.borrow_mut().as_mut() {
                    shell.app.card_h = needed;
                }
            });
            position_window(hwnd, scale, needed);
        }
    }
}
