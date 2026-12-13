//! 카드 한 장을 GDI로 그리고, 적중 영역을 기록한다.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{DRAW_TEXT_FORMAT, HDC, HFONT};

use crate::audio::{Device, Flow};
use crate::state::{Act, App, Hit, Tile};
use crate::theme::{self, Fonts, Rgb};

const PAD: f32 = 8.0;
const ROW_H: f32 = 20.0;
const CAP_H: f32 = 20.0;

pub fn draw_and_record(hdc: HDC, client: RECT, app: &mut App, fonts: &Fonts, scale: f32) {
    let mut p = Painter {
        hdc,
        fonts,
        scale,
        hits: Vec::new(),
        tiles: Vec::new(),
        track: [None; 2],
        pressed: app.pressed,
        bottom: 0,
    };
    p.window(client, app);
    app.hits = std::mem::take(&mut p.hits);
    app.tiles = std::mem::take(&mut p.tiles);
    app.track = p.track;
    app.needed_h = p.bottom;
}

struct Painter<'a> {
    hdc: HDC,
    fonts: &'a Fonts,
    scale: f32,
    hits: Vec<Hit>,
    tiles: Vec<(RECT, crate::state::Tile)>,
    track: [Option<RECT>; 2],
    pressed: Option<RECT>,
    bottom: i32,
}

impl<'a> Painter<'a> {
    fn u(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }

    fn r(&self, left: f32, top: f32, right: f32, bottom: f32) -> RECT {
        theme::rect(self.u(left), self.u(top), self.u(right), self.u(bottom))
    }

    fn is_down(&self, rect: RECT) -> bool {
        self.pressed == Some(rect)
    }

    fn hit(&mut self, rect: RECT, act: Act) {
        self.hits.push(Hit { rect, act });
    }

    fn text(&self, rect: RECT, s: &str, font: HFONT, color: Rgb, flags: DRAW_TEXT_FORMAT) {
        theme::text(self.hdc, rect, s, font, color, flags);
    }

    fn window(&mut self, client: RECT, app: &App) {
        let frame = self.u(2.0);
        theme::fill(self.hdc, client, theme::FACE);
        theme::raised(self.hdc, client, frame);

        let caption = theme::rect(
            client.left + frame,
            client.top + frame,
            client.right - frame,
            client.top + frame + self.u(CAP_H),
        );
        theme::fill(self.hdc, caption, theme::CAPTION);

        let icon_box = theme::rect(
            caption.left + self.u(3.0),
            caption.top + self.u(3.0),
            caption.left + self.u(19.0),
            caption.top + self.u(19.0),
        );
        draw_speaker(self.hdc, icon_box, self.scale, theme::CAPTION_TEXT);

        let close = theme::rect(
            caption.right - self.u(19.0),
            caption.top + self.u(3.0),
            caption.right - self.u(3.0),
            caption.bottom - self.u(3.0),
        );
        if self.is_down(close) {
            theme::pressed(self.hdc, close, self.u(1.0));
        } else {
            theme::raised(self.hdc, close, self.u(1.0));
        }
        self.text(close, "×", self.fonts.bold, theme::TEXT, theme::TEXT_CENTER);
        self.hit(close, Act::Hide);

        let hotkey_w = self.u(52.0);
        let title = theme::rect(
            icon_box.right + self.u(3.0),
            caption.top,
            caption.right - hotkey_w - self.u(4.0),
            caption.bottom,
        );
        self.text(
            title,
            "OVL",
            self.fonts.bold,
            theme::CAPTION_TEXT,
            theme::TEXT_ELLIPSIS,
        );

        if !app.hotkey.is_empty() {
            let label = theme::rect(
                caption.right - hotkey_w - self.u(2.0),
                caption.top,
                caption.right - self.u(21.0),
                caption.bottom,
            );
            self.text(
                label,
                &app.hotkey,
                self.fonts.body,
                theme::RAISED_LIGHT,
                theme::TEXT_RIGHT,
            );
        }

        let left = PAD;
        let right = client.right as f32 / self.scale - PAD;
        let mut y = (client.top + frame + self.u(CAP_H) + self.u(1.0)) as f32 / self.scale + PAD;

        if let Some(message) = app.error.as_deref() {
            let rect = self.r(left, y, right, y + 14.0);
            self.text(
                rect,
                message,
                self.fonts.body,
                theme::ERROR,
                theme::TEXT_ELLIPSIS,
            );
            y += 18.0;
        }

        y = self.audio_section(app, left, right, y);
        y += 4.0;
        y = self.volume_section(app, left, right, y);
        y += 8.0;
        y = self.preset_section(app, left, right, y);
        y += 6.0;
        y = self.meter_section(app, left, right, y);
        y += 6.0;
        y = self.launcher_section(app, left, right, y);

        self.bottom = self.u(y + PAD) + frame;
    }

