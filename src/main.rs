// SPDX-License-Identifier: MIT

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

rust_i18n::i18n!("locales", fallback = "en");

mod app;
mod ble;
mod gaia;
mod i18n;
mod instance;
mod presets;
mod settings;
mod tray;

use eframe::egui;
use instance::{SingleInstance, WINDOW_TITLE};
use tray::IconPixels;

#[cfg(debug_assertions)]
fn parse_args() -> app::LaunchOptions {
    let mut args = std::env::args_os().skip(1);
    let mut opts = app::LaunchOptions::default();
    while let Some(arg) = args.next() {
        match arg.to_string_lossy().as_ref() {
            "--demo" => opts.demo = true,
            "--screenshot" => {
                opts.screenshot = args.next().map(std::path::PathBuf::from);
                opts.demo = true;
            }
            "--theme" => {
                if let Some(val) = args.next() {
                    opts.theme = match val.to_string_lossy().as_ref() {
                        "light" => Some(settings::ThemeChoice::Light),
                        "dark" => Some(settings::ThemeChoice::Dark),
                        "system" => Some(settings::ThemeChoice::System),
                        _ => None,
                    };
                }
            }
            "--lang" => {
                if let Some(val) = args.next() {
                    opts.lang = Some(i18n::Lang::from_code(&val.to_string_lossy()));
                }
            }
            _ => {}
        }
    }
    opts
}

fn main() -> eframe::Result {
    #[cfg(debug_assertions)]
    let opts = parse_args();

    #[cfg(debug_assertions)]
    let skip_guard = opts.demo || opts.screenshot.is_some();
    #[cfg(not(debug_assertions))]
    let skip_guard = false;

    let _instance = if skip_guard {
        None
    } else {
        match SingleInstance::acquire() {
            Some(guard) => Some(guard),
            None => return Ok(()),
        }
    };
    let icon = IconPixels::load();
    let window_icon = egui::IconData {
        rgba: icon.rgba.clone(),
        width: icon.width,
        height: icon.height,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_icon(window_icon)
            .with_inner_size([850.0, 800.0])
            .with_min_inner_size([520.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "bt-gaia-control",
        options,
        Box::new(move |cc| {
            #[cfg(debug_assertions)]
            let app = app::App::new(&cc.egui_ctx, opts, icon);
            #[cfg(not(debug_assertions))]
            let app = app::App::new(&cc.egui_ctx, icon);
            Ok(Box::new(app))
        }),
    )
}
