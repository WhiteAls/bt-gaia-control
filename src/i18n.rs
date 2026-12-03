// SPDX-License-Identifier: MIT

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{borrow::Cow, sync::OnceLock};

pub fn available() -> &'static [Cow<'static, str>] {
    static LOCALES: OnceLock<Vec<Cow<'static, str>>> = OnceLock::new();
    LOCALES.get_or_init(|| {
        let mut locales = rust_i18n::available_locales!();
        locales.sort_unstable();
        locales
    })
}

/// Normalized, `Copy` language code backed by `rust-i18n` compiled locales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lang(&'static str);

impl Lang {
    pub const EN: Self = Self("en");

    pub fn from_code(code: &str) -> Self {
        Self(normalize(code))
    }

    pub const fn code(self) -> &'static str {
        self.0
    }

    pub fn badge(self) -> Cow<'static, str> {
        t(self, "locale.badge")
    }

    pub fn native_name(self) -> Cow<'static, str> {
        t(self, "locale.name")
    }
}

impl Default for Lang {
    fn default() -> Self {
        Self::EN
    }
}

impl Serialize for Lang {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for Lang {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::from_code(&raw))
    }
}

pub fn normalize(code: &str) -> &'static str {
    let prefix = code
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    available()
        .iter()
        .find(|loc| loc.as_ref() == prefix)
        .map_or("en", |loc| loc.as_ref())
}

pub fn t(lang: Lang, key: &'static str) -> Cow<'static, str> {
    crate::_rust_i18n_translate(lang.code(), key)
}

pub fn gaia_status(lang: Lang, status: u8) -> Cow<'static, str> {
    let key = match status {
        0 => "gaia.status.0",
        1 => "gaia.status.1",
        2 => "gaia.status.2",
        3 => "gaia.status.3",
        4 => "gaia.status.4",
        5 => "gaia.status.5",
        6 => "gaia.status.6",
        7 => "gaia.status.7",
        _ => "gaia.status.unknown",
    };
    t(lang, key)
}

pub fn stock_preset_name(lang: Lang, index: usize) -> Cow<'static, str> {
    let key = match index {
        0 => "eq.stock.0",
        1 => "eq.stock.1",
        2 => "eq.stock.2",
        3 => "eq.stock.3",
        4 => "eq.stock.4",
        5 => "eq.stock.5",
        6 => "eq.stock.6",
        _ => return Cow::Borrowed(""),
    };
    t(lang, key)
}

pub fn band_name(lang: Lang, index: usize) -> Cow<'static, str> {
    let key = match index {
        0 => "eq.band.0",
        1 => "eq.band.1",
        2 => "eq.band.2",
        _ => return Cow::Borrowed(""),
    };
    t(lang, key)
}

pub fn flag_name(lang: Lang, index: usize) -> Cow<'static, str> {
    let key = match index {
        0 => "dsp.flag.0",
        1 => "dsp.flag.1",
        2 => "dsp.flag.2",
        3 => "dsp.flag.3",
        4 => "dsp.flag.4",
        5 => "dsp.flag.5",
        6 => "dsp.flag.6",
        7 => "dsp.flag.7",
        _ => return Cow::Borrowed(""),
    };
    t(lang, key)
}

pub fn flag_value_label(lang: Lang, index: usize, value: u8) -> Cow<'static, str> {
    match (index, value) {
        (2, v) => Cow::Owned(format!("{v} — {} {v}", t(lang, "dsp.bank"))),
        (4, 1) => t(lang, "dsp.profile.1"),
        (4, 2) => t(lang, "dsp.profile.2"),
        (4, v) => Cow::Owned(format!("{v} — {} {v}", t(lang, "dsp.profile.other"))),
        (_, v) => Cow::Owned(v.to_string()),
    }
}

pub fn charging_text(lang: Lang, value: Option<u8>) -> Cow<'static, str> {
    let key = match value {
        Some(0) => "main.charging.off",
        Some(1) => "main.charging.on",
        Some(2) => "main.charging.done",
        _ => "main.charging.unknown",
    };
    t(lang, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashMap};

    #[test]
    fn normalizes_locale_tags_and_falls_back_to_english() {
        assert_eq!(normalize("ru-RU"), "ru");
        assert_eq!(normalize("RU"), "ru");
        assert_eq!(normalize("en-US"), "en");
        assert_eq!(normalize("de-DE"), "en");
        assert_eq!(normalize(""), "en");
    }

    #[test]
    fn all_locale_files_match_english_key_set() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
        let en_raw = std::fs::read_to_string(dir.join("en.json")).unwrap();
        let en: HashMap<String, String> = serde_json::from_str(&en_raw).unwrap();
        let en_keys: BTreeSet<&str> = en.keys().map(String::as_str).collect();
        assert!(!en_keys.is_empty());
        for code in available() {
            let raw =
                std::fs::read_to_string(dir.join(format!("{code}.json"))).unwrap();
            let map: HashMap<String, String> = serde_json::from_str(&raw).unwrap();
            let keys: BTreeSet<&str> = map.keys().map(String::as_str).collect();
            assert_eq!(keys, en_keys, "key mismatch in locale {code}");
            assert!(
                map.values().all(|v| !v.trim().is_empty()),
                "empty value in locale {code}"
            );
        }
    }
}
