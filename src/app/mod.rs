// SPDX-License-Identifier: MIT

#[cfg(any(debug_assertions, test))]
mod capture;
mod charts;
#[cfg(any(debug_assertions, test))]
mod demo;
mod header;
mod state;
mod tabs;
mod theme;

#[cfg(any(debug_assertions, test))]
use self::capture::Capture;
use self::state::{Busy, ChartKind, Device, Tab, local_hms};
use crate::{
    ble::{self, BleCommand, BleError, BleEvent, Candidate, Target},
    gaia::{self, DSP, EqKnobs, Request, SENN},
    i18n::{self, Lang},
    presets::Preset,
    settings::{self, Settings, ThemeChoice},
    tray::{self, IconPixels, Tray},
};
use eframe::egui::{self, vec2};
use std::{collections::VecDeque, path::PathBuf, sync::mpsc::Receiver};
use tokio::sync::mpsc::UnboundedSender;

#[cfg(any(debug_assertions, test))]
#[derive(Default)]
pub struct LaunchOptions {
    pub demo: bool,
    pub screenshot: Option<PathBuf>,
    pub theme: Option<ThemeChoice>,
    pub lang: Option<Lang>,
}

#[derive(Default)]
pub struct App {
    #[cfg(any(debug_assertions, test))]
    demo: bool,
    #[cfg(any(debug_assertions, test))]
    capture: Option<Capture>,
    tx: Option<UnboundedSender<BleCommand>>,
    rx: Option<Receiver<BleEvent>>,
    tray: Option<Tray>,
    last_tray_tooltip: String,
    trimmed_while_hidden: bool,
    exit: bool,
    settings: Settings,
    settings_path: Option<PathBuf>,
    tab: Tab,
    chart: ChartKind,
    connected: bool,
    auto_connect: bool,
    pending_connect: Option<Target>,
    busy: Option<Busy>,
    device: Device,
    candidates: Vec<Candidate>,
    selected: Option<Target>,
    mac: String,
    eq: EqKnobs,
    eq_dirty: bool,
    preset_name: String,
    presets: Vec<Preset>,
    delete: Option<String>,
    confirm_reset: bool,
    needs_pairing_help: bool,
    preset_available: bool,
    saving: bool,
    vendor: String,
    command: String,
    payload: String,
    log: VecDeque<String>,
    log_text: String,
    error: Option<String>,
    note: Option<String>,
    console_note: Option<String>,
}

impl App {
    pub(super) fn with_defaults() -> Self {
        Self {
            vendor: "000A".into(),
            command: "0300".into(),
            ..Self::default()
        }
    }

    fn init_base(
        ctx: &egui::Context,
        settings: Settings,
        settings_path: Option<PathBuf>,
        icon: Option<IconPixels>,
        start_worker: bool,
    ) -> Self {
        ctx.set_theme(settings.theme.to_egui());
        let mut app = Self {
            settings,
            settings_path,
            ..Self::with_defaults()
        };
        if let Some(pixels) = icon {
            app.tray = Tray::new(ctx, app.settings.lang, pixels);
        }
        if start_worker {
            app.start_ble(ctx);
        }
        app.update_tray();
        app
    }

    #[cfg(any(debug_assertions, test))]
    pub fn new(ctx: &egui::Context, opts: LaunchOptions, icon: IconPixels) -> Self {
        theme::configure(ctx);
        let settings_path = settings::path();
        let mut loaded = settings_path
            .as_deref()
            .map(settings::load)
            .unwrap_or_default();
        if let Some(theme) = opts.theme {
            loaded.theme = theme;
        }
        if let Some(lang) = opts.lang {
            loaded.lang = lang;
        }
        if opts.demo {
            ctx.set_theme(loaded.theme.to_egui());
            let mut app = Self::demo_with_lang(loaded.lang);
            app.settings = loaded;
            app.settings_path = settings_path;
            if let Some(dir) = opts.screenshot {
                app.capture = Some(Capture::new(dir));
            } else {
                app.tray = Tray::new(ctx, app.settings.lang, icon);
            }
            app.update_tray();
            return app;
        }
        let icon = opts.screenshot.is_none().then_some(icon);
        let mut app = Self::init_base(ctx, loaded, settings_path, icon, true);
        if let Some(dir) = opts.screenshot {
            app.capture = Some(Capture::new(dir));
        }
        app
    }

