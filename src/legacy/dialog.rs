//! 표준 컨트롤(EDIT/COMBOBOX/BUTTON)로 만든 모달 폼.
//! 매니페스트에 comctl32 v6를 쓰지 않으므로 컨트롤이 95 클래식으로 그려진다.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetSysColorBrush, COLOR_BTNFACE, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetDlgItem,
    GetMessageW, GetWindowRect, GetWindowTextW, IsDialogMessageW, IsWindow, MessageBoxW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CS_HREDRAW, CS_VREDRAW,
    ES_AUTOHSCROLL, HICON, MB_ICONWARNING, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_COMMAND,
    WM_CREATE, WM_DESTROY, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::Win32::UI::WindowsAndMessaging::{HCURSOR, HMENU, WINDOW_EX_STYLE, WINDOW_STYLE};

use crate::audio::Device;
use crate::launcher::{self, Entry, Preset};
use crate::state::App;

const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;
const CLASS_NAME: PCWSTR = w!("ovl.form");

struct Form {
    app: *mut App,
    kind: Kind,
    saved: bool,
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
        edit(&entry.icon, 36.0, 148.0, 102),
        button("파일…", 212.0, 36.0, 68.0, 21.0, 1001, 0),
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
        edit(&preset.icon, 36.0, 148.0, 202),
        button("파일…", 212.0, 36.0, 68.0, 21.0, 2001, 0),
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
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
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
        if !IsWindow(Some(hwnd)).as_bool() {
            break;
        }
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
    match msg {
        WM_CREATE => LRESULT(0),
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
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
                    if let Some(path) = launcher::pick_icon() {
                        let target = if id == 1001 { 102 } else { 202 };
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
