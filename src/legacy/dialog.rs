//! 표준 컨트롤(EDIT/COMBOBOX/BUTTON)로 만든 모달 폼.
//! app.manifest의 comctl32 v6 선언으로 컨트롤이 Windows 11 스타일로 그려진다.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetStockObject, SetBkMode, SetTextColor, HDC, HFONT, NULL_BRUSH, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetDlgItem, GetMessageW, GetWindowRect, GetWindowTextW, IsDialogMessageW,
    IsWindow, MessageBoxW, PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow,
    SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK, BS_AUTOCHECKBOX,
    BS_DEFPUSHBUTTON, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, HICON, MB_ICONWARNING, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE,
    SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC, WM_DESTROY, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_PAINT, WM_SETFONT, WNDCLASSW, WS_CAPTION,
    WS_CHILD, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::Win32::UI::WindowsAndMessaging::{HCURSOR, HMENU, WINDOW_EX_STYLE, WINDOW_STYLE};

use crate::audio::Device;
use crate::launcher::{self, Entry, Preset};
use crate::state::App;
use crate::theme;

const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;
const CLASS_NAME: PCWSTR = w!("ovl.form");

struct Form {
    app: *mut App,
    kind: Kind,
    saved: bool,
    scale: f32,
    font: HFONT,
}

enum Kind {
    Entry {
        index: Option<usize>,
        id: u64,
    },
    Preset {
        index: Option<usize>,
        id: u64,
        render: Vec<Option<String>>,
        capture: Vec<Option<String>>,
        current_render: Option<String>,
        current_capture: Option<String>,
    },
}

/// 단일 스레드 모달 폼의 상태. 폼은 한 번에 하나만 열린다.
static mut FORM: Option<Form> = None;

pub fn entry_dialog(
    owner: HWND,
    app: &mut App,
    index: Option<usize>,
    scale: f32,
    font: windows::Win32::Graphics::Gdi::HFONT,
) -> bool {
    let id = match index {
        Some(index) => app
            .config
            .entries
            .get(index)
            .map(|entry| entry.id)
            .unwrap_or_else(|| app.config.next_id()),
        None => app.config.next_id(),
    };
    let entry = match index {
        Some(index) => app.config.entries.get(index).cloned(),
        None => Some(Entry::new(id)),
    };
    let Some(entry) = entry else {
        return false;
    };

    unsafe {
        FORM = Some(Form {
            app: app as *mut App,
            kind: Kind::Entry { index, id },
            saved: false,
            scale,
            font,
        });
        run_form(owner, w!("위젯"), scale, font, &entry_layout(&entry), None)
    }
}

pub fn preset_dialog(
    owner: HWND,
    app: &mut App,
    index: Option<usize>,
    scale: f32,
    font: HFONT,
) -> bool {
    let next = app.config.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let id = match index {
        Some(index) => app
            .config
            .presets
            .get(index)
            .map(|preset| preset.id)
            .unwrap_or(next),
        None => next,
    };
    let preset = match index {
        Some(index) => app.config.presets.get(index).cloned(),
        None => Some(Preset {
            id,
            name: String::new(),
            icon: "\u{F6FB}".into(),
            render: None,
            render_name: String::new(),
            capture: None,
            capture_name: String::new(),
        }),
    };
    let Some(preset) = preset else {
        return false;
    };

    let mut render: Vec<Option<String>> = vec![None];
    render.extend(app.devices.iter().map(|device| Some(device.id.clone())));
    let mut capture: Vec<Option<String>> = vec![None];
    capture.extend(app.capture.iter().map(|device| Some(device.id.clone())));

    unsafe {
        FORM = Some(Form {
            app: app as *mut App,
            kind: Kind::Preset {
                index,
                id,
                render,
                capture,
                current_render: preset.render.clone(),
                current_capture: preset.capture.clone(),
            },
            saved: false,
            scale,
            font,
        });
        run_form(
            owner,
            w!("프리셋"),
            scale,
            font,
            &preset_layout(&preset),
            Some((
                app.devices.clone(),
                app.capture.clone(),
                preset.render.clone(),
                preset.capture.clone(),
            )),
        )
    }
}