    fn section(&mut self, y: &mut f32, left: f32, right: f32, title: &str) {
        let rect = self.r(left, *y, right, *y + 14.0);
        self.text(rect, title, self.fonts.bold, theme::TEXT, theme::TEXT_LEFT);
        *y += 17.0;
    }

    fn audio_section(&mut self, app: &App, left: f32, right: f32, mut y: f32) -> f32 {
        let hidden_total = app.hidden.len() + app.hidden_render.len();
        self.section(&mut y, left, right, "재생 장치");

        if hidden_total > 0 {
            let button = self.r(right - 56.0, y - 16.0, right, y - 2.0);
            theme::fill(self.hdc, button, theme::FACE);
            if self.is_down(button) {
                theme::pressed(self.hdc, button, self.u(1.0));
            } else {
                theme::raised(self.hdc, button, self.u(1.0));
            }
            self.text(
                button,
                &format!("숨김 {hidden_total}"),
                self.fonts.body,
                theme::TEXT,
                theme::TEXT_CENTER,
            );
            self.hit(button, Act::ToggleHidden);
        }

        y = self.device_list(Flow::Render, &app.devices, left, right, y);
        y += 4.0;

        let caption = self.r(left, y, right, y + 14.0);
        self.text(
            caption,
            "녹음 장치",
            self.fonts.bold,
            theme::TEXT,
            theme::TEXT_LEFT,
        );
        y += 17.0;
        y = self.device_list(Flow::Capture, &app.capture, left, right, y);

        if app.show_hidden {
            y += 4.0;
            let caption = self.r(left, y, right, y + 14.0);
            self.text(
                caption,
                "숨긴 장치",
                self.fonts.body,
                theme::DISABLED,
                theme::TEXT_LEFT,
            );
            y += 16.0;
            if app.hidden_render.is_empty() && app.hidden.is_empty() {
                let rect = self.r(left, y, right, y + 14.0);
                self.text(
                    rect,
                    "없음",
                    self.fonts.body,
                    theme::SHADOW,
                    theme::TEXT_LEFT,
                );
                y += 16.0;
            }
            for device in app.hidden_render.iter() {
                let label = format!("재생 · {}", device.name);
                y = self.hidden_row(&label, Flow::Render, device, left, right, y);
            }
            for device in app.hidden.iter() {
                let label = format!("녹음 · {}", device.name);
                y = self.hidden_row(&label, Flow::Capture, device, left, right, y);
            }
            if app.hidden_render.len() + app.hidden.len() > 1 {
                let button = self.r(left, y + 2.0, left + 80.0, y + 20.0);
                theme::fill(self.hdc, button, theme::FACE);
                if self.is_down(button) {
                    theme::pressed(self.hdc, button, self.u(1.0));
                } else {
                    theme::raised(self.hdc, button, self.u(1.0));
                }
                self.text(
                    button,
                    "모두 복원",
                    self.fonts.body,
                    theme::TEXT,
                    theme::TEXT_CENTER,
                );
                self.hit(button, Act::UnhideAll);
                y += 24.0;
            }
        }
        y
    }

    fn device_list(
        &mut self,
        flow: Flow,
        devices: &[Device],
        left: f32,
        right: f32,
        mut y: f32,
    ) -> f32 {
        for device in devices {
            let row = self.r(left, y, right, y + ROW_H);
            let placeholder = device.name == "숨겨진 장치";
            theme::fill(
                self.hdc,
                row,
                if device.is_default {
                    theme::SELECTION
                } else {
                    theme::FIELD
                },
            );

            let color = if device.is_default {
                theme::SELECTION_TEXT
            } else {
                theme::TEXT
            };
            let name_right = if device.is_default {
                right - 40.0
            } else {
                right - 32.0
            };
            let name = self.r(left + 5.0, y, name_right, y + ROW_H);
            self.text(
                name,
                &device.name,
                self.fonts.body,
                color,
                theme::TEXT_ELLIPSIS,
            );

            if device.is_default {
                let tag = self.r(right - 40.0, y, right - 5.0, y + ROW_H);
                self.text(tag, "기본", self.fonts.body, color, theme::TEXT_RIGHT);
            } else if !placeholder {
                let zone = self.r(right - 32.0, y, right, y + ROW_H);
                let tag = self.r(right - 32.0, y, right - 4.0, y + ROW_H);
                self.text(
                    tag,
                    "숨김",
                    self.fonts.body,
                    theme::SHADOW,
                    theme::TEXT_RIGHT,
                );
                self.hit(zone, Act::HideDevice(flow, device.id.clone()));
                self.hit(
                    self.r(left, y, right - 32.0, y + ROW_H),
                    Act::Switch(flow, device.id.clone()),
                );
            }
            y += ROW_H;
        }
        y
    }

