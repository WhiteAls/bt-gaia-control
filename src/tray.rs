// SPDX-License-Identifier: MIT

use crate::{
    i18n::{self, Lang},
    instance::WINDOW_TITLE,
};
use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon-32.png");

pub struct IconPixels {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl IconPixels {
    pub fn load() -> Self {
        match image::load_from_memory(ICON_PNG) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (width, height) = rgba.dimensions();
                Self {
                    rgba: rgba.into_raw(),
                    width,
                    height,
                }
            }
            Err(_) => Self {
                rgba: vec![0; 32 * 32 * 4],
                width: 32,
                height: 32,
            },
        }
    }
}

pub enum Action {
    Show,
    Refresh,
    Exit,
}

pub struct Tray {
    icon: TrayIcon,
    show_item: MenuItem,
    refresh_item: MenuItem,
    exit_item: MenuItem,
    actions: Receiver<Action>,
}

impl Tray {
    pub fn new(ctx: &egui::Context, lang: Lang, pixels: IconPixels) -> Option<Self> {
        let menu = Menu::new();
        let show_item =
            MenuItem::new(i18n::t(lang, "app.tray.show").as_ref(), true, None);
        let refresh_item =
            MenuItem::new(i18n::t(lang, "app.tray.refresh").as_ref(), true, None);
        let exit_item =
            MenuItem::new(i18n::t(lang, "app.tray.exit").as_ref(), true, None);
        menu.append_items(&[&show_item, &refresh_item, &exit_item])
            .ok()?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(WINDOW_TITLE)
            .with_icon(Icon::from_rgba(pixels.rgba, pixels.width, pixels.height).ok()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        let (tx, actions) = mpsc::channel();
        let menu_tx = tx.clone();
        let menu_ctx = ctx.clone();
        let (show_id, refresh_id, exit_id) = (
            show_item.id().clone(),
            refresh_item.id().clone(),
            exit_item.id().clone(),
        );
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(
            move |event: MenuEvent| {
                let action = if event.id == show_id {
                    Action::Show
                } else if event.id == refresh_id {
                    Action::Refresh
                } else if event.id == exit_id {
                    Action::Exit
                } else {
                    return;
                };
                if menu_tx.send(action).is_ok() {
                    menu_ctx.request_repaint();
                }
            },
        )));
        let click_ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) && tx.send(Action::Show).is_ok()
            {
                click_ctx.request_repaint();
            }
        }));
        Some(Self {
            icon,
            show_item,
            refresh_item,
            exit_item,
            actions,
        })
    }

    pub fn set_lang(&self, lang: Lang) {
        self.show_item
            .set_text(i18n::t(lang, "app.tray.show").as_ref());
        self.refresh_item
            .set_text(i18n::t(lang, "app.tray.refresh").as_ref());
        self.exit_item
            .set_text(i18n::t(lang, "app.tray.exit").as_ref());
    }

    pub fn update(&self, tooltip: &str) {
        let _ = self.icon.set_tooltip(Some(tooltip));
    }

    pub fn next(&self) -> Option<Action> {
        self.actions.try_recv().ok()
    }
}
