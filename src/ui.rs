use egui::{Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, RichText, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

use crate::audio::{Device, Flow};
use crate::launcher::{Entry, Preset};

pub const W: f32 = 340.0;
pub const H_HUD: f32 = 34.0;

pub fn accent() -> Color32 {
    Color32::from_rgb(94, 234, 212)
}
pub fn text() -> Color32 {
    Color32::from_rgb(232, 234, 238)
}
pub fn dim() -> Color32 {
    Color32::from_rgb(148, 156, 168)
}
pub fn faint() -> Color32 {
    Color32::from_rgb(108, 116, 128)
}
pub fn stroke_color() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 22)
}
pub fn track() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
}
pub fn danger() -> Color32 {
    Color32::from_rgb(248, 113, 113)
}
pub fn surface_card() -> Color32 {
    Color32::from_rgba_unmultiplied(14, 16, 21, 242)
}
pub fn selected_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(94, 234, 212, 24)
}
pub fn hover_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 12)
}

pub const ICON_CLOSE: &str = "\u{F36A}";
pub const ICON_UP: &str = "\u{F2B7}";
pub const ICON_DOWN: &str = "\u{F2A4}";
pub const ICON_EDIT: &str = "\u{F3DE}";
pub const ICON_ADD: &str = "\u{F10A}";
pub const ICON_SPEAKER: &str = "\u{F6FB}";
pub const ICON_HIDE: &str = "\u{E5F6}";
pub const ICON_UNDO: &str = "\u{F19A}";
pub const ICON_MIC: &str = "\u{E7FA}";

pub const ICON_CHOICES: [(&str, &str, &str); 20] = [
    ("play", "\u{F606}", "실행"),
    ("game", "\u{EEB9}", "게임"),
    ("games", "\u{F451}", "게임2"),
    ("chat", "\u{F287}", "채팅"),
    ("music", "\u{E855}", "음악"),
    ("video", "\u{F84D}", "영상"),
    ("camera", "\u{F255}", "카메라"),
    ("mail", "\u{F507}", "메일"),
    ("globe", "\u{F45B}", "웹"),
    ("code", "\u{F2F0}", "코드"),
    ("folder", "\u{F419}", "폴더"),
    ("star", "\u{F710}", "별"),
    ("heart", "\u{F47A}", "하트"),
    ("bookmark", "\u{F1F6}", "북마크"),
    ("cloud", "\u{F2E5}", "클라우드"),
    ("link", "\u{F4E5}", "링크"),
    ("phone", "\u{F5E1}", "폰"),
    ("tv", "\u{EDC3}", "TV"),
    ("rocket", "\u{F678}", "로켓"),
    ("briefcase", "\u{F1FD}", "업무"),
];

pub fn icon_glyph(key: &str) -> Option<&'static str> {
    ICON_CHOICES
        .iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, glyph, _)| *glyph)
}

pub fn resolve_icon(value: &str) -> Option<&str> {
    if value.chars().count() == 1 {
        return Some(value);
    }
    ICON_CHOICES
        .iter()
        .find(|(name, _, _)| *name == value)
        .map(|(_, glyph, _)| *glyph)
}

/// 아이콘 값이 파일 경로(.ico / .exe / 이미지)면 그 경로를 돌려준다.
pub fn icon_source(value: &str) -> Option<&str> {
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

pub fn short_path(value: &str) -> String {
    std::path::Path::new(value)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| value.to_string())
}

static ICON_TEXTURES: Mutex<Option<HashMap<String, (SystemTime, egui::TextureHandle)>>> =
    Mutex::new(None);