struct Control {
    class: PCWSTR,
    text: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    id: i32,
    style: i32,
}

fn label(text: &str, y: f32) -> Control {
    Control {
        class: w!("STATIC"),
        text: text.into(),
        x: 8.0,
        y,
        w: 50.0,
        h: 16.0,
        id: 0,
        style: 0,
    }
}

fn edit(text: &str, y: f32, w: f32, id: i32) -> Control {
    Control {
        class: w!("EDIT"),
        text: text.into(),
        x: 60.0,
        y,
        w,
        h: 21.0,
        id,
        style: ES_AUTOHSCROLL,
    }
}

fn button(text: &str, x: f32, y: f32, w: f32, h: f32, id: i32, style: i32) -> Control {
    Control {
        class: w!("BUTTON"),
        text: text.into(),
        x,
        y,
        w,
        h,
        id,
        style,
    }
}

fn entry_layout(entry: &Entry) -> (Vec<Control>, f32) {
    let controls = vec![
        label("이름", 13.0),
        edit(&entry.label, 8.0, 220.0, 101),
        label("아이콘", 41.0),
        edit(&entry.icon, 36.0, 100.0, 102),
        button("아이콘…", 164.0, 36.0, 116.0, 21.0, 1001, 0),
        label("대상", 69.0),
        edit(&entry.target, 64.0, 148.0, 103),
        button("찾아보기", 212.0, 64.0, 68.0, 21.0, 1002, 0),
        label("인자", 97.0),
        edit(&entry.args, 92.0, 220.0, 104),
        label("작업 폴더", 125.0),
        edit(&entry.workdir, 120.0, 220.0, 105),
        button(
            "관리자 권한으로 실행",
            60.0,
            150.0,
            220.0,
            18.0,
            106,
            BS_AUTOCHECKBOX,
        ),
        button(
            "저장",
            130.0,
            176.0,
            72.0,
            22.0,
            ID_OK as i32,
            BS_DEFPUSHBUTTON,
        ),
        button("취소", 208.0, 176.0, 72.0, 22.0, ID_CANCEL as i32, 0),
    ];
    (controls, 210.0)
}

fn preset_layout(preset: &Preset) -> (Vec<Control>, f32) {
    let controls = vec![
        label("이름", 13.0),
        edit(&preset.name, 8.0, 220.0, 201),
        label("아이콘", 41.0),
        edit(&preset.icon, 36.0, 100.0, 202),
        button("아이콘…", 164.0, 36.0, 116.0, 21.0, 2001, 0),
        label("재생", 69.0),
        Control {
            class: w!("COMBOBOX"),
            text: String::new(),
            x: 60.0,
            y: 64.0,
            w: 220.0,
            h: 120.0,
            id: 203,
            style: CBS_DROPDOWNLIST | WS_VSCROLL.0 as i32,
        },
        label("녹음", 97.0),
        Control {
            class: w!("COMBOBOX"),
            text: String::new(),
            x: 60.0,
            y: 92.0,
            w: 220.0,
            h: 120.0,
            id: 204,
            style: CBS_DROPDOWNLIST | WS_VSCROLL.0 as i32,
        },
        button(
            "저장",
            130.0,
            128.0,
            72.0,
            22.0,
            ID_OK as i32,
            BS_DEFPUSHBUTTON,
        ),
        button("취소", 208.0, 128.0, 72.0, 22.0, ID_CANCEL as i32, 0),
    ];
    (controls, 162.0)
}

/// 20종 픽셀/플루언트 아이콘을 골라주는 모달 창. 파일에서 고를 수도 있다.
pub fn pick_icon(owner: HWND, scale: f32, font: HFONT) -> Option<String> {
    crate::log_line("picker open");
    unsafe {
        PICKER = Some(Picker {
            scale,
            font,
            result: None,
            cells: Vec::new(),
            pressed: None,
        });
        if !run_picker(owner) {
            return None;
        }
        PICKER.take().and_then(|picker| picker.result)
    }
}

