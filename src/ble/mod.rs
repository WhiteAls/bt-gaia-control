// SPDX-License-Identifier: MIT

mod conn;
mod discover;
pub mod error;
mod pair;
mod worker;

use crate::{
    gaia::{self, DSP, EqKnobs, Request},
    presets::Preset,
};
use windows::{
    Devices::Bluetooth::BluetoothAddressType,
    core::{GUID, HSTRING},
};

pub use error::BleError;
pub use worker::start;

pub(crate) const SERVICE: GUID =
    GUID::from_u128(0x0000fdce_0000_1000_8000_00805f9b34fb);
pub(crate) const WRITE: GUID = GUID::from_u128(0x63331338_23c1_11e5_b696_feff819cdc9f);
pub(crate) const READ: GUID = GUID::from_u128(0x63331339_23c1_11e5_b696_feff819cdc9f);

pub const FLAGS: [(u16, u16, u8); 8] = [
    (0x0287, 0x0207, 1),
    (0x028a, 0x020a, 1),
    (0x0292, 0x0212, 7),
    (0x0285, 0x0205, 1),
    (0x0294, 0x0214, 6),
    (0x0295, 0x0215, 1),
    (0x0296, 0x0216, 1),
    (0x02a0, 0x0220, 1),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Device(HSTRING),
    Address(u64, Option<BluetoothAddressType>),
}

impl Target {
    pub fn address(&self) -> Option<u64> {
        match self {
            Self::Address(address, _) => Some(*address),
            Self::Device(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub target: Target,
    pub paired: bool,
}

pub enum BleCommand {
    Discover,
    Pair(Target),
    Connect(Target),
    Disconnect,
    Refresh,
    ProbeFlags,
    Send(Request),
    Apply(EqKnobs, bool),
    Save(Vec<Preset>),
}

pub enum BleEvent {
    Devices(Vec<Candidate>),
    Connected(String),
    Disconnected,
    Wire(String),
    Reply(Request, Vec<u8>),
    EqApplied,
    PresetsLoaded(Vec<Preset>),
    PresetsSaved(Vec<Preset>),
    Error(BleError),
    Idle,
}

fn contains_ascii_ci(haystack: &str, needle: &[u8]) -> bool {
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

pub fn model_name(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return None;
    }
    if name.contains("458") {
        Some("HD 458BT")
    } else if name.contains("450") {
        Some("HD 450BT")
    } else if contains_ascii_ci(name, b"sennheiser") {
        Some("Sennheiser")
    } else {
        None
    }
}

pub fn format_address(address: u64) -> String {
    let b = address.to_be_bytes();
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[2], b[3], b[4], b[5], b[6], b[7]
    )
}

pub fn parse_address(text: &str) -> Option<u64> {
    let mut value = 0_u64;
    let mut digits = 0_u8;
    for b in text.trim().bytes() {
        if b == b':' || b == b'-' {
            continue;
        }
        let nibble = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        };
        if digits >= 12 {
            return None;
        }
        value = (value << 4) | u64::from(nibble);
        digits += 1;
    }
    (digits == 12).then_some(value)
}

pub(crate) fn target_tag(target: &Target) -> String {
    match target {
        Target::Device(id) => format!("id:{}", id.to_string_lossy()),
        Target::Address(mac, Some(kind)) => format!("mac:{mac:012X} type={}", kind.0),
        Target::Address(mac, None) => format!("mac:{mac:012X}"),
    }
}

pub(crate) const TELEMETRY: [(u16, u16); 4] = [
    (gaia::SENN, 0x0182),
    (gaia::SENN, 0x0185),
    (DSP, 0x0301),
    (DSP, 0x0302),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_complete_mac_and_rejects_non_hex_or_short_input() {
        assert_eq!(parse_address("AA:BB:01:02:03:FF"), Some(0xaabb010203ff));
        assert_eq!(format_address(0xaabb010203ff), "AA:BB:01:02:03:FF");
        assert_eq!(parse_address("AA:BB:CC"), None);
        assert_eq!(parse_address("+A:BB:01:02:03:FF"), None);
    }

    #[test]
    fn matches_mac_in_both_pnp_and_aep_device_ids() {
        let mac = 0x001b_66d1_28e8;
        assert!(discover::id_matches_mac(
            r"\\?\BTHLEDevice#{0000fdce-0000-1000-8000-00805f9b34fb}_001b66d128e8#9",
            mac
        ));
        assert!(discover::id_matches_mac(
            "BluetoothLE#BluetoothLE9c:b6:d0:11:22:33-00:1b:66:d1:28:e8",
            mac
        ));
        assert!(!discover::id_matches_mac(
            r"\\?\BTHLE#Dev_aabbccddeeff#1",
            mac
        ));
    }
}
