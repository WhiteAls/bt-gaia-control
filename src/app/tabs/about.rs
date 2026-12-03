// SPDX-License-Identifier: MIT

use super::super::{App, theme::card};
use crate::{i18n, settings};
use eframe::egui;
use std::path::Path;

const REPO_URL: &str = env!("CARGO_PKG_REPOSITORY");
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn open_folder(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

impl App {
    pub(in super::super) fn about_tab(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let title = i18n::t(lang, "about.card");
        card(ui, &title, |ui| {
            ui.label(i18n::t(lang, "about.summary").as_ref());
            ui.add_space(6.0);
            egui::Grid::new("about-info")
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.weak(i18n::t(lang, "about.version").as_ref());
                    ui.label(format!("v{VERSION}"));
                    ui.end_row();

                    ui.weak(i18n::t(lang, "about.license").as_ref());
                    ui.label("MIT (SPDX-License-Identifier: MIT)");
                    ui.end_row();

                    ui.weak(i18n::t(lang, "about.repo").as_ref());
                    ui.hyperlink(REPO_URL);
                    ui.end_row();
                });
        });
        ui.add_space(10.0);
        let compat_title = i18n::t(lang, "about.models_card");
        card(ui, &compat_title, |ui| {
            ui.label(i18n::t(lang, "about.models").as_ref());
            if let Some(dir) = settings::data_dir() {
                ui.add_space(8.0);
                ui.weak(i18n::t(lang, "about.data_dir").as_ref());
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(dir.display().to_string());
                    if ui
                        .button(i18n::t(lang, "about.open_folder").as_ref())
                        .clicked()
                    {
                        open_folder(&dir);
                    }
                });
            }
        });
        ui.add_space(10.0);
        let disc_title = i18n::t(lang, "about.disclaimer_card");
        card(ui, &disc_title, |ui| {
            ui.weak(i18n::t(lang, "about.disclaimer").as_ref());
        });
    }
}