struct Picker {
    scale: f32,
    font: HFONT,
    result: Option<String>,
    cells: Vec<(RECT, usize)>,
    pressed: Option<usize>,
}

static mut PICKER: Option<Picker> = None;
static mut PICKER_WINDOW: Option<HWND> = None;

const PICKER_ICONS: &[(&str, &str)] = &[
    ("play", "실행"),
    ("game", "게임"),
    ("games", "게임2"),
    ("chat", "채팅"),
    ("music", "음악"),
    ("video", "영상"),
    ("camera", "카메라"),
    ("mail", "메일"),
    ("globe", "웹"),
    ("code", "코드"),
    ("folder", "폴더"),
    ("star", "별"),
    ("heart", "하트"),
    ("bookmark", "북마크"),
    ("cloud", "클라우드"),
    ("link", "링크"),
    ("phone", "전화"),
    ("tv", "TV"),
    ("rocket", "로켓"),
    ("briefcase", "업무"),
];

const PICKER_CLASS: PCWSTR = w!("ovl.picker");

pub fn register_picker() {
    unsafe { register_picker_inner() }
}

unsafe fn register_picker_inner() {
    let instance = match windows::Win32::System::LibraryLoader::GetModuleHandleW(None) {
        Ok(instance) => instance,
        Err(_) => return,
    };
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(picker_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance.into(),
        hIcon: HICON(std::ptr::null_mut()),
        hCursor: HCURSOR(std::ptr::null_mut()),
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(std::ptr::null_mut()),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: PICKER_CLASS,
    };
    let reg = unsafe { RegisterClassW(&class) };
    crate::log_line(&format!("picker class reg={reg}"));
}

unsafe fn run_picker(owner: HWND) -> bool {
    let instance = match GetModuleHandleW(None) {
        Ok(instance) => instance,
        Err(_) => return false,
    };
    register_picker();

    let scale = PICKER.as_ref().map(|p| p.scale).unwrap_or(1.0);
    let width = (320.0 * scale).round() as i32;
    let height = (300.0 * scale).round() as i32;
    let hwnd = match CreateWindowExW(
        WS_EX_DLGMODALFRAME | windows::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST,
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
            crate::log_line(&format!("picker create failed: {error}"));
            return false;
        }
    };
    crate::log_line("picker created");
    theme::round_window(hwnd);

    center_on(owner, hwnd, width, height + (26.0 * scale) as i32);
    let _ = EnableWindow(owner, false);
    PICKER_WINDOW = Some(hwnd);
    let _ = SetWindowPos(
        hwnd,
        Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
        0,
        0,
        0,
        0,
        windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
            | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
    );
    let _ = EnableWindow(hwnd, true);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = ShowWindow(owner, SW_HIDE);
    let _ = SetForegroundWindow(hwnd);

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    PICKER_WINDOW = None;
    let _ = ShowWindow(owner, SW_SHOW);
    let _ = EnableWindow(owner, true);
    let _ = SetFocus(Some(owner));
    PICKER.as_ref().map(|p| p.result.is_some()).unwrap_or(false)
}

fn picker_rects(scale: f32) -> Vec<(RECT, usize)> {
    let mut cells = Vec::new();
    let cell_w = 72.0;
    let cell_h = 52.0;
    for index in 0..PICKER_ICONS.len() {
        let col = (index % 4) as f32;
        let row = (index / 4) as f32;
        let x = 8.0 + col * cell_w;
        let y = 8.0 + row * cell_h;
        cells.push((
            theme::rect(
                (x * scale).round() as i32,
                (y * scale).round() as i32,
                ((x + cell_w - 4.0) * scale).round() as i32,
                ((y + cell_h - 4.0) * scale).round() as i32,
            ),
            index,
        ));
    }
    cells
}

