// SPDX-License-Identifier: MIT

use egui_kittest::{Harness, kittest::Queryable};

use super::*;

fn harness(lang: &str) -> Harness<'static, App> {
    Harness::builder()
        .with_size(vec2(850.0, 800.0))
        .with_context_setup(theme::configure)
        .build_ui_state(
            |ui, app: &mut App| app.draw(ui),
            App::demo_with_lang(Lang::from_code(lang)),
        )
}

#[test]
fn unlocks_each_tab_via_visible_navigation() {
    let mut h = harness("en");
    for (name, title) in [
        ("Equalizer", "Three-band equalizer"),
        ("Hidden (DSP)", "DSP settings"),
        ("GAIA Console", "GAIA command exchange"),
        ("About", "About BT GAIA Control"),
        ("General", "Sound and calls"),
    ] {
        h.get_by_label(name).click();
        h.run();
        h.get_by_label(title);
    }
}

#[test]
fn switches_language_between_english_and_russian() {
    let mut h = harness("en");
    h.get_by_label("Sound and calls");
    h.get_by_label("EN").click();
    h.run();
    h.get_by_label("Русский").click();
    h.run();
    assert_eq!(h.state().settings.lang.code(), "ru");
    h.get_by_label("Звук и звонки");
}

#[test]
fn switches_telemetry_chart_between_voltage_and_rssi() {
    let mut h = harness("en");
    assert_eq!(h.state().chart, ChartKind::Voltage);
    h.get_by_label("Signal (RSSI)").click();
    h.run();
    assert_eq!(h.state().chart, ChartKind::Rssi);
    h.get_by_label("Signal samples");
}

#[test]
fn changes_sidetone_in_demo() {
    let mut h = harness("en");
    h.get_by_label("Max").click();
    h.run();
    assert_eq!(h.state().device.sidetone, Some(2));
}

#[test]
fn loads_a_stock_eq_preset() {
    let mut h = harness("en");
    h.get_by_label("Equalizer").click();
    h.run();
    h.get_by_label("Rock").click();
    h.run();
    assert_eq!(h.state().eq.gains, [0.0, 3.0, 0.0]);
}

#[test]
fn toggles_the_led_and_hardware_boost_independently() {
    let mut h = harness("en");
    h.get_by_label("Hidden (DSP)").click();
    h.run();
    h.get_by_label("LED indicator").click();
    h.run();
    h.get_by_label("Hardware bass boost").click();
    h.run();
    assert_eq!(h.state().device.flags[0], Some(0));
    assert_eq!(h.state().device.flags[5], Some(1));
    assert!(!h.state().eq.boost);
}

#[test]
fn console_note_stays_isolated_to_console_tab() {
    let mut h = harness("en");
    h.get_by_label("GAIA Console").click();
    h.run();
    h.get_by_label("Battery mV").click();
    h.run();
    assert_eq!(
        h.state().console_note.as_deref(),
        Some("Battery voltage: 3937 mV")
    );
    h.get_by_label("Battery voltage: 3937 mV");
    h.get_by_label("General").click();
    h.run();
    h.get_by_label("Sound and calls");
    assert!(h.query_by_label("Battery voltage: 3937 mV").is_none());
}

#[test]
fn background_poll_does_not_overwrite_console_note() {
    let mut h = harness("en");
    h.get_by_label("GAIA Console").click();
    h.run();
    h.get_by_label("API version").click();
    h.run();
    assert_eq!(
        h.state().console_note.as_deref(),
        Some("GAIA API version: 1.2.5")
    );
    // Background 15s telemetry poll arrives while busy is None.
    h.state_mut().event(BleEvent::Reply(
        Request::new(DSP, 0x0302, []),
        vec![0x00, 0x0a, 0x83, 0x02, 0x00, 0x0f, 0x61],
    ));
    h.run();
    assert_eq!(
        h.state().console_note.as_deref(),
        Some("GAIA API version: 1.2.5")
    );
}

#[test]
fn console_sends_a_user_edited_command_and_clears_log() {
    let mut h = harness("en");
    h.get_by_label("GAIA Console").click();
    h.run();
    let command = h.get_all_by_value("0300").next().unwrap();
    command.click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_all_by_value("0300").next().unwrap().type_text("0301");
    h.run();
    h.get_by_label("Send").click();
    h.run();
    assert_eq!(h.state().command, "0301");
    assert!(h.state().log.back().unwrap().contains("00 0A 83 01 00 DC"));
    h.get_by_label("Clear").click();
    h.run();
    assert!(h.state().log.is_empty());
    assert!(h.state().log_text.is_empty());
}

#[test]
fn factory_reset_modal_closes_on_escape_and_confirms_0101() {
    let mut h = harness("en");
    h.get_by_label("Hidden (DSP)").click();
    h.run();
    h.get_by_label("Reset headphone settings…").click();
    h.run();
    assert!(h.state().confirm_reset);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().confirm_reset);
    assert!(!h.state().log.iter().any(|l| l.contains("04 94 01 01")));
    h.get_by_label("Reset headphone settings…").click();
    h.run();
    h.get_by_label("Confirm reset").click();
    h.run();
    assert!(!h.state().confirm_reset);
    assert!(h.state().log.iter().any(|l| l.contains("04 94 01 01")));
}

#[test]
fn shows_and_hides_ble_pairing_help_on_encryption_error() {
    let mut h = harness("ru");
    h.state_mut()
        .event(BleEvent::Error(BleError::EncryptionRequired));
    h.run();
    h.get_by_label("Как подключить с шифрованием BLE");
    h.get_by_label("Скрыть подсказку").click();
    h.run();
    assert!(!h.state().needs_pairing_help);
}
