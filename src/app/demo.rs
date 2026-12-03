// SPDX-License-Identifier: MIT

use super::{
    App,
    state::{Device, Sample, local_day_seconds, seconds},
};
use crate::{
    ble::{BleCommand, FLAGS},
    gaia::{self, DSP, EqKnobs, Request, SENN},
    i18n::{self, Lang},
    presets::Preset,
    settings::{Settings, ThemeChoice},
};

impl App {
    pub(crate) fn demo_with_lang(lang: Lang) -> Self {
        let mut app = Self {
            demo: true,
            settings: Settings {
                lang,
                theme: ThemeChoice::System,
            },
            connected: true,
            preset_available: true,
            device: Device {
                name: "HD 458BT".into(),
                model: Some("HD458 R".into()),
                firmware: Some("v5.8.0".into()),
                battery: Some(90),
                charging: Some(0),
                sidetone: Some(0),
                mode: Some(1),
                flags: [
                    Some(1),
                    Some(0),
                    Some(0),
                    Some(0),
                    Some(1),
                    Some(0),
                    Some(0),
                    Some(1),
                ],
                ..Device::default()
            },
            eq: EqKnobs::decode(0xb051, 0x4050),
            presets: vec![Preset {
                name: i18n::t(lang, "demo.preset_name").into_owned(),
                eq: EqKnobs {
                    gains: [2.0, -1.0, 0.5],
                    boost: false,
                },
            }],
            ..Self::with_defaults()
        };
        let now = seconds();
        let base_sec = local_day_seconds();
        let mvs = [3952_u16, 3949, 3950, 3946, 3940, 3943, 3939, 3937];
        let rssis = [-41_i8, -39, -37, -38, -35, -36, -34, -36];
        for (i, (mv, rssi)) in mvs.into_iter().zip(rssis).enumerate() {
            let ago = 15 * (7 - i) as u32;
            let s = (base_sec + 86_400 - ago) % 86_400;
            let label = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
            let t = now - f64::from(ago);
            app.device.voltage_history.push_back(Sample {
                t,
                label: label.clone(),
                value: mv,
            });
            app.device.rssi_history.push_back(Sample {
                t,
                label,
                value: rssi,
            });
        }
        app.mock(Request::new(DSP, 0x0300, []));
        app.mock(Request::new(DSP, 0x0302, []));
        app.mock(Request::new(DSP, 0x0301, []));
        app.note = None;
        app.console_note = None;
        app
    }

    pub(super) fn issue_demo(&mut self, cmd: BleCommand) {
        let lang = self.settings.lang;
        match cmd {
            BleCommand::Send(req) => self.mock(req),
            BleCommand::Apply(eq, _) => {
                for req in eq.writes() {
                    self.mock(req);
                }
                self.eq_dirty = false;
                self.note = Some(i18n::t(lang, "eq.saved_demo").into_owned());
            }
            BleCommand::ProbeFlags => {
                for (get, _, _) in FLAGS {
                    self.mock(Request::new(DSP, get, []));
                }
                self.console_note =
                    Some(i18n::t(lang, "console.flags_demo").into_owned());
            }
            BleCommand::Refresh => self.mock(Request::new(DSP, 0x0302, [])),
            _ => {}
        }
    }

    fn mock(&mut self, req: Request) {
        self.log(format!("TX  {}", gaia::hex(&req.bytes())));
        let given = match (req.vendor, req.command) {
            (DSP, 0x0300) => Some(vec![1, 2, 5]),
            (DSP, 0x0302) => Some(3937_u16.to_be_bytes().to_vec()),
            (DSP, 0x0301) => Some(vec![(-36_i8) as u8]),
            (DSP, id) => FLAGS
                .iter()
                .position(|f| f.0 == id)
                .map(|i| vec![self.device.flags[i].unwrap_or_default()])
                .or_else(|| {
                    (id == 0x021b || FLAGS.iter().any(|f| f.1 == id)).then(Vec::new)
                }),
            (SENN, 0x0707 | 0x0706 | 0x0605 | 0x0101) => Some(Vec::new()),
            (SENN, 0x0182) => Some(vec![90, 0]),
            _ => None,
        };
        let status = u8::from(given.is_none());
        let bytes = [
            req.vendor.to_be_bytes().as_slice(),
            &(req.command | 0x8000).to_be_bytes(),
            &[status],
            given.as_deref().unwrap_or_default(),
        ]
        .concat();
        let lang = self.settings.lang;
        self.log(format!(
            "RX  {}  ·  {} ({status})",
            gaia::hex(&bytes),
            i18n::gaia_status(lang, status)
        ));
        self.reply(&req, &bytes, true);
    }
}