unsafe extern "system" fn picker_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            picker_paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_xy(lparam);
            crate::log_line(&format!(
                "picker down {x},{y} cells={}",
                PICKER.as_ref().map(|p| p.cells.len()).unwrap_or(0)
            ));
            if let Some(picker) = PICKER.as_mut() {
                let hit = picker
                    .cells
                    .iter()
                    .find(|(rect, _)| point_in(*rect, x, y))
                    .map(|(_, index)| *index);
                picker.pressed = hit;
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = mouse_xy(lparam);
            let mut chosen: Option<String> = None;
            if let Some(picker) = PICKER.as_mut() {
                if let Some(index) = picker.pressed.take() {
                    if picker
                        .cells
                        .iter()
                        .any(|(rect, i)| *i == index && point_in(*rect, x, y))
                    {
                        chosen = Some(PICKER_ICONS[index].0.to_string());
                    }
                }
            }
            if let Some(key) = chosen {
                if let Some(picker) = PICKER.as_mut() {
                    picker.result = Some(key);
                }
                let _ = DestroyWindow(hwnd);
            } else {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => LRESULT(0),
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

unsafe fn picker_paint(hwnd: HWND) {
    let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
    let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
    let w = client.right;
    let h = client.bottom;

    let mem = windows::Win32::Graphics::Gdi::CreateCompatibleDC(Some(hdc));
    let bmp = windows::Win32::Graphics::Gdi::CreateCompatibleBitmap(hdc, w, h);
    let old = windows::Win32::Graphics::Gdi::SelectObject(
        mem,
        windows::Win32::Graphics::Gdi::HGDIOBJ(bmp.0),
    );

    theme::fill(mem, client, theme::SURFACE);

    if let Some(picker) = PICKER.as_mut() {
        let scale = picker.scale;
        let icon_font = theme::icon_font((18.0 * scale).round() as i32);
        picker.cells = picker_rects(scale);
        let cells = picker.cells.clone();
        for (rect, index) in cells.iter() {
            let down = picker.pressed == Some(*index);
            let bg = if down {
                theme::CONTROL_PRESSED
            } else {
                theme::CARD
            };
            theme::round_frame(mem, *rect, (6.0 * scale).round() as i32, theme::BORDER, bg);
            let (key, label) = PICKER_ICONS[*index];
            let glyph = icon_glyph(key);
            let icon_area = theme::rect(
                rect.left,
                rect.top + (4.0 * scale) as i32,
                rect.right,
                rect.top + (30.0 * scale) as i32,
            );
            theme::text(
                mem,
                icon_area,
                glyph,
                icon_font,
                theme::TEXT,
                theme::TEXT_CENTER,
            );
            let label_area = theme::rect(
                rect.left,
                rect.bottom - (18.0 * scale) as i32,
                rect.right,
                rect.bottom,
            );
            theme::text(
                mem,
                label_area,
                label,
                picker.font,
                theme::TEXT_SECONDARY,
                theme::TEXT_CENTER,
            );
        }
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::DeleteObject(icon_font.into());
        }
    }

    let _ = windows::Win32::Graphics::Gdi::BitBlt(
        hdc,
        0,
        0,
        w,
        h,
        Some(mem),
        0,
        0,
        windows::Win32::Graphics::Gdi::SRCCOPY,
    );
    windows::Win32::Graphics::Gdi::SelectObject(mem, windows::Win32::Graphics::Gdi::HGDIOBJ(old.0));
    let _ = windows::Win32::Graphics::Gdi::DeleteObject(bmp.into());
    let _ = windows::Win32::Graphics::Gdi::DeleteDC(mem);
    let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
}

fn icon_glyph(key: &str) -> &'static str {
    const TABLE: &[(&str, &str)] = &[
        ("play", "\u{F606}"),
        ("game", "\u{EEB9}"),
        ("games", "\u{F451}"),
        ("chat", "\u{F287}"),
        ("music", "\u{E855}"),
        ("video", "\u{F84D}"),
        ("camera", "\u{F255}"),
        ("mail", "\u{F507}"),
        ("globe", "\u{F45B}"),
        ("code", "\u{F2F0}"),
        ("folder", "\u{F419}"),
        ("star", "\u{F710}"),
        ("heart", "\u{F47A}"),
        ("bookmark", "\u{F1F6}"),
        ("cloud", "\u{F2E5}"),
        ("link", "\u{F4E5}"),
        ("phone", "\u{F5E1}"),
        ("tv", "\u{EDC3}"),
        ("rocket", "\u{F678}"),
        ("briefcase", "\u{F1FD}"),
    ];
    TABLE
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, glyph)| *glyph)
        .unwrap_or("\u{F606}")
}

