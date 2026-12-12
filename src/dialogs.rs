use std::sync::OnceLock;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnableWindow, GetDlgItem,
    GetMessageW, GetWindowLongPtrW, GetWindowTextW, IsDialogMessageW, IsWindow, RegisterClassW,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_DESTROY, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::app::App;
use crate::launcher::{Entry, Preset};

const ID_NAME: usize = 100;
const ID_TARGET: usize = 101;
const ID_ICON: usize = 102;
const ID_ARGS: usize = 103;
const ID_RENDER: usize = 104;
const ID_CAPTURE: usize = 105;
const ID_BROWSE_TARGET: usize = 110;
const ID_BROWSE_ICON: usize = 111;
const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;
const ID_LIST: usize = 120;
const ID_ADD: usize = 121;
const ID_EDIT: usize = 122;
const ID_DELETE: usize = 123;
const ID_CLOSE: usize = 124;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Entry,
    Preset,
    EntryList,
    PresetList,
}

struct State {
    app: *mut App,
    mode: Mode,
    index: Option<usize>,
    render_ids: Vec<Option<String>>,
    capture_ids: Vec<Option<String>>,
}

static CLASS_READY: OnceLock<bool> = OnceLock::new();

fn ensure_class() {
    CLASS_READY.get_or_init(|| unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dialog_proc),
            hInstance: instance.into(),
            lpszClassName: w!("ovl_dialog"),
            ..Default::default()
        };
        RegisterClassW(&class);
        true
    });
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn create(
    control: &str,
    text: &str,
    style: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: HWND,
    id: usize,
) -> HWND {
    let class = wide(control);
    let text_w = wide(text);
    CreateWindowExW(
        Default::default(),
        PCWSTR::from_raw(class.as_ptr()),
        PCWSTR::from_raw(text_w.as_ptr()),
        style,
        x,
        y,
        w,
        h,
        Some(parent),
        Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut core::ffi::c_void)),
        Some(GetModuleHandleW(None).unwrap_or_default().into()),
        None,
    )
    .unwrap_or_default()
}

