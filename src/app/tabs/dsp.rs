// SPDX-License-Identifier: MIT

use super::super::{App, theme::card};
use crate::{
    ble::FLAGS,
    gaia::{DSP, SENN},
    i18n,
};
use eframe::egui::{self, RichText};

impl App {
    fn flag(&mut self, ui: &mut egui::Ui, i: usize) {
        let lang = self.settings.lang;
        let (_, set, max) = FLAGS[i];
        let name = i18n::flag_name(lang, i);
        let current = self.device.flags[i];
        let ready = self.ready() && current.is_some();
        let no_data = i18n::t(lang, "dsp.no_data");
        ui.horizontal_wrapped(|ui| {
            if max == 1 {
                let mut on = current == Some(1);
                if ui
                    .add_enabled(ready, egui::Checkbox::new(&mut on, name.as_ref()))
                    .changed()
                {
                    self.change(DSP, set, [u8::from(on)]);
                }
            } else {
                ui.add_enabled_ui(ready, |ui| {
                    let selected = current.map(|v| i18n::flag_value_label(lang, i, v));
                    egui::ComboBox::from_label(name.as_ref())
                        .selected_text(selected.as_deref().unwrap_or(no_data.as_ref()))
                        .show_ui(ui, |ui| {
                            for v in 0..=max {
                                let label = i18n::flag_value_label(lang, i, v);
                                if ui
                                    .selectable_label(
                                        current == Some(v),
                                        label.as_ref(),
                                    )
                                    .clicked()
                                {
                                    self.change(DSP, set, [v]);
                                }
                            }
                        });
                });
            }
            if max == 1 && current.is_none() {
                ui.weak(no_data.as_ref());
            }
        });
    }

    pub(in super::super) fn dsp_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let dsp_title = i18n::t(lang, "dsp.card");
        card(ui, &dsp_title, |ui| {
            ui.weak(i18n::t(lang, "dsp.subtitle").as_ref());
            ui.add_space(6.0);
            for i in [0, 1, 2, 3] {
                self.flag(ui, i);
            }
            ui.add_space(8.0);
            self.flag(ui, 4);
            ui.weak(i18n::t(lang, "dsp.profile_note").as_ref());
            ui.add_space(6.0);
            for i in [5, 6] {
                self.flag(ui, i);
            }
        });
        ui.add_space(10.0);
        let maint_title = i18n::t(lang, "dsp.maint_card");
        card(ui, &maint_title, |ui| {
            if ui
                .add_enabled(
                    self.ready(),
                    egui::Button::new(i18n::t(lang, "dsp.reset_btn").as_ref()),
                )
                .clicked()
            {
                self.confirm_reset = true;
            }
            ui.add_space(6.0);
            ui.weak(i18n::t(lang, "dsp.hw_title").as_ref());
            ui.weak(i18n::t(lang, "dsp.hw_soft").as_ref());
            ui.weak(i18n::t(lang, "dsp.hw_clear").as_ref());
        });
        if self.confirm_reset {
            let modal = egui::Modal::new(ui.scope_id().with("factory-reset-modal"))
                .show(ui.ctx(), |ui| {
                    ui.set_max_width(380.0);
                    ui.heading(i18n::t(lang, "dsp.modal.title").as_ref());
                    ui.add_space(6.0);
                    ui.label(i18n::t(lang, "dsp.modal.body").as_ref());
                    ui.add_space(12.0);
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let danger = ui.visuals().error_fg_color;
                            let confirm_label = i18n::t(lang, "dsp.modal.confirm");
                            let confirm_btn = egui::Button::new(
                                RichText::new(confirm_label.as_ref()).color(danger),
                            )
                            .stroke(egui::Stroke::new(1.5, danger));
                            if ui.add_enabled(self.ready(), confirm_btn).clicked() {
                                self.confirm_reset = false;
                                self.change(SENN, 0x0101, []);
                            }
                            if ui.button(i18n::t(lang, "eq.cancel").as_ref()).clicked()
                            {
                                self.confirm_reset = false;
                            }
                        },
                    );
                });
            if modal.should_close() {
                self.confirm_reset = false;
            }
        }
    }
}
