use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect, SelectObject, SetBkMode,
    SetTextColor, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_QUALITY, DT_CENTER,
    DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HDC, HGDIOBJ, HFONT, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, GetClientRect, MessageBoxW, SetForegroundWindow, SetWindowPos,
    ShowWindow, DI_NORMAL, HWND_TOPMOST, MB_ICONWARNING, MB_OK, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOZORDER, SW_SHOW,
};

use crate::audio::{self, Device, Flow};
use crate::launcher::{self, Entry, Preset};
use crate::perf::{CpuSampler, GpuSampler, Memory};

pub const ID_TRAY_OPEN: usize = 9001;
pub const ID_TRAY_EXIT: usize = 9002;

const BG: u32 = 0xC0C0C0;
const DARK: u32 = 0x404040;
const BLACK: u32 = 0x000000;
const LIGHT: u32 = 0xFFFFFF;
const NAVY: u32 = 0x800000;
const GRAY: u32 = 0x808080;

pub const WIDTH_PUB: i32 = 460;
pub static VISIBLE: AtomicBool = AtomicBool::new(false);
const WIDTH: i32 = WIDTH_PUB;
const ROW: i32 = 18;

#[derive(Clone)]
pub enum Hit {
    Switch(Flow, String),
    ApplyPreset(usize),
    Launch(usize),
    Close,
    Mute(Flow),
    Volume(Flow),
    Hidden(String),
    Unhide(String),
    UnhideAll,
    ToggleHidden,
    AddEntry,
    EditEntries,
    AddPreset,
    EditPresets,
    ToggleDrag,
}

pub struct App {
    pub hwnd: HWND,
    pub visible: bool,
    pub hotkey_label: String,
    devices: Vec<Device>,
    capture: Vec<Device>,
    hidden: Vec<Device>,
    hidden_render: Vec<Device>,
    show_hidden: bool,
    volume: f32,
    muted: bool,
    mic_volume: f32,
    mic_muted: bool,
    cpu: CpuSampler,
    gpu: GpuSampler,
    cpu_pct: f32,
    gpu_pct: Option<f32>,
    ram: Option<Memory>,
    pub config: launcher::Config,
    last_poll: Instant,
    last_gpu: Instant,
    last_audio: Instant,
    hits: Vec<(RECT, Hit)>,
    dragging: Option<Flow>,
    pressed: Option<(RECT, Instant)>,
    pub mouse_down: bool,
    pub font: HFONT,
    pub font_bold: HFONT,
    br_bg: windows::Win32::Graphics::Gdi::HBRUSH,
    br_navy: windows::Win32::Graphics::Gdi::HBRUSH,
    br_light: windows::Win32::Graphics::Gdi::HBRUSH,
    br_dark: windows::Win32::Graphics::Gdi::HBRUSH,
    br_black: windows::Win32::Graphics::Gdi::HBRUSH,
    br_track: windows::Win32::Graphics::Gdi::HBRUSH,
    pub content_height: i32,
    client_width: i32,
    last_paint: Instant,
    vol_render_rect: Option<RECT>,
    vol_capture_rect: Option<RECT>,
    tray: bool,
}