fn point_in(rect: RECT, x: i32, y: i32) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    let raw = lparam.0 as u32;
    (
        (raw & 0xFFFF) as u16 as i16 as i32,
        ((raw >> 16) & 0xFFFF) as u16 as i16 as i32,
    )
}

unsafe fn run_form(
    owner: HWND,
    title: PCWSTR,
    scale: f32,
    font: HFONT,
    layout: &(Vec<Control>, f32),
    combos: Option<(Vec<Device>, Vec<Device>, Option<String>, Option<String>)>,
) -> bool {
    let instance = match GetModuleHandleW(None) {
        Ok(instance) => instance,
        Err(_) => {
            FORM = None;
            return false;
        }
    };

    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(form_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance.into(),
        hIcon: HICON(std::ptr::null_mut()),
        hCursor: HCURSOR(std::ptr::null_mut()),
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(std::ptr::null_mut()),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: CLASS_NAME,
    };
    if RegisterClassW(&class) == 0 {
        crate::log_line(&format!("form class register failed: {:?}", unsafe {
            windows::Win32::Foundation::GetLastError()
        }));
    }

    let width = (300.0 * scale).round() as i32;
    let height = (layout.1 * scale).round() as i32 + (26.0 * scale).round() as i32;
    let hwnd = match CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        CLASS_NAME,
        title,
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        0,
        0,
        width,
        height,
        Some(owner),
        None,
        Some(instance.into()),
        None,
    ) {
        Ok(hwnd) => {
            theme::round_window(hwnd);
            crate::log_line("form window created");
            hwnd
        }
        Err(error) => {
            crate::log_line(&format!("form create failed: {error}"));
            FORM = None;
            return false;
        }
    };

    for control in layout.0.iter() {
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(control.style as u32);
        let class_name = control.class;
        let text = HSTRING::from(control.text.as_str());
        if let Ok(child) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            &text,
            style,
            (control.x * scale).round() as i32,
            (control.y * scale).round() as i32,
            (control.w * scale).round() as i32,
            (control.h * scale).round() as i32,
            Some(hwnd),
            Some(HMENU(control.id as isize as *mut core::ffi::c_void)),
            Some(instance.into()),
            None,
        ) {
            let _ = SendMessageW(
                child,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
    }

    if let Some((render, capture, current_render, current_capture)) = combos {
        fill_combo(hwnd, 203, &render, current_render.as_deref());
        fill_combo(hwnd, 204, &capture, current_capture.as_deref());
    }

    for id in [101, 201] {
        if let Ok(first) = GetDlgItem(Some(hwnd), id) {
            let _ = SetFocus(Some(first));
        }
    }
    for (combo_id, edit_id) in [(107, 102), (207, 202)] {
        if let Ok(combo) = GetDlgItem(Some(hwnd), combo_id) {
            for (key, label) in PICKER_ICONS.iter() {
                let text = HSTRING::from(format!("{label} ({key})"));
                SendMessageW(
                    combo,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(text.as_ptr() as isize)),
                );
            }
            if let Ok(edit) = GetDlgItem(Some(hwnd), edit_id) {
                let mut buffer = [0u16; 128];
                let len = GetWindowTextW(edit, &mut buffer);
                let current = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
                if let Some(index) = PICKER_ICONS.iter().position(|(k, _)| *k == current) {
                    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None);
                }
            }
        }
    }

    center_on(owner, hwnd, width, height);
    let _ = EnableWindow(owner, false);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = BringWindowToTop(hwnd);

    let mut msg = MSG::default();
    crate::log_line("form loop start");
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if IsDialogMessageW(hwnd, &msg).as_bool() {
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let _ = EnableWindow(owner, true);
    let _ = SetFocus(Some(owner));

    match FORM.take() {
        Some(form) => form.saved,
        None => false,
    }
}

