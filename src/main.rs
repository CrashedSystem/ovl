#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod dialogs;
mod hook;
mod launcher;
mod perf;

use std::sync::atomic::Ordering;

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Graphics::Gdi::{GetDC, HDC, ReleaseDC};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetWindowLongPtrW, GetWindowRect, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA,
    HTCAPTION, HTCLIENT, IDC_ARROW, IDI_APPLICATION, LoadCursorW, MF_STRING, SW_HIDE, SW_SHOW, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCHITTEST, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    MSG, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use app::App;

pub const WM_TRAY: u32 = WM_APP + 1;
const ID_TRAY_OPEN: usize = 9001;
const ID_TRAY_EXIT: usize = 9002;
const TIMER_ID: usize = 1;
const WM_TICK: u32 = WM_APP + 5;
const WM_TEST_CLICK: u32 = WM_APP + 7;
const WM_PRINTCLIENT: u32 = 0x0318;

static mut WIDE_TMP: [u16; 1024] = [0; 1024];

pub fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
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

fn main() {
    let test_mode = std::env::args().any(|a| a == "--test");
    unsafe {
        let _ = CreateMutexW(None, true, w!("Local\\ovl_single_instance"));
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            return;
        }

        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: w!("ovl_window"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("ovl_window"),
            w!("ovl"),
            WS_POPUP,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            app::WIDTH_PUB,
            260,
            None,
            None,
            Some(instance.into()),
            None,
        );
        let Ok(hwnd) = hwnd else { return };

        let mut state = Box::new(App::new(hwnd));
        state.refresh_audio();
        let ptr = &mut *state as *mut App;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        if test_mode {
            state.visible = true;
            app::VISIBLE.store(true, Ordering::SeqCst);
            let app = &mut *ptr;
            let dc = GetDC(Some(hwnd));
            app.render(dc);
            let _ = ReleaseDC(Some(hwnd), dc);
            log_line("test mode");
        } else {
            create_tray(hwnd);
            hook::install();
        }
        log_line("BUILDMARK-4");

        let tick_hwnd = hwnd.0 as isize;
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_millis(10));
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(tick_hwnd as *mut core::ffi::c_void)),
                    WM_TICK,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });

        let mut message = MSG::default();
        let mut first = true;
        let mut last_down = false;
        loop {
            let result = GetMessageW(&mut message, None, 0, 0);

            if !result.as_bool() {
                log_line(&format!("loop end {}", result.0));
                break;
            }
            if message.message == WM_TICK {
                let app = &mut *(ptr as *mut App);
                app.poll();
                if hook::PRESSED.swap(false, Ordering::SeqCst) {
                    app.toggle();
                }
                app.on_timer();
                // WM_LBUTTONDOWN is unreliable in this window, so poll the button at 10ms.
                let down = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                let mut point = POINT { x: 0, y: 0 };
                if GetCursorPos(&mut point).is_ok() {
                    let mut client = point;
                    if windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut client).as_bool()
                        && client.x >= 0
                        && client.y >= 0
                        && client.x < app::WIDTH_PUB
                        && client.y < app.content_height
                        && app.visible
                    {
                        if down && !last_down {
                            app.begin_press(client.x, client.y);
                        } else if down && last_down {
                            app.mouse_move(client.x, client.y);
                        }
                    }
                }
                if !down && last_down {
                    let mut point = POINT { x: 0, y: 0 };
                    let mut client = point;
                    if GetCursorPos(&mut point).is_ok()
                        && windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut client).as_bool()
                    {
                        app.end_press(client.x, client.y);
                    } else {
                        app.end_press(-1, -1);
                    }
                }
                last_down = down;
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn create_tray(hwnd: HWND) {
    unsafe {
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        let tip = "ovl";
        for (i, ch) in tip.encode_utf16().enumerate().take(127) {
            data.szTip[i] = ch;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
}

unsafe fn remove_tray(hwnd: HWND) {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    let app = if ptr.is_null() { None } else { Some(&mut *ptr) };

    match msg {
        WM_PAINT => {
            if let Some(app) = app {
                app.paint();
            } else {
                let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                let _ = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
                let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER | WM_TICK => {
            if let Some(app) = app {
                app.poll();
                if hook::PRESSED.swap(false, Ordering::SeqCst) {
                    app.toggle();
                }
                app.on_timer();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(app) = app {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                app.begin_press(x, y);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(app) = app {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                app.mouse_move(x, y);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(app) = app {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                app.end_press(x, y);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(app) = app {
                let delta = (wparam.0 >> 16) as i16 as i32;
                let mut point = windows::Win32::Foundation::POINT { x: 0, y: 0 };
                if GetCursorPos(&mut point).is_ok() {
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point);
                    app.wheel(point.x, point.y, delta);
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_PRINTCLIENT => {
            log_line("printclient");
            if let Some(app) = app {
                app.render(HDC(wparam.0 as *mut core::ffi::c_void));
            }
            LRESULT(0)
        }
        WM_TEST_CLICK => {
            if let Some(app) = app {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                app.begin_press(x, y);
                app.end_press(x, y);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetCursor(Some(
                LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ));
            LRESULT(1)
        }
        WM_TRAY => {
            let event = lparam.0 as u32;
            if event == WM_LBUTTONDBLCLK {
                if let Some(app) = app {
                    app.toggle();
                }
            } else if event == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if id == ID_TRAY_OPEN {
                if let Some(app) = app {
                    if !app.visible {
                        app.toggle();
                    }
                }
            } else if id == ID_TRAY_EXIT {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = PostQuitMessage(0);
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray(hwnd);
            let _ = PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, w!("?닿린"));
    let _ = AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, w!("醫낅즺"));
    let mut point = POINT { x: 0, y: 0 };
    let _ = GetCursorPos(&mut point);
    let _ = SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        Some(0),
        hwnd,
        None,
    );
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    if command.0 != 0 {
        let _ = SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command.0 as usize)), Some(LPARAM(0)));
    }
    let _ = DestroyMenu(menu);
}