fn icon_texture(ui: &egui::Ui, value: &str, px: u32) -> Option<egui::TextureHandle> {
    let path = icon_source(value)?;
    let stamp = std::fs::metadata(path).ok()?.modified().ok()?;
    let key = format!("{path}|{px}");

    let mut guard = ICON_TEXTURES.lock().ok()?;
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some((cached, texture)) = cache.get(&key) {
        if *cached == stamp {
            return Some(texture.clone());
        }
    }
    drop(guard);

    let (pixels, width, height) = crate::launcher::icon_rgba(path, px)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &pixels);
    let texture = ui
        .ctx()
        .load_texture(key.clone(), image, egui::TextureOptions::LINEAR);
    if let Ok(mut guard) = ICON_TEXTURES.lock() {
        guard
            .get_or_insert_with(HashMap::new)
            .insert(key, (stamp, texture.clone()));
    }
    Some(texture)
}

/// 파일 아이콘을 그린다. 그릴 수 없으면 false.
fn paint_icon_image(ui: &egui::Ui, center: egui::Pos2, side: f32, value: &str) -> bool {
    let Some(texture) = icon_texture(ui, value, (side * 2.0).round().max(16.0) as u32) else {
        return false;
    };
    let rect = egui::Rect::from_center_size(center, Vec2::splat(side));
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    true
}

static CATALOG: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();

fn catalog() -> &'static Vec<(String, String)> {
    CATALOG.get_or_init(|| {
        let raw = include_str!("../assets/fluent.json");
        let map: std::collections::BTreeMap<String, u32> =
            serde_json::from_str(raw).unwrap_or_default();
        map.into_iter()
            .filter_map(|(name, code)| char::from_u32(code).map(|c| (name, c.to_string())))
            .collect()
    })
}

fn display_name(raw: &str) -> String {
    raw.trim_start_matches("ic_fluent_")
        .trim_end_matches("_regular")
        .replace('_', " ")
}

fn icon_picker(
    ui: &mut egui::Ui,
    current: &mut String,
    query: &mut String,
    actions: &mut Vec<Action>,
) {
    ui.add_sized(
        [ui.available_width(), 22.0],
        egui::TextEdit::singleline(query).hint_text("아이콘 검색 (영문)"),
    );

    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("파일에서…").size(9.0))
            .on_hover_text("ico 파일이나 exe/dll의 아이콘을 그대로 씁니다")
            .clicked()
        {
            actions.push(Action::BrowseIcon);
        }
        if let Some(path) = icon_source(current).map(|path| path.to_string()) {
            if ui.button(RichText::new("지우기").size(9.0)).clicked() {
                *current = "play".into();
            }
            ui.label(RichText::new(short_path(&path)).size(8.5).color(faint()));
        }
    });

    let needle = query.trim().to_lowercase();
    let items: Vec<&(String, String)> = if needle.is_empty() {
        catalog().iter().take(96).collect()
    } else {
        catalog()
            .iter()
            .filter(|(name, _)| name.contains(&needle))
            .take(96)
            .collect()
    };
    let total = if needle.is_empty() {
        catalog().len()
    } else {
        catalog()
            .iter()
            .filter(|(name, _)| name.contains(&needle))
            .count()
    };

    egui::ScrollArea::vertical()
        .max_height(112.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.horizontal_wrapped(|ui| {
                for (name, glyph) in items {
                    let selected = current == glyph;
                    let mut button =
                        egui::Button::new(icon(glyph, 15.0, if selected { accent() } else { dim() }))
                            .min_size(Vec2::splat(26.0))
                            .frame(selected)
                            .corner_radius(CornerRadius::same(6));
                    if selected {
                        button = button.fill(selected_bg());
                    }
                    if ui.add(button).on_hover_text(display_name(name)).clicked() {
                        *current = glyph.clone();
                    }
                }
            });
        });
    if total > 96 {
        ui.label(
            RichText::new(format!("{total}개 중 96개 표시 — 검색어를 입력하세요"))
                .size(8.5)
                .color(faint()),
        );
    }
}

pub fn icon(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name("icons".into())))
        .color(color)
}

