//! 표준 컨트롤(EDIT + 소유자 그리기 LISTBOX)로 만든 아이콘 선택 창.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HDC, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetDlgItem,
    GetMessageW, GetWindowTextW, IsDialogMessageW, PostQuitMessage, SendMessageW, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, BS_DEFPUSHBUTTON, ES_AUTOHSCROLL, HWND_TOPMOST,
    LBN_DBLCLK, LBS_NOTIFY, LBS_OWNERDRAWFIXED, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT,
    LB_SETCURSEL, MSG, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
    WM_MEASUREITEM, WM_SETFONT, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME,
    WS_EX_TOPMOST, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::theme;

const CLASS_NAME: PCWSTR = w!("ovl.form");
const IEDIT: i32 = 401;
const ILIST: i32 = 403;
const IOK: usize = 402;

struct Picker {
    scale: f32,
    font: HFONT,
    icon_font: HFONT,
    items: Vec<(String, String)>,
    filtered: Vec<usize>,
    result: Option<String>,
}

static mut PICKER: Option<Picker> = None;
static mut PICKER_WINDOW: Option<HWND> = None;

fn catalog() -> Vec<(String, String)> {
    let raw = include_str!("../../assets/fluent.json");
    let map: std::collections::BTreeMap<String, u32> =
        serde_json::from_str(raw).unwrap_or_default();
    map.into_iter()
        .filter_map(|(name, code)| char::from_u32(code).map(|c| (name, c.to_string())))
        .collect()
}

fn filter(picker: &mut Picker, needle: &str) {
    let needle = needle.trim().to_lowercase();
    picker.filtered = picker
        .items
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| needle.is_empty() || name.contains(&needle))
        .map(|(index, _)| index)
        .collect();
}

pub fn pick_icon(owner: HWND, scale: f32, font: HFONT) -> Option<String> {
    crate::log_line("picker2 open");
    unsafe {
        let items = catalog();
        let mut picker = Picker {
            scale,
            font,
            icon_font: theme::icon_font((18.0 * scale).round() as i32),
            items,
            filtered: Vec::new(),
            result: None,
        };
        filter(&mut picker, "");
        PICKER = Some(picker);
        if !run(owner) {
            let _ = DeleteObject(
                PICKER
                    .as_ref()
                    .map(|p| p.icon_font)
                    .unwrap_or(HFONT(std::ptr::null_mut()))
                    .into(),
            );
            return None;
        }
        let out = PICKER.take();
        if let Some(picker) = out.as_ref() {
            let _ = DeleteObject(picker.icon_font.into());
        }
        out.and_then(|p| p.result)
    }
}

unsafe fn run(owner: HWND) -> bool {
    let instance = match GetModuleHandleW(None) {
        Ok(instance) => instance,
        Err(_) => return false,
    };
    let scale = PICKER.as_ref().map(|p| p.scale).unwrap_or(1.0);
    let width = (300.0 * scale).round() as i32;
    let height = (330.0 * scale).round() as i32;
    let hwnd = match CreateWindowExW(
        WS_EX_DLGMODALFRAME | WS_EX_TOPMOST,
        CLASS_NAME,
        w!("아이콘 선택"),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        0,
        0,
        width,
        height,
        None,
        None,
        Some(instance.into()),
        None,
    ) {
        Ok(hwnd) => hwnd,
        Err(error) => {
            crate::log_line(&format!("picker2 create failed: {error}"));
            return false;
        }
    };
    PICKER_WINDOW = Some(hwnd);
    theme::round_window(hwnd);

    let mk = |class: PCWSTR, text: &str, style: u32, x: f32, y: f32, w2: f32, h: f32, id: i32| {
        let t = HSTRING::from(text);
        let child = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &t,
            WINDOW_STYLE(style),
            (x * scale).round() as i32,
            (y * scale).round() as i32,
            (w2 * scale).round() as i32,
            (h * scale).round() as i32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                id as isize as *mut _,
            )),
            Some(instance.into()),
            None,
        );
        if let Ok(child) = child {
            if let Some(picker) = PICKER.as_ref() {
                let _ = SendMessageW(
                    child,
                    WM_SETFONT,
                    Some(WPARAM(picker.font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            child
        } else {
            HWND(std::ptr::null_mut())
        }
    };

    mk(
        w!("EDIT"),
        "",
        (WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32)).0,
        8.0,
        8.0,
        284.0,
        21.0,
        IEDIT,
    );
    mk(
        w!("LISTBOX"),
        "",
        (WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_VSCROLL
            | WS_BORDER
            | WINDOW_STYLE(LBS_NOTIFY as u32)
            | WINDOW_STYLE(LBS_OWNERDRAWFIXED as u32))
        .0,
        8.0,
        36.0,
        284.0,
        210.0,
        ILIST,
    );
    mk(
        w!("BUTTON"),
        "선택",
        (WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32)).0,
        130.0,
        256.0,
        72.0,
        22.0,
        IOK as i32,
    );
    mk(
        w!("BUTTON"),
        "취소",
        (WS_CHILD | WS_VISIBLE | WS_TABSTOP).0,
        208.0,
        256.0,
        72.0,
        22.0,
        2,
    );

    fill_list(hwnd);

    let mut rc = RECT::default();
    let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(owner, &mut rc);
    let x = rc.left + ((rc.right - rc.left) - width) / 2;
    let y = rc.top + ((rc.bottom - rc.top) - height) / 2;
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_TOPMOST),
        x.max(0),
        y.max(0),
        width,
        height + (26.0 * scale) as i32,
        SWP_NOMOVE | SWP_NOSIZE,
    );

    let _ = EnableWindow(hwnd, true);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = ShowWindow(owner, SW_HIDE);
    let _ = SetFocus(Some(hwnd));

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if IsDialogMessageW(hwnd, &msg).as_bool() {
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    PICKER_WINDOW = None;
    let _ = ShowWindow(owner, SW_SHOW);
    let _ = EnableWindow(owner, true);
    let _ = SetFocus(Some(owner));
    PICKER.as_ref().map(|p| p.result.is_some()).unwrap_or(false)
}