impl App {
    pub fn new(hwnd: HWND) -> Self {
        unsafe {
            let font = CreateFontW(
                -13, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0,
                w!("Gulim"),
            );
            let font_bold = CreateFontW(
                -13, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0,
                w!("Gulim"),
            );
            let (volume, muted) = audio::volume(Flow::Render).unwrap_or((0.5, false));
            let (mic_volume, mic_muted) = audio::volume(Flow::Capture).unwrap_or((0.5, false));
            Self {
                hwnd,
                visible: false,
                hotkey_label: "Win+G".into(),
                devices: Vec::new(),
                capture: Vec::new(),
                hidden: Vec::new(),
                hidden_render: Vec::new(),
                show_hidden: false,
                volume,
                muted,
                mic_volume,
                mic_muted,
                cpu: CpuSampler::new(),
                gpu: GpuSampler::new(),
                cpu_pct: 0.0,
                gpu_pct: None,
                ram: None,
                config: launcher::Config::load(),
                last_poll: Instant::now(),
                last_gpu: Instant::now(),
                last_audio: Instant::now(),
                hits: Vec::new(),
                dragging: None,
                pressed: None,
                mouse_down: false,
                font,
                font_bold,
                br_bg: CreateSolidBrush(COLORREF(BG)),
                br_navy: CreateSolidBrush(COLORREF(NAVY)),
                br_light: CreateSolidBrush(COLORREF(LIGHT)),
                br_dark: CreateSolidBrush(COLORREF(GRAY)),
                br_black: CreateSolidBrush(COLORREF(BLACK)),
                br_track: CreateSolidBrush(COLORREF(0xA0A0A0)),
                content_height: 200,
                client_width: 460,
                last_paint: Instant::now(),
                vol_render_rect: None,
                vol_capture_rect: None,
                tray: false,
            }
        }
    }

    pub fn refresh_audio(&mut self) {
        let all_render = audio::list_devices(Flow::Render);
        self.hidden_render = all_render
            .iter()
            .filter(|d| self.config.hidden_render.contains(&d.id))
            .cloned()
            .collect();
        let mut render: Vec<Device> = all_render
            .iter()
            .filter(|d| !self.config.hidden_render.contains(&d.id))
            .cloned()
            .collect();
        if let Some(default) = all_render.iter().find(|d| d.is_default) {
            if self.config.hidden_render.contains(&default.id) {
                render.insert(0, Device { id: default.id.clone(), name: "숨겨진 장치".into(), is_default: true });
            }
        }
        self.devices = render;

        let all_capture = audio::list_devices(Flow::Capture);
        self.hidden = all_capture
            .iter()
            .filter(|d| self.config.hidden_capture.contains(&d.id))
            .cloned()
            .collect();
        let mut capture: Vec<Device> = all_capture
            .iter()
            .filter(|d| !self.config.hidden_capture.contains(&d.id))
            .cloned()
            .collect();
        if let Some(default) = all_capture.iter().find(|d| d.is_default) {
            if self.config.hidden_capture.contains(&default.id) {
                capture.insert(0, Device { id: default.id.clone(), name: "숨겨진 장치".into(), is_default: true });
            }
        }
        self.capture = capture;

        if let Some((v, m)) = audio::volume(Flow::Render) {
            self.volume = v;
            self.muted = m;
        }
        if let Some((v, m)) = audio::volume(Flow::Capture) {
            self.mic_volume = v;
            self.mic_muted = m;
        }
    }