pub enum Action {
    Close,
    SwitchDevice(Flow, String),
    SetVolume(f32),
    ToggleMute,
    SetMicVolume(f32),
    ToggleMicMute,
    Launch(usize),
    AddEntry,
    EditEntry(usize),
    DeleteEntry(usize),
    MoveEntry(usize, i32),
    SaveDraft,
    CancelDraft,
    ToggleEdit,
    BrowseTarget,
    HideCapture(String),
    HideRender(String),
    UnhideCapture(String),
    UnhideRender(String),
    UnhideAll,
    ToggleHiddenPanel,
    ApplyPreset(usize),
    AddPreset,
    EditPreset(usize),
    DeletePreset(usize),
    SavePreset,
    CancelPreset,
    TogglePresetEdit,
    BrowseIcon,
}

pub struct Draft {
    pub index: Option<usize>,
    pub label: String,
    pub icon: String,
    pub icon_query: String,
    pub target: String,
    pub args: String,
    pub workdir: String,
    pub run_as_admin: bool,
}

pub struct PresetDraft {
    pub index: Option<usize>,
    pub name: String,
    pub icon: String,
    pub icon_query: String,
    pub render: Option<String>,
    pub capture: Option<String>,
}

impl PresetDraft {
    pub fn empty() -> Self {
        Self {
            index: None,
            name: String::new(),
            icon: "\u{F287}".into(),
            icon_query: String::new(),
            render: None,
            capture: None,
        }
    }

    pub fn from_preset(index: usize, preset: &Preset) -> Self {
        Self {
            index: Some(index),
            name: preset.name.clone(),
            icon: if preset.icon.is_empty() {
                "\u{F287}".into()
            } else {
                preset.icon.clone()
            },
            icon_query: String::new(),
            render: preset.render.clone(),
            capture: preset.capture.clone(),
        }
    }
}

impl Draft {
    pub fn empty() -> Self {
        Self {
            index: None,
            label: String::new(),
            icon: "\u{F606}".into(),
            icon_query: String::new(),
            target: String::new(),
            args: String::new(),
            workdir: String::new(),
            run_as_admin: false,
        }
    }

    pub fn from_entry(index: usize, entry: &Entry) -> Self {
        Self {
            index: Some(index),
            label: entry.label.clone(),
            icon: entry.icon.clone(),
            icon_query: String::new(),
            target: entry.target.clone(),
            args: entry.args.clone(),
            workdir: entry.workdir.clone(),
            run_as_admin: entry.run_as_admin,
        }
    }
}

pub struct CardData<'a> {
    pub devices: &'a [Device],
    pub capture: &'a [Device],
    pub hidden: &'a [Device],
    pub hidden_render: &'a [Device],
    pub show_hidden: bool,
    pub presets: &'a [Preset],
    pub preset_edit: bool,
    pub volume: f32,
    pub muted: bool,
    pub mic_volume: f32,
    pub mic_muted: bool,
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub ram: Option<crate::perf::Memory>,
    pub entries: &'a [Entry],
    pub error: Option<&'a str>,
    pub edit_mode: bool,
    pub hotkey: &'a str,
}

fn short(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let mut out: String = value.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn section(ui: &mut egui::Ui, title: &str) -> egui::Response {
    ui.add_space(9.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(9.0).color(faint()).strong());
        let remaining = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(remaining.max(0.0), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(1),
            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
        );
        response
    })
    .inner
}

fn hideable_row(ui: &mut egui::Ui, name: &str, selected: bool) -> (bool, bool) {
    ui.add_space(1.0);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 23.0),
        egui::Sense::click(),
    );
    let background = if selected {
        selected_bg()
    } else if response.hovered() {
        hover_bg()
    } else {
        Color32::TRANSPARENT
    };
    if background != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), background);
    }
    if selected {
        let bar = egui::Rect::from_min_size(
            rect.left_center() + Vec2::new(0.0, -6.0),
            Vec2::new(2.5, 12.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), accent());
    }
    ui.painter().text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        short(name, 26),
        FontId::proportional(11.5),
        if selected { accent() } else { text() },
    );
    if selected {
        ui.painter().text(
            rect.right_center() - Vec2::new(26.0, 0.0),
            Align2::RIGHT_CENTER,
            "기본",
            FontId::proportional(9.0),
            accent(),
        );
    }
    let eye_color = if response.hovered() { dim() } else { faint() };
    ui.painter().text(
        rect.right_center() - Vec2::new(9.0, 0.0),
        Align2::RIGHT_CENTER,
        ICON_HIDE,
        FontId::new(11.5, FontFamily::Name("icons".into())),
        eye_color,
    );

    if response.clicked() {
        if let Some(position) = response.interact_pointer_pos() {
            if position.x > rect.right() - 22.0 {
                return (false, true);
            }
        }
        return (!selected, false);
    }
    (false, false)
}