fn get_text(hwnd: HWND) -> String {
    let mut buffer = [0u16; 1024];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

pub fn show_entry(app: &mut App, index: Option<usize>) {
    open_dialog(app, Mode::Entry, index.filter(|i| *i < app.config.entries.len()));
}

pub fn show_preset(app: &mut App, index: Option<usize>) {
    open_dialog(app, Mode::Preset, index.filter(|i| *i < app.config.presets.len()));
}

pub fn show_entry_list(app: &mut App) {
    open_dialog(app, Mode::EntryList, None);
}

pub fn show_preset_list(app: &mut App) {
    open_dialog(app, Mode::PresetList, None);
}

fn open_dialog(app: &mut App, mode: Mode, index: Option<usize>) {
    ensure_class();
    let title = match mode {
        Mode::Entry => "위젯",
        Mode::Preset => "프리셋",
        Mode::EntryList => "위젯 관리",
        Mode::PresetList => "프리셋 관리",
    };
    let (width, height) = match mode {
        Mode::Entry => (380, 210),
        Mode::Preset => (380, 190),
        Mode::EntryList => (340, 240),
        Mode::PresetList => (340, 240),
    };

    let mut state = Box::new(State {
        app: app as *mut App,
        mode,
        index,
        render_ids: Vec::new(),
        capture_ids: Vec::new(),
    });
    let param = &mut *state as *mut State;

    unsafe {
        let parent = app.hwnd;
        let mut point = windows::Win32::Foundation::POINT { x: 0, y: 0 };
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point);
        let mut wa = windows::Win32::Foundation::RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            windows::Win32::UI::WindowsAndMessaging::SPI_GETWORKAREA,
            0,
            Some(&mut wa as *mut _ as *mut core::ffi::c_void),
            Default::default(),
        );
        let x = (wa.right - width) / 2;
        let y = (wa.bottom - height) / 2;

        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            w!("ovl_dialog"),
            &windows::core::HSTRING::from(title),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            width,
            height,
            Some(parent),
            None,
            Some(GetModuleHandleW(None).unwrap_or_default().into()),
            Some(param as *const core::ffi::c_void),
        );
        let Ok(hwnd) = hwnd else { return };

        let _ = EnableWindow(parent, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if IsDialogMessageW(hwnd, &message).as_bool() {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
            if !IsWindow(hwnd).as_bool() {
                break;
            }
        }
        let _ = EnableWindow(parent, true);
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(parent);
    }
    drop(Box::from_raw(state.as_mut() as *mut State));
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    let state = if ptr.is_null() { None } else { Some(&mut *ptr) };

    match msg {
        WM_CREATE => {
            let create_struct = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let state_ptr = create_struct.lpCreateParams as *mut State;
            if state_ptr.is_null() {
                return LRESULT(-1);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            let state = &mut *state_ptr;
            let font = windows::Win32::Graphics::Gdi::GetStockObject(
                windows::Win32::Graphics::Gdi::DEFAULT_GUI_FONT,
            );

            match state.mode {
                Mode::Entry => {
                    create("STATIC", "이름", WS_CHILD | WS_VISIBLE, 12, 16, 40, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 60, 14, 290, 22, hwnd, ID_NAME);
                    create("STATIC", "대상", WS_CHILD | WS_VISIBLE, 12, 48, 40, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 60, 46, 210, 22, hwnd, ID_TARGET);
                    create("BUTTON", "...", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 278, 46, 72, 22, hwnd, ID_BROWSE_TARGET);
                    create("STATIC", "아이콘", WS_CHILD | WS_VISIBLE, 12, 80, 40, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 60, 78, 210, 22, hwnd, ID_ICON);
                    create("BUTTON", "파일", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 278, 78, 72, 22, hwnd, ID_BROWSE_ICON);
                    create("STATIC", "인자", WS_CHILD | WS_VISIBLE, 12, 112, 40, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 60, 110, 290, 22, hwnd, ID_ARGS);
                    create("BUTTON", "확인", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 190, 146, 72, 24, hwnd, ID_OK);
                    create("BUTTON", "취소", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 270, 146, 72, 24, hwnd, ID_CANCEL);

                    if let Some(index) = state.index {
                        if let Some(entry) = (*state.app).config.entries.get(index) {
                            SetWindowTextW(GetDlgItem(hwnd, ID_NAME as i32).unwrap_or_default(), &windows::core::HSTRING::from(entry.label.clone()));
                            SetWindowTextW(GetDlgItem(hwnd, ID_TARGET as i32).unwrap_or_default(), &windows::core::HSTRING::from(entry.target.clone()));
                            SetWindowTextW(GetDlgItem(hwnd, ID_ICON as i32).unwrap_or_default(), &windows::core::HSTRING::from(entry.icon.clone()));
                            SetWindowTextW(GetDlgItem(hwnd, ID_ARGS as i32).unwrap_or_default(), &windows::core::HSTRING::from(entry.args.clone()));
                        }
                    }
                }
                Mode::Preset => {
                    create("STATIC", "이름", WS_CHILD | WS_VISIBLE, 12, 16, 40, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 60, 14, 290, 22, hwnd, ID_NAME);
                    create("STATIC", "재생", WS_CHILD | WS_VISIBLE, 12, 48, 40, 18, hwnd, 0);
                    create("COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0x0003), 60, 46, 290, 200, hwnd, ID_RENDER);
                    create("STATIC", "녹음", WS_CHILD | WS_VISIBLE, 12, 80, 40, 18, hwnd, 0);
                    create("COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0x0003), 60, 78, 290, 200, hwnd, ID_CAPTURE);
                    create("BUTTON", "확인", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 190, 126, 72, 24, hwnd, ID_OK);
                    create("BUTTON", "취소", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 270, 126, 72, 24, hwnd, ID_CANCEL);

                    let devices = crate::audio::list_devices(crate::audio::Flow::Render);
                    let capture = crate::audio::list_devices(crate::audio::Flow::Capture);
                    let combo = GetDlgItem(hwnd, ID_RENDER as i32).unwrap_or_default();
                    let item = windows::core::HSTRING::from("없음");
                    SendMessageW(combo, 0x0143, Some(WPARAM(0)), Some(LPARAM(item.as_ptr() as isize)));
                    state.render_ids.push(None);
                    for device in devices {
                        let text = windows::core::HSTRING::from(device.name.clone());
                        SendMessageW(combo, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
                        state.render_ids.push(Some(device.id));
                    }
                    let combo = GetDlgItem(hwnd, ID_CAPTURE as i32).unwrap_or_default();
                    let item = windows::core::HSTRING::from("없음");
                    SendMessageW(combo, 0x0143, Some(WPARAM(0)), Some(LPARAM(item.as_ptr() as isize)));
                    state.capture_ids.push(None);
                    for device in capture {
                        let text = windows::core::HSTRING::from(device.name.clone());
                        SendMessageW(combo, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
                        state.capture_ids.push(Some(device.id));
                    }

                    if let Some(index) = state.index {
                        if let Some(preset) = (*state.app).config.presets.get(index) {
                            SetWindowTextW(GetDlgItem(hwnd, ID_NAME as i32).unwrap_or_default(), &windows::core::HSTRING::from(preset.name.clone()));
                            let render_index = preset.render.as_ref().and_then(|id| state.render_ids.iter().position(|v| v.as_ref() == Some(id))).unwrap_or(0);
                            let capture_index = preset.capture.as_ref().and_then(|id| state.capture_ids.iter().position(|v| v.as_ref() == Some(id))).unwrap_or(0);
                            SendMessageW(GetDlgItem(hwnd, ID_RENDER as i32).unwrap_or_default(), 0x014E, Some(WPARAM(render_index)), Some(LPARAM(0)));
                            SendMessageW(GetDlgItem(hwnd, ID_CAPTURE as i32).unwrap_or_default(), 0x014E, Some(WPARAM(capture_index)), Some(LPARAM(0)));
                        }
                    }
                }
                Mode::EntryList | Mode::PresetList => {
                    create("LISTBOX", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0x0020), 10, 10, 320, 160, hwnd, ID_LIST);
                    create("BUTTON", "추가", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 10, 180, 70, 24, hwnd, ID_ADD);
                    create("BUTTON", "수정", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 86, 180, 70, 24, hwnd, ID_EDIT);
                    create("BUTTON", "삭제", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 162, 180, 70, 24, hwnd, ID_DELETE);
                    create("BUTTON", "닫기", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 248, 180, 70, 24, hwnd, ID_CLOSE);
                    fill_list(hwnd, state);
                }
            }

            for id in [ID_NAME, ID_TARGET, ID_ICON, ID_ARGS, ID_RENDER, ID_CAPTURE, ID_LIST, ID_ADD, ID_EDIT, ID_DELETE, ID_CLOSE, ID_OK, ID_CANCEL] {
                if let Ok(control) = GetDlgItem(hwnd, id as i32) {
                    SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if let Some(state) = state {
                match id {
                    ID_BROWSE_TARGET => {
                        if let Some(path) = crate::launcher::pick_file() {
                            let control = GetDlgItem(hwnd, ID_TARGET as i32).unwrap_or_default();
                            SetWindowTextW(control, &windows::core::HSTRING::from(path));
                        }
                    }
                    ID_BROWSE_ICON => {
                        if let Some(path) = crate::launcher::pick_icon() {
                            let control = GetDlgItem(hwnd, ID_ICON as i32).unwrap_or_default();
                            SetWindowTextW(control, &windows::core::HSTRING::from(path));
                        }
                    }
                    ID_OK => {
                        save(state, hwnd);
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_CANCEL | ID_CLOSE => {
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_ADD => {
                        let app = &mut *state.app;
                        match state.mode {
                            Mode::EntryList => crate::dialogs::show_entry(app, None),
                            _ => crate::dialogs::show_preset(app, None),
                        }
                        fill_list(hwnd, state);
                    }
                    ID_EDIT => {
                        let selection = SendMessageW(GetDlgItem(hwnd, ID_LIST as i32).unwrap_or_default(), 0x0188, Some(WPARAM(0)), Some(LPARAM(0)));
                        if selection.0 >= 0 {
                            let app = &mut *state.app;
                            match state.mode {
                                Mode::EntryList => crate::dialogs::show_entry(app, Some(selection.0 as usize)),
                                _ => crate::dialogs::show_preset(app, Some(selection.0 as usize)),
                            }
                            fill_list(hwnd, state);
                        }
                    }
                    ID_DELETE => {
                        let selection = SendMessageW(GetDlgItem(hwnd, ID_LIST as i32).unwrap_or_default(), 0x0188, Some(WPARAM(0)), Some(LPARAM(0)));
                        if selection.0 >= 0 {
                            let app = &mut *state.app;
                            match state.mode {
                                Mode::EntryList => {
                                    app.config.entries.remove(selection.0 as usize);
                                }
                                _ => {
                                    app.config.presets.remove(selection.0 as usize);
                                }
                            }
                            app.config.save();
                            fill_list(hwnd, state);
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn fill_list(hwnd: HWND, state: &mut State) {
    let list = GetDlgItem(hwnd, ID_LIST as i32).unwrap_or_default();
    SendMessageW(list, 0x014B, Some(WPARAM(0)), Some(LPARAM(0)));
    let app = &*state.app;
    match state.mode {
        Mode::EntryList => {
            for entry in &app.config.entries {
                let text = windows::core::HSTRING::from(entry.label.clone());
                SendMessageW(list, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
            }
        }
        _ => {
            for preset in &app.config.presets {
                let text = windows::core::HSTRING::from(preset.name.clone());
                SendMessageW(list, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
            }
        }
    }
}

unsafe fn save(state: &mut State, hwnd: HWND) {
    let app = &mut *state.app;
    match state.mode {
        Mode::Entry => {
            let name = get_text(GetDlgItem(hwnd, ID_NAME as i32).unwrap_or_default());
            let target = get_text(GetDlgItem(hwnd, ID_TARGET as i32).unwrap_or_default());
            let icon = get_text(GetDlgItem(hwnd, ID_ICON as i32).unwrap_or_default());
            let args = get_text(GetDlgItem(hwnd, ID_ARGS as i32).unwrap_or_default());
            if target.trim().is_empty() {
                return;
            }
            let id = state
                .index
                .and_then(|index| app.config.entries.get(index))
                .map(|entry| entry.id)
                .unwrap_or_else(|| app.config.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1);
            let entry = Entry {
                id,
                label: if name.trim().is_empty() { "이름 없음".into() } else { name.trim().to_string() },
                icon,
                target,
                args,
                workdir: String::new(),
                run_as_admin: false,
            };
            match state.index {
                Some(index) if index < app.config.entries.len() => app.config.entries[index] = entry,
                _ => app.config.entries.push(entry),
            }
        }
        Mode::Preset => {
            let name = get_text(GetDlgItem(hwnd, ID_NAME as i32).unwrap_or_default());
            let render_index = SendMessageW(GetDlgItem(hwnd, ID_RENDER as i32).unwrap_or_default(), 0x0147, Some(WPARAM(0)), Some(LPARAM(0))).0 as usize;
            let capture_index = SendMessageW(GetDlgItem(hwnd, ID_CAPTURE as i32).unwrap_or_default(), 0x0147, Some(WPARAM(0)), Some(LPARAM(0))).0 as usize;
            let render = state.render_ids.get(render_index).cloned().flatten();
            let capture = state.capture_ids.get(capture_index).cloned().flatten();
            let render_name = render
                .as_ref()
                .and_then(|id| crate::audio::list_devices(crate::audio::Flow::Render).into_iter().find(|d| &d.id == id))
                .map(|d| d.name)
                .unwrap_or_default();
            let capture_name = capture
                .as_ref()
                .and_then(|id| crate::audio::list_devices(crate::audio::Flow::Capture).into_iter().find(|d| &d.id == id))
                .map(|d| d.name)
                .unwrap_or_default();
            if name.trim().is_empty() {
                return;
            }
            let id = state
                .index
                .and_then(|index| app.config.presets.get(index))
                .map(|preset| preset.id)
                .unwrap_or_else(|| app.config.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1);
            let preset = Preset {
                id,
                name: name.trim().to_string(),
                icon: String::new(),
                render,
                render_name,
                capture,
                capture_name,
            };
            match state.index {
                Some(index) if index < app.config.presets.len() => app.config.presets[index] = preset,
                _ => app.config.presets.push(preset),
            }
        }
        _ => {}
    }
    app.config.save();
    let _ = crate::app::refresh(app);
}