    #[cfg(not(any(debug_assertions, test)))]
    pub fn new(ctx: &egui::Context, icon: IconPixels) -> Self {
        theme::configure(ctx);
        let settings_path = settings::path();
        let loaded = settings_path
            .as_deref()
            .map(settings::load)
            .unwrap_or_default();
        Self::init_base(ctx, loaded, settings_path, Some(icon), true)
    }

    fn start_ble(&mut self, ctx: &egui::Context) {
        let (tx, rx) = ble::start(ctx.clone());
        self.tx = Some(tx);
        self.rx = Some(rx);
        self.auto_connect = true;
        self.issue(BleCommand::Discover, Busy::Discover);
    }

    pub(super) fn is_demo(&self) -> bool {
        #[cfg(any(debug_assertions, test))]
        {
            self.demo
        }
        #[cfg(not(any(debug_assertions, test)))]
        {
            false
        }
    }

    fn persist_settings(&self) {
        if self.is_demo() {
            return;
        }
        if let Some(path) = self.settings_path.clone() {
            let current = self.settings;
            std::thread::spawn(move || {
                let _ = settings::save(&path, current);
            });
        }
    }

    pub(super) fn set_lang(&mut self, lang: Lang) {
        if self.settings.lang == lang {
            return;
        }
        self.settings.lang = lang;
        if let Some(tray) = &self.tray {
            tray.set_lang(lang);
        }
        self.update_tray();
        self.persist_settings();
    }

    pub(super) fn set_theme(&mut self, ctx: &egui::Context, theme: ThemeChoice) {
        self.settings.theme = theme;
        ctx.set_theme(theme.to_egui());
        self.persist_settings();
    }

    pub(super) fn log(&mut self, line: String) {
        let entry = format!("{}  {line}", local_hms());
        if self.log.len() >= 512 {
            self.log.pop_front();
            self.log.push_back(entry);
            self.rebuild_log_text();
        } else {
            if !self.log_text.is_empty() {
                self.log_text.push('\n');
            }
            self.log_text.push_str(&entry);
            self.log.push_back(entry);
        }
    }

    pub(super) fn clear_log(&mut self) {
        self.log.clear();
        self.log_text.clear();
    }

    fn rebuild_log_text(&mut self) {
        self.log_text.clear();
        for (i, line) in self.log.iter().enumerate() {
            if i > 0 {
                self.log_text.push('\n');
            }
            self.log_text.push_str(line);
        }
    }

    fn update_tray(&mut self) {
        let Some(tray) = &self.tray else { return };
        let lang = self.settings.lang;
        let name = self.device.name();
        let mv_unit = i18n::t(lang, "unit.mv");
        let text = match (self.connected, self.device.battery, self.device.mv()) {
            (true, Some(p), Some(mv)) => format!("{name} — {p}% ({mv} {mv_unit})"),
            (true, _, _) => format!("{name} — {}", self.device.battery_text(lang)),
            (false, _, _) => {
                format!("{name} — {}", i18n::t(lang, "app.disconnected"))
            }
        };
        if text != self.last_tray_tooltip {
            tray.update(&text);
            self.last_tray_tooltip = text;
        }
    }