fn hidden_row(
    ui: &mut egui::Ui,
    tag: &str,
    device: &Device,
    capture: bool,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(tag).size(8.5).color(faint()));
        ui.label(
            RichText::new(short(&device.name, 22))
                .size(10.0)
                .color(dim()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(icon(ICON_UNDO, 11.0, dim()))
                        .frame(false)
                        .min_size(Vec2::new(20.0, 20.0)),
                )
                .on_hover_text("복원")
                .clicked()
            {
                if capture {
                    actions.push(Action::UnhideCapture(device.id.clone()));
                } else {
                    actions.push(Action::UnhideRender(device.id.clone()));
                }
            }
        });
    });
}

fn device_row(ui: &mut egui::Ui, name: &str, selected: bool, width: f32) -> bool {
    ui.add_space(1.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 23.0), egui::Sense::click());
    let background = if selected {
        selected_bg()
    } else if response.hovered() {
        hover_bg()
    } else {
        Color32::TRANSPARENT
    };
    if background != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), background);
    }
    if selected {
        let bar = egui::Rect::from_min_size(
            rect.left_center() + Vec2::new(0.0, -6.0),
            Vec2::new(2.5, 12.0),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), accent());
    }
    ui.painter().text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        short(name, 28),
        FontId::proportional(11.5),
        if selected { accent() } else { text() },
    );
    if selected {
        ui.painter().text(
            rect.right_center() - Vec2::new(8.0, 0.0),
            Align2::RIGHT_CENTER,
            "기본",
            FontId::proportional(9.0),
            accent(),
        );
    }
    response.clicked()
}

fn meter_text(ui: &mut egui::Ui, label: &str, shown: String, value: Option<f32>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.0).color(dim()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(shown).size(12.0).color(text()));
        });
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), track());
    if let Some(value) = value {
        let width = rect.width() * (value / 100.0).clamp(0.0, 1.0);
        if width > 1.0 {
            let filled = egui::Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
            ui.painter()
                .rect_filled(filled, CornerRadius::same(2), accent());
        }
    }
}

fn meter(ui: &mut egui::Ui, label: &str, value: Option<f32>) {
    let shown = match value {
        Some(v) => format!("{v:.0}%"),
        None => "—".into(),
    };
    meter_text(ui, label, shown, value);
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(RichText::new(label).size(9.0).color(faint()));
    ui.add_sized(
        Vec2::new(ui.available_width(), 23.0),
        egui::TextEdit::singleline(value).hint_text(hint),
    );
}

fn preset_tile(ui: &mut egui::Ui, preset: &Preset, size: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let background = if response.hovered() {
        hover_bg()
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), background);
    if response.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(94, 234, 212, 90)),
            egui::StrokeKind::Inside,
        );
    }

    let icon_center = rect.center_top() + Vec2::new(0.0, size * 0.36);
    if !paint_icon_image(ui, icon_center, size * 0.42, &preset.icon) {
        let glyph = resolve_icon(&preset.icon).unwrap_or(ICON_SPEAKER);
        ui.painter().text(
            icon_center,
            Align2::CENTER_CENTER,
            glyph,
            FontId::new(size * 0.28, FontFamily::Name("icons".into())),
            accent(),
        );
    }
    ui.painter().text(
        rect.center_bottom() - Vec2::new(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        short(&preset.name, 10),
        FontId::proportional(10.0),
        text(),
    );
    response
        .on_hover_text(format!(
            "재생: {}\n녹음: {}",
            if preset.render_name.is_empty() {
                "없음"
            } else {
                &preset.render_name
            },
            if preset.capture_name.is_empty() {
                "없음"
            } else {
                &preset.capture_name
            }
        ))
        .clicked()
}