unsafe fn fill_combo(hwnd: HWND, id: i32, devices: &[Device], current: Option<&str>) {
    let Ok(combo) = GetDlgItem(Some(hwnd), id) else {
        return;
    };
    let mut selected = 0;
    let none_text = HSTRING::from("없음");
    SendMessageW(
        combo,
        CB_ADDSTRING,
        None,
        Some(LPARAM(none_text.as_ptr() as isize)),
    );
    for (index, device) in devices.iter().enumerate() {
        let text = HSTRING::from(device.name.as_str());
        SendMessageW(
            combo,
            CB_ADDSTRING,
            None,
            Some(LPARAM(text.as_ptr() as isize)),
        );
        if current.map(|id| id == device.id).unwrap_or(false) {
            selected = index + 1;
        }
    }
    if current.is_none() {
        selected = 0;
    }
    let text = HSTRING::from("없음");
    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(selected)), None);
    let _ = text;
}

unsafe extern "system" fn form_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if crate::picker::is_picker(hwnd) {
        return crate::picker::picker_proc(hwnd, msg, wparam, lparam);
    }
    if PICKER_WINDOW == Some(hwnd) {
        return picker_proc(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_CREATE => LRESULT(0),
        WM_ERASEBKGND => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            theme::fill(hdc, client, theme::SURFACE);
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            unsafe {
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, theme::cref(theme::TEXT));
            }
            LRESULT(GetStockObject(NULL_BRUSH).0 as isize)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            if id >= 1000 {
                crate::log_line(&format!("form cmd {id}"));
            }
            match id {
                ID_OK => {
                    if let Some(form) = FORM.as_mut() {
                        if collect(form, hwnd) {
                            form.saved = true;
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    LRESULT(0)
                }
                ID_CANCEL => {
                    let _ = DestroyWindow(hwnd);
                    LRESULT(0)
                }
                1001 | 2001 => {
                    let (scale, font) = match FORM.as_ref() {
                        Some(form) => (form.scale, form.font),
                        None => return LRESULT(0),
                    };
                    if let Some(icon) = crate::picker::pick_icon(hwnd, scale, font) {
                        let target = if id == 1001 { 102 } else { 202 };
                        if let Ok(edit) = GetDlgItem(Some(hwnd), target) {
                            let _ = SetWindowTextW(edit, &HSTRING::from(icon.as_str()));
                        }
                    }
                    LRESULT(0)
                }
                107 | 207 => {
                    let hi = ((wparam.0 >> 16) & 0xFFFF) as u32;
                    if hi == 1 {
                        let sel = combo_sel(hwnd, id as i32);
                        let edit_id = if id == 107 { 102 } else { 202 };
                        if let Some((key, _)) = PICKER_ICONS.get(sel) {
                            if let Ok(edit) = GetDlgItem(Some(hwnd), edit_id) {
                                let _ = SetWindowTextW(edit, &HSTRING::from(*key));
                            }
                        }
                    }
                    LRESULT(0)
                }
                1003 | 2003 => {
                    if let Some(path) = launcher::pick_icon() {
                        let target = if id == 1003 { 102 } else { 202 };
                        if let Ok(edit) = GetDlgItem(Some(hwnd), target) {
                            let _ = SetWindowTextW(edit, &HSTRING::from(path.as_str()));
                        }
                    }
                    LRESULT(0)
                }
                1002 => {
                    if let Some(path) = launcher::pick_file() {
                        if let Ok(edit) = GetDlgItem(Some(hwnd), 103) {
                            let _ = SetWindowTextW(edit, &HSTRING::from(path.as_str()));
                        }
                    }
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn collect(form: &mut Form, hwnd: HWND) -> bool {
    let app = &mut *form.app;
    match &mut form.kind {
        Kind::Entry { index, id } => {
            let label_text = field_text(hwnd, 101);
            let target = field_text(hwnd, 103);
            if target.trim().is_empty() {
                MessageBoxW(
                    Some(hwnd),
                    w!("대상을 입력하세요"),
                    w!("위젯"),
                    MB_ICONWARNING,
                );
                return false;
            }
            let entry = Entry {
                id: *id,
                label: if label_text.trim().is_empty() {
                    "이름 없음".into()
                } else {
                    label_text.trim().to_string()
                },
                icon: field_text(hwnd, 102),
                target: target.trim().to_string(),
                args: field_text(hwnd, 104),
                workdir: field_text(hwnd, 105),
                run_as_admin: send(hwnd, 106, BM_GETCHECK) != 0,
            };
            match *index {
                Some(index) if index < app.config.entries.len() => {
                    app.config.entries[index] = entry;
                }
                _ => app.config.entries.push(entry),
            }
            app.config.save();
            true
        }
        Kind::Preset {
            index,
            id,
            render,
            capture,
            ..
        } => {
            let name = field_text(hwnd, 201);
            if name.trim().is_empty() {
                MessageBoxW(
                    Some(hwnd),
                    w!("프리셋 이름을 입력하세요"),
                    w!("프리셋"),
                    MB_ICONWARNING,
                );
                return false;
            }
            let render_id = render.get(combo_sel(hwnd, 203)).cloned().flatten();
            let capture_id = capture.get(combo_sel(hwnd, 204)).cloned().flatten();
            let preset = Preset {
                id: *id,
                name: name.trim().to_string(),
                icon: field_text(hwnd, 202),
                render: render_id.clone(),
                render_name: device_name(&app.devices, render_id.as_deref()),
                capture: capture_id.clone(),
                capture_name: device_name(&app.capture, capture_id.as_deref()),
            };
            match *index {
                Some(index) if index < app.config.presets.len() => {
                    app.config.presets[index] = preset;
                }
                _ => app.config.presets.push(preset),
            }
            app.config.save();
            true
        }
    }
}

fn device_name(devices: &[Device], id: Option<&str>) -> String {
    match id {
        None => String::new(),
        Some(id) => devices
            .iter()
            .find(|device| device.id == id)
            .map(|device| device.name.clone())
            .unwrap_or_else(|| "오프라인".into()),
    }
}

unsafe fn field_text(hwnd: HWND, id: i32) -> String {
    let Ok(edit) = GetDlgItem(Some(hwnd), id) else {
        return String::new();
    };
    let mut buffer = [0u16; 512];
    let len = GetWindowTextW(edit, &mut buffer);
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

unsafe fn send(hwnd: HWND, id: i32, msg: u32) -> isize {
    let Ok(control) = GetDlgItem(Some(hwnd), id) else {
        return 0;
    };
    SendMessageW(control, msg, None, None).0
}

unsafe fn combo_sel(hwnd: HWND, id: i32) -> usize {
    send(hwnd, id, CB_GETCURSEL).max(0) as usize
}

unsafe fn center_on(owner: HWND, hwnd: HWND, width: i32, height: i32) {
    let mut rect = windows::Win32::Foundation::RECT::default();
    if GetWindowRect(owner, &mut rect).is_err() {
        return;
    }
    let x = rect.left + ((rect.right - rect.left) - width) / 2;
    let y = rect.top + ((rect.bottom - rect.top) - height) / 3;
    let _ = SetWindowPos(
        hwnd,
        None,
        x.max(0),
        y.max(0),
        width,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
