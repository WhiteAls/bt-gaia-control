// SPDX-License-Identifier: MIT

use super::state::Tab;
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

pub struct Capture {
    dir: PathBuf,
    index: usize,
    result: Option<Receiver<bool>>,
}

impl Capture {
    const TABS: [(Tab, &str); 5] = [
        (Tab::Main, "main.png"),
        (Tab::Equalizer, "equalizer.png"),
        (Tab::Dsp, "dsp.png"),
        (Tab::Console, "console.png"),
        (Tab::About, "about.png"),
    ];

    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            index: 0,
            result: None,
        }
    }

    pub fn tab(&self) -> Tab {
        Self::TABS[self.index.min(Self::TABS.len() - 1)].0
    }

    pub fn advance(&mut self, ctx: &egui::Context) -> Result<bool, ()> {
        if let Some(rx) = &self.result {
            match rx.try_recv() {
                Ok(true) => {
                    self.result = None;
                    self.index += 1;
                    return Ok(self.index >= Self::TABS.len());
                }
                Ok(false) | Err(TryRecvError::Disconnected) => {
                    self.result = None;
                    return Err(());
                }
                Err(TryRecvError::Empty) => return Ok(false),
            }
        }
        let path = self.dir.join(Self::TABS[self.index].1);
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
            egui::ScreenshotCallback::new(move |image| {
                thread::spawn(move || {
                    let ok = path
                        .parent()
                        .is_none_or(|d| std::fs::create_dir_all(d).is_ok())
                        && image::save_buffer(
                            &path,
                            image.as_raw(),
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        )
                        .is_ok();
                    let _ = tx.send(ok);
                    repaint.request_repaint();
                });
            }),
        ));
        self.result = Some(rx);
        Ok(false)
    }
}