fn launcher_tile(ui: &mut egui::Ui, entry: &Entry, size: f32) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    let background = if response.hovered() {
        hover_bg()
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), background);
    if response.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(94, 234, 212, 90)),
            egui::StrokeKind::Inside,
        );
    }

    let icon_center = rect.center_top() + Vec2::new(0.0, size * 0.36);
    if !paint_icon_image(ui, icon_center, size * 0.42, &entry.icon) {
        match resolve_icon(&entry.icon) {
            Some(glyph) => ui.painter().text(
                icon_center,
                Align2::CENTER_CENTER,
                glyph,
                FontId::new(size * 0.28, FontFamily::Name("icons".into())),
                text(),
            ),
            None => ui.painter().text(
                icon_center,
                Align2::CENTER_CENTER,
                short(&entry.icon, 2),
                FontId::proportional(size * 0.22),
                text(),
            ),
        };
    }
    ui.painter().text(
        rect.center_bottom() - Vec2::new(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        short(&entry.label, 10),
        FontId::proportional(10.0),
        dim(),
    );
    response.clicked()
}

fn add_tile(ui: &mut egui::Ui, size: f32, label: &str) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(255, 255, 255, 5),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center() - Vec2::new(0.0, 8.0),
        Align2::CENTER_CENTER,
        ICON_ADD,
        FontId::new(size * 0.26, FontFamily::Name("icons".into())),
        dim(),
    );
    ui.painter().text(
        rect.center_bottom() - Vec2::new(0.0, size * 0.16),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        faint(),
    );
    response.clicked()
}

pub fn device_label(devices: &[Device], id: Option<&str>) -> String {
    match id {
        None => "없음".into(),
        Some(id) => devices
            .iter()
            .find(|device| device.id == id)
            .map(|device| device.name.clone())
            .unwrap_or_else(|| "오프라인".into()),
    }
}

fn launcher_row(
    ui: &mut egui::Ui,
    entry: &Entry,
    edit_mode: bool,
    index: usize,
    actions: &mut Vec<Action>,
) {
    ui.add_space(2.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), egui::Sense::click());
    let background = if response.hovered() {
        hover_bg()
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 8)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), background);

    let icon_center = rect.left_center() + Vec2::new(16.0, 0.0);
    if !paint_icon_image(ui, icon_center, 18.0, &entry.icon) {
        match resolve_icon(&entry.icon) {
            Some(glyph) => ui.painter().text(
                icon_center,
                Align2::CENTER_CENTER,
                glyph,
                FontId::new(14.0, FontFamily::Name("icons".into())),
                text(),
            ),
            None => ui.painter().text(
                icon_center,
                Align2::CENTER_CENTER,
                short(&entry.icon, 2),
                FontId::proportional(12.0),
                text(),
            ),
        };
    }
    ui.painter().text(
        rect.left_center() + Vec2::new(32.0, 0.0),
        Align2::LEFT_CENTER,
        short(&entry.label, 24),
        FontId::proportional(11.0),
        text(),
    );

    if edit_mode {
        for (slot, glyph) in [ICON_CLOSE, ICON_EDIT, ICON_DOWN, ICON_UP]
            .iter()
            .enumerate()
        {
            let x = rect.right() - 12.0 - slot as f32 * 22.0;
            ui.painter().text(
                egui::pos2(x, rect.center().y),
                Align2::CENTER_CENTER,
                *glyph,
                FontId::new(11.0, FontFamily::Name("icons".into())),
                dim(),
            );
        }
        if response.clicked() {
            if let Some(position) = response.interact_pointer_pos() {
                let offset = rect.right() - position.x;
                if offset < 22.0 {
                    actions.push(Action::DeleteEntry(index));
                } else if offset < 44.0 {
                    actions.push(Action::EditEntry(index));
                } else if offset < 66.0 {
                    actions.push(Action::MoveEntry(index, 1));
                } else if offset < 88.0 {
                    actions.push(Action::MoveEntry(index, -1));
                } else {
                    actions.push(Action::Launch(index));
                }
            }
        }
    } else if response.clicked() {
        actions.push(Action::Launch(index));
    }
}

