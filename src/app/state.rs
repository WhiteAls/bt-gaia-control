// SPDX-License-Identifier: MIT

use crate::{
    ble::{self, FLAGS},
    gaia::{self, DSP, EqKnobs, Request, SENN},
    i18n::{self, Lang},
};
use std::{
    borrow::Cow,
    collections::VecDeque,
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Main,
    Equalizer,
    Dsp,
    Console,
    About,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Main,
        Self::Equalizer,
        Self::Dsp,
        Self::Console,
        Self::About,
    ];

    pub fn label(self, lang: Lang) -> Cow<'static, str> {
        let key = match self {
            Self::Main => "tab.main",
            Self::Equalizer => "tab.equalizer",
            Self::Dsp => "tab.dsp",
            Self::Console => "tab.console",
            Self::About => "tab.about",
        };
        i18n::t(lang, key)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartKind {
    #[default]
    Voltage,
    Rssi,
}

impl ChartKind {
    pub fn label(self, lang: Lang) -> Cow<'static, str> {
        match self {
            Self::Voltage => i18n::t(lang, "chart.voltage"),
            Self::Rssi => i18n::t(lang, "chart.rssi"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Discover,
    Pair,
    Connect,
    Refresh,
    ApplyEq,
    ProbeFlags,
    Send,
}

impl Busy {
    pub fn label(self, lang: Lang) -> Cow<'static, str> {
        let key = match self {
            Self::Discover => "busy.discover",
            Self::Pair => "busy.pair",
            Self::Connect => "busy.connect",
            Self::Refresh => "busy.refresh",
            Self::ApplyEq => "busy.apply_eq",
            Self::ProbeFlags => "busy.probe_flags",
            Self::Send => "busy.send",
        };
        i18n::t(lang, key)
    }
}

#[derive(Clone)]
pub struct Sample<T> {
    pub t: f64,
    pub label: String,
    pub value: T,
}

fn push_sample<T>(history: &mut VecDeque<Sample<T>>, value: T) {
    if history.len() >= 240 {
        history.pop_front();
    }
    history.push_back(Sample {
        t: seconds(),
        label: local_hms(),
        value,
    });
}

#[derive(Default)]
pub struct Device {
    pub name: String,
    pub model: Option<String>,
    pub firmware: Option<String>,
    pub battery: Option<u8>,
    pub charging: Option<u8>,
    pub sidetone: Option<u8>,
    pub mode: Option<u16>,
    pub words: [Option<u16>; 2],
    pub flags: [Option<u8>; 8],
    pub voltage_history: VecDeque<Sample<u16>>,
    pub rssi_history: VecDeque<Sample<i8>>,
}

impl Device {
    pub fn mv(&self) -> Option<u16> {
        self.voltage_history.back().map(|s| s.value)
    }

    pub fn rssi(&self) -> Option<i8> {
        self.rssi_history.back().map(|s| s.value)
    }

    pub fn battery_text(&self, lang: Lang) -> String {
        match (self.battery, self.charging) {
            (Some(p), Some(1)) => {
                format!("{p}% · {}", i18n::t(lang, "app.charging_short"))
            }
            (Some(p), Some(2)) => {
                format!("{p}% · {}", i18n::t(lang, "app.charged_short"))
            }
            (Some(p), _) => format!("{p}%"),
            _ => i18n::t(lang, "app.battery_unknown").into_owned(),
        }
    }

    pub fn name(&self) -> &str {
        if self.name.is_empty() {
            "BT GAIA Control"
        } else {
            &self.name
        }
    }

    pub fn reply(&mut self, req: &Request, ack: &gaia::Ack<'_>) -> Option<EqKnobs> {
        let p = ack.payload;
        if ack.status != 0 {
            if ack.status == 1
                && req.vendor == DSP
                && let Some(i) = FLAGS.iter().position(|f| f.0 == req.command)
            {
                self.flags[i] = None;
            }
            return None;
        }
        let first = p.first().copied();
        let word = match p {
            [h, l, ..] => Some(u16::from_be_bytes([*h, *l])),
            _ => None,
        };
        match (req.vendor, req.command) {
            (SENN, 0x0280) => {
                if let [a, b, c, d, e, f] = p {
                    self.firmware = Some(format!(
                        "v{}.{}.{}",
                        u16::from_be_bytes([*a, *b]),
                        u16::from_be_bytes([*c, *d]),
                        u16::from_be_bytes([*e, *f])
                    ));
                }
            }
            (SENN, 0x018b) => {
                let text = p.split(|&v| v == 0).next().unwrap_or_default();
                if text.iter().all(|v| v.is_ascii_graphic() || *v == b' ') {
                    self.model = std::str::from_utf8(text)
                        .ok()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    if let Some(name) = self.model.as_deref().and_then(ble::model_name)
                    {
                        self.name = name.into();
                    }
                }
            }
            (SENN, 0x0182) => self.battery = first.filter(|v| *v <= 100),
            (SENN, 0x0185) => self.charging = first.filter(|v| *v <= 2),
            (SENN, 0x0787) => self.sidetone = first.filter(|v| *v <= 2),
            (SENN, 0x0707) => {
                self.sidetone = req.payload.first().copied().filter(|v| *v <= 2);
            }
            (SENN, 0x0786) => self.mode = word.filter(|v| (1..=2).contains(v)),
            (SENN, 0x0706) => {
                if let [h, l] = req.payload.as_slice() {
                    self.mode = Some(u16::from_be_bytes([*h, *l]))
                        .filter(|v| (1..=2).contains(v));
                }
            }
            (SENN, 0x0685) => {
                if let [0, index @ 0..=1] = req.payload.as_slice() {
                    self.words[usize::from(*index)] = word;
                    if *index == 1
                        && let [Some(x), Some(y)] = self.words
                    {
                        return Some(EqKnobs::decode(x, y));
                    }
                }
            }
            (DSP, 0x0301) => {
                if let Some(v) = first {
                    push_sample(&mut self.rssi_history, v as i8);
                }
            }
            (DSP, 0x0302) => {
                if let Some(mv) = word {
                    push_sample(&mut self.voltage_history, mv);
                }
            }
            (DSP, id) => {
                if let Some((i, &(get, _, max))) = FLAGS
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.0 == id || f.1 == id)
                {
                    let value = if id == get {
                        first
                    } else {
                        req.payload.first().copied()
                    };
                    self.flags[i] = value.filter(|v| *v <= max);
                }
            }
            _ => {}
        }
        None
    }
}

pub fn seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

#[cfg(any(debug_assertions, test))]
pub fn local_day_seconds() -> u32 {
    let st = unsafe { GetLocalTime() };
    u32::from(st.wHour) * 3600 + u32::from(st.wMinute) * 60 + u32::from(st.wSecond)
}

pub fn local_hms() -> String {
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
}

pub struct Measure<'a, T> {
    value: Option<T>,
    sep: &'a str,
    unit: &'a str,
}

impl<T: fmt::Display> fmt::Display for Measure<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.value {
            Some(v) => write!(f, "{v}{}{}", self.sep, self.unit),
            None => f.write_str("—"),
        }
    }
}

pub fn measure<'a, T>(value: Option<T>, sep: &'a str, unit: &'a str) -> Measure<'a, T> {
    Measure { value, sep, unit }
}
