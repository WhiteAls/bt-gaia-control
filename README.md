<!-- SPDX-License-Identifier: MIT -->

# BT GAIA Control

**English** | [Русский](README.ru.md)

Native Windows desktop utility for **Qualcomm GAIA v2** Bluetooth headphones over BLE (verified on **Sennheiser HD 458BT**, compatible with HD 450BT and other GAIA v2 headsets exposing GATT service `0000FDCE`). Reproduces official Smart Control settings on Windows and exposes hidden DSP controls unavailable in mobile apps.

![General tab](docs/screenshot-main.png)
![Equalizer tab](docs/screenshot-eq.png)

## Features

- **General:** call sidetone (`Off / Low / Max`), audio mode (`Music with EQ / Podcast`), live battery percentage, charging status, firmware version, and interactive session charts with a **Voltage (mV) / Signal (RSSI dBm)** toggle.
- **Equalizer:** interactive 3-band frequency response curve (`±6 dB` bass/mid/treble + curve bass boost), 7 built-in Sennheiser presets, and custom presets persisted atomically to `%APPDATA%\bt-gaia-control\presets.json`.
- **Hidden DSP (Qualcomm GAIA v2):** LED indicator, voice prompts, voice prompt bank selector (`0–7`), reversed volume buttons, 7 DSP EQ profiles (`0–6`), hardware bass boost, 3D enhancement, and confirmed factory reset (`0494 / 0101`) in a modal dialog.
- **GAIA Console:** raw hex packet exchange with quick probes, bounded timestamped BLE/GAIA event log (512 entries), copy to clipboard, and clear.
- **About & desktop integration:** version/license/repository info, quick button to open `%APPDATA%\bt-gaia-control`, system tray icon, single-instance guard, Dark/Light/System themes, and `rust-i18n` English/Russian UI saved to `%APPDATA%\bt-gaia-control\settings.json`.

## Installation

Download the latest release from GitHub Releases:

- **Installer:** `bt-gaia-control-<version>-windows-x64-setup.exe` (NSIS per-user installer with optional Desktop shortcut and Start with Windows).
- **Portable:** `bt-gaia-control-<version>-windows-x64.exe` (single self-contained executable).

## First-Time BLE Pairing

GAIA v2 headsets require an encrypted BLE bond (LTK) before accepting writes; an unencrypted pairing returns `GATT 15`.

1. If Windows already stores an unencrypted LE headset entry, remove it in **Windows Settings → Bluetooth & devices**.
2. Power off the headphones, then hold the Power button for 4 seconds until the LED blinks red and blue.
3. Click **Pair BLE** in the app. Windows takes ~35–40 seconds once on a fresh bond to settle GATT; subsequent connections take 1–2 seconds and auto-connect on startup.

## Building from Source

Prerequisites: Windows 10/11 x64, Rust `>= 1.95` (`x86_64-pc-windows-msvc`), [`just`](https://github.com/casey/just), and optionally [NSIS](https://nsis.sourceforge.io/) (`makensis`) for building the installer.

```powershell
just setup             # install rustfmt/clippy components and fetch locked dependencies
just check             # format check, debug + release clippy, and all tests
just build             # build target\release\bt-gaia-control.exe
just run               # build and launch the release app
just demo              # launch debug build offline with mocked telemetry
just package           # build portable exe, NSIS installer, and SHA256SUMS into dist/
```

## User Data

| File | Purpose |
|---|---|
| `%APPDATA%\bt-gaia-control\presets.json` | Custom 3-band EQ presets |
| `%APPDATA%\bt-gaia-control\settings.json` | Selected language and theme |

## Adding a Translation

Translations are compiled via [`rust-i18n`](https://crates.io/crates/rust-i18n) from `locales/`:

1. Copy `locales/en.json` to `locales/<code>.json`, set `locale.badge` / `locale.name`, and translate all values.
2. Run `just test` — `rust-i18n` discovers the new file automatically and `all_locale_files_match_english_key_set` verifies key parity.

## Verified GAIA v2 Protocol Reference (HD 458BT FW 5.8.0)

BLE GATT service `0000FDCE`, write `63331338-23C1-11E5-B696-FEFF819CDC9F`, notify `63331339-23C1-11E5-B696-FEFF819CDC9F`.

| Vendor | Get / Set | Function |
|---|---|---|
| `0494` | `0280` / — | Firmware version (`3 × u16`) |
| `0494` | `0182`, `0185`, `018B` | Battery %, charging state (`0–2`), model string |
| `0494` | `0787` / `0707` | Call sidetone (`0 = Off`, `1 = Low`, `2 = Max`) |
| `0494` | `0786` / `0706` | Audio mode (`1 = Music EQ`, `2 = Podcast`) |
| `0494` | `0685` / `0605` | 3-band EQ knob storage (words 0 & 1) |
| `0494` | — / `0101` | `Service_FactoryReset` |
| `000A` | — / `021B` | 3-band DSP EQ parameter group (20 × `u16` BE) |
| `000A` | `0287` / `0207` | LED indicator (`0/1`) |
| `000A` | `028A` / `020A` | Voice prompts (`0/1`) |
| `000A` | `0292` / `0212` | Voice prompt bank (`0–7`, firmware-dependent) |
| `000A` | `0285` / `0205` | Reverse volume orientation (`0/1`) |
| `000A` | `0294` / `0214` | DSP EQ profile (`0–6`; `1` = default, `2` = podcast/speech) |
| `000A` | `0295` / `0215` | Hardware bass boost (`0/1`) |
| `000A` | `0296` / `0216` | 3D enhancement (`0/1`) |
| `000A` | `02A0` / `0220` | User EQ enable (`0/1`) |
| `000A` | `0300`, `0301`, `0302` | GAIA API version, RSSI (`i8` dBm), battery voltage (`u16` mV) |

## Disclaimer & License

Independent open-source project. Not affiliated with, endorsed by, or sponsored by Sennheiser, Sonova, or Qualcomm. All trademarks belong to their respective owners.

Licensed under [MIT](LICENSE) (`SPDX-License-Identifier: MIT`).