fn add_row(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_space(2.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(8),
        Color32::from_rgba_unmultiplied(255, 255, 255, 4),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("+  {label}"),
        FontId::proportional(10.0),
        dim(),
    );
    response.clicked()
}

fn volume_control(ui: &mut egui::Ui, glyph: &str, value: f32, muted: bool) -> (Option<f32>, bool) {
    let mut change = None;
    let mut toggle = false;
    let row = ui.horizontal(|ui| {
        ui.label(icon(glyph, 12.0, dim()));
        ui.spacing_mut().slider_width = 178.0;
        let mut level = value;
        if ui
            .add(
                egui::Slider::new(&mut level, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(true),
            )
            .changed()
        {
            change = Some(level);
        }
        let mut percent = (value * 100.0).round() as i32;
        if ui
            .add(
                egui::DragValue::new(&mut percent)
                    .range(0..=100)
                    .speed(0.5)
                    .max_decimals(0)
                    .suffix("%"),
            )
            .changed()
        {
            change = Some(percent as f32 / 100.0);
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(if muted { "음소거" } else { "소리" })
                        .size(9.5)
                        .color(if muted { danger() } else { faint() }),
                )
                .frame(false),
            )
            .clicked()
        {
            toggle = true;
        }
    });

    let notches: f32 = ui.input(|i| {
        i.events
            .iter()
            .map(|event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / 40.0,
                    egui::MouseWheelUnit::Page => delta.y * 10.0,
                },
                _ => 0.0,
            })
            .sum()
    });
    if row.response.contains_pointer() && notches.abs() > 0.0 {
        let next = (value + notches * 0.02).clamp(0.0, 1.0);
        if (next - value).abs() > 0.0005 {
            change = Some(next);
        }
    }
    (change, toggle)
}