    fn hidden_row(
        &mut self,
        label: &str,
        flow: Flow,
        device: &Device,
        left: f32,
        right: f32,
        y: f32,
    ) -> f32 {
        let row = self.r(left, y, right - 56.0, y + 18.0);
        self.text(
            row,
            label,
            self.fonts.body,
            theme::TEXT,
            theme::TEXT_ELLIPSIS,
        );
        let button = self.r(right - 52.0, y, right, y + 18.0);
        theme::fill(self.hdc, button, theme::FACE);
        if self.is_down(button) {
            theme::pressed(self.hdc, button, self.u(1.0));
        } else {
            theme::raised(self.hdc, button, self.u(1.0));
        }
        self.text(
            button,
            "복원",
            self.fonts.body,
            theme::TEXT,
            theme::TEXT_CENTER,
        );
        self.hit(button, Act::Unhide(flow, device.id.clone()));
        y + 20.0
    }

    fn volume_section(&mut self, app: &App, left: f32, right: f32, mut y: f32) -> f32 {
        self.volume_row(
            Flow::Render,
            left,
            right,
            y,
            app.volume,
            app.muted,
            Act::ToggleMute,
        );
        y += 22.0;
        self.volume_row(
            Flow::Capture,
            left,
            right,
            y,
            app.mic_volume,
            app.mic_muted,
            Act::ToggleMicMute,
        );
        y + 22.0
    }

    fn volume_row(
        &mut self,
        flow: Flow,
        left: f32,
        right: f32,
        y: f32,
        value: f32,
        muted: bool,
        toggle: Act,
    ) {
        let glyph = self.r(left, y + 3.0, left + 14.0, y + 19.0);
        match flow {
            Flow::Render => draw_speaker(self.hdc, glyph, self.scale, theme::TEXT),
            Flow::Capture => draw_mic(self.hdc, glyph, self.scale, theme::TEXT),
        }

        let button = self.r(right - 46.0, y + 1.0, right, y + 19.0);
        theme::fill(self.hdc, button, theme::FACE);
        if self.is_down(button) {
            theme::pressed(self.hdc, button, self.u(1.0));
        } else {
            theme::raised(self.hdc, button, self.u(1.0));
        }
        self.text(
            button,
            if muted { "음소거" } else { "소리" },
            self.fonts.body,
            if muted { theme::ERROR } else { theme::TEXT },
            theme::TEXT_CENTER,
        );
        self.hit(button, toggle);

        let percent = self.r(right - 96.0, y, right - 50.0, y + 20.0);
        self.text(
            percent,
            &format!("{:.0}%", value * 100.0),
            self.fonts.body,
            theme::TEXT,
            theme::TEXT_RIGHT,
        );

        let groove = self.r(left + 18.0, y + 7.0, right - 100.0, y + 13.0);
        theme::fill(self.hdc, groove, theme::FIELD);
        theme::sunken(self.hdc, groove, self.u(1.0));

        let span = theme::width(groove) - self.u(2.0);
        let thumb_x = groove.left + self.u(1.0) + (span as f32 * value.clamp(0.0, 1.0)) as i32;
        let thumb = theme::rect(
            thumb_x - self.u(5.0),
            self.u(y + 2.0),
            thumb_x + self.u(5.0),
            self.u(y + 18.0),
        );
        theme::fill(self.hdc, thumb, theme::FACE);
        theme::raised(self.hdc, thumb, self.u(1.0));

        self.track[match flow {
            Flow::Render => 0,
            Flow::Capture => 1,
        }] = Some(groove);
    }

