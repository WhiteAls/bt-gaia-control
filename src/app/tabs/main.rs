// SPDX-License-Identifier: MIT

use super::super::{
    App,
    charts::telemetry_section,
    state::measure,
    theme::{card, choice_chip},
};
use crate::{gaia::SENN, i18n};
use eframe::egui;

impl App {
    pub(in super::super) fn main_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let sound_title = i18n::t(lang, "main.sound_card");
        card(ui, &sound_title, |ui| {
            ui.label(i18n::t(lang, "main.sidetone").as_ref());
            ui.add_enabled_ui(self.ready(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (n, key) in [
                        (0, "main.sidetone.off"),
                        (1, "main.sidetone.low"),
                        (2, "main.sidetone.max"),
                    ] {
                        if choice_chip(
                            ui,
                            self.device.sidetone == Some(n),
                            i18n::t(lang, key).as_ref(),
                        )
                        .clicked()
                        {
                            self.change(SENN, 0x0707, [n]);
                        }
                    }
                });
            });
            ui.add_space(8.0);
            ui.label(i18n::t(lang, "main.audio_mode").as_ref());
            ui.add_enabled_ui(self.ready(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (n, key) in [
                        (1_u16, "main.audio_mode.music"),
                        (2, "main.audio_mode.podcast"),
                    ] {
                        if choice_chip(
                            ui,
                            self.device.mode == Some(n),
                            i18n::t(lang, key).as_ref(),
                        )
                        .clicked()
                        {
                            self.change(SENN, 0x0706, n.to_be_bytes());
                        }
                    }
                });
            });
        });
        ui.add_space(10.0);
        let power_title = i18n::t(lang, "main.power_card");
        card(ui, &power_title, |ui| {
            if !self.connected {
                ui.label(i18n::t(lang, "main.connect_hint").as_ref());
                return;
            }
            let mv_unit = i18n::t(lang, "unit.mv");
            let dbm_unit = i18n::t(lang, "unit.dbm");
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{}: {}",
                    i18n::t(lang, "main.battery"),
                    measure(self.device.battery, "", "%")
                ));
                ui.label("·");
                ui.label(format!(
                    "{}: {}",
                    i18n::t(lang, "main.voltage"),
                    measure(self.device.mv(), " ", &mv_unit)
                ));
                ui.label("·");
                ui.label(format!(
                    "{}: {}",
                    i18n::t(lang, "main.signal"),
                    measure(self.device.rssi(), " ", &dbm_unit)
                ));
            });
            ui.label(i18n::charging_text(lang, self.device.charging).as_ref());
            telemetry_section(
                ui,
                &mut self.chart,
                &self.device.voltage_history,
                &self.device.rssi_history,
                lang,
            );
            if let Some(model) = &self.device.model {
                ui.add_space(4.0);
                ui.weak(format!("{}: {model}", i18n::t(lang, "main.model_id")));
            }
        });
    }
}
