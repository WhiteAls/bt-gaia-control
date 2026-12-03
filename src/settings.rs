// SPDX-License-Identifier: MIT

use crate::i18n::{self, Lang};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn to_egui(self) -> egui::ThemePreference {
        match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        }
    }

    pub fn label(self, lang: Lang) -> Cow<'static, str> {
        match self {
            Self::System => i18n::t(lang, "app.theme.system"),
            Self::Light => i18n::t(lang, "app.theme.light"),
            Self::Dark => i18n::t(lang, "app.theme.dark"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub theme: ThemeChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: system_lang(),
            theme: ThemeChoice::System,
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("bt-gaia-control"))
}

pub fn data_path(file: &str) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(file))
}

pub fn save_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(dir)?;
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|err| err.error)?;
    Ok(())
}

pub fn path() -> Option<PathBuf> {
    data_path("settings.json")
}

pub fn load(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: Settings) -> io::Result<()> {
    save_json(path, &settings)
}

pub fn system_lang() -> Lang {
    let mut buf = [0_u16; 85];
    let len =
        unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut buf) };
    if len <= 1 {
        return Lang::EN;
    }
    let locale = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
    Lang::from_code(&locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads_settings_atomically() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("app/settings.json");
        let expected = Settings {
            lang: Lang::from_code("ru"),
            theme: ThemeChoice::Dark,
        };
        save(&file, expected).unwrap();
        assert_eq!(load(&file), expected);
    }
}
