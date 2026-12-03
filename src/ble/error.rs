// SPDX-License-Identifier: MIT

use crate::i18n::{self, Lang};
use std::{borrow::Cow, time::Duration};
use tokio::time;
use windows::{
    Devices::Bluetooth::GenericAttributeProfile::GattCommunicationStatus,
    core::RuntimeType,
};
use windows_future::IAsyncOperation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    DeviceList,
    OpenDevice,
    Pair,
    Unpair,
    FindService,
    FindChars,
    Subscribe,
    WriteCommand,
    GaiaReply,
}

impl Stage {
    pub fn label(self, lang: Lang) -> Cow<'static, str> {
        let key = match self {
            Self::DeviceList => "stage.device_list",
            Self::OpenDevice => "stage.open_device",
            Self::Pair => "stage.pair",
            Self::Unpair => "stage.unpair",
            Self::FindService => "stage.find_service",
            Self::FindChars => "stage.find_chars",
            Self::Subscribe => "stage.subscribe",
            Self::WriteCommand => "stage.write_cmd",
            Self::GaiaReply => "stage.gaia_reply",
        };
        i18n::t(lang, key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingKind {
    BluetoothSubsystem,
    GaiaService,
    GaiaChars,
}

impl MissingKind {
    fn label(self, lang: Lang) -> Cow<'static, str> {
        let key = match self {
            Self::BluetoothSubsystem => "missing.bt",
            Self::GaiaService => "missing.service",
            Self::GaiaChars => "missing.chars",
        };
        i18n::t(lang, key)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BleError {
    Windows(i32),
    Timeout(Stage),
    Link,
    Missing(MissingKind),
    Gatt(i32),
    EncryptionRequired,
    Rejected(u16, u8),
    TooLong,
    ScanWindows(Box<BleError>),
    ScanNearby(Box<BleError>),
    PresetsDirMissing,
    PresetsLoad,
    PresetsSave,
}

impl BleError {
    pub fn format(&self, lang: Lang) -> String {
        match self {
            Self::Windows(code) => {
                format!("{} ({code:#010X}).", i18n::t(lang, "err.windows_bt"))
            }
            Self::Timeout(stage) => {
                format!("{} ({}).", i18n::t(lang, "err.timeout"), stage.label(lang))
            }
            Self::Link => i18n::t(lang, "err.link").into(),
            Self::Missing(kind) => {
                format!("{}: {}.", i18n::t(lang, "err.missing"), kind.label(lang))
            }
            Self::Gatt(code) => {
                format!("{} (GATT {code}).", i18n::t(lang, "err.gatt"))
            }
            Self::EncryptionRequired => i18n::t(lang, "err.encryption").into(),
            Self::Rejected(cmd, status) => format!(
                "{} {cmd:04X}: {}.",
                i18n::t(lang, "err.rejected"),
                i18n::gaia_status(lang, *status)
            ),
            Self::TooLong => i18n::t(lang, "err.too_long").into(),
            Self::ScanWindows(inner) => {
                format!("{}: {}", i18n::t(lang, "err.scan_win"), inner.format(lang))
            }
            Self::ScanNearby(inner) => {
                format!(
                    "{}: {}",
                    i18n::t(lang, "err.scan_nearby"),
                    inner.format(lang)
                )
            }
            Self::PresetsDirMissing => i18n::t(lang, "err.presets_dir").into(),
            Self::PresetsLoad => i18n::t(lang, "err.presets_load").into(),
            Self::PresetsSave => i18n::t(lang, "err.presets_save").into(),
        }
    }

    pub fn log_text(&self) -> String {
        self.format(Lang::EN)
    }
}

impl From<windows::core::Error> for BleError {
    fn from(value: windows::core::Error) -> Self {
        Self::Windows(value.code().0)
    }
}

pub type Result<T> = std::result::Result<T, BleError>;

pub async fn wait<T: RuntimeType>(
    op: IAsyncOperation<T>,
    secs: u64,
    stage: Stage,
) -> Result<T> {
    match time::timeout(Duration::from_secs(secs), op.clone().into_future()).await {
        Ok(result) => Ok(result?),
        Err(_) => {
            let _ = op.Cancel();
            Err(BleError::Timeout(stage))
        }
    }
}

pub fn check_gatt(status: GattCommunicationStatus) -> Result<()> {
    if status == GattCommunicationStatus::Success {
        Ok(())
    } else {
        Err(BleError::Gatt(status.0))
    }
}