pub fn card(
    ui: &mut egui::Ui,
    data: &CardData<'_>,
    draft: Option<&mut Draft>,
    preset_draft: Option<&mut PresetDraft>,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("OVL").size(12.0).color(text()).strong());
        ui.add_space(2.0);
        ui.label(
            RichText::new(data.hotkey)
                .size(9.5)
                .color(Color32::from_rgb(112, 120, 132)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(icon(ICON_CLOSE, 13.0, faint()))
                        .frame(false)
                        .min_size(Vec2::new(20.0, 20.0)),
                )
                .clicked()
            {
                actions.push(Action::Close);
            }
        });
    });

    if let Some(message) = data.error {
        ui.add_space(3.0);
        ui.label(RichText::new(message).size(10.0).color(danger()));
    }

    section(ui, "오디오");
    for device in data.devices.iter() {
        if device.name == "숨겨진 장치" {
            device_row(ui, &device.name, true, ui.available_width());
            continue;
        }
        let (switch, hide) = hideable_row(ui, &device.name, device.is_default);
        if hide {
            actions.push(Action::HideRender(device.id.clone()));
        } else if switch && !device.is_default {
            actions.push(Action::SwitchDevice(Flow::Render, device.id.clone()));
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("녹음").size(9.0).color(faint()));
        let hidden_total = data.hidden.len() + data.hidden_render.len();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if hidden_total > 0 {
                let label = format!("숨김 {hidden_total}");
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).size(9.5).color(text()))
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 14))
                            .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    actions.push(Action::ToggleHiddenPanel);
                }
            }
        });
    });
    for device in data.capture.iter() {
        if device.name == "숨겨진 장치" {
            device_row(ui, &device.name, true, ui.available_width());
            continue;
        }
        let (switch, hide) = hideable_row(ui, &device.name, device.is_default);
        if hide {
            actions.push(Action::HideCapture(device.id.clone()));
        } else if switch && !device.is_default {
            actions.push(Action::SwitchDevice(Flow::Capture, device.id.clone()));
        }
    }

    if data.show_hidden {
        ui.add_space(5.0);
        ui.label(RichText::new("숨긴 장치").size(9.0).color(faint()));
        if data.hidden_render.is_empty() && data.hidden.is_empty() {
            ui.label(RichText::new("없음").size(10.0).color(dim()));
        }
        for device in data.hidden_render.iter() {
            hidden_row(ui, "재생", device, false, actions);
        }
        for device in data.hidden.iter() {
            hidden_row(ui, "녹음", device, true, actions);
        }
        if data.hidden_render.len() + data.hidden.len() > 1 {
            if ui.button(RichText::new("모두 복원").size(9.5)).clicked() {
                actions.push(Action::UnhideAll);
            }
        }
    }

    ui.add_space(5.0);
    let (render_change, render_toggle) =
        volume_control(ui, ICON_SPEAKER, data.volume, data.muted);
    if let Some(level) = render_change {
        actions.push(Action::SetVolume(level));
    }
    if render_toggle {
        actions.push(Action::ToggleMute);
    }

    let (mic_change, mic_toggle) =
        volume_control(ui, ICON_MIC, data.mic_volume, data.mic_muted);
    if let Some(level) = mic_change {
        actions.push(Action::SetMicVolume(level));
    }
    if mic_toggle {
        actions.push(Action::ToggleMicMute);
    }

    section(ui, "프리셋");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let tile = ((ui.available_width() - 12.0) / 3.0).clamp(86.0, 104.0);
        for (index, preset) in data.presets.iter().enumerate() {
            if preset_tile(ui, preset, tile) {
                actions.push(Action::ApplyPreset(index));
            }
        }
        if add_tile(ui, tile, "프리셋 추가") {
            actions.push(Action::AddPreset);
        }
    });

    if !data.presets.is_empty() {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(icon(ICON_EDIT, 11.0, faint()))
                        .frame(false)
                        .min_size(Vec2::new(22.0, 20.0)),
                )
                .on_hover_text("프리셋 편집")
                .clicked()
            {
                actions.push(Action::TogglePresetEdit);
            }
        });
    }

    if data.preset_edit {
        for (index, preset) in data.presets.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(short(&preset.name, 18))
                        .size(10.0)
                        .color(text()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(icon(ICON_CLOSE, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::DeletePreset(index));
                    }
                    if ui
                        .add(egui::Button::new(icon(ICON_EDIT, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::EditPreset(index));
                    }
                });
            });
        }
    }

    if let Some(draft) = preset_draft {
        ui.add_space(5.0);
        ui.label(
            RichText::new(if draft.index.is_some() { "프리셋 수정" } else { "새 프리셋" })
                .size(10.0)
                .color(accent()),
        );
        field(ui, "이름", &mut draft.name, "게임");
        ui.label(RichText::new("아이콘").size(9.0).color(faint()));
        icon_picker(ui, &mut draft.icon, &mut draft.icon_query, actions);
        ui.label(RichText::new("재생 장치").size(9.0).color(faint()));
        egui::ComboBox::from_id_salt("preset_render")
            .selected_text(device_label(data.devices, draft.render.as_deref()))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.render, None, "없음");
                for device in data.devices {
                    ui.selectable_value(
                        &mut draft.render,
                        Some(device.id.clone()),
                        &device.name,
                    );
                }
            });
        ui.label(RichText::new("녹음 장치").size(9.0).color(faint()));
        egui::ComboBox::from_id_salt("preset_capture")
            .selected_text(device_label(data.capture, draft.capture.as_deref()))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut draft.capture, None, "없음");
                for device in data.capture {
                    ui.selectable_value(
                        &mut draft.capture,
                        Some(device.id.clone()),
                        &device.name,
                    );
                }
            });
        ui.horizontal(|ui| {
            if ui.button(RichText::new("저장").size(10.0)).clicked() {
                actions.push(Action::SavePreset);
            }
            if ui.button(RichText::new("취소").size(10.0)).clicked() {
                actions.push(Action::CancelPreset);
            }
        });
    }

    section(ui, "점유율");
    meter(ui, "CPU", Some(data.cpu));
    ui.add_space(3.0);
    meter(ui, "GPU", data.gpu);
    ui.add_space(3.0);
    let ram_text = data
        .ram
        .as_ref()
        .map(|m| format!("{:.1} / {:.0} GB", m.used_gb, m.total_gb))
        .unwrap_or_else(|| "—".into());
    meter_text(ui, "RAM", ram_text, data.ram.map(|m| m.percent));

    section(ui, "런처");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let tile = ((ui.available_width() - 12.0) / 3.0).clamp(86.0, 104.0);
        for (index, entry) in data.entries.iter().enumerate() {
            if launcher_tile(ui, entry, tile) {
                actions.push(Action::Launch(index));
            }
        }
        if add_tile(ui, tile, "위젯 추가") {
            actions.push(Action::AddEntry);
        }
    });
    if data.entries.is_empty() {
        ui.add_space(2.0);
        ui.label(
            RichText::new("게임이나 Discord 바로가기를 추가하세요")
                .size(9.0)
                .color(faint()),
        );
    } else {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(icon(ICON_EDIT, 11.0, faint()))
                        .frame(false)
                        .min_size(Vec2::new(22.0, 20.0)),
                )
                .clicked()
            {
                actions.push(Action::ToggleEdit);
            }
        });
    }

    if data.edit_mode {
        for (index, entry) in data.entries.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(short(&entry.label, 18))
                        .size(10.0)
                        .color(text()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(icon(ICON_CLOSE, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::DeleteEntry(index));
                    }
                    if ui
                        .add(egui::Button::new(icon(ICON_EDIT, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::EditEntry(index));
                    }
                    if ui
                        .add(egui::Button::new(icon(ICON_DOWN, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::MoveEntry(index, 1));
                    }
                    if ui
                        .add(egui::Button::new(icon(ICON_UP, 11.0, dim())).frame(false))
                        .clicked()
                    {
                        actions.push(Action::MoveEntry(index, -1));
                    }
                });
            });
        }
    }

    if let Some(draft) = draft {
        ui.add_space(6.0);
        ui.label(
            RichText::new(if draft.index.is_some() { "위젯 수정" } else { "새 위젯" })
                .size(10.5)
                .color(accent()),
        );
        field(ui, "이름", &mut draft.label, "Discord");
        ui.label(RichText::new("아이콘").size(9.0).color(faint()));
        icon_picker(ui, &mut draft.icon, &mut draft.icon_query, actions);
        ui.label(RichText::new("대상").size(9.0).color(faint()));
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 70.0).max(90.0);
            ui.add_sized(
                [width, 23.0],
                egui::TextEdit::singleline(&mut draft.target).hint_text("경로 또는 discord://"),
            );
            if ui.button(RichText::new("찾아보기").size(9.5)).clicked() {
                actions.push(Action::BrowseTarget);
            }
        });
        field(ui, "인자", &mut draft.args, "(선택)");
        field(ui, "작업 폴더", &mut draft.workdir, "(선택)");
        ui.checkbox(
            &mut draft.run_as_admin,
            RichText::new("관리자 권한으로 실행").size(10.0),
        );
        ui.horizontal(|ui| {
            if ui.button(RichText::new("저장").size(10.5)).clicked() {
                actions.push(Action::SaveDraft);
            }
            if ui.button(RichText::new("취소").size(10.5)).clicked() {
                actions.push(Action::CancelDraft);
            }
        });
    }
}
