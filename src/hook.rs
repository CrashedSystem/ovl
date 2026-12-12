use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_SYSKEYDOWN,
};

pub static PRESSED: AtomicBool = AtomicBool::new(false);
pub const WM_MOUSE_EVENT: u32 = 0x8006;
static APP_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static LAST_TRIGGER: AtomicU64 = AtomicU64::new(0);

const VK_G: u32 = 0x47;

unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = wparam.0 as u32;
        if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
            let data = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            if data.vkCode == VK_G {
                let super_down = GetAsyncKeyState(VK_LWIN.0 as i32) as u16 & 0x8000 != 0
                    || GetAsyncKeyState(VK_RWIN.0 as i32) as u16 & 0x8000 != 0;
                if super_down {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    if now.saturating_sub(LAST_TRIGGER.load(Ordering::Relaxed)) > 250 {
                        LAST_TRIGGER.store(now, Ordering::Relaxed);
                        PRESSED.store(true, Ordering::SeqCst);
                    }
                    // Swallow the key so the shell's Game Bar hotkey never sees it.
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Claims Win+G with a low-level keyboard hook when the shell already owns it.
pub fn install() {
    std::thread::spawn(|| unsafe {
        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), None, 0) else {
            crate::log_line("hook install failed");
            return;
        };
        crate::log_line("win+g hook installed");
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {}
        let _ = UnhookWindowsHookEx(hook);
    });
}

unsafe extern "system" fn mouse_callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let message = wparam.0 as u32;
        if message == WM_LBUTTONDOWN || message == WM_LBUTTONUP {
            let data = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            let target = APP_HWND.load(Ordering::Relaxed);
            if target != 0 {
                let x = data.pt.x as i16 as u16 as isize;
                let y = (data.pt.y as i16 as isize) << 16;
                let hwnd = windows::Win32::Foundation::HWND(target as *mut core::ffi::c_void);
                let _ = PostMessageW(Some(hwnd), WM_MOUSE_EVENT, WPARAM(message as usize), LPARAM(x | y));
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn install_mouse(hwnd: windows::Win32::Foundation::HWND) {
    APP_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    std::thread::spawn(|| unsafe {
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_callback), None, 0) else {
            crate::log_line("mouse hook install failed");
            return;
        };
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {}
        let _ = UnhookWindowsHookEx(hook);
    });
}