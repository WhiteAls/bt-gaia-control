// SPDX-License-Identifier: MIT

pub const SENN: u16 = 0x0494;
pub const DSP: u16 = 0x000a;
pub const NEW_STORAGE: u16 = 0x4000;
pub const BASS_BOOST: u16 = 0x1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub vendor: u16,
    pub command: u16,
    pub payload: Vec<u8>,
}

impl Request {
    pub fn new(vendor: u16, command: u16, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            vendor,
            command,
            payload: payload.into(),
        }
    }

    pub fn from_words(vendor: u16, command: u16, words: &[u16]) -> Self {
        let mut payload = Vec::with_capacity(words.len() * 2);
        for word in words {
            payload.extend_from_slice(&word.to_be_bytes());
        }
        Self {
            vendor,
            command,
            payload,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        [
            self.vendor.to_be_bytes().as_slice(),
            &self.command.to_be_bytes(),
            &self.payload,
        ]
        .concat()
    }

    pub fn matches(&self, ack: &Ack<'_>) -> bool {
        self.vendor == ack.vendor && self.command | 0x8000 == ack.command
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Ack<'a> {
    pub vendor: u16,
    pub command: u16,
    pub status: u8,
    pub payload: &'a [u8],
}

pub fn decode(bytes: &[u8]) -> Option<Ack<'_>> {
    let [vh, vl, ch, cl, status, payload @ ..] = bytes else {
        return None;
    };
    if ch & 0x80 == 0 {
        return None;
    }
    Some(Ack {
        vendor: u16::from_be_bytes([*vh, *vl]),
        command: u16::from_be_bytes([*ch, *cl]),
        status: *status,
        payload,
    })
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len().saturating_mul(3));
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let _ = write!(out, "{b:02X}");
    }
    out
}

pub fn parse_request(vendor: &str, cmd: &str, payload: &str) -> Option<Request> {
    fn word(s: &str) -> Option<u16> {
        let s = s.trim();
        let s = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        u16::from_str_radix(s, 16).ok()
    }
    let command = word(cmd)?;
    if command & 0x8000 != 0 || payload.len() > 4096 {
        return None;
    }
    fn nibble(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let mut bytes = Vec::with_capacity(payload.len() / 2);
    let mut high: Option<u8> = None;
    for b in payload.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let n = nibble(b)?;
        match high.take() {
            None => high = Some(n),
            Some(hi) => bytes.push((hi << 4) | n),
        }
    }
    if high.is_some() {
        return None;
    }
    Some(Request::new(word(vendor)?, command, bytes))
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize,
)]
pub struct EqKnobs {
    pub gains: [f64; 3],
    pub boost: bool,
}

impl EqKnobs {
    pub fn decode(x: u16, y: u16) -> Self {
        let gains = [x as u8, (x >> 8) as u8, y as u8]
            .map(|v| (f64::from(v as i8) / 127.0 * 600.0).round() / 100.0);
        Self {
            gains,
            boost: y & BASS_BOOST != 0,
        }
    }

    pub fn encode(self) -> (u16, u16) {
        let [b, m, t] = self
            .gains
            .map(|g| (g.clamp(-6.0, 6.0) / 6.0 * 127.0).round() as i8 as u8);
        (
            u16::from_le_bytes([b, m]),
            u16::from(t) | NEW_STORAGE | if self.boost { BASS_BOOST } else { 0 },
        )
    }

    pub fn dsp_parameters(self) -> (f64, f64, f64, u16) {
        let mut t = self.gains.map(|g| g.clamp(-6.0, 6.0));
        if self.boost {
            t[0] += 5.0;
        }
        let avg = t.iter().sum::<f64>() / 3.0;
        let t = t.map(|g| g - avg);
        let over = t.into_iter().fold(4.0, f64::max) - 4.0;
        let [n, i, r] = t.map(|g| g - over);
        (i, n - i, r - i, if self.boost { 150 } else { 280 })
    }

    pub fn writes(self) -> [Request; 3] {
        fn gain(db: f64) -> u16 {
            (60.0 * db) as i16 as u16
        }
        let (master, low, high, hz) = self.dsp_parameters();
        let words = [
            9,
            257,
            gain(master),
            272,
            10,
            273,
            3 * hz,
            274,
            gain(low),
            275,
            2896,
            288,
            11,
            289,
            4800,
            290,
            gain(high),
            291,
            2896,
            0,
        ];
        let (x, y) = self.encode();
        [
            Request::from_words(DSP, 0x021b, &words),
            Request::from_words(SENN, 0x0605, &[0, x]),
            Request::from_words(SENN, 0x0605, &[1, y]),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gatt_packet_has_no_serial_header_and_matches_ack() {
        let request = Request::new(SENN, 0x0182, []);
        assert_eq!(request.bytes(), [4, 148, 1, 130]);
        let ack = decode(&[4, 148, 129, 130, 0, 90, 0]).unwrap();
        assert!(request.matches(&ack));
        assert_eq!(ack.payload, [90, 0]);
        assert!(!request.matches(&decode(&[0, 10, 129, 130, 0]).unwrap()));
        assert!(decode(&[4, 148, 129, 130]).is_none());
        assert!(decode(&[4, 148, 1, 130, 0]).is_none());
    }

    #[test]
    fn live_eq_vector_round_trips() {
        let knobs = EqKnobs::decode(0xb051, 0x4050);
        assert_eq!(
            knobs,
            EqKnobs {
                gains: [3.83, -3.78, 3.78],
                boost: false
            }
        );
        assert_eq!(knobs.encode(), (0xb051, 0x4050));
    }

    #[test]
    fn all_supported_signed_knob_values_round_trip() {
        for value in -127_i8..=127 {
            let byte = value as u8;
            let x = u16::from_le_bytes([byte; 2]);
            let y = NEW_STORAGE | BASS_BOOST | u16::from(byte);
            let knobs = EqKnobs::decode(x, y);
            assert!(knobs.boost);
            assert_eq!(knobs.encode(), (x, y));
        }
    }

    #[test]
    fn boost_group_uses_two_shelves_and_writes_knobs_afterwards() {
        let writes = EqKnobs {
            gains: [0.0, 0.0, 0.0],
            boost: true,
        }
        .writes();
        assert_eq!(
            hex(&writes[0].bytes()),
            concat!(
                "00 0A 02 1B 00 09 01 01 FF 9C 01 10 00 0A 01 11 01 C2 01 12 01 2C ",
                "01 13 0B 50 01 20 00 0B 01 21 12 C0 01 22 00 00 01 23 0B 50 00 00"
            )
        );
        assert_eq!(hex(&writes[1].bytes()), "04 94 06 05 00 00 00 00");
        assert_eq!(hex(&writes[2].bytes()), "04 94 06 05 00 01 50 00");
    }

    #[test]
    fn console_rejects_malformed_hex_and_ack_commands() {
        assert!(parse_request("000a", "8301", "").is_none());
        assert!(parse_request("000a", "0301", "1").is_none());
        assert!(parse_request("000a", "0301", "+1").is_none());
    }
}