unsafe fn fill_list(hwnd: HWND) {
    let Ok(list) = GetDlgItem(Some(hwnd), ILIST) else {
        return;
    };
    SendMessageW(list, LB_RESETCONTENT, None, None);
    let labels: Vec<String> = PICKER
        .as_ref()
        .map(|picker| {
            picker
                .filtered
                .iter()
                .map(|index| picker.items[*index].0.clone())
                .collect()
        })
        .unwrap_or_default();
    for label in labels {
        let text = HSTRING::from(label);
        SendMessageW(
            list,
            LB_ADDSTRING,
            None,
            Some(LPARAM(text.as_ptr() as isize)),
        );
    }
}

pub fn is_picker(hwnd: HWND) -> bool {
    unsafe { PICKER_WINDOW == Some(hwnd) }
}

pub unsafe extern "system" fn picker_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => LRESULT(0),
        WM_ERASEBKGND => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            theme::fill(hdc, client, theme::SURFACE);
            LRESULT(1)
        }
        WM_MEASUREITEM => {
            let item = &mut *(lparam.0 as *mut windows::Win32::UI::Controls::MEASUREITEMSTRUCT);
            if let Some(picker) = PICKER.as_ref() {
                item.itemHeight = (22.0 * picker.scale).round() as u32;
            }
            LRESULT(1)
        }
        WM_DRAWITEM => {
            draw_item(lparam);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            let hi = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if id == IEDIT as usize && hi == 0x300 {
                let mut buffer = [0u16; 128];
                let Ok(edit) = GetDlgItem(Some(hwnd), IEDIT) else {
                    return LRESULT(0);
                };
                let len = GetWindowTextW(edit, &mut buffer);
                let needle = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
                if let Some(picker) = PICKER.as_mut() {
                    filter(picker, &needle);
                }
                fill_list(hwnd);
                return LRESULT(0);
            }
            if (id == ILIST as usize && hi == LBN_DBLCLK) || id == IOK {
                accept(hwnd);
                return LRESULT(0);
            }
            if id == 2 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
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
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn accept(hwnd: HWND) {
    let Ok(list) = GetDlgItem(Some(hwnd), ILIST) else {
        return;
    };
    let sel = SendMessageW(list, LB_GETCURSEL, None, None).0;
    if sel < 0 {
        return;
    }
    if let Some(picker) = PICKER.as_mut() {
        if let Some(index) = picker.filtered.get(sel as usize) {
            picker.result = Some(picker.items[*index].1.clone());
        }
    }
    let _ = DestroyWindow(hwnd);
}

unsafe fn draw_item(lparam: LPARAM) {
    let item = &*(lparam.0 as *const windows::Win32::UI::Controls::DRAWITEMSTRUCT);
    let Some(picker) = PICKER.as_ref() else {
        return;
    };
    let index = item.itemID as usize;
    let Some(item_index) = picker.filtered.get(index) else {
        return;
    };
    let (name, glyph) = &picker.items[*item_index];
    let selected = item.itemState.0 & 1 != 0;
    let rect = theme::rect(
        item.rcItem.left,
        item.rcItem.top,
        item.rcItem.right,
        item.rcItem.bottom,
    );
    let bg = if selected {
        theme::ACCENT_SOFT
    } else {
        theme::CARD
    };
    let fg = if selected { theme::ACCENT } else { theme::TEXT };
    theme::fill(item.hDC, rect, bg);
    let icon_box = theme::rect(rect.left + 2, rect.top, rect.left + 26, rect.bottom);
    theme::text(
        item.hDC,
        icon_box,
        glyph,
        picker.icon_font,
        fg,
        theme::TEXT_CENTER,
    );
    let label = theme::rect(rect.left + 30, rect.top, rect.right - 4, rect.bottom);
    theme::text(item.hDC, label, name, picker.font, fg, theme::TEXT_ELLIPSIS);
}

unsafe extern "system" fn dummy() {}
unsafe extern "system" fn unused_proc(_h: HWND, _m: u32, _w: WPARAM, _l: LPARAM) -> LRESULT {
    LRESULT(0)
}