    fn preset_section(&mut self, app: &App, left: f32, right: f32, mut y: f32) -> f32 {
        if app.config.presets.is_empty() {
            return y;
        }
        self.section(&mut y, left, right, "프리셋");
        let items: Vec<(String, String)> = app
            .config
            .presets
            .iter()
            .map(|preset| (preset.icon.clone(), preset.name.clone()))
            .collect();
        self.tiles(
            &items,
            left,
            right,
            y,
            |index| Act::ApplyPreset(index),
            |index| Tile::Preset(index),
            "프리셋 추가",
            Act::AddPreset,
        )
    }

    fn launcher_section(&mut self, app: &App, left: f32, right: f32, mut y: f32) -> f32 {
        self.section(&mut y, left, right, "런처");
        if app.config.entries.is_empty() {
            let hint = self.r(left, y, right, y + 14.0);
            self.text(
                hint,
                "게임이나 Discord 바로가기를 추가하세요",
                self.fonts.body,
                theme::SHADOW,
                theme::TEXT_ELLIPSIS,
            );
            y += 18.0;
        }
        let items: Vec<(String, String)> = app
            .config
            .entries
            .iter()
            .map(|entry| (entry.icon.clone(), entry.label.clone()))
            .collect();
        self.tiles(
            &items,
            left,
            right,
            y,
            |index| Act::Launch(index),
            |index| Tile::Entry(index),
            "위젯 추가",
            Act::AddEntry,
        )
    }

    fn tiles(
        &mut self,
        items: &[(String, String)],
        left: f32,
        right: f32,
        y: f32,
        act: fn(usize) -> Act,
        kind: fn(usize) -> Tile,
        add_label: &str,
        add_act: Act,
    ) -> f32 {
        let gap = 6.0;
        let tile_w = ((right - left) - gap * 2.0) / 3.0;
        let tile_h = 76.0;
        let count = items.len() + 1;
        for index in 0..count {
            let col = (index % 3) as f32;
            let row = (index / 3) as f32;
            let x = left + col * (tile_w + gap);
            let top = y + row * (tile_h + gap);
            let rect = self.r(x, top, x + tile_w, top + tile_h);
            theme::fill(self.hdc, rect, theme::FACE);
            if self.is_down(rect) {
                theme::pressed(self.hdc, rect, self.u(2.0));
            } else {
                theme::raised(self.hdc, rect, self.u(2.0));
            }

            let icon_rect = self.r(
                x + tile_w / 2.0 - 14.0,
                top + 8.0,
                x + tile_w / 2.0 + 14.0,
                top + 36.0,
            );
            let text_rect = self.r(
                x + 3.0,
                top + tile_h - 24.0,
                x + tile_w - 3.0,
                top + tile_h - 6.0,
            );

            if index == items.len() {
                self.text(
                    icon_rect,
                    "+",
                    self.fonts.bold,
                    theme::SHADOW,
                    theme::TEXT_CENTER,
                );
                self.text(
                    text_rect,
                    add_label,
                    self.fonts.body,
                    theme::SHADOW,
                    theme::TEXT_CENTER_ELLIPSIS,
                );
                self.hit(rect, add_act.clone());
            } else {
                let (icon, label) = &items[index];
                self.icon(icon_rect, icon);
                self.text(
                    text_rect,
                    &short(label, 12),
                    self.fonts.body,
                    theme::TEXT,
                    theme::TEXT_CENTER_ELLIPSIS,
                );
                self.hit(rect, act(index));
                self.tiles.push((rect, kind(index)));
            }
        }
        let rows = count.div_ceil(3) as f32;
        y + rows * tile_h + (rows - 1.0) * gap
    }

