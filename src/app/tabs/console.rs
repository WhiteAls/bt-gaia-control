// SPDX-License-Identifier: MIT

use super::super::{
    App,
    state::Busy,
    theme::{card, primary},
};
use crate::{
    ble::BleCommand,
    gaia::{self, DSP},
    i18n,
};
use eframe::egui::{self, vec2};

impl App {
    pub(in super::super) fn console_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let card_title = i18n::t(lang, "console.card");
        card(ui, &card_title, |ui| {
            ui.weak(i18n::t(lang, "console.hint").as_ref());
            ui.add_space(4.0);
            let vendor_lbl = i18n::t(lang, "console.vendor");
            let cmd_lbl = i18n::t(lang, "console.command");
            let payload_lbl = i18n::t(lang, "console.payload");
            let payload_hint = i18n::t(lang, "console.payload_hint");
            egui::Grid::new("console-inputs")
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for (id, label, value, hint) in [
                        ("vendor", vendor_lbl.as_ref(), &mut self.vendor, "000A"),
                        ("command", cmd_lbl.as_ref(), &mut self.command, "0300"),
                        (
                            "payload",
                            payload_lbl.as_ref(),
                            &mut self.payload,
                            payload_hint.as_ref(),
                        ),
                    ] {
                        let label = ui.label(label);
                        let width = if id == "payload" { 280.0 } else { 140.0 };
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .id_salt(id)
                                .desired_width(width)
                                .min_size(vec2(width, 0.0))
                                .hint_text(hint)
                                .char_limit(if id == "payload" { 4096 } else { 6 }),
                        )
                        .labelled_by(label.id);
                        ui.end_row();
                    }
                });
            let parsed =
                gaia::parse_request(&self.vendor, &self.command, &self.payload);
            if parsed.is_none() {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    i18n::t(lang, "console.invalid").as_ref(),
                );
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let send_lbl = i18n::t(lang, "console.send");
                if ui
                    .add_enabled(
                        self.ready() && parsed.is_some(),
                        primary(ui, &send_lbl),
                    )
                    .clicked()
                    && let Some(req) = parsed
                {
                    self.issue(BleCommand::Send(req), Busy::Send);
                }
                ui.add_enabled_ui(self.ready(), |ui| {
                    let api_lbl = i18n::t(lang, "console.api_version");
                    let mv_lbl = i18n::t(lang, "console.battery_mv");
                    for (label, cmd) in [
                        (api_lbl.as_ref(), 0x0300),
                        (mv_lbl.as_ref(), 0x0302),
                        ("RSSI", 0x0301),
                    ] {
                        if ui.button(label).clicked() {
                            self.change(DSP, cmd, []);
                        }
                    }
                    if ui
                        .button(i18n::t(lang, "console.all_flags").as_ref())
                        .clicked()
                    {
                        self.issue(BleCommand::ProbeFlags, Busy::ProbeFlags);
                    }
                });
            });
            if let Some(note) = &self.console_note {
                ui.add_space(4.0);
                ui.colored_label(ui.visuals().hyperlink_color, note);
            }
        });
        ui.add_space(10.0);
        let log_title = i18n::t(lang, "console.log_card");
        card(ui, &log_title, |ui| {
            let log_hint = ui.horizontal_wrapped(|ui| {
                let has_log = !self.log.is_empty();
                if ui
                    .add_enabled(
                        has_log,
                        egui::Button::new(i18n::t(lang, "console.copy").as_ref()),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(self.log_text.clone());
                    self.console_note =
                        Some(i18n::t(lang, "console.copied").into_owned());
                }
                if ui
                    .add_enabled(
                        has_log,
                        egui::Button::new(i18n::t(lang, "console.clear").as_ref()),
                    )
                    .clicked()
                {
                    self.clear_log();
                    self.console_note =
                        Some(i18n::t(lang, "console.cleared").into_owned());
                }
                if self.log.is_empty() {
                    ui.weak(i18n::t(lang, "console.empty").as_ref())
                } else {
                    ui.weak(format!(
                        "{}: {}",
                        i18n::t(lang, "console.entries"),
                        self.log.len()
                    ))
                }
            });
            ui.add_space(4.0);
            // Passing &mut &str makes TextEdit read-only and avoids per-frame cloning.
            let mut view = self.log_text.as_str();
            egui::Frame::new()
                .inner_margin(8)
                .corner_radius(8)
                .fill(ui.visuals().extreme_bg_color)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("wire")
                        .stick_to_bottom(true)
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut view)
                                    .id_salt("wire-text")
                                    .font(egui::TextStyle::Monospace)
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(10),
                            )
                            .labelled_by(log_hint.inner.id);
                        });
                });
        });
    }
}
