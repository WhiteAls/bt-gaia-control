// SPDX-License-Identifier: MIT

use super::{
    state::{ChartKind, Sample},
    theme::{choice_chip, draw_cursor_pill, rssi_color, voltage_color},
};
use crate::{
    gaia::EqKnobs,
    i18n::{self, Lang},
};
use eframe::egui::{self, Align2, Stroke, vec2};
use std::{collections::VecDeque, fmt};

struct SeriesSpec<'a> {
    title: &'a str,
    unit: &'a str,
    table_title: &'a str,
    salt: &'a str,
    color: egui::Color32,
    pad: f32,
}

fn nearest_sample<T>(
    values: &VecDeque<Sample<T>>,
    target_t: f64,
) -> Option<&Sample<T>> {
    if values.is_empty() {
        return None;
    }
    let idx = values.partition_point(|s| s.t < target_t);
    match (
        idx.checked_sub(1).and_then(|i| values.get(i)),
        values.get(idx),
    ) {
        (Some(a), Some(b)) => {
            if (target_t - a.t).abs() <= (b.t - target_t).abs() {
                Some(a)
            } else {
                Some(b)
            }
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn telemetry_chart<T: Copy + Into<f32> + fmt::Display>(
    ui: &mut egui::Ui,
    values: &VecDeque<Sample<T>>,
    spec: &SeriesSpec<'_>,
) {
    ui.weak(spec.title);
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 112.0), egui::Sense::hover());
    let rect = egui::Rect::from_min_max(
        outer.min + vec2(48.0, 10.0),
        outer.max - vec2(12.0, 22.0),
    );
    let (Some(first), Some(last)) = (values.front(), values.back()) else {
        return;
    };
    let start = first.t;
    let span = (last.t - start).max(0.001);
    let min_v = values
        .iter()
        .map(|s| s.value.into())
        .fold(f32::INFINITY, f32::min);
    let max_v = values
        .iter()
        .map(|s| s.value.into())
        .fold(f32::NEG_INFINITY, f32::max);
    let lo = (min_v - spec.pad).floor();
    let hi = (max_v + spec.pad).ceil();
    let point = |s: &Sample<T>| {
        egui::pos2(
            rect.left() + rect.width() * ((s.t - start) / span) as f32,
            rect.bottom() - rect.height() * (s.value.into() - lo) / (hi - lo).max(1.0),
        )
    };
    let p = ui.painter();
    let ink = ui.visuals().weak_text_color();
    let font = egui::TextStyle::Small.resolve(ui.style());
    for (y, label) in [(rect.top(), hi as i32), (rect.bottom(), lo as i32)] {
        p.hline(
            rect.x_range(),
            y,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        p.text(
            egui::pos2(rect.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            label,
            font.clone(),
            ink,
        );
    }
    p.text(
        egui::pos2(rect.left(), rect.bottom() + 4.0),
        Align2::LEFT_TOP,
        &first.label,
        font.clone(),
        ink,
    );
    if values.len() >= 3 {
        let mid = &values[values.len() / 2];
        p.text(
            egui::pos2(point(mid).x, rect.bottom() + 4.0),
            Align2::CENTER_TOP,
            &mid.label,
            font.clone(),
            ink,
        );
    }
    p.text(
        egui::pos2(rect.right(), rect.bottom() + 4.0),
        Align2::RIGHT_TOP,
        &last.label,
        font,
        ink,
    );
    p.add(egui::Shape::line(
        values.iter().map(point).collect(),
        Stroke::new(2.0, spec.color),
    ));
    if let Some(hover) = response.hover_pos() {
        let frac = f64::from(((hover.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
        if let Some(sample) = nearest_sample(values, start + frac * span) {
            let xy = point(sample);
            p.vline(xy.x, rect.y_range(), Stroke::new(1.0, ink));
            p.circle_filled(xy, 4.0, spec.color);
            draw_cursor_pill(
                ui,
                outer,
                xy,
                &format!("{} {} · {}", sample.value, spec.unit, sample.label),
            );
        }
    }
    let row_height = ui.text_style_height(&egui::TextStyle::Body);
    let total = values.len();
    egui::CollapsingHeader::new(spec.table_title)
        .id_salt(spec.salt)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("rows", spec.salt))
                .max_height(130.0)
                .show_rows(ui, row_height, total, |ui, range| {
                    for row in range {
                        if let Some(s) = values.get(total - 1 - row) {
                            ui.label(format!(
                                "{} · {} {}",
                                s.label, s.value, spec.unit
                            ));
                        }
                    }
                });
        });
}

pub fn telemetry_section(
    ui: &mut egui::Ui,
    kind: &mut ChartKind,
    voltage: &VecDeque<Sample<u16>>,
    rssi: &VecDeque<Sample<i8>>,
    lang: Lang,
) {
    let has_v = voltage.len() > 1;
    let has_r = rssi.len() > 1;
    if !has_v && !has_r {
        return;
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for choice in [ChartKind::Voltage, ChartKind::Rssi] {
            let enabled = match choice {
                ChartKind::Voltage => has_v,
                ChartKind::Rssi => has_r,
            };
            ui.add_enabled_ui(enabled, |ui| {
                let label = choice.label(lang);
                if choice_chip(ui, *kind == choice, label.as_ref()).clicked() {
                    *kind = choice;
                }
            });
        }
    });
    ui.add_space(4.0);
    let dark = ui.visuals().dark_mode;
    match *kind {
        ChartKind::Voltage if has_v => {
            let title = i18n::t(lang, "chart.voltage.title");
            let unit = i18n::t(lang, "unit.mv");
            let table_title = i18n::t(lang, "chart.voltage.samples");
            telemetry_chart(
                ui,
                voltage,
                &SeriesSpec {
                    title: &title,
                    unit: &unit,
                    table_title: &table_title,
                    salt: "voltage-samples",
                    color: voltage_color(dark),
                    pad: 5.0,
                },
            );
        }
        ChartKind::Rssi if has_r => {
            let title = i18n::t(lang, "chart.rssi.title");
            let unit = i18n::t(lang, "unit.dbm");
            let table_title = i18n::t(lang, "chart.rssi.samples");
            telemetry_chart(
                ui,
                rssi,
                &SeriesSpec {
                    title: &title,
                    unit: &unit,
                    table_title: &table_title,
                    salt: "rssi-samples",
                    color: rssi_color(dark),
                    pad: 2.0,
                },
            );
        }
        _ => {}
    }
}

pub fn eq_curve(ui: &mut egui::Ui, eq: &mut EqKnobs, lang: Lang) -> bool {
    ui.weak(i18n::t(lang, "eq.preview_hint").as_ref());
    let (outer, hover) =
        ui.allocate_exact_size(vec2(ui.available_width(), 134.0), egui::Sense::hover());
    let rect = egui::Rect::from_min_max(
        outer.min + vec2(36.0, 10.0),
        outer.max - vec2(14.0, 22.0),
    );
    let x =
        |freq: f64| rect.left() + rect.width() * ((freq / 20.0).log10() / 3.0) as f32;
    let y = |gain: f64| {
        egui::remap_clamp(gain as f32, -12.0..=12.0, rect.bottom()..=rect.top())
    };
    let p = ui.painter();
    let ink = ui.visuals().weak_text_color();
    let grid = ui.visuals().widgets.noninteractive.bg_stroke;
    let font = egui::TextStyle::Small.resolve(ui.style());
    let line = voltage_color(ui.visuals().dark_mode);
    for gain in [-12, -6, 0, 6, 12] {
        let y = y(f64::from(gain));
        p.hline(
            rect.x_range(),
            y,
            if gain == 0 {
                Stroke::new(1.0, ink)
            } else {
                grid
            },
        );
        p.text(
            egui::pos2(rect.left() - 5.0, y),
            Align2::RIGHT_CENTER,
            gain,
            font.clone(),
            ink,
        );
    }
    let khz_1 = i18n::t(lang, "unit.khz1");
    let khz_10 = i18n::t(lang, "unit.khz10");
    for (freq, label) in [
        (20.0, "20"),
        (100.0, "100"),
        (1000.0, khz_1.as_ref()),
        (10000.0, khz_10.as_ref()),
    ] {
        let x = x(freq);
        p.vline(x, rect.y_range(), grid);
        p.text(
            egui::pos2(x + 2.0, rect.bottom() + 4.0),
            Align2::CENTER_TOP,
            label,
            font.clone(),
            ink,
        );
    }
    let (mid, low, high, hz) = eq.dsp_parameters();
    let gain = |f: f64| {
        mid + low / (1.0 + (f / f64::from(hz)).powi(4))
            + high / (1.0 + (1600.0 / f).powi(4))
    };
    // 10^(1/32) steps logarithmically from 20 Hz to 20 kHz in 96 uniform x intervals.
    let step_ratio = 10_f64.powf(1.0 / 32.0);
    let mut freq = 20.0;
    let mut pts = Vec::with_capacity(97);
    for s in 0..=96 {
        let px = rect.left() + rect.width() * (s as f32 / 96.0);
        pts.push(egui::pos2(px, y(gain(freq))));
        freq *= step_ratio;
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.0, line)));
    let mut changed = false;
    let mut point_hovered = false;
    let db_unit = i18n::t(lang, "unit.db");
    let hz_unit = i18n::t(lang, "unit.hz");
    for (i, freq) in [100.0, 700.0, 6500.0].into_iter().enumerate() {
        let pos = egui::pos2(x(freq), y(eq.gains[i]));
        let hit = egui::Rect::from_center_size(pos, vec2(25.0, 25.0));
        let r = ui.interact(hit, ui.scope_id().with(("band", i)), egui::Sense::drag());
        if r.dragged()
            && let Some(pos) = r.interact_pointer_pos()
        {
            let db =
                f64::from(egui::remap(pos.y, rect.bottom()..=rect.top(), -12.0..=12.0));
            eq.gains[i] = (db * 100.0).round().clamp(-600.0, 600.0) / 100.0;
            changed = true;
        }
        p.circle_filled(pos, 7.0, ui.visuals().panel_fill);
        p.circle_stroke(pos, 6.0, Stroke::new(2.0, line));
        if r.hovered() || r.dragged() {
            point_hovered = true;
            draw_cursor_pill(
                ui,
                outer,
                pos,
                &format!(
                    "{}: {:+.2} {db_unit}",
                    i18n::band_name(lang, i),
                    eq.gains[i]
                ),
            );
        }
    }
    if !point_hovered
        && let Some(pos) = hover.hover_pos().filter(|pos| rect.contains(*pos))
    {
        let f =
            20.0 * 10_f64.powf(3.0 * f64::from((pos.x - rect.left()) / rect.width()));
        let g = gain(f);
        p.vline(pos.x, rect.y_range(), grid);
        p.circle_filled(egui::pos2(pos.x, y(g)), 3.5, line);
        draw_cursor_pill(
            ui,
            outer,
            pos,
            &format!("{f:.0} {hz_unit} · {g:+.2} {db_unit}"),
        );
    }
    changed
}
