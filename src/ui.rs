use egui::{Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, RichText, Stroke, Vec2};

use crate::audio::{Device, Flow};
use crate::launcher::Entry;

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
pub const ICON_SETTINGS: &str = "\u{F6AA}";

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
    Elevate,
}

pub struct Draft {
    pub index: Option<usize>,
    pub label: String,
    pub icon: String,
    pub target: String,
    pub args: String,
    pub workdir: String,
    pub run_as_admin: bool,
}

impl Draft {
    pub fn empty() -> Self {
        Self {
            index: None,
            label: String::new(),
            icon: "play".into(),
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
    pub volume: f32,
    pub muted: bool,
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub entries: &'a [Entry],
    pub error: Option<&'a str>,
    pub elevated: bool,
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

fn meter(ui: &mut egui::Ui, label: &str, value: Option<f32>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.0).color(dim()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let shown = match value {
                Some(v) => format!("{v:.0}%"),
                None => "—".into(),
            };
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

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(RichText::new(label).size(9.0).color(faint()));
    ui.add_sized(
        Vec2::new(ui.available_width(), 23.0),
        egui::TextEdit::singleline(value).hint_text(hint),
    );
}

fn launcher_tile(ui: &mut egui::Ui, entry: &Entry, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.0), egui::Sense::click());
    let background = if response.hovered() {
        hover_bg()
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 8)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), background);
    if response.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(94, 234, 212, 90)),
            egui::StrokeKind::Inside,
        );
    }

    let icon_center = rect.center_top() + Vec2::new(0.0, 19.0);
    match icon_glyph(&entry.icon) {
        Some(glyph) => ui.painter().text(
            icon_center,
            Align2::CENTER_CENTER,
            glyph,
            FontId::new(18.0, FontFamily::Name("icons".into())),
            text(),
        ),
        None => ui.painter().text(
            icon_center,
            Align2::CENTER_CENTER,
            short(&entry.icon, 2),
            FontId::proportional(15.0),
            text(),
        ),
    };
    ui.painter().text(
        rect.center_bottom() - Vec2::new(0.0, 12.0),
        Align2::CENTER_CENTER,
        short(&entry.label, 10),
        FontId::proportional(9.5),
        dim(),
    );
    response.clicked()
}

pub fn card(
    ui: &mut egui::Ui,
    data: &CardData<'_>,
    draft: Option<&mut Draft>,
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
        if data.elevated {
            ui.label(RichText::new("관리자").size(9.0).color(accent()));
        }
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
                        egui::Button::new(RichText::new(label).size(9.0).color(dim()))
                            .frame(false),
                    )
                    .on_hover_text("숨긴 장치 관리")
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
    ui.horizontal(|ui| {
        ui.label(icon(ICON_SPEAKER, 12.0, dim()));
        ui.spacing_mut().slider_width = 178.0;
        let mut volume = data.volume;
        if ui
            .add(
                egui::Slider::new(&mut volume, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(true),
            )
            .changed()
        {
            actions.push(Action::SetVolume(volume));
        }
        let mut percent = (data.volume * 100.0).round() as i32;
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
            actions.push(Action::SetVolume(percent as f32 / 100.0));
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(if data.muted { "음소거" } else { "소리" })
                        .size(9.5)
                        .color(if data.muted { danger() } else { faint() }),
                )
                .frame(false),
            )
            .clicked()
        {
            actions.push(Action::ToggleMute);
        }
    });

    section(ui, "점유율");
    meter(ui, "CPU", Some(data.cpu));
    ui.add_space(3.0);
    meter(ui, "GPU", data.gpu);

    section(ui, "런처");
    if !data.entries.is_empty() {
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(icon(ICON_EDIT, 11.0, faint()))
                        .frame(false)
                        .min_size(Vec2::new(20.0, 20.0)),
                )
                .on_hover_text(if data.edit_mode { "편집 완료" } else { "런처 편집" })
                .clicked()
            {
                actions.push(Action::ToggleEdit);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(icon(ICON_ADD, 12.0, faint()))
                            .frame(false)
                            .min_size(Vec2::new(20.0, 20.0)),
                    )
                    .on_hover_text("위젯 추가")
                    .clicked()
                {
                    actions.push(Action::AddEntry);
                }
            });
        });
    }

    if data.entries.is_empty() {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 62.0), egui::Sense::click());
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 6),
        );
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center_top() + Vec2::new(0.0, 18.0),
            Align2::CENTER_CENTER,
            ICON_ADD,
            FontId::new(16.0, FontFamily::Name("icons".into())),
            dim(),
        );
        ui.painter().text(
            rect.center_bottom() - Vec2::new(0.0, 16.0),
            Align2::CENTER_CENTER,
            "위젯 추가",
            FontId::proportional(10.0),
            dim(),
        );
        if response.clicked() {
            actions.push(Action::AddEntry);
        }
        ui.add_space(3.0);
        ui.label(
            RichText::new("게임이나 Discord 바로가기를 추가하세요")
                .size(9.0)
                .color(faint()),
        );
    } else {
        let tile_width = 96.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for (index, entry) in data.entries.iter().enumerate() {
                if launcher_tile(ui, entry, tile_width) {
                    actions.push(Action::Launch(index));
                }
            }
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(tile_width, 58.0), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(255, 255, 255, 5),
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                ICON_ADD,
                FontId::new(15.0, FontFamily::Name("icons".into())),
                dim(),
            );
            if response.clicked() {
                actions.push(Action::AddEntry);
            }
        });
    }

    if data.edit_mode {
        ui.add_space(4.0);
        for (index, entry) in data.entries.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} {}", entry.icon, short(&entry.label, 14)))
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
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (key, glyph, name) in ICON_CHOICES {
                let selected = draft.icon == key;
                let mut button =
                    egui::Button::new(icon(glyph, 14.0, if selected { accent() } else { dim() }))
                        .min_size(Vec2::new(26.0, 26.0))
                        .frame(selected)
                        .corner_radius(CornerRadius::same(6));
                if selected {
                    button = button.fill(selected_bg());
                }
                if ui.add(button).on_hover_text(name).clicked() {
                    draft.icon = key.to_string();
                }
            }
        });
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

    ui.add_space(8.0);
    ui.separator();
    ui.horizontal(|ui| {
        if !data.elevated {
            if ui
                .add(
                    egui::Button::new(icon(ICON_SETTINGS, 11.0, faint()))
                        .frame(false)
                        .min_size(Vec2::new(20.0, 20.0)),
                )
                .on_hover_text("관리자로 재시작")
                .clicked()
            {
                actions.push(Action::Elevate);
            }
        }
        ui.label(
            RichText::new("우클릭: 녹음 숨김 관리")
                .size(8.5)
                .color(Color32::from_rgb(96, 104, 116)),
        );
    });
}
