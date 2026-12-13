//! 1~2단계 스파이크: Win32 단일 창 + GDI 더블버퍼 + Classic 프리미티브.
//! 기존 egui 앱(main.rs)은 그대로 두고 별도 바이너리로만 빌드한다.

#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod theme;

use std::cell::RefCell;

use theme::*;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    EndPaint, InvalidateRect, SelectObject, HBRUSH, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SetWindowPos, ShowWindow,
    TranslateMessage, CS_HREDRAW, CS_VREDRAW, HCURSOR, HICON, HWND_TOPMOST, IDC_ARROW, MSG,
    SM_CXSCREEN, SWP_NOACTIVATE, SW_SHOWNOACTIVATE, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("ovl.classic");
const BASE_W: f32 = 340.0;
const BASE_H: f32 = 420.0;

struct State {
    fonts: Fonts,
    scale: f32,
    close_rect: RECT,
    hover_close: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn main() {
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
            return;
        }

        let hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS_NAME,
            w!("ovl"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(_) => return,
        };

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        let scale = dpi / 96.0;
        let width = (BASE_W * scale).round() as i32;
        let height = (BASE_H * scale).round() as i32;
        let x = GetSystemMetrics(SM_CXSCREEN) - width - (24.0 * scale).round() as i32;
        let y = (24.0 * scale).round() as i32;
        STATE.with(|slot| {
            *slot.borrow_mut() = Some(State {
                fonts: Fonts::new((scale * 12.0).round() as i32),
                scale,
                close_rect: rect(0, 0, 0, 0),
                hover_close: false,
            });
        });
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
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
        WM_MOUSEMOVE => {
            let (x, y) = mouse_point(lparam);
            let mut repaint = false;
            STATE.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    let inside = point_in(state.close_rect, x, y);
                    if inside != state.hover_close {
                        state.hover_close = inside;
                        repaint = true;
                    }
                }
            });
            if repaint {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => LRESULT(0),
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_point(lparam);
            let close = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| point_in(state.close_rect, x, y))
                    .unwrap_or(false)
            });
            if close {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            STATE.with(|slot| *slot.borrow_mut() = None);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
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

/// 16×16 격자 픽셀 스피커(원본). 캡션과 타일에서 재사용한다.
fn draw_speaker(hdc: HDC, box_rect: RECT, scale: f32) {
    let p = |x: f32, y: f32| {
        (
            box_rect.left + (x * scale).round() as i32,
            box_rect.top + (y * scale).round() as i32,
        )
    };
    let block = |x0: f32, y0: f32, x1: f32, y1: f32, color: Rgb| {
        let (l, t) = p(x0, y0);
        let (r, b) = p(x1, y1);
        fill(hdc, rect(l, t, r, b), color);
    };
    block(3.0, 6.0, 6.0, 10.0, DARK);
    block(6.0, 5.0, 8.0, 11.0, DARK);
    block(8.0, 4.0, 9.0, 12.0, DARK);
    block(11.0, 6.0, 12.0, 10.0, DARK);
    block(13.0, 5.0, 14.0, 11.0, DARK);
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

    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            draw_window(mem, client, state);
        }
    });

    unsafe {
        let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

/// 95 클래식 창 한 장을 그려 프리미티브를 눈으로 검증한다.
fn draw_window(hdc: HDC, client: RECT, state: &mut State) {
    let scale = state.scale;
    let u = |v: f32| (v * scale).round() as i32;
    let frame = u(2.0);

    fill(hdc, client, FACE);
    raised(hdc, client, frame);

    let caption = rect(
        client.left + frame,
        client.top + frame,
        client.right - frame,
        client.top + frame + u(20.0),
    );
    fill(hdc, caption, CAPTION);

    let body = rect(
        caption.left + u(1.0),
        caption.bottom + u(1.0),
        caption.right - u(1.0),
        client.bottom - frame - u(1.0),
    );

    // 캡션: 아이콘 자리 + 굵은 제목
    let icon_box = rect(
        caption.left + u(3.0),
        caption.top + u(3.0),
        caption.left + u(19.0),
        caption.top + u(19.0),
    );
    draw_speaker(hdc, icon_box, scale);

    let title = rect(
        icon_box.right + u(3.0),
        caption.top,
        caption.right - u(22.0),
        caption.bottom,
    );
    text(
        hdc,
        title,
        "ovl — 오디오",
        state.fonts.bold,
        CAPTION_TEXT,
        TEXT_ELLIPSIS,
    );

    // 닫기 버튼
    let close = rect(
        caption.right - u(19.0),
        caption.top + u(3.0),
        caption.right - u(3.0),
        caption.bottom - u(3.0),
    );
    if state.hover_close {
        pressed(hdc, close, u(1.0));
    } else {
        raised(hdc, close, u(1.0));
    }
    text(hdc, close, "×", state.fonts.bold, TEXT, TEXT_CENTER);
    state.close_rect = close;

    // 본문
    let left = body.left + u(8.0);
    let right = body.right - u(8.0);
    let mut y = body.top + u(8.0);

    text(
        hdc,
        rect(left, y, right, y + u(14.0)),
        "재생 장치",
        state.fonts.bold,
        TEXT,
        TEXT_LEFT,
    );
    y += u(18.0);

    // 목록: 흰 음각 + 네이비 선택
    let list_h = u(23.0) * 3;
    let list = rect(left, y, right, y + list_h);
    fill(hdc, list, FIELD);
    sunken(hdc, list, u(1.0));
    let rows = ["스피커 (Realtek)", "헤드셋", "HDMI 출력"];
    for (i, name) in rows.iter().enumerate() {
        let top = list.top + u(1.0) + u(23.0) * i as i32;
        let row = rect(list.left + u(1.0), top, list.right - u(1.0), top + u(23.0));
        if i == 0 {
            fill(hdc, row, SELECTION);
        }
        let color = if i == 0 { SELECTION_TEXT } else { TEXT };
        text(
            hdc,
            rect(row.left + u(5.0), row.top, row.right - u(34.0), row.bottom),
            name,
            state.fonts.body,
            color,
            TEXT_ELLIPSIS,
        );
        if i == 0 {
            text(
                hdc,
                rect(row.right - u(34.0), row.top, row.right - u(5.0), row.bottom),
                "기본",
                state.fonts.body,
                SELECTION_TEXT,
                TEXT_RIGHT,
            );
        }
    }
    y += list_h + u(10.0);

    // 볼륨: 음각 홈 + 돌출 썸
    let vol = rect(left, y, right, y + u(20.0));
    let groove = rect(vol.left, vol.top + u(7.0), vol.right, vol.top + u(13.0));
    fill(hdc, groove, FIELD);
    sunken(hdc, groove, u(1.0));
    let thumb_x = vol.left + (vol.right - vol.left) * 62 / 100;
    let thumb = rect(
        thumb_x - u(5.0),
        vol.top + u(2.0),
        thumb_x + u(5.0),
        vol.top + u(18.0),
    );
    fill(hdc, thumb, FACE);
    raised(hdc, thumb, u(1.0));
    y += u(26.0);

    // 미터: 음각 웰 + 네이비 분절
    let meter = rect(left, y, right, y + u(12.0));
    fill(hdc, meter, FIELD);
    sunken(hdc, meter, u(1.0));
    let inner = inset(meter, u(2.0));
    let segments = 20;
    let seg_w = (width(inner) - u(1.0) * segments) / segments;
    for i in 0..segments {
        if i < 13 {
            let x0 = inner.left + (seg_w + u(1.0)) * i;
            fill(hdc, rect(x0, inner.top, x0 + seg_w, inner.bottom), CAPTION);
        }
    }
    y += u(20.0);

    // 버튼: 돌출 75x23
    let button = rect(left, y, left + u(75.0), y + u(23.0));
    fill(hdc, button, FACE);
    raised(hdc, button, u(1.0));
    text(hdc, button, "적용", state.fonts.body, TEXT, TEXT_CENTER);
}