    pub fn poll(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_poll) >= Duration::from_secs(1) {
            self.last_poll = now;
            self.cpu_pct = self.cpu.percent();
        }
        let gpu_interval = if self.visible { 3 } else { 10 };
        if now.duration_since(self.last_gpu) >= Duration::from_secs(gpu_interval) {
            self.last_gpu = now;
            self.gpu_pct = self.gpu.percent();
            self.ram = crate::perf::memory();
        }
        let audio_interval = if self.visible { 5 } else { 30 };
        if now.duration_since(self.last_audio) >= Duration::from_secs(audio_interval) {
            self.last_audio = now;
            self.refresh_audio();
        }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        VISIBLE.store(self.visible, Ordering::Relaxed);
        unsafe {
            if self.visible {
                let h = self.content_height;
                let screen = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                    windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
                );
                SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    screen - WIDTH - 24,
                    24,
                    WIDTH,
                    h,
                    SWP_NOACTIVATE,
                );
                ShowWindow(self.hwnd, SW_SHOW);
                SetForegroundWindow(self.hwnd);
            } else {
                ShowWindow(self.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
            }
            crate::log_line(if self.visible { "show" } else { "hide" });
            InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn on_timer(&mut self) {
        if self.visible && self.last_paint.elapsed() >= Duration::from_millis(100) {
            self.last_paint = Instant::now();
            unsafe {
                InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    pub fn begin_press(&mut self, x: i32, y: i32) {
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|(rect, _)| x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom)
            .map(|(rect, hit)| (*rect, hit.clone()));
        let Some((rect, hit)) = hit else { return };
        self.pressed = Some((rect, Instant::now()));
        if let Hit::Volume(flow) = hit {
            self.dragging = Some(flow);
        } else {
            self.apply_hit(hit);
        }
        unsafe {
            InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn end_press(&mut self, _x: i32, _y: i32) {
        self.dragging = None;
    }

    fn apply_hit(&mut self, hit: Hit) {
        match hit {
            Hit::Close => self.toggle(),
            Hit::Switch(flow, id) => {
                let _ = audio::set_default_device(&id);
                self.refresh_audio();
            }
            Hit::ApplyPreset(index) => self.apply_preset(index),
            Hit::Launch(index) => {
                if let Some(entry) = self.config.entries.get(index) {
                    let _ = launcher::launch(entry);
                }
            }
            Hit::Mute(flow) => {
                if flow == Flow::Render {
                    self.muted = !self.muted;
                    audio::set_mute(Flow::Render, self.muted);
                } else {
                    self.mic_muted = !self.mic_muted;
                    audio::set_mute(Flow::Capture, self.mic_muted);
                }
            }
            Hit::Volume(flow) => self.dragging = Some(flow),
            Hit::Hidden(id) => {
                self.config.hidden_capture.push(id);
                self.config.save();
                self.refresh_audio();
            }
            Hit::Unhide(id) => {
                self.config.hidden_capture.retain(|v| *v != id);
                self.config.hidden_render.retain(|v| *v != id);
                self.config.save();
                self.refresh_audio();
            }
            Hit::UnhideAll => {
                self.config.hidden_capture.clear();
                self.config.hidden_render.clear();
                self.config.save();
                self.refresh_audio();
            }
            Hit::ToggleHidden => self.show_hidden = !self.show_hidden,
            Hit::AddEntry => self.entry_dialog(None),
            Hit::EditEntries => crate::dialogs::show_entry_list(self),
            Hit::AddPreset => self.preset_dialog(None),
            Hit::EditPresets => crate::dialogs::show_preset_list(self),
            Hit::ToggleDrag => {}
        }
        unsafe {
            InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn apply_preset(&mut self, index: usize) {
        let Some(preset) = self.config.presets.get(index).cloned() else { return };
        let mut problems = Vec::new();
        if let Some(id) = preset.render.clone() {
            let all = audio::list_devices(Flow::Render);
            if all.iter().any(|d| d.id == id) {
                if audio::set_default_device(&id).is_err() {
                    problems.push(format!("재생 {}", preset.render_name));
                }
            } else {
                problems.push(format!("재생 오프라인 ({})", preset.render_name));
            }
        }
        if let Some(id) = preset.capture.clone() {
            let all = audio::list_devices(Flow::Capture);
            if all.iter().any(|d| d.id == id) {
                if audio::set_default_device(&id).is_err() {
                    problems.push(format!("녹음 {}", preset.capture_name));
                }
            } else {
                problems.push(format!("녹음 오프라인 ({})", preset.capture_name));
            }
        }
        self.refresh_audio();
        if !problems.is_empty() {
            crate::log_line(&format!("preset {}: {}", preset.name, problems.join(", ")));
            unsafe {
                let text = crate::to_wide(&format!("{}", problems.join("\r\n")));
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    Some(self.hwnd),
                    PCWSTR(text.as_ptr()),
                    w!("프리셋"),
                    windows::Win32::UI::WindowsAndMessaging::MB_OK
                        | windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                );
            }
        }
    }

    pub fn drag_to(&mut self, x: i32, row: RECT) {
        if let Some(flow) = self.dragging {
            let ratio = ((x - row.left) as f32 / (row.right - row.left) as f32).clamp(0.0, 1.0);
            if flow == Flow::Render {
                self.volume = ratio;
                audio::set_volume(Flow::Render, ratio);
            } else {
                self.mic_volume = ratio;
                audio::set_volume(Flow::Capture, ratio);
            }
            unsafe {
                InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    pub fn wheel(&mut self, x: i32, y: i32, delta: i32) {
        for (rect, hit) in &self.hits {
            if x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom {
                if let Hit::Volume(flow) = hit {
                    let step = if delta > 0 { 0.02 } else { -0.02 };
                    if *flow == Flow::Render {
                        self.volume = (self.volume + step).clamp(0.0, 1.0);
                        audio::set_volume(Flow::Render, self.volume);
                    } else {
                        self.mic_volume = (self.mic_volume + step).clamp(0.0, 1.0);
                        audio::set_volume(Flow::Capture, self.mic_volume);
                    }
                    unsafe {
                        InvalidateRect(Some(self.hwnd), None, false);
                    }
                }
            }
        }
    }

    pub fn drag_end(&mut self) {
        self.dragging = None;
    }

    pub fn mouse_move(&mut self, x: i32, _y: i32) {
        if let Some(flow) = self.dragging {
            let rect = if flow == Flow::Render {
                self.vol_render_rect
            } else {
                self.vol_capture_rect
            };
            if let Some(rect) = rect {
                self.drag_to(x, rect);
            }
        }
    }

    // ---------------- painting ----------------

    pub fn paint(&mut self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            self.render(hdc);
            EndPaint(self.hwnd, &mut ps);
        }
    }

    pub fn render(&mut self, hdc: HDC) {
        unsafe {
            let mut client = RECT::default();
            GetClientRect(self.hwnd, &mut client);
            let width = client.right;
            self.client_width = width;
            let height = client.bottom;

            let mem = CreateCompatibleDC(Some(hdc));
            let bmp = CreateCompatibleBitmap(hdc, width, height);
            let old = SelectObject(mem, HGDIOBJ(bmp.0));

            let full = RECT { left: 0, top: 0, right: width, bottom: height };
            FillRect(mem, &full, self.br_bg);
            SetBkMode(mem, TRANSPARENT);
            SelectObject(mem, HGDIOBJ(self.font.0));
            SetTextColor(mem, COLORREF(BLACK));

            self.hits.clear();
            let mut y = 4;
            self.draw_header(mem, width, &mut y);
            y += 2;
            self.draw_audio(mem, width, &mut y);
            self.draw_volumes(mem, width, &mut y);
            self.draw_presets(mem, width, &mut y);
            self.draw_metrics(mem, width, &mut y);
            self.draw_launcher(mem, width, &mut y);
            y += 6;

            BitBlt(hdc, 0, 0, width, height, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(HGDIOBJ(bmp.0));
            DeleteDC(mem);

            if self.content_height != y.max(60) {
                self.content_height = y.max(60);
                SetWindowPos(self.hwnd,
                    None,
                    0,
                    0,
                    WIDTH,
                    self.content_height,
                    SWP_NOMOVE | SWP_NOZORDER | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                );
            }
        }
    }

    fn text_at(&self, hdc: HDC, x: i32, y: i32, value: &str, bold: bool, color: u32) {
        unsafe {
            SelectObject(hdc, HGDIOBJ(if bold { self.font_bold.0 } else { self.font.0 }));
            SetTextColor(hdc, COLORREF(color));
            let text = self.fit_text(hdc, value, self.client_width - x - 8);
            let mut wide = crate::to_wide(&text);
            let mut rect = RECT { left: x, top: y, right: self.client_width - 4, bottom: y + 16 };
            DrawTextW(hdc, &mut wide, &mut rect as *mut _, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        }
    }

    fn fit_text(&self, hdc: HDC, value: &str, max: i32) -> String {
        if max <= 10 {
            return String::new();
        }
        let mut chars: Vec<char> = value.chars().collect();
        loop {
            let candidate: String = chars.iter().collect();
            let text = crate::to_wide(&candidate);
            let mut size = windows::Win32::Foundation::SIZE::default();
            unsafe {
                SelectObject(hdc, HGDIOBJ(self.font.0));
                let _ = windows::Win32::Graphics::Gdi::GetTextExtentPoint32W(hdc, &text[..text.len() - 1], &mut size);
            }
            if size.cx <= max || chars.len() <= 1 {
                return candidate;
            }
            chars.pop();
        }
    }

    fn text_right(&self, hdc: HDC, right: i32, y: i32, value: &str, color: u32) {
        unsafe {
            SelectObject(hdc, HGDIOBJ(self.font.0));
            SetTextColor(hdc, COLORREF(color));
            let mut wide = crate::to_wide(value);
            let mut rect = RECT { left: right - 300, top: y, right, bottom: y + 16 };
            DrawTextW(hdc, &mut wide, &mut rect as *mut _, DT_SINGLELINE | DT_VCENTER | DT_RIGHT);
        }
    }

    fn button(&mut self, hdc: HDC, rect: RECT, label: &str, hit: Hit) {
        let pressed = self
            .pressed
            .as_ref()
            .map(|(r, at)| {
                at.elapsed() < Duration::from_millis(150)
                    && r.left == rect.left
                    && r.top == rect.top
                    && r.right == rect.right
                    && r.bottom == rect.bottom
            })
            .unwrap_or(false);
        unsafe {
            FillRect(hdc, &rect, self.br_bg);
            // Win95 raised: outer highlight/frame, inner face/shadow
            let t = RECT { left: rect.left, top: rect.top, right: rect.right, bottom: rect.top + 1 };
            FillRect(hdc, &t, if pressed { self.br_black } else { self.br_light });
            let l = RECT { left: rect.left, top: rect.top, right: rect.left + 1, bottom: rect.bottom };
            FillRect(hdc, &l, if pressed { self.br_black } else { self.br_light });
            let b = RECT { left: rect.left, top: rect.bottom - 1, right: rect.right, bottom: rect.bottom };
            FillRect(hdc, &b, if pressed { self.br_light } else { self.br_black });
            let r = RECT { left: rect.right - 1, top: rect.top, right: rect.right, bottom: rect.bottom };
            FillRect(hdc, &r, if pressed { self.br_light } else { self.br_black });
            let t2 = RECT { left: rect.left + 1, top: rect.top + 1, right: rect.right - 1, bottom: rect.top + 2 };
            FillRect(hdc, &t2, self.br_bg);
            let l2 = RECT { left: rect.left + 1, top: rect.top + 1, right: rect.left + 2, bottom: rect.bottom - 1 };
            FillRect(hdc, &l2, self.br_bg);
            let b2 = RECT { left: rect.left + 1, top: rect.bottom - 2, right: rect.right - 1, bottom: rect.bottom - 1 };
            FillRect(hdc, &b2, self.br_dark);
            let r2 = RECT { left: rect.right - 2, top: rect.top + 1, right: rect.right - 1, bottom: rect.bottom - 1 };
            FillRect(hdc, &r2, self.br_dark);
            let mut wide = crate::to_wide(label);
            let mut text_rect = rect;
            if pressed {
                text_rect.left += 1;
                text_rect.top += 1;
            }
            SetTextColor(hdc, COLORREF(BLACK));
            SelectObject(hdc, HGDIOBJ(self.font.0));
            DrawTextW(hdc, &mut wide, &mut text_rect as *mut _, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            self.hits.push((rect, hit));
        }
    }

    fn divider(&self, hdc: HDC, x1: i32, x2: i32, y: i32) {
        unsafe {
            let dark = RECT { left: x1, top: y, right: x2, bottom: y + 1 };
            FillRect(hdc, &dark, self.br_dark);
            let light = RECT { left: x1, top: y + 1, right: x2, bottom: y + 2 };
            FillRect(hdc, &light, self.br_light);
        }
    }

    fn draw_header(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        unsafe {
            SelectObject(hdc, HGDIOBJ(self.font_bold.0));
            SetTextColor(hdc, COLORREF(BLACK));
            let mut title = crate::to_wide("ovl");
            let mut rect = RECT { left: 8, top: *y, right: 60, bottom: *y + 20 };
            DrawTextW(hdc, &mut title, &mut rect as *mut _, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        }
        self.text_at(hdc, 34, *y, &self.hotkey_label, false, GRAY);
        let close = RECT { left: width - 26, top: *y - 1, right: width - 8, bottom: *y + 20 };
        self.button(hdc, close, "X", Hit::Close);
        *y += 22;
        self.divider(hdc, 6, width - 6, *y);
        *y += 4;
    }

    fn draw_audio(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        self.text_at(hdc, 8, *y, "오디오", true, BLACK);
        *y += 25;

        for (index, device) in self.devices.clone().iter().enumerate() {
            let rect = RECT { left: 8, top: *y, right: width - 8, bottom: *y + 20 };
            unsafe {
                if device.is_default {
                    FillRect(hdc, &rect, self.br_navy);
                }
            }
            let color = if device.is_default { LIGHT } else { BLACK };
            self.text_at(hdc, 12, *y, &truncate(&device.name, 34), false, color);
            if device.is_default {
                self.text_right(hdc, width - 14, *y, "기본", LIGHT);
            }
            if index < self.devices.len() {
                self.hits.push((rect, Hit::Switch(Flow::Render, device.id.clone())));
            }
            *y += 21;
        }

        *y += 2;
        self.text_at(hdc, 8, *y, "녹음", true, BLACK);
        if !self.hidden.is_empty() {
            let btn = RECT { left: width - 78, top: *y - 1, right: width - 44, bottom: *y + 20 };
            self.button(hdc, btn, "숨김", Hit::ToggleHidden);
        }
        let edit = RECT { left: width - 40, top: *y - 1, right: width - 8, bottom: *y + 20 };
        self.button(hdc, edit, "편집", Hit::ToggleHidden);
        *y += 25;

        for device in self.capture.clone().iter() {
            let rect = RECT { left: 8, top: *y, right: width - 26, bottom: *y + 20 };
            unsafe {
                if device.is_default {
                    FillRect(hdc, &rect, self.br_navy);
                }
            }
            let color = if device.is_default { LIGHT } else { BLACK };
            self.text_at(hdc, 12, *y, &truncate(&device.name, 32), false, color);
            if device.name != "숨겨진 장치" {
                self.hits.push((rect, Hit::Switch(Flow::Capture, device.id.clone())));
                let hide = RECT { left: width - 24, top: *y, right: width - 8, bottom: *y + 20 };
                self.button(hdc, hide, "-", Hit::Hidden(device.id.clone()));
            }
            *y += 21;
        }

        if self.show_hidden {
            *y += 2;
            self.text_at(hdc, 8, *y, "숨긴 장치", false, GRAY);
            *y += 15;
            let mut count = 0;
            for device in self.hidden_render.clone() {
                count += 1;
                self.text_at(hdc, 12, *y, &format!("재생 {}", truncate(&device.name, 26)), false, GRAY);
                let restore = RECT { left: width - 24, top: *y, right: width - 8, bottom: *y + 20 };
                self.button(hdc, restore, "+", Hit::Unhide(device.id.clone()));
                *y += 25;
            }
            for device in self.hidden.clone() {
                count += 1;
                self.text_at(hdc, 12, *y, &format!("녹음 {}", truncate(&device.name, 26)), false, GRAY);
                let restore = RECT { left: width - 24, top: *y, right: width - 8, bottom: *y + 20 };
                self.button(hdc, restore, "+", Hit::Unhide(device.id.clone()));
                *y += 25;
            }
            if count > 1 {
                let all = RECT { left: 8, top: *y, right: 90, bottom: *y + 20 };
                self.button(hdc, all, "모두 복원", Hit::UnhideAll);
                *y += 22;
            }
            if count == 0 {
                self.text_at(hdc, 12, *y, "없음", false, GRAY);
                *y += 25;
            }
        }
        *y += 3;
    }

    fn draw_volumes(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        self.volume_row(hdc, width, y, "재생", Flow::Render, self.volume, self.muted);
        self.volume_row(hdc, width, y, "녹음", Flow::Capture, self.mic_volume, self.mic_muted);
        *y += 2;
        self.divider(hdc, 6, width - 6, *y);
        *y += 4;
    }

    fn volume_row(&mut self, hdc: HDC, width: i32, y: &mut i32, label: &str, flow: Flow, value: f32, muted: bool) {
        self.text_at(hdc, 8, *y, label, false, BLACK);
        let bar = RECT { left: 46, top: *y + 2, right: width - 92, bottom: *y + 20 };
        unsafe {
            FillRect(hdc, &bar, self.br_track);
            let sunken = RECT { left: bar.left, top: bar.top, right: bar.right, bottom: bar.top + 1 };
            FillRect(hdc, &sunken, self.br_dark);
            let sunken_l = RECT { left: bar.left, top: bar.top, right: bar.left + 1, bottom: bar.bottom };
            FillRect(hdc, &sunken_l, self.br_dark);
            let sunken_b = RECT { left: bar.left, top: bar.bottom - 1, right: bar.right, bottom: bar.bottom };
            FillRect(hdc, &sunken_b, self.br_light);
            let sunken_r = RECT { left: bar.right - 1, top: bar.top, right: bar.right, bottom: bar.bottom };
            FillRect(hdc, &sunken_r, self.br_light);
            let filled = RECT {
                left: bar.left + 1,
                top: bar.top + 1,
                right: bar.left + 1 + (((bar.right - bar.left) - 3) as f32 * value) as i32,
                bottom: bar.bottom - 1,
            };
            FillRect(hdc, &filled, self.br_navy);
        }
        self.text_at(hdc, width - 84, *y, &format!("{:>3}%", (value * 100.0).round() as i32), false, BLACK);
        let mute = RECT { left: width - 44, top: *y, right: width - 8, bottom: *y + 20 };
        self.button(hdc, mute, if muted { "M해제" } else { "M" }, Hit::Mute(flow));
        self.hits.push((bar, Hit::Volume(flow)));
        if flow == Flow::Render {
            self.vol_render_rect = Some(bar);
        } else {
            self.vol_capture_rect = Some(bar);
        }
        *y += 21;
    }

    fn draw_presets(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        self.text_at(hdc, 8, *y, "프리셋", true, BLACK);
        let edit = RECT { left: width - 44, top: *y - 1, right: width - 8, bottom: *y + 20 };
        self.button(hdc, edit, "편집", Hit::EditPresets);
        *y += 25;

        let mut x = 8;
        for (index, preset) in self.config.presets.clone().iter().enumerate() {
            let w = 104;
            if x + w > width - 8 {
                x = 8;
                *y += 22;
            }
            let rect = RECT { left: x, top: *y, right: x + w, bottom: *y + 22 };
            self.button(hdc, rect, &truncate(&preset.name, 8), Hit::ApplyPreset(index));
            x += w + 4;
        }
        if x + 40 > width - 8 {
            x = 8;
            *y += 22;
        }
        let add = RECT { left: x, top: *y, right: x + 32, bottom: *y + 22 };
        self.button(hdc, add, "+", Hit::AddPreset);
        *y += 25;
        self.divider(hdc, 6, width - 6, *y);
        *y += 4;
    }

    fn draw_metrics(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        self.text_at(hdc, 8, *y, "점유율", true, BLACK);
        *y += 25;
        self.metric_row(hdc, width, *y, "CPU", self.cpu_pct);
        *y += 25;
        self.metric_row(hdc, width, *y, "GPU", self.gpu_pct.unwrap_or(0.0));
        *y += 25;
        let ram = self
            .ram
            .map(|m| format!("{:.1} / {:.0} GB", m.used_gb, m.total_gb))
            .unwrap_or_else(|| "-".into());
        self.text_at(hdc, 8, *y, "RAM", false, BLACK);
        self.text_at(hdc, 46, *y, &ram, false, BLACK);
        let pct = self.ram.map(|m| m.percent).unwrap_or(0.0);
        let bar = RECT { left: 150, top: *y + 6, right: width - 8, bottom: *y + 12 };
        unsafe {
            FillRect(hdc, &bar, self.br_track);
            let filled = RECT {
                left: bar.left + 1,
                top: bar.top + 1,
                right: bar.left + 1 + (((bar.right - bar.left) - 2) as f32 * pct / 100.0) as i32,
                bottom: bar.bottom - 1,
            };
            FillRect(hdc, &filled, self.br_navy);
        }
        *y += 21;
        self.divider(hdc, 6, width - 6, *y);
        *y += 4;
    }

    fn metric_row(&mut self, hdc: HDC, width: i32, y: i32, label: &str, pct: f32) {
        self.text_at(hdc, 8, y, label, false, BLACK);
        self.text_at(hdc, 40, y, &format!("{pct:.0}%"), false, BLACK);
        let bar = RECT { left: 78, top: y + 6, right: width - 8, bottom: y + 12 };
        unsafe {
            FillRect(hdc, &bar, self.br_track);
            let filled = RECT {
                left: bar.left + 1,
                top: bar.top + 1,
                right: bar.left + 1 + (((bar.right - bar.left) - 2) as f32 * pct / 100.0) as i32,
                bottom: bar.bottom - 1,
            };
            FillRect(hdc, &filled, self.br_navy);
        }
    }

    fn draw_launcher(&mut self, hdc: HDC, width: i32, y: &mut i32) {
        self.text_at(hdc, 8, *y, "런처", true, BLACK);
        let edit = RECT { left: width - 44, top: *y - 1, right: width - 8, bottom: *y + 20 };
        self.button(hdc, edit, "편집", Hit::EditEntries);
        *y += 25;

        for (index, entry) in self.config.entries.clone().iter().enumerate() {
            let rect = RECT { left: 8, top: *y, right: width - 8, bottom: *y + 18 };
            unsafe {
                FillRect(hdc, &rect, self.br_bg);
            }
            if let Some(path) = launcher::icon_source(&entry.icon) {
                draw_icon(hdc, path, 10, *y + 1, 16);
            } else {
                self.text_at(hdc, 10, *y, "■", false, BLACK);
            }
            self.text_at(hdc, 30, *y, &truncate(&entry.label, 30), false, BLACK);
            self.hits.push((rect, Hit::Launch(index)));
            *y += 24;
        }

        let add = RECT { left: 8, top: *y, right: 96, bottom: *y + 22 };
        self.button(hdc, add, "+ 위젯 추가", Hit::AddEntry);
        *y += 25;
    }
}

fn draw_icon(hdc: HDC, path: &str, x: i32, y: i32, size: i32) {
    unsafe {
        let wide = crate::to_wide(path);
        let mut icon = windows::Win32::UI::WindowsAndMessaging::HICON::default();
        let count = ExtractIconExW(PCWSTR(wide.as_ptr()), 0, Some(&mut icon), None, 1);
        if count > 0 && !icon.is_invalid() {
            let _ = DrawIconEx(hdc, x, y, icon, size, size, 0, None, DI_NORMAL);
            let _ = DestroyIcon(icon);
        }
    }
}

pub fn refresh(app: &mut App) {
    app.refresh_audio();
}

pub fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('~');
    out
}

impl App {
    fn entry_dialog(&mut self, index: Option<usize>) {
        crate::dialogs::show_entry(self, index);
    }
    fn preset_dialog(&mut self, index: Option<usize>) {
        crate::dialogs::show_preset(self, index);
    }
}
