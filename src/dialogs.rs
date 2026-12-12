use std::sync::OnceLock;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, LoadCursorW, DispatchMessageW, GetDlgItem, GetMessageW,
    GetWindowLongPtrW, GetWindowTextW, IsDialogMessageW, IsWindow, RegisterClassW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW,
    CS_VREDRAW, GWLP_USERDATA, HMENU, MSG, SW_SHOW, WM_CREATE, WM_DESTROY, WM_CLOSE, WM_COMMAND,
    WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WINDOW_STYLE, IDC_ARROW,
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
const ID_LIST: usize = 120;
const ID_ADD: usize = 121;
const ID_EDIT: usize = 122;
const ID_DELETE: usize = 123;
const ID_CLOSE: usize = 124;
const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;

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
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        true
    });
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ctl(parent: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(Some(parent), id as i32).unwrap_or_default() }
}

fn set_text(parent: HWND, id: usize, value: &str) {
    unsafe {
        let control = ctl(parent, id);
        if !control.is_invalid() {
            let _ = SetWindowTextW(control, &windows::core::HSTRING::from(value));
        }
    }
}

fn get_text(parent: HWND, id: usize) -> String {
    let mut buffer = [0u16; 1024];
    let control = ctl(parent, id);
    let len = unsafe { GetWindowTextW(control, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

unsafe fn create(
    class: &str,
    text: &str,
    style: WINDOW_STYLE,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: HWND,
    id: usize,
) -> HWND {
    let class = wide(class);
    let text = wide(text);
    CreateWindowExW(
        Default::default(),
        PCWSTR::from_raw(class.as_ptr()),
        PCWSTR::from_raw(text.as_ptr()),
        style,
        x,
        y,
        w,
        h,
        Some(parent),
        Some(HMENU(id as *mut core::ffi::c_void)),
        Some(GetModuleHandleW(None).unwrap_or_default().into()),
        None,
    )
    .unwrap_or_default()
}

fn combo_add(combo: HWND, text: &str) {
    let text = windows::core::HSTRING::from(text);
    unsafe {
        SendMessageW(combo, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
    }
}

fn combo_select(combo: HWND, index: usize) {
    unsafe {
        SendMessageW(combo, 0x014E, Some(WPARAM(index)), Some(LPARAM(0)));
    }
}

fn combo_index(combo: HWND) -> usize {
    unsafe { SendMessageW(combo, 0x0147, Some(WPARAM(0)), Some(LPARAM(0))).0 as usize }
}

fn list_add(list: HWND, text: &str) {
    let text = windows::core::HSTRING::from(text);
    unsafe {
        SendMessageW(list, 0x0143, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
    }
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
        Mode::Entry => (390, 210),
        Mode::Preset => (390, 190),
        _ => (350, 250),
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
        let mut wa = windows::Win32::Foundation::RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            windows::Win32::UI::WindowsAndMessaging::SPI_GETWORKAREA,
            0,
            Some(&mut wa as *mut _ as *mut core::ffi::c_void),
            Default::default(),
        );
        let x = (wa.right - width) / 2;
        let y = (wa.bottom - height) / 2;

        let class = wide("ovl_dialog");
        let title_w = wide(title);
        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            PCWSTR::from_raw(class.as_ptr()),
            PCWSTR::from_raw(title_w.as_ptr()),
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
        let Ok(hwnd) = hwnd else {
            crate::log_line(&format!("dialog create failed: {:?}", hwnd.err()));
            return;
        };
        crate::log_line("dialog created");

        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if IsDialogMessageW(hwnd, &message).as_bool() {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
            if IsWindow(Some(hwnd)).as_bool() == false {
                break;
            }
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(parent);
    }
    drop(state);
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;

    match msg {
        WM_CREATE => {
            let create_struct = &*(lparam.0 as *const CREATESTRUCTW);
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
                    create("STATIC", "이름", WS_CHILD | WS_VISIBLE, 12, 16, 44, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 62, 14, 300, 22, hwnd, ID_NAME);
                    create("STATIC", "대상", WS_CHILD | WS_VISIBLE, 12, 48, 44, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 62, 46, 220, 22, hwnd, ID_TARGET);
                    create("BUTTON", "...", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 290, 46, 72, 22, hwnd, ID_BROWSE_TARGET);
                    create("STATIC", "아이콘", WS_CHILD | WS_VISIBLE, 12, 80, 44, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 62, 78, 220, 22, hwnd, ID_ICON);
                    create("BUTTON", "파일", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 290, 78, 72, 22, hwnd, ID_BROWSE_ICON);
                    create("STATIC", "인자", WS_CHILD | WS_VISIBLE, 12, 112, 44, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 62, 110, 300, 22, hwnd, ID_ARGS);
                    create("BUTTON", "확인", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 210, 146, 72, 24, hwnd, ID_OK);
                    create("BUTTON", "취소", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 290, 146, 72, 24, hwnd, ID_CANCEL);

                    if let Some(index) = state.index {
                        let app = &*state.app;
                        if let Some(entry) = app.config.entries.get(index) {
                            set_text(hwnd, ID_NAME, &entry.label);
                            set_text(hwnd, ID_TARGET, &entry.target);
                            set_text(hwnd, ID_ICON, &entry.icon);
                            set_text(hwnd, ID_ARGS, &entry.args);
                        }
                    }
                }
                Mode::Preset => {
                    create("STATIC", "이름", WS_CHILD | WS_VISIBLE, 12, 16, 44, 18, hwnd, 0);
                    create("EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP, 62, 14, 300, 22, hwnd, ID_NAME);
                    create("STATIC", "재생", WS_CHILD | WS_VISIBLE, 12, 48, 44, 18, hwnd, 0);
                    create("COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x0003), 62, 46, 300, 200, hwnd, ID_RENDER);
                    create("STATIC", "녹음", WS_CHILD | WS_VISIBLE, 12, 80, 44, 18, hwnd, 0);
                    create("COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x0003), 62, 78, 300, 200, hwnd, ID_CAPTURE);
                    create("BUTTON", "확인", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 210, 126, 72, 24, hwnd, ID_OK);
                    create("BUTTON", "취소", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 290, 126, 72, 24, hwnd, ID_CANCEL);

                    let render = ctl(hwnd, ID_RENDER);
                    combo_add(render, "없음");
                    state.render_ids.push(None);
                    for device in crate::audio::list_devices(crate::audio::Flow::Render) {
                        combo_add(render, &device.name);
                        state.render_ids.push(Some(device.id));
                    }
                    let capture = ctl(hwnd, ID_CAPTURE);
                    combo_add(capture, "없음");
                    state.capture_ids.push(None);
                    for device in crate::audio::list_devices(crate::audio::Flow::Capture) {
                        combo_add(capture, &device.name);
                        state.capture_ids.push(Some(device.id));
                    }

                    if let Some(index) = state.index {
                        let app = &*state.app;
                        if let Some(preset) = app.config.presets.get(index) {
                            set_text(hwnd, ID_NAME, &preset.name);
                            let render_index = preset
                                .render
                                .as_ref()
                                .and_then(|id| state.render_ids.iter().position(|v| v.as_ref() == Some(id)))
                                .unwrap_or(0);
                            let capture_index = preset
                                .capture
                                .as_ref()
                                .and_then(|id| state.capture_ids.iter().position(|v| v.as_ref() == Some(id)))
                                .unwrap_or(0);
                            combo_select(render, render_index);
                            combo_select(capture, capture_index);
                        }
                    }
                }
                Mode::EntryList | Mode::PresetList => {
                    create("LISTBOX", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | WINDOW_STYLE(0x0020), 10, 10, 320, 170, hwnd, ID_LIST);
                    create("BUTTON", "추가", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 10, 190, 70, 24, hwnd, ID_ADD);
                    create("BUTTON", "수정", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 86, 190, 70, 24, hwnd, ID_EDIT);
                    create("BUTTON", "삭제", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 162, 190, 70, 24, hwnd, ID_DELETE);
                    create("BUTTON", "닫기", WS_CHILD | WS_VISIBLE | WS_TABSTOP, 238, 190, 70, 24, hwnd, ID_CLOSE);
                    fill_list(hwnd, state);
                }
            }

            for id in [
                ID_NAME, ID_TARGET, ID_ICON, ID_ARGS, ID_RENDER, ID_CAPTURE, ID_LIST, ID_ADD,
                ID_EDIT, ID_DELETE, ID_CLOSE, ID_OK, ID_CANCEL,
            ] {
                let control = ctl(hwnd, id);
                if !control.is_invalid() {
                    SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if !ptr.is_null() {
                let state = &mut *ptr;
                match id {
                    ID_BROWSE_TARGET => {
                        if let Some(path) = crate::launcher::pick_file() {
                            set_text(hwnd, ID_TARGET, &path);
                        }
                    }
                    ID_BROWSE_ICON => {
                        if let Some(path) = crate::launcher::pick_icon() {
                            set_text(hwnd, ID_ICON, &path);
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
                            Mode::EntryList => show_entry(app, None),
                            _ => show_preset(app, None),
                        }
                        fill_list(hwnd, state);
                    }
                    ID_EDIT => {
                        let selection = unsafe {
                            SendMessageW(ctl(hwnd, ID_LIST), 0x0188, Some(WPARAM(0)), Some(LPARAM(0))).0
                        };
                        if selection >= 0 {
                            let app = &mut *state.app;
                            match state.mode {
                                Mode::EntryList => show_entry(app, Some(selection as usize)),
                                _ => show_preset(app, Some(selection as usize)),
                            }
                            fill_list(hwnd, state);
                        }
                    }
                    ID_DELETE => {
                        let selection = unsafe {
                            SendMessageW(ctl(hwnd, ID_LIST), 0x0188, Some(WPARAM(0)), Some(LPARAM(0))).0
                        };
                        if selection >= 0 {
                            let app = &mut *state.app;
                            match state.mode {
                                Mode::EntryList => {
                                    app.config.entries.remove(selection as usize);
                                }
                                _ => {
                                    app.config.presets.remove(selection as usize);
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
    let list = ctl(hwnd, ID_LIST);
    SendMessageW(list, 0x014B, Some(WPARAM(0)), Some(LPARAM(0)));
    let app = &*state.app;
    match state.mode {
        Mode::EntryList => {
            for entry in &app.config.entries {
                list_add(list, &entry.label);
            }
        }
        _ => {
            for preset in &app.config.presets {
                list_add(list, &preset.name);
            }
        }
    }
}

unsafe fn save(state: &mut State, hwnd: HWND) {
    let app = &mut *state.app;
    match state.mode {
        Mode::Entry => {
            let name = get_text(hwnd, ID_NAME);
            let target = get_text(hwnd, ID_TARGET);
            let icon = get_text(hwnd, ID_ICON);
            let args = get_text(hwnd, ID_ARGS);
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
            let name = get_text(hwnd, ID_NAME);
            if name.trim().is_empty() {
                return;
            }
            let render_index = combo_index(ctl(hwnd, ID_RENDER));
            let capture_index = combo_index(ctl(hwnd, ID_CAPTURE));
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
    crate::app::refresh(app);
}