    fn icon(&mut self, rect: RECT, value: &str) {
        if let Some(path) = icon_source(value) {
            if theme::draw_icon_image(self.hdc, rect, path) {
                return;
            }
        }
        if let Some(glyph) = resolve_icon(value) {
            let px = (theme::height(rect) as f32 * 0.9) as i32;
            let font = theme::icon_font(px.max(8));
            self.text(rect, glyph, font, theme::TEXT, theme::TEXT_CENTER);
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::DeleteObject(font.into());
            }
            return;
        }
        let label = short(value, 2);
        self.text(
            rect,
            &label,
            self.fonts.bold,
            theme::TEXT,
            theme::TEXT_CENTER,
        );
    }

    fn meter_section(&mut self, app: &App, left: f32, right: f32, mut y: f32) -> f32 {
        self.section(&mut y, left, right, "점유율");
        y = self.meter(
            left,
            right,
            y,
            "CPU",
            Some(app.cpu_pct),
            &format!("{:.0}%", app.cpu_pct),
        );
        let gpu_text = app
            .gpu_pct
            .map(|v| format!("{v:.0}%"))
            .unwrap_or_else(|| "—".into());
        y = self.meter(left, right, y, "GPU", app.gpu_pct, &gpu_text);
        let ram_text = app
            .ram
            .as_ref()
            .map(|m| format!("{:.1} / {:.0} GB", m.used_gb, m.total_gb))
            .unwrap_or_else(|| "—".into());
        self.meter(left, right, y, "RAM", app.ram.map(|m| m.percent), &ram_text)
    }

    fn meter(
        &mut self,
        left: f32,
        right: f32,
        y: f32,
        label: &str,
        value: Option<f32>,
        shown: &str,
    ) -> f32 {
        let head = self.r(left, y, right, y + 14.0);
        self.text(head, label, self.fonts.body, theme::TEXT, theme::TEXT_LEFT);
        let shown_rect = self.r(right - 90.0, y, right, y + 14.0);
        self.text(
            shown_rect,
            shown,
            self.fonts.body,
            theme::TEXT,
            theme::TEXT_RIGHT,
        );

        let bar = self.r(left, y + 15.0, right, y + 27.0);
        theme::fill(self.hdc, bar, theme::FIELD);
        theme::sunken(self.hdc, bar, self.u(1.0));

        if let Some(percent) = value {
            let inner = theme::inset(bar, self.u(2.0));
            let segments = 24;
            let gap = self.u(1.0);
            let seg_w = (theme::width(inner) - gap * segments) / segments;
            let filled = ((percent / 100.0).clamp(0.0, 1.0) * segments as f32).round() as i32;
            for i in 0..filled.min(segments) {
                let x0 = inner.left + (seg_w + gap) * i;
                theme::fill(
                    self.hdc,
                    theme::rect(x0, inner.top, x0 + seg_w, inner.bottom),
                    theme::CAPTION,
                );
            }
        }
        y + 31.0
    }
}

/// 16×16 격자 픽셀 스피커.
pub fn draw_speaker(hdc: HDC, box_rect: RECT, scale: f32, color: Rgb) {
    pixel_blocks(
        hdc,
        box_rect,
        scale,
        color,
        &[
            (3.0, 6.0, 6.0, 10.0),
            (6.0, 5.0, 8.0, 11.0),
            (8.0, 4.0, 9.0, 12.0),
            (11.0, 6.0, 12.0, 10.0),
            (13.0, 5.0, 14.0, 11.0),
        ],
    );
}

/// 16×16 격자 픽셀 마이크.
pub fn draw_mic(hdc: HDC, box_rect: RECT, scale: f32, color: Rgb) {
    pixel_blocks(
        hdc,
        box_rect,
        scale,
        color,
        &[
            (6.0, 2.0, 10.0, 10.0),
            (4.0, 5.0, 6.0, 8.0),
            (10.0, 5.0, 12.0, 8.0),
            (4.0, 9.0, 6.0, 12.0),
            (10.0, 9.0, 12.0, 12.0),
            (6.0, 12.0, 10.0, 14.0),
            (7.0, 14.0, 9.0, 16.0),
        ],
    );
}

fn pixel_blocks(hdc: HDC, box_rect: RECT, scale: f32, color: Rgb, blocks: &[(f32, f32, f32, f32)]) {
    for (x0, y0, x1, y1) in blocks {
        let left = box_rect.left + (x0 * scale).round() as i32;
        let top = box_rect.top + (y0 * scale).round() as i32;
        let right = box_rect.left + (x1 * scale).round() as i32;
        let bottom = box_rect.top + (y1 * scale).round() as i32;
        theme::fill(hdc, theme::rect(left, top, right, bottom), color);
    }
}

const ICONS: &[(&str, &str)] = &[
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
    ("speaker", "\u{F6FB}"),
];

fn resolve_icon<'a>(value: &'a str) -> Option<&'a str> {
    if value.chars().count() == 1 {
        return Some(value);
    }
    ICONS
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, glyph)| *glyph)
}

fn icon_source(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.len() < 4 {
        return None;
    }
    if !(trimmed.contains('\\') || trimmed.contains('/')) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    const EXTS: [&str; 7] = [".ico", ".exe", ".dll", ".png", ".bmp", ".jpg", ".jpeg"];
    if EXTS.iter().any(|ext| lower.ends_with(ext)) {
        Some(trimmed)
    } else {
        None
    }
}

fn short(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}
