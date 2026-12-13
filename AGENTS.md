<!-- SPDX-License-Identifier: MIT -->

# AGENTS.md

Canonical guidance for coding agents working in `bt-gaia-control`.

## Maintenance Rule

Keep this file accurate as the codebase evolves. Whenever a change alters architecture, commands, invariants, protocol findings, packaging, or non-obvious platform gotchas that future agents need to know, update `AGENTS.md` in the same change.

## Commands

All checks run on Windows (WinRT BLE crates require a Windows MSVC toolchain):

```powershell
just setup                     # add rustfmt/clippy components and fetch locked crates
just check                     # fmt-check + clippy (debug & release) + tests (matches CI)
just test                      # run all unit and egui_kittest UI tests
cargo test <test_name>         # run a single test (e.g. cargo test live_eq_vector)
just demo                      # launch debug build offline with mocked headphones
just build                     # build optimized release binary (target/release/bt-gaia-control.exe)
just installer                 # build NSIS installer into dist/ (auto-installs NSIS if missing)
just package                   # build portable exe, NSIS installer, and SHA256SUMS into dist/
```

## Architecture

- **Two-thread model (`src/app/` ↔ `src/ble/worker.rs`):** `eframe` runs on the main UI thread and never blocks. `ble::start()` spawns a dedicated OS thread (`bt-gaia-ble`) initialized in a WinRT MTA (`RoInitialize(RO_INIT_MULTITHREADED)`) driving a current-thread Tokio runtime. Communication uses an unbounded Tokio command channel (`BleCommand`) and a `std::sync::mpsc` event channel (`BleEvent`) that calls `ctx.request_repaint()` on every event.
- **BLE GAIA v2 wire protocol (`src/gaia.rs`, `src/ble/conn.rs`):** Over BLE GATT (`0000FDCE`, write `63331338`, notify `63331339`), packets omit the classic RFCOMM `0xFF` framing header: big-endian `[vendor:u16, cmd:u16, payload...]`, ACK `[vendor:u16, cmd|0x8000:u16, status:u8, payload...]`. Three-band EQ writes use a 44-byte GATT Long Write (`0x000A/0x021B`) followed by Sennheiser knob storage (`0x0494/0x0605` words 0 and 1).
- **Windows BLE pairing & handle lifetime (`src/ble/pair.rs`, `src/ble/discover.rs`):**
  - Unpackaged Win32 apps have no UWP pairing dialog; encrypted bonding requires `DeviceInformationPairing::Custom().PairWithProtectionLevelAsync(ConfirmOnly, Encryption)` with a `PairingRequested` handler calling `Accept()`.
  - After `UnpairAsync()`, `BluetoothLEDevice` must be closed and reopened because the prior `DeviceInformation` snapshot keeps `CanPair == false`.
  - `Owned<T: Closeable>` wraps WinRT handles in `ManuallyDrop` so `Close()` always runs on error/timeout without `.expect()`/`unwrap()`.
  - `BluetoothLEDevice::GetDeviceSelector()` already filters to paired devices, even though `entry.Pairing().IsPaired()` reports `false` on it.
  - On Windows 10, the first GATT open after a fresh BLE bond stalls ~35–40 s inside `bthleenum`; `pair_and_open` handles this with a single post-pair retry.
- **Debug-only demo and screenshots (`src/app/demo.rs`, `src/app/capture.rs`):** `--demo`, `--screenshot`, `--theme`, `--lang` CLI parsing and mock replies are compiled only under `#[cfg(any(debug_assertions, test))]` so release binaries ship no mock code.
- **Localization (`locales/*.json`, `src/i18n.rs`):** Powered by `rust-i18n` (`i18n!("locales", fallback = "en")` in `src/main.rs`). Adding a new language requires only adding `locales/<code>.json` with `locale.badge` and `locale.name`. `all_locale_files_match_english_key_set` enforces identical key sets and non-empty values across every locale file.
- **Persistence & single instance (`src/presets.rs`, `src/settings.rs`, `src/instance.rs`):** Custom EQ presets and UI settings save atomically via `settings::save_json` under `%APPDATA%\bt-gaia-control\`. Release builds enforce a single instance via `Local\bt-gaia-control-single-instance` mutex and restore the existing window on relaunch.
- **UI invariants (`src/app/theme.rs`, `src/app/tabs/`):** Tabs use custom fixed-size allocation so hover highlights without shifting layout; toggle controls use framed `theme::choice_chip` instead of borderless `selectable_label`. Dropdown menus use `theme::dropdown_menu` because `egui`'s default `menu_style` resets `button_padding` to `2×0`. Console quick-button output (`console_note`) stays isolated to the Console tab and ignores background 15 s telemetry polls.
- **Git-tag versioning (`Cargo.toml`, `build.rs`, `justfile`):** `Cargo.toml` stays at `0.0.0`; `build.rs` and `justfile` derive `APP_VERSION` from the `APP_VERSION` env var or `git describe --tags --always --dirty` and propagate it to About, Windows PE version info, and NSIS (`/DAPP_VERSION`).
- **NSIS packaging (`installer/bt-gaia-control.nsi`):** Both install and uninstall stop any running `bt-gaia-control.exe` tray process before replacing or deleting files.

## Repo Conventions

- Every source file carries an `SPDX-License-Identifier: MIT` header.
- Formatting is enforced via `rustfmt.toml` (`max_width = 88`) and `.editorconfig`.
- Production code forbids `.unwrap()` and `.expect()` (`clippy.toml` permits them in tests only).
- `egui` 0.38 APIs apply (`App::ui` + `App::logic`, `Panel::top`, `Frame::NONE`, `Ui::scope_id`, `ScreenshotCallback`).
- CI (`.github/workflows/ci.yml`) runs `just` recipes (`fmt-check`, `lint`, `test`, `msrv-check`, `installer`) so local and CI checks stay identical.
