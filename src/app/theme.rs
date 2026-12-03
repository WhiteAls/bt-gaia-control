// SPDX-License-Identifier: MIT

use super::state::Tab;
use crate::i18n::Lang;
use eframe::egui::{
    self, Color32, FontFamily, FontId, RichText, Stroke, TextStyle,
    containers::menu::{MenuButton, MenuConfig},
    vec2,
};
use std::sync::Arc;

// Validated via dataviz/scripts/validate_palette.js against #f5f8f8 (light)
// and #161d21 (dark): all 5 checks pass (L band, chroma >= 0.1, CVD dE >= 12.8).
pub fn voltage_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x1c, 0xa8, 0x9e)
    } else {
        Color32::from_rgb(0x00, 0x89, 0x7b)
    }
}

pub fn rssi_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xc9, 0x7a, 0x2b)
    } else {
        Color32::from_rgb(0xc2, 0x59, 0x0a)
    }
}

pub fn configure(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let root = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:\\Windows".into());
    for (name, file, family) in [
        ("segoe", "segoeui.ttf", FontFamily::Proportional),
        ("consolas", "consola.ttf", FontFamily::Monospace),
    ] {
        if let Ok(bytes) = std::fs::read(root.join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            if let Some(list) = fonts.families.get_mut(&family) {
                list.insert(0, name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.interact_size.y = 30.0;
        s.animation_time = 0.12;
        s.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(20.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
        ]
        .into();
    });
    ctx.style_mut_of(egui::Theme::Light, |s| {
        s.visuals.panel_fill = Color32::from_rgb(245, 248, 248);
        s.visuals.selection.bg_fill = Color32::from_rgb(15, 103, 101);
        s.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        s.visuals.hyperlink_color = voltage_color(false);
    });
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.visuals.panel_fill = Color32::from_rgb(22, 29, 33);
        s.visuals.widgets.noninteractive.fg_stroke.color =
            Color32::from_rgb(218, 228, 230);
        s.visuals.weak_text_color = Some(Color32::from_rgb(158, 177, 182));
        s.visuals.selection.bg_fill = Color32::from_rgb(55, 215, 200);
        s.visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(13, 30, 30));
        s.visuals.hyperlink_color = voltage_color(true);
    });
}

fn dropdown_style(style: &mut egui::Style) {
    // Override egui's menu_style default (vec2(2.0, 0.0)) so menu items have padding.
    style.spacing.button_padding = vec2(12.0, 6.0);
    style.spacing.item_spacing = vec2(6.0, 4.0);
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    style.visuals.widgets.active.bg_stroke = Stroke::NONE;
    style.visuals.widgets.open.bg_stroke = Stroke::NONE;
}

pub fn dropdown_menu(
    ui: &mut egui::Ui,
    title: impl Into<egui::WidgetText>,
    tooltip: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    let (resp, _) = MenuButton::new(title)
        .config(MenuConfig::new().style(dropdown_style))
        .ui(ui, body);
    resp.on_hover_text(tooltip);
}

pub fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.strong(title);
            ui.add_space(6.0);
            body(ui);
        });
}

pub fn badge(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let inner = egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small());
        });
    inner.response.interact(egui::Sense::hover())
}

pub fn primary<'a>(ui: &egui::Ui, label: &'a str) -> egui::Button<'a> {
    let sel = ui.visuals().selection;
    egui::Button::new(RichText::new(label).color(sel.stroke.color)).fill(sel.bg_fill)
}

/// Framed toggle button so unselected options visibly read as clickable controls.
pub fn choice_chip(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let sel = ui.visuals().selection;
    let btn = if selected {
        egui::Button::new(RichText::new(label).color(sel.stroke.color))
            .fill(sel.bg_fill)
            .stroke(Stroke::new(1.0, sel.bg_fill))
    } else {
        egui::Button::new(label)
            .fill(ui.visuals().widgets.inactive.weak_bg_fill)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
    };
    ui.add(btn)
}

pub fn tab_bar(ui: &mut egui::Ui, current: &mut Tab, lang: Lang) {
    let accent = ui.visuals().selection.bg_fill;
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    let bar = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let font = TextStyle::Button.resolve(ui.style());
        let pad = vec2(12.0, 6.0);
        for tab in Tab::ALL {
            let active = *current == tab;
            let text = tab.label(lang);
            let galley = ui.painter().layout_no_wrap(
                text.to_string(),
                font.clone(),
                ui.visuals().strong_text_color(),
            );
            let size = galley.size() + pad * 2.0;
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::Button,
                    ui.is_enabled(),
                    active,
                    text.as_ref(),
                )
            });
            if resp.clicked() {
                *current = tab;
            }
            let hovered = resp.hovered();
            let radius = egui::CornerRadius {
                nw: 6,
                ne: 6,
                sw: 0,
                se: 0,
            };
            if active {
                ui.painter()
                    .rect_filled(rect, radius, ui.visuals().faint_bg_color);
            } else if hovered {
                ui.painter().rect_filled(
                    rect,
                    radius,
                    ui.visuals().widgets.hovered.weak_bg_fill,
                );
            }
            let fg = if active || hovered {
                ui.visuals().strong_text_color()
            } else {
                ui.visuals().weak_text_color()
            };
            ui.painter().galley(rect.min + pad, galley, fg);
            if active {
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left() + 4.0, rect.bottom()),
                        egui::pos2(rect.right() - 4.0, rect.bottom()),
                    ],
                    Stroke::new(2.5, accent),
                );
            }
        }
    });
    let r = bar.response.rect;
    ui.painter()
        .hline(ui.max_rect().x_range(), r.bottom() + 1.0, border);
}

pub fn draw_cursor_pill(
    ui: &egui::Ui,
    bounds: egui::Rect,
    anchor: egui::Pos2,
    text: &str,
) {
    let p = ui.painter();
    let font = TextStyle::Small.resolve(ui.style());
    let galley = p.layout_no_wrap(text.into(), font, ui.visuals().text_color());
    let pad = vec2(7.0, 4.0);
    let size = galley.size() + pad * 2.0;
    let mut top_left = anchor + vec2(12.0, -size.y - 8.0);
    if top_left.x + size.x > bounds.right() {
        top_left.x = (anchor.x - size.x - 12.0).max(bounds.left());
    }
    if top_left.y < bounds.top() {
        top_left.y = (anchor.y + 12.0).min(bounds.bottom() - size.y);
    }
    let box_rect = egui::Rect::from_min_size(top_left, size);
    p.rect_filled(box_rect, 6.0, ui.visuals().window_fill);
    p.rect_stroke(
        box_rect,
        6.0,
        ui.visuals().window_stroke,
        egui::StrokeKind::Outside,
    );
    p.galley(box_rect.min + pad, galley, ui.visuals().text_color());
}