    pub(super) fn issue(&mut self, cmd: BleCommand, kind: Busy) {
        if self.busy.is_some() {
            return;
        }
        self.error = None;
        self.note = None;
        #[cfg(any(debug_assertions, test))]
        if self.demo {
            self.issue_demo(cmd);
            return;
        }
        if self.tx.as_ref().is_some_and(|tx| tx.send(cmd).is_ok()) {
            self.busy = Some(kind);
        } else {
            self.error = Some(
                i18n::t(self.settings.lang, "err.worker_unavailable").into_owned(),
            );
        }
    }

    pub(super) fn reply(&mut self, req: &Request, bytes: &[u8], interactive: bool) {
        let Some(ack) = gaia::decode(bytes) else {
            return;
        };
        if let Some(eq) = self.device.reply(req, &ack)
            && !self.eq_dirty
        {
            self.eq = eq;
        }
        let lang = self.settings.lang;
        if ack.status == 0 {
            let show_console = interactive && self.tab == Tab::Console;
            match (req.vendor, req.command, ack.payload) {
                (DSP, 0x0300, [a, b, c]) if show_console => {
                    self.console_note = Some(format!(
                        "{}: {a}.{b}.{c}",
                        i18n::t(lang, "console.api_label")
                    ));
                }
                (DSP, 0x0302, [h, l]) if show_console => {
                    let mv = u16::from_be_bytes([*h, *l]);
                    self.console_note = Some(format!(
                        "{}: {mv} {}",
                        i18n::t(lang, "console.voltage_label"),
                        i18n::t(lang, "unit.mv")
                    ));
                }
                (DSP, 0x0301, [v]) if show_console => {
                    self.console_note = Some(format!(
                        "RSSI: {} {}",
                        *v as i8,
                        i18n::t(lang, "unit.dbm")
                    ));
                }
                (SENN, 0x0101, _) => {
                    self.note = Some(i18n::t(lang, "dsp.reset_sent").into_owned());
                }
                _ => {}
            }
        }
        if ack.status != 0 && self.busy == Some(Busy::Send) {
            self.error = Some(BleError::Rejected(req.command, ack.status).format(lang));
        }
    }

    pub(crate) fn event(&mut self, event: BleEvent) {
        let lang = self.settings.lang;
        match event {
            BleEvent::Devices(found) => {
                if self
                    .selected
                    .as_ref()
                    .is_none_or(|t| !found.iter().any(|d| &d.target == t))
                {
                    self.selected = found.first().map(|d| d.target.clone());
                }
                if found.is_empty() && self.error.is_none() {
                    self.note = Some(i18n::t(lang, "conn.none_found").into_owned());
                }
                if self.auto_connect {
                    self.auto_connect = false;
                    self.pending_connect =
                        found.iter().find(|d| d.paired).map(|d| d.target.clone());
                }
                self.candidates = found;
            }
            BleEvent::Connected(name) => {
                self.connected = true;
                self.needs_pairing_help = false;
                self.device = Device {
                    name,
                    ..Device::default()
                };
                self.eq_dirty = false;
                self.update_tray();
            }
            BleEvent::Disconnected => {
                self.connected = false;
                self.update_tray();
            }
            BleEvent::Error(err) => {
                if matches!(err, BleError::EncryptionRequired) {
                    self.needs_pairing_help = true;
                }
                if matches!(
                    err,
                    BleError::PresetsDirMissing
                        | BleError::PresetsLoad
                        | BleError::PresetsSave
                ) {
                    self.saving = false;
                }
                self.error = Some(err.format(lang));
            }
            BleEvent::Wire(line) => self.log(line),
            BleEvent::Reply(req, bytes) => {
                let interactive = self.busy == Some(Busy::Send);
                self.reply(&req, &bytes, interactive);
                self.update_tray();
            }
            BleEvent::Idle => {
                if self.busy == Some(Busy::ProbeFlags) && self.error.is_none() {
                    self.console_note =
                        Some(i18n::t(lang, "console.flags_updated").into_owned());
                }
                self.busy = None;
                if let Some(target) = self.pending_connect.take() {
                    self.issue(BleCommand::Connect(target), Busy::Connect);
                }
            }
            BleEvent::EqApplied => {
                self.eq_dirty = false;
                if self.error.is_none() {
                    self.note = Some(i18n::t(lang, "eq.saved").into_owned());
                }
            }
            BleEvent::PresetsLoaded(items) => {
                self.presets = items;
                self.preset_available = true;
            }
            BleEvent::PresetsSaved(items) => {
                self.presets = items;
                self.saving = false;
                self.note = Some(i18n::t(lang, "eq.presets_saved").into_owned());
            }
        }
    }

