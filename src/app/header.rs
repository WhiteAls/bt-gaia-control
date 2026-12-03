// SPDX-License-Identifier: MIT

use super::{
    App,
    state::Busy,
    theme::{badge, card, dropdown_menu, primary, tab_bar},
};
use crate::{
    ble::{self, BleCommand, Candidate, Target},
    i18n::{self, Lang},
    settings::ThemeChoice,
};
use eframe::egui;

fn candidate_label(d: &Candidate, lang: Lang) -> String {
    let status = if d.paired {
        i18n::t(lang, "conn.paired")
    } else {
        i18n::t(lang, "conn.nearby")
    };
    match d.target.address() {
        Some(mac) => format!("{} ({}, {status})", d.name, ble::format_address(mac)),
        None => format!("{} ({status})", d.name),
    }
}

impl App {
    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.horizontal_wrapped(|ui| {
            ui.heading(self.device.name());
            if self.connected
                && let Some(fw) = &self.device.firmware
            {
                badge(ui, fw).on_hover_text(i18n::t(lang, "tip.firmware").as_ref());
            }
            let status = if self.is_demo() {
                i18n::t(lang, "app.demo")
            } else if self.connected {
                i18n::t(lang, "app.connected")
            } else {
                i18n::t(lang, "app.disconnected")
            };
            badge(ui, &status).on_hover_text(i18n::t(lang, "tip.status").as_ref());
            if self.connected {
                badge(ui, &self.device.battery_text(lang))
                    .on_hover_text(i18n::t(lang, "tip.battery").as_ref());
                if let Some(rssi) = self.device.rssi() {
                    badge(ui, &format!("{rssi} {}", i18n::t(lang, "unit.dbm")))
                        .on_hover_text(i18n::t(lang, "tip.rssi").as_ref());
                }
            }
            dropdown_menu(
                ui,
                lang.badge().as_ref(),
                i18n::t(lang, "tip.language").as_ref(),
                |ui| {
                    for code in i18n::available() {
                        let choice = Lang::from_code(code);
                        if ui
                            .selectable_label(
                                lang == choice,
                                choice.native_name().as_ref(),
                            )
                            .clicked()
                        {
                            self.set_lang(choice);
                            ui.close();
                        }
                    }
                },
            );
            dropdown_menu(
                ui,
                i18n::t(lang, "app.theme").as_ref(),
                i18n::t(lang, "tip.theme").as_ref(),
                |ui| {
                    for choice in ThemeChoice::ALL {
                        if ui
                            .selectable_label(
                                self.settings.theme == choice,
                                choice.label(lang).as_ref(),
                            )
                            .clicked()
                        {
                            self.set_theme(ui.ctx(), choice);
                            ui.close();
                        }
                    }
                },
            );
            if let Some(busy) = self.busy {
                ui.add_space(6.0);
                ui.spinner();
                ui.weak(busy.label(lang).as_ref());
            }
        });
        if !self.is_demo() {
            ui.add_space(6.0);
            if !self.connected {
                self.connection_controls(ui);
            } else {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.busy.is_none(),
                            egui::Button::new(i18n::t(lang, "app.disconnect").as_ref()),
                        )
                        .clicked()
                    {
                        self.issue(BleCommand::Disconnect, Busy::Connect);
                    }
                    if ui
                        .add_enabled(
                            self.busy.is_none(),
                            egui::Button::new(i18n::t(lang, "app.refresh").as_ref()),
                        )
                        .clicked()
                    {
                        self.refresh();
                    }
                });
            }
        }
        ui.add_space(10.0);
        tab_bar(ui, &mut self.tab, lang);
    }

    fn connection_controls(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_enabled_ui(self.busy.is_none(), |ui| {
            let mut action = None;
            let mut mac_invalid = false;
            ui.horizontal_wrapped(|ui| {
                let selected = self
                    .candidates
                    .iter()
                    .find(|c| Some(&c.target) == self.selected.as_ref());
                egui::ComboBox::from_label(i18n::t(lang, "conn.headphones").as_ref())
                    .selected_text(
                        selected.map(|c| candidate_label(c, lang)).unwrap_or_else(
                            || i18n::t(lang, "conn.select").into_owned(),
                        ),
                    )
                    .show_ui(ui, |ui| {
                        for candidate in &self.candidates {
                            if ui
                                .selectable_value(
                                    &mut self.selected,
                                    Some(candidate.target.clone()),
                                    candidate_label(candidate, lang),
                                )
                                .clicked()
                            {
                                self.mac.clear();
                            }
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.mac)
                        .id_salt("mac")
                        .desired_width(140.0)
                        .hint_text(i18n::t(lang, "conn.mac_hint").as_ref()),
                );
                let parsed_mac = if self.mac.trim().is_empty() {
                    None
                } else {
                    let parsed = ble::parse_address(&self.mac);
                    mac_invalid = parsed.is_none();
                    parsed
                };
                let has_target = parsed_mac.is_some()
                    || (self.mac.trim().is_empty() && self.selected.is_some());
                let resolve_target = || {
                    parsed_mac
                        .map(|mac| Target::Address(mac, None))
                        .or_else(|| self.selected.clone())
                };
                let connect_label = i18n::t(lang, "conn.connect");
                if ui
                    .add_enabled(has_target, primary(ui, &connect_label))
                    .clicked()
                    && let Some(target) = resolve_target()
                {
                    action = Some((BleCommand::Connect(target), Busy::Connect));
                }
                if ui
                    .add_enabled(
                        has_target,
                        egui::Button::new(i18n::t(lang, "conn.pair_ble").as_ref()),
                    )
                    .on_hover_text(i18n::t(lang, "conn.pair_ble_tip").as_ref())
                    .clicked()
                    && let Some(target) = resolve_target()
                {
                    action = Some((BleCommand::Pair(target), Busy::Pair));
                }
                if ui.button(i18n::t(lang, "conn.scan").as_ref()).clicked() {
                    self.refresh();
                }
                if ui.button(i18n::t(lang, "conn.help").as_ref()).clicked() {
                    self.needs_pairing_help = !self.needs_pairing_help;
                }
            });
            if let Some((cmd, busy)) = action {
                self.issue(cmd, busy);
            }
            if mac_invalid {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    i18n::t(lang, "conn.mac_invalid").as_ref(),
                );
            }
        });
    }

    pub(super) fn pairing_help(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let title = i18n::t(lang, "conn.help.title");
        card(ui, &title, |ui| {
            ui.label(i18n::t(lang, "conn.help.intro").as_ref());
            ui.add_space(4.0);
            ui.label(i18n::t(lang, "conn.help.step1").as_ref());
            ui.label(i18n::t(lang, "conn.help.step2").as_ref());
            ui.label(i18n::t(lang, "conn.help.step3").as_ref());
            ui.add_space(4.0);
            if ui
                .button(i18n::t(lang, "conn.help.hide").as_ref())
                .clicked()
            {
                self.needs_pairing_help = false;
            }
        });
    }
}
