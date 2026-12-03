// SPDX-License-Identifier: MIT

use super::super::{
    App,
    charts::eq_curve,
    state::Busy,
    theme::{badge, card, choice_chip, primary},
};
use crate::{
    ble::BleCommand,
    gaia::EqKnobs,
    i18n,
    presets::{Preset, STOCK_GAINS},
};
use eframe::egui;

impl App {
    pub(in super::super) fn eq_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let eq_title = i18n::t(lang, "eq.card");
        card(ui, &eq_title, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.eq_dirty |= ui
                    .checkbox(
                        &mut self.eq.boost,
                        i18n::t(lang, "eq.curve_boost").as_ref(),
                    )
                    .changed();
                if let Some(state) = self.device.flags[7] {
                    let key = if state == 1 {
                        "eq.user_eq_on"
                    } else {
                        "eq.user_eq_off"
                    };
                    badge(ui, &i18n::t(lang, key));
                }
            });
            self.eq_dirty |= eq_curve(ui, &mut self.eq, lang);
            ui.spacing_mut().slider_width = 240.0;
            let suffix = format!(" {}", i18n::t(lang, "unit.db"));
            for i in 0..3 {
                self.eq_dirty |= ui
                    .add(
                        egui::Slider::new(&mut self.eq.gains[i], -6.0..=6.0)
                            .text(i18n::band_name(lang, i).as_ref())
                            .fixed_decimals(2)
                            .suffix(&suffix)
                            .step_by(0.01),
                    )
                    .changed();
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(i18n::t(lang, "eq.reset").as_ref()).clicked() {
                    self.eq = EqKnobs::default();
                    self.eq_dirty = true;
                }
                let can_apply = self.ready();
                let apply_label = i18n::t(lang, "eq.apply");
                if ui
                    .add_enabled(can_apply, primary(ui, &apply_label))
                    .on_disabled_hover_text(i18n::t(lang, "eq.apply_disabled").as_ref())
                    .clicked()
                {
                    self.issue(
                        BleCommand::Apply(self.eq, self.device.flags[7] == Some(0)),
                        Busy::ApplyEq,
                    );
                }
                if self.eq_dirty {
                    ui.weak(i18n::t(lang, "eq.unsaved").as_ref());
                }
            });
        });
        ui.add_space(10.0);
        let presets_title = i18n::t(lang, "eq.presets_card");
        card(ui, &presets_title, |ui| {
            ui.weak(i18n::t(lang, "eq.stock_label").as_ref());
            ui.horizontal_wrapped(|ui| {
                for (i, gains) in STOCK_GAINS.into_iter().enumerate() {
                    let title = i18n::stock_preset_name(lang, i);
                    if choice_chip(
                        ui,
                        self.eq.gains == gains && !self.eq.boost,
                        title.as_ref(),
                    )
                    .clicked()
                    {
                        self.eq = EqKnobs {
                            gains,
                            boost: false,
                        };
                        self.eq_dirty = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.weak(i18n::t(lang, "eq.custom_label").as_ref());
            let mut delete = None;
            for p in &self.presets {
                ui.push_id(&p.name, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if choice_chip(ui, self.eq == p.eq, &p.name).clicked() {
                            self.eq = p.eq;
                            self.eq_dirty = true;
                        }
                        if ui
                            .add_enabled(
                                !self.saving,
                                egui::Button::new(i18n::t(lang, "eq.delete").as_ref()),
                            )
                            .clicked()
                        {
                            delete = Some(p.name.clone());
                        }
                    });
                });
            }
            if delete.is_some() {
                self.delete = delete;
            }
            let mut confirmed_delete = false;
            let mut canceled_delete = false;
            if let Some(name) = self.delete.as_deref() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} «{name}»?", i18n::t(lang, "eq.delete")));
                    if ui
                        .button(i18n::t(lang, "eq.delete_confirm").as_ref())
                        .clicked()
                    {
                        confirmed_delete = true;
                    }
                    if ui.button(i18n::t(lang, "eq.cancel").as_ref()).clicked() {
                        canceled_delete = true;
                    }
                });
            }
            if confirmed_delete && let Some(name) = self.delete.take() {
                let next = self
                    .presets
                    .iter()
                    .filter(|p| p.name != name)
                    .cloned()
                    .collect();
                self.save_presets(next);
            } else if canceled_delete {
                self.delete = None;
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.preset_name)
                        .id_salt("preset-name")
                        .desired_width(220.0)
                        .char_limit(64)
                        .hint_text(i18n::t(lang, "eq.preset_name_hint").as_ref()),
                );
                let name = self.preset_name.trim();
                let duplicate = self.presets.iter().any(|p| p.name == name);
                let enabled = self.preset_available
                    && !self.saving
                    && !name.is_empty()
                    && !duplicate;
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(i18n::t(lang, "eq.save_preset").as_ref()),
                    )
                    .clicked()
                {
                    let mut next = self.presets.clone();
                    next.push(Preset {
                        name: name.into(),
                        eq: self.eq,
                    });
                    self.save_presets(next);
                    self.preset_name.clear();
                }
                if duplicate {
                    ui.weak(i18n::t(lang, "eq.duplicate_name").as_ref());
                }
            });
        });
    }
}