    pub(super) fn change(
        &mut self,
        vendor: u16,
        cmd: u16,
        payload: impl Into<Vec<u8>>,
    ) {
        self.issue(
            BleCommand::Send(Request::new(vendor, cmd, payload)),
            Busy::Send,
        );
    }

    pub(super) fn ready(&self) -> bool {
        self.connected && self.busy.is_none()
    }

    pub(super) fn refresh(&mut self) {
        if self.connected {
            self.issue(BleCommand::Refresh, Busy::Refresh);
        } else {
            self.issue(BleCommand::Discover, Busy::Discover);
        }
    }

    pub(super) fn save_presets(&mut self, next: Vec<Preset>) {
        if self.is_demo() {
            self.presets = next;
            return;
        }
        if self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.send(BleCommand::Save(next)).is_ok())
        {
            self.saving = true;
        } else {
            self.error =
                Some(i18n::t(self.settings.lang, "eq.presets_save_err").into_owned());
        }
    }

    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("header")
            .frame(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(20, 14))
                    .fill(ui.visuals().window_fill),
            )
            .show(ui, |ui| self.header(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(20, 12))
                    .fill(ui.visuals().panel_fill),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.tab as u8)
                    .show(ui, |ui| {
                        // Fixed-height strip prevents content shift during updates.
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if let Some(error) = &self.error {
                                    ui.colored_label(
                                        ui.visuals().error_fg_color,
                                        error,
                                    );
                                } else if let Some(note) = &self.note {
                                    ui.colored_label(
                                        ui.visuals().hyperlink_color,
                                        note,
                                    );
                                }
                            },
                        );
                        ui.add_space(4.0);
                        if self.needs_pairing_help {
                            self.pairing_help(ui);
                            ui.add_space(10.0);
                        }
                        match self.tab {
                            Tab::Main => self.main_tab(ui),
                            Tab::Equalizer => self.eq_tab(ui),
                            Tab::Dsp => self.dsp_tab(ui),
                            Tab::Console => self.console_tab(ui),
                            Tab::About => self.about_tab(ui),
                        }
                    });
            });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Some(event) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.event(event);
        }
        while let Some(action) = self.tray.as_ref().and_then(Tray::next) {
            match action {
                tray::Action::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                tray::Action::Refresh => self.refresh(),
                tray::Action::Exit => {
                    self.exit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.tray.is_some()
            && !self.exit
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // ViewportInfo::visible() only inspects minimized/occluded, not
            // Visible(false); minimizing before hiding lets eframe skip GL
            // frames in tray and triggers working-set trimming on the next tick.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let hidden = ctx.input(|i| i.viewport().visible()) == Some(false);
        if hidden && !self.trimmed_while_hidden {
            crate::instance::trim_working_set();
            self.trimmed_while_hidden = true;
        } else if !hidden {
            self.trimmed_while_hidden = false;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(any(debug_assertions, test))]
        if let Some(capture) = &self.capture {
            self.tab = capture.tab();
        }
        self.draw(ui);
        #[cfg(any(debug_assertions, test))]
        if let Some(capture) = &mut self.capture {
            match capture.advance(ui.ctx()) {
                Ok(true) => {
                    self.capture = None;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Ok(false) => {}
                Err(()) => {
                    self.error = Some(
                        i18n::t(self.settings.lang, "err.screenshots").into_owned(),
                    );
                    self.capture = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
