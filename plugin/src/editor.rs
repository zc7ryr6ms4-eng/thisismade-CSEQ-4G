//! Oberfläche des CSEQ-G im thisismade-Design (Fenster 1120 × 860).

use nih_plug::prelude::*;
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::params::Oversampling;
use cseq_dsp::eq::{Eq, EqSettings, FilterSettings, Filters};
use crate::presets::PRESETS;
use crate::{CseqParams, SharedMeters};

pub const WINDOW_W: u32 = 1120;
pub const WINDOW_H: u32 = 860;

const BG: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF1);
const LINE: Color32 = Color32::from_rgb(0xC9, 0xC9, 0xC7);
const DOT: Color32 = Color32::from_rgb(0xD2, 0xD2, 0xD0);
const TEXT: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
const LABEL: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x68);
const KEY: Color32 = Color32::from_rgb(0xFB, 0xFB, 0xF9);
const ORANGE: Color32 = Color32::from_rgb(0xFD, 0x69, 0x00);
const DISPLAY: Color32 = Color32::from_rgb(0x10, 0x0C, 0x0B);
const RED: Color32 = Color32::from_rgb(0xFF, 0x20, 0x14);
const GREEN: Color32 = Color32::from_rgb(0x3F, 0xB4, 0x5A);
const LED_OFF: Color32 = Color32::from_rgb(0x3A, 0x34, 0x32);
const TRACK: Color32 = Color32::from_rgb(0x2A, 0x24, 0x22);
const SHADOW: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 28);

/// Knopffarbe: (Kappe, Rand, Zeiger)
type Cap = (Color32, Color32, Color32);
const CAP_WHITE: Cap = (KEY, LINE, ORANGE);
const CAP_PINK: Cap = (Color32::from_rgb(0xC2, 0x57, 0x8F), Color32::from_rgb(0x9C, 0x3F, 0x70), KEY);
const CAP_GREEN: Cap = (Color32::from_rgb(0x3E, 0x8F, 0x5A), Color32::from_rgb(0x2D, 0x6E, 0x44), KEY);
const CAP_BLUE: Cap = (Color32::from_rgb(0x2F, 0x7F, 0xD0), Color32::from_rgb(0x22, 0x63, 0xA6), KEY);
const CAP_DARK: Cap = (Color32::from_rgb(0x3A, 0x3A, 0x3C), Color32::from_rgb(0x1C, 0x1C, 0x1E), KEY);
const CAP_RED: Cap = (Color32::from_rgb(0xC8, 0x32, 0x3A), Color32::from_rgb(0x9E, 0x24, 0x2B), KEY);
// Punktfarben in der EQ-Grafik (heller, für das dunkle Display)
const DOT_HF: Color32 = Color32::from_rgb(0xD5, 0x6A, 0xA2);
const DOT_HMF: Color32 = Color32::from_rgb(0x4F, 0xAE, 0x70);
const DOT_LMF: Color32 = Color32::from_rgb(0x4A, 0x97, 0xE6);
const DOT_LF: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x98);

const GR_STEPS: [f32; 10] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 14.0, 20.0, 30.0];
/// Nicht in A/B, Undo und Presets einbezogen.
const EXCLUDED: [&str; 2] = ["bypass", "os"];

#[derive(Default)]
struct UiState {
    undo: Vec<Vec<f32>>,
    redo: Vec<Vec<f32>>,
    last: Option<Vec<f32>>,
    slots: [Option<Vec<f32>>; 2],
    slot: usize,
    preset: Option<usize>,
    menu: bool,
}

pub fn create(params: Arc<CseqParams>, meters: Arc<SharedMeters>) -> Option<Box<dyn Editor>> {
    let state = params.editor_state.clone();
    create_egui_editor(
        state,
        UiState::default(),
        |ctx, _| {
            ctx.set_visuals(egui::Visuals::light());
        },
        move |ctx, setter, st| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG))
                .show(ctx, |ui| draw(ui, &params, &meters, setter, st));
            ctx.request_repaint();
        },
    )
}

// ---------- Zustand, Presets, Undo, A/B ----------

fn snapshot(params: &CseqParams) -> Vec<f32> {
    params.param_map().iter().map(|(_, p, _)| unsafe { p.unmodulated_normalized_value() }).collect()
}

fn apply(params: &CseqParams, setter: &ParamSetter, values: &[f32]) {
    for ((id, p, _), v) in params.param_map().iter().zip(values) {
        if EXCLUDED.contains(&id.as_str()) {
            continue;
        }
        unsafe {
            if (p.unmodulated_normalized_value() - v).abs() > 1e-7 {
                setter.raw_context.raw_begin_set_parameter(*p);
                setter.raw_context.raw_set_parameter_normalized(*p, *v);
                setter.raw_context.raw_end_set_parameter(*p);
            }
        }
    }
}

fn preset_values(params: &CseqParams, idx: usize) -> Vec<f32> {
    let pr = &PRESETS[idx];
    params
        .param_map()
        .iter()
        .map(|(id, p, _)| unsafe {
            match pr.values.iter().find(|(k, _)| *k == id.as_str()) {
                Some((_, plain)) => p.preview_normalized(*plain),
                None => p.default_normalized_value(),
            }
        })
        .collect()
}

fn load_preset(params: &CseqParams, setter: &ParamSetter, st: &mut UiState, idx: usize) {
    let cur = snapshot(params);
    let v = preset_values(params, idx);
    st.undo.push(cur);
    st.redo.clear();
    apply(params, setter, &v);
    st.last = Some(snapshot(params));
    st.preset = Some(idx);
}

fn track_undo(ctx: &egui::Context, params: &CseqParams, st: &mut UiState) {
    if ctx.input(|i| i.pointer.any_down()) {
        return;
    }
    let snap = snapshot(params);
    match st.last.take() {
        Some(l) if l != snap => {
            st.undo.push(l);
            if st.undo.len() > 200 {
                st.undo.remove(0);
            }
            st.redo.clear();
        }
        _ => {}
    }
    st.last = Some(snap);
}

// ---------- Zeichenhilfen ----------

fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, size: f32, color: Color32) -> Rect {
    p.text(pos, align, s, FontId::proportional(size), color)
}

fn dotted_h(p: &Painter, x0: f32, x1: f32, y: f32) {
    let mut x = x0;
    while x < x1 {
        p.line_segment([Pos2::new(x, y), Pos2::new((x + 1.5).min(x1), y)], Stroke::new(1.0, DOT));
        x += 4.0;
    }
}

fn dir(t: f32) -> Vec2 {
    let a = (-135.0 + 270.0 * t).to_radians();
    Vec2::new(a.sin(), -a.cos())
}

fn knob(ui: &mut Ui, setter: &ParamSetter, p: &FloatParam, c: Pos2, r: f32, label: &str, bipolar: bool) {
    knob_c(ui, setter, p, c, r, label, bipolar, CAP_WHITE);
}

#[allow(clippy::too_many_arguments)]
fn knob_c(ui: &mut Ui, setter: &ParamSetter, p: &FloatParam, c: Pos2, r: f32, label: &str, bipolar: bool, cap: Cap) {
    let rect = Rect::from_center_size(c, Vec2::splat(r * 2.0));
    let resp = ui.interact(rect, ui.id().with(p.name()), Sense::click_and_drag());
    if resp.drag_started() {
        setter.begin_set_parameter(p);
    }
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = -resp.drag_delta().y / if fine { 900.0 } else { 220.0 };
        setter.set_parameter_normalized(p, (p.unmodulated_normalized_value() + d).clamp(0.0, 1.0));
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(p);
    }
    if resp.double_clicked() {
        setter.begin_set_parameter(p);
        setter.set_parameter(p, p.default_plain_value());
        setter.end_set_parameter(p);
    }
    if resp.hovered() && !resp.dragged() {
        let s = ui.input(|i| i.smooth_scroll_delta.y);
        if s != 0.0 {
            setter.begin_set_parameter(p);
            setter.set_parameter_normalized(p, (p.unmodulated_normalized_value() + s / 1500.0).clamp(0.0, 1.0));
            setter.end_set_parameter(p);
        }
    }

    let v = p.unmodulated_normalized_value();
    let painter = ui.painter();
    let ticks = 27;
    for i in 0..=ticks {
        let t = i as f32 / ticks as f32;
        let on = if bipolar {
            (t - 0.5) * (v - 0.5) >= 0.0 && (t - 0.5).abs() <= (v - 0.5).abs() + 1e-3 && (v - 0.5).abs() > 0.004
        } else {
            t <= v + 1e-3
        };
        let d = dir(t);
        painter.line_segment([c + d * (r - 6.0), c + d * r], Stroke::new(2.0, if on { ORANGE } else { DOT }));
    }
    let br = r - 8.0;
    painter.circle_filled(c + Vec2::new(0.0, 1.5), br, SHADOW);
    painter.circle_filled(c, br, cap.0);
    painter.circle_stroke(c, br, Stroke::new(1.0, cap.1));
    let d = dir(v);
    painter.line_segment([c + d * (br - 3.0), c + d * (br - 14.0)], Stroke::new(2.5, cap.2));

    text(painter, Pos2::new(c.x, c.y + r + 8.0), Align2::CENTER_CENTER, label, 10.0, LABEL);
    let value = p.normalized_value_to_string(v, true);
    text(painter, Pos2::new(c.x, c.y + r + 21.0), Align2::CENTER_CENTER, &value, 11.0, TEXT);
    resp.on_hover_cursor(CursorIcon::ResizeVertical);
}

/// Pillen-Taste; gibt `true` bei Klick zurück.
fn button(ui: &mut Ui, rect: Rect, label: &str, active: bool, id: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(id), Sense::click());
    let painter = ui.painter();
    let (fill, stroke) = if active { (ORANGE, ORANGE) } else { (KEY, LINE) };
    let cr = CornerRadius::same((rect.height() / 2.0) as u8);
    painter.rect_filled(rect, cr, fill);
    painter.rect_stroke(rect, cr, Stroke::new(1.0, stroke), StrokeKind::Inside);
    text(painter, rect.center(), Align2::CENTER_CENTER, label, 10.0, TEXT);
    resp.clicked()
}

fn toggle(ui: &mut Ui, setter: &ParamSetter, p: &BoolParam, rect: Rect, label: &str) {
    if button(ui, rect, label, p.value(), p.name()) {
        setter.begin_set_parameter(p);
        setter.set_parameter(p, !p.value());
        setter.end_set_parameter(p);
    }
}

fn pill(x: f32, y: f32, w: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 26.0))
}

fn section_title(p: &Painter, x: f32, y: f32, num: &str, title: &str) {
    let r = text(p, Pos2::new(x, y), Align2::LEFT_CENTER, num, 11.0, LABEL);
    text(p, Pos2::new(r.max.x + 6.0, y), Align2::LEFT_CENTER, title, 11.0, TEXT);
}

fn to_db(v: f32) -> f32 {
    20.0 * v.max(1e-6).log10()
}

fn gr_meter(p: &Painter, x: f32, y: f32, title: &str, gr: f32, color: Color32) {
    text(p, Pos2::new(x + 17.0, y), Align2::CENTER_CENTER, title, 9.0, LABEL);
    let top = y + 9.0;
    p.rect_filled(Rect::from_min_size(Pos2::new(x, top), Vec2::new(36.0, 110.0)), CornerRadius::same(4), DISPLAY);
    for (i, step) in GR_STEPS.iter().enumerate() {
        let sy = top + 5.0 + i as f32 * 10.0;
        let lit = gr >= step - 0.5;
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x + 4.0, sy), Vec2::new(10.0, 8.0)),
            CornerRadius::same(1),
            if lit { color } else { LED_OFF },
        );
        text(p, Pos2::new(x + 18.0, sy + 4.0), Align2::LEFT_CENTER, &format!("{step}"), 8.0, DOT);
    }
}

// ---------- Fenster ----------

fn draw(ui: &mut Ui, params: &CseqParams, meters: &SharedMeters, setter: &ParamSetter, st: &mut UiState) {
    let p = params;
    let painter = ui.painter().clone();
    let w = WINDOW_W as f32;

    // Rahmenlinien
    painter.line_segment([Pos2::new(0.0, 60.0), Pos2::new(w, 60.0)], Stroke::new(1.0, LINE));
    painter.line_segment([Pos2::new(0.0, 624.0), Pos2::new(w, 624.0)], Stroke::new(1.0, LINE));
    painter.line_segment([Pos2::new(0.0, 804.0), Pos2::new(w, 804.0)], Stroke::new(1.0, LINE));
    for x in [170.0, 500.0, 830.0] {
        painter.line_segment([Pos2::new(x, 60.0), Pos2::new(x, 624.0)], Stroke::new(1.0, LINE));
    }

    // Kopf
    let r = text(&painter, Pos2::new(24.0, 31.0), Align2::LEFT_CENTER, "thisismade", 13.0, LABEL);
    let r = text(&painter, Pos2::new(r.max.x + 10.0, 30.0), Align2::LEFT_CENTER, "CSEQ-G", 22.0, TEXT);
    text(&painter, Pos2::new(r.max.x + 18.0, 31.0), Align2::LEFT_CENTER, "G-SERIES CHANNEL STRIP · EQ · DYNAMICS", 11.0, LABEL);
    let stereo = meters.stereo.load(Ordering::Relaxed);
    let os = p.oversampling.value();
    let info = format!("{} · {}", if stereo { "STEREO" } else { "MONO" }, match os {
        Oversampling::X1 => "1x",
        Oversampling::X2 => "2x OS",
        Oversampling::X4 => "4x OS",
    });
    let r = text(&painter, Pos2::new(w - 24.0, 31.0), Align2::RIGHT_CENTER, &info, 11.0, LABEL);
    painter.circle_filled(Pos2::new(r.min.x - 10.0, 31.0), 4.0, if p.bypass.value() { DOT } else { ORANGE });

    // 01 Input / Filter
    section_title(&painter, 12.0, 76.0, "01", "INPUT / FILTERS");
    knob(ui, setter, &p.input, Pos2::new(85.0, 125.0), 29.0, "INPUT", true);
    knob(ui, setter, &p.hpf, Pos2::new(85.0, 220.0), 29.0, "HPF", false);
    knob(ui, setter, &p.lpf, Pos2::new(85.0, 315.0), 29.0, "LPF", false);
    toggle(ui, setter, &p.phase, pill(24.0, 392.0, 40.0), "Ø");
    toggle(ui, setter, &p.flt_sc, pill(70.0, 392.0, 80.0), "FLT › S/C");

    // 02 EQ
    section_title(&painter, 186.0, 76.0, "02", "EQUALISER · 4 BAND");
    let rows: [(&str, f32); 4] = [("HF", 92.0), ("HMF", 190.0), ("LMF", 288.0), ("LF", 386.0)];
    for (i, (name, y)) in rows.iter().enumerate() {
        let cy = y + 34.0;
        text(&painter, Pos2::new(186.0, cy), Align2::LEFT_CENTER, name, 12.0, TEXT);
        if i < 3 {
            dotted_h(&painter, 186.0, 484.0, y + 94.0);
        }
    }
    let kx = [256.0, 322.0, 388.0];
    let kr = 27.0;
    knob_c(ui, setter, &p.hf_gain, Pos2::new(kx[0], 126.0), kr, "GAIN", true, CAP_PINK);
    knob_c(ui, setter, &p.hf_freq, Pos2::new(kx[1], 126.0), kr, "FREQ", false, CAP_PINK);
    toggle(ui, setter, &p.hf_bell, pill(436.0, 113.0, 48.0), "BELL");
    knob_c(ui, setter, &p.hmf_gain, Pos2::new(kx[0], 224.0), kr, "GAIN", true, CAP_GREEN);
    knob_c(ui, setter, &p.hmf_freq, Pos2::new(kx[1], 224.0), kr, "FREQ", false, CAP_GREEN);
    knob_c(ui, setter, &p.hmf_q, Pos2::new(kx[2], 224.0), kr, "Q", false, CAP_GREEN);
    toggle(ui, setter, &p.hmf_x3, pill(436.0, 211.0, 48.0), "×3");
    knob_c(ui, setter, &p.lmf_gain, Pos2::new(kx[0], 322.0), kr, "GAIN", true, CAP_BLUE);
    knob_c(ui, setter, &p.lmf_freq, Pos2::new(kx[1], 322.0), kr, "FREQ", false, CAP_BLUE);
    knob_c(ui, setter, &p.lmf_q, Pos2::new(kx[2], 322.0), kr, "Q", false, CAP_BLUE);
    toggle(ui, setter, &p.lmf_d3, pill(436.0, 309.0, 48.0), "÷3");
    knob_c(ui, setter, &p.lf_gain, Pos2::new(kx[0], 420.0), kr, "GAIN", true, CAP_DARK);
    knob_c(ui, setter, &p.lf_freq, Pos2::new(kx[1], 420.0), kr, "FREQ", false, CAP_DARK);
    toggle(ui, setter, &p.lf_bell, pill(436.0, 407.0, 48.0), "BELL");
    text(&painter, Pos2::new(186.0, 512.0), Align2::LEFT_CENTER, "EQ", 10.0, LABEL);
    toggle(ui, setter, &p.eq_in, pill(186.0, 524.0, 64.0), "EQ IN");
    toggle(ui, setter, &p.eq_sc, pill(256.0, 524.0, 80.0), "EQ › S/C");

    // 03 Dynamics
    section_title(&painter, 516.0, 76.0, "03", "DYNAMICS");
    let comp_gr = meters.comp_gr.load(Ordering::Relaxed);
    let gate_gr = meters.gate_gr.load(Ordering::Relaxed);
    let dx = [546.0, 610.0, 674.0, 738.0];
    // Kompressor
    text(&painter, Pos2::new(516.0, 100.0), Align2::LEFT_CENTER, "COMPRESSOR", 12.0, TEXT);
    knob(ui, setter, &p.c_ratio, Pos2::new(dx[0], 140.0), kr, "RATIO", false);
    knob(ui, setter, &p.c_thr, Pos2::new(dx[1], 140.0), kr, "THRESH", false);
    knob(ui, setter, &p.c_rel, Pos2::new(dx[2], 140.0), kr, "RELEASE", false);
    knob(ui, setter, &p.c_mix, Pos2::new(dx[3], 140.0), kr, "MIX", false);
    toggle(ui, setter, &p.c_fast, pill(516.0, 206.0, 74.0), "FAST ATK");
    toggle(ui, setter, &p.c_peak, pill(596.0, 206.0, 56.0), "PEAK");
    gr_meter(&painter, 778.0, 98.0, "COMP", comp_gr, ORANGE);
    dotted_h(&painter, 516.0, 814.0, 246.0);
    // Gate / Expander
    text(&painter, Pos2::new(516.0, 262.0), Align2::LEFT_CENTER, "GATE / EXPANDER", 12.0, TEXT);
    knob_c(ui, setter, &p.g_range, Pos2::new(dx[0], 302.0), kr, "RANGE", false, CAP_GREEN);
    knob_c(ui, setter, &p.g_thr, Pos2::new(dx[1], 302.0), kr, "THRESH", false, CAP_GREEN);
    knob_c(ui, setter, &p.g_rel, Pos2::new(dx[2], 302.0), kr, "RELEASE", false, CAP_GREEN);
    knob_c(ui, setter, &p.g_hold, Pos2::new(dx[3], 302.0), kr, "HOLD", false, CAP_GREEN);
    toggle(ui, setter, &p.g_fast, pill(516.0, 368.0, 74.0), "FAST ATK");
    toggle(ui, setter, &p.g_exp, pill(596.0, 368.0, 48.0), "EXP");
    gr_meter(&painter, 778.0, 260.0, "GATE", gate_gr, GREEN);
    dotted_h(&painter, 516.0, 814.0, 408.0);
    // Routing
    text(&painter, Pos2::new(516.0, 426.0), Align2::LEFT_CENTER, "ROUTING", 10.0, LABEL);
    toggle(ui, setter, &p.dyn_in, pill(516.0, 438.0, 70.0), "DYN IN");
    toggle(ui, setter, &p.dyn_pre, pill(592.0, 438.0, 90.0), "DYN PRE EQ");
    toggle(ui, setter, &p.ext_sc, pill(688.0, 438.0, 72.0), "EXT S/C");

    // 04 Output
    section_title(&painter, 846.0, 76.0, "04", "OUTPUT");
    io_meters(ui, &painter, meters);
    knob(ui, setter, &p.output, Pos2::new(900.0, 376.0), 29.0, "OUTPUT", true);
    knob_c(ui, setter, &p.width, Pos2::new(975.0, 376.0), 29.0, "WIDTH", true, CAP_BLUE);
    knob_c(ui, setter, &p.drive, Pos2::new(1050.0, 376.0), 29.0, "DRIVE", false, CAP_RED);
    toggle(ui, setter, &p.auto_gain, pill(858.0, 448.0, 90.0), "AUTO GAIN");
    toggle(ui, setter, &p.bypass, pill(954.0, 448.0, 80.0), "BYPASS");
    text(&painter, Pos2::new(846.0, 600.0), Align2::LEFT_CENTER, "Doppelklick: Grundstellung · Shift: fein", 10.0, LABEL);

    eq_graph(&painter, params, meters);
    bottom_bar(ui, &painter, params, setter, st);
    track_undo(ui.ctx(), params, st);
}

/// 05 EQ GRAPH: Frequenzgang von Filtern und EQ im Audioweg (reine Anzeige).
fn eq_graph(painter: &Painter, p: &CseqParams, meters: &SharedMeters) {
    section_title(painter, 12.0, 642.0, "05", "EQ GRAPH");
    text(painter, Pos2::new(12.0, 666.0), Align2::LEFT_CENTER, "Kurve aus Filtern und EQ", 10.0, LABEL);
    text(painter, Pos2::new(12.0, 680.0), Align2::LEFT_CENTER, "20 Hz – 20 kHz · ±18 dB", 10.0, LABEL);

    let disp = Rect::from_min_max(Pos2::new(172.0, 638.0), Pos2::new(1104.0, 790.0));
    painter.rect_filled(disp, CornerRadius::same(10), DISPLAY);
    let plot = Rect::from_min_max(Pos2::new(190.0, 650.0), Pos2::new(1086.0, 770.0));

    let mut fs = meters.fs.load(Ordering::Relaxed) as f64;
    if fs < 8000.0 {
        fs = 48000.0;
    }
    let v = |x: &FloatParam| x.value() as f64;
    let fset = FilterSettings { hpf_hz: v(&p.hpf), lpf_hz: v(&p.lpf) };
    let eset = EqSettings {
        hf_gain: v(&p.hf_gain),
        hf_freq: v(&p.hf_freq),
        hf_bell: p.hf_bell.value(),
        hmf_gain: v(&p.hmf_gain),
        hmf_freq: v(&p.hmf_freq),
        hmf_q: v(&p.hmf_q),
        hmf_x3: p.hmf_x3.value(),
        lmf_gain: v(&p.lmf_gain),
        lmf_freq: v(&p.lmf_freq),
        lmf_q: v(&p.lmf_q),
        lmf_d3: p.lmf_d3.value(),
        lf_gain: v(&p.lf_gain),
        lf_freq: v(&p.lf_freq),
        lf_bell: p.lf_bell.value(),
    };
    let mut filt = Filters::default();
    filt.update(fs, &fset);
    let mut eq = Eq::default();
    eq.update(fs, &eset);
    let use_filt = !p.flt_sc.value();
    let use_eq = p.eq_in.value() && !p.eq_sc.value();
    let nyq = fs * 0.499;
    let resp = |f: f64| -> f32 {
        let f = f.min(nyq);
        let mut m = 1.0;
        if use_filt {
            m *= filt.magnitude(fs, f);
        }
        if use_eq {
            m *= eq.magnitude(fs, f);
        }
        (20.0 * m.max(1e-6).log10()) as f32
    };
    let xof = |f: f64| plot.min.x + ((f / 20.0).log10() / 3.0) as f32 * plot.width();
    let mid = plot.center().y;
    let yof = |db: f32| mid - db.clamp(-18.0, 18.0) / 18.0 * plot.height() / 2.0;

    // Raster
    for (f, l) in [(20.0, "20"), (50.0, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k"), (20000.0, "20k")] {
        let x = xof(f);
        painter.line_segment([Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)], Stroke::new(1.0, TRACK));
        text(painter, Pos2::new(x, plot.max.y + 10.0), Align2::CENTER_CENTER, l, 9.0, DOT);
    }
    for d in [12.0f32, 6.0, 0.0, -6.0, -12.0] {
        let y = yof(d);
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0, if d == 0.0 { LED_OFF } else { TRACK }));
        let l = if d > 0.0 { format!("+{d}") } else if d < 0.0 { format!("−{}", -d) } else { "0".to_string() };
        text(painter, Pos2::new(plot.max.x - 4.0, y - 6.0), Align2::RIGHT_CENTER, &l, 9.0, DOT);
    }

    // Kurve mit Fläche
    const N: usize = 240;
    let pts: Vec<Pos2> = (0..=N)
        .map(|i| {
            let f = 20.0 * 10f64.powf(3.0 * i as f64 / N as f64);
            Pos2::new(xof(f), yof(resp(f)))
        })
        .collect();
    let fill = Color32::from_rgba_unmultiplied(0xFD, 0x69, 0x00, 46);
    for w in pts.windows(2) {
        painter.add(egui::Shape::convex_polygon(
            vec![w[0], w[1], Pos2::new(w[1].x, mid), Pos2::new(w[0].x, mid)],
            fill,
            Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(2.0, ORANGE)));

    // Punkte der Bänder
    let bands = [
        ("HPF", fset.hpf_hz, BG, use_filt && fset.hpf_on()),
        ("LF", eset.lf_freq, DOT_LF, use_eq),
        ("LMF", eset.lmf_center(), DOT_LMF, use_eq),
        ("HMF", eset.hmf_center(), DOT_HMF, use_eq),
        ("HF", eset.hf_freq, DOT_HF, use_eq),
        ("LPF", fset.lpf_hz, BG, use_filt && fset.lpf_on()),
    ];
    for (name, f, color, show) in bands {
        if !show {
            continue;
        }
        let f = f.clamp(20.0, 20000.0);
        let c = Pos2::new(xof(f), yof(resp(f)));
        painter.circle(c, 5.0, color, Stroke::new(1.5, DISPLAY));
        let ly = if c.y < plot.min.y + 16.0 { c.y + 13.0 } else { c.y - 12.0 };
        text(painter, Pos2::new(c.x, ly), Align2::CENTER_CENTER, name, 9.0, BG);
    }
}

fn io_meters(ui: &mut Ui, painter: &Painter, m: &SharedMeters) {
    let bx = Rect::from_min_size(Pos2::new(855.0, 92.0), Vec2::new(240.0, 232.0));
    painter.rect_filled(bx, CornerRadius::same(10), DISPLAY);
    let top = 114.0;
    let h = 170.0;
    let bottom = top + h;
    let ypos = |db: f32| bottom - ((db + 60.0) / 60.0).clamp(0.0, 1.0) * h;
    for d in [0, -6, -12, -18, -24, -36, -48, -60] {
        let s = if d == 0 { "0".to_string() } else { format!("−{}", -d) };
        text(painter, Pos2::new(975.0, ypos(d as f32)), Align2::CENTER_CENTER, &s, 9.0, DOT);
    }
    let stereo = m.stereo.load(Ordering::Relaxed);
    let groups = [
        ("IN", [905.0, 925.0], &m.in_peak, &m.in_rms, &m.in_clip),
        ("OUT", [1009.0, 1029.0], &m.out_peak, &m.out_rms, &m.out_clip),
    ];
    for (name, xs, peak, rms, clip) in groups {
        let mut max_db = -100.0f32;
        for (i, x) in xs.iter().enumerate() {
            let c = if stereo { i } else { 0 };
            let pk = to_db(peak[c].load(Ordering::Relaxed));
            let rm = to_db(rms[c].load(Ordering::Relaxed));
            max_db = max_db.max(pk);
            let led = Rect::from_min_size(Pos2::new(*x, top - 8.0), Vec2::new(16.0, 5.0));
            let clipped = clip[c].load(Ordering::Relaxed);
            painter.rect_filled(led, CornerRadius::same(1), if clipped { RED } else { LED_OFF });
            let hit = ui.interact(led.expand(4.0), ui.id().with((name, i, "clip")), Sense::click());
            if hit.clicked() {
                clip[c].store(false, Ordering::Relaxed);
            }
            let bar = Rect::from_min_size(Pos2::new(*x, top), Vec2::new(16.0, h));
            painter.rect_filled(bar, CornerRadius::same(2), TRACK);
            let y = ypos(rm);
            let red_y = ypos(-10.0);
            if y < bottom {
                painter.rect_filled(Rect::from_min_max(Pos2::new(*x, y.max(red_y)), Pos2::new(x + 16.0, bottom)), CornerRadius::ZERO, ORANGE);
                if y < red_y {
                    painter.rect_filled(Rect::from_min_max(Pos2::new(*x, y), Pos2::new(x + 16.0, red_y)), CornerRadius::ZERO, RED);
                }
            }
            if pk > -60.0 {
                let py = ypos(pk);
                painter.rect_filled(Rect::from_min_max(Pos2::new(*x, py - 1.0), Pos2::new(x + 16.0, py + 1.0)), CornerRadius::ZERO, BG);
            }
        }
        let cx = (xs[0] + xs[1] + 16.0) / 2.0;
        text(painter, Pos2::new(cx, bottom + 14.0), Align2::CENTER_CENTER, name, 10.0, DOT);
        let v = if max_db <= -60.0 { "−∞".to_string() } else { format!("{max_db:.1}").replace('-', "−") };
        text(painter, Pos2::new(cx, bottom + 28.0), Align2::CENTER_CENTER, &v, 10.0, ORANGE);
    }
}

fn bottom_bar(ui: &mut Ui, painter: &Painter, params: &CseqParams, setter: &ParamSetter, st: &mut UiState) {
    let y = 817.0;
    let b = |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 30.0));

    if button(ui, b(20.0, 52.0), "undo", false, "undo") {
        if let Some(v) = st.undo.pop() {
            st.redo.push(snapshot(params));
            apply(params, setter, &v);
            st.last = Some(snapshot(params));
        }
    }
    if button(ui, b(78.0, 52.0), "redo", false, "redo") {
        if let Some(v) = st.redo.pop() {
            st.undo.push(snapshot(params));
            apply(params, setter, &v);
            st.last = Some(snapshot(params));
        }
    }
    painter.line_segment([Pos2::new(140.0, y + 4.0), Pos2::new(140.0, y + 26.0)], Stroke::new(1.0, LINE));
    for (i, (x, l)) in [(150.0, "A"), (190.0, "B")].iter().enumerate() {
        if button(ui, b(*x, 34.0), l, st.slot == i, l) && st.slot != i {
            let cur = snapshot(params);
            st.slots[st.slot] = Some(cur.clone());
            match st.slots[i].clone() {
                Some(v) => apply(params, setter, &v),
                None => st.slots[i] = Some(cur),
            }
            st.slot = i;
            st.last = Some(snapshot(params));
        }
    }
    painter.line_segment([Pos2::new(234.0, y + 4.0), Pos2::new(234.0, y + 26.0)], Stroke::new(1.0, LINE));

    let n = PRESETS.len();
    if button(ui, b(244.0, 30.0), "‹", false, "prev") {
        let i = st.preset.map(|i| (i + n - 1) % n).unwrap_or(0);
        load_preset(params, setter, st, i);
    }
    let disp = Rect::from_min_size(Pos2::new(282.0, y), Vec2::new(300.0, 30.0));
    let resp = ui.interact(disp, ui.id().with("preset-display"), Sense::click());
    painter.rect_filled(disp, CornerRadius::same(6), DISPLAY);
    match st.preset {
        Some(i) => {
            let pr = &PRESETS[i];
            let r = text(painter, Pos2::new(disp.min.x + 12.0, disp.center().y), Align2::LEFT_CENTER, pr.category, 12.0, ORANGE);
            text(painter, Pos2::new(r.max.x + 6.0, disp.center().y), Align2::LEFT_CENTER, &format!("· {}", pr.name), 12.0, BG);
            text(painter, Pos2::new(disp.max.x - 24.0, disp.center().y), Align2::RIGHT_CENTER, &format!("{} / {}", i + 1, n), 11.0, DOT);
        }
        None => {
            text(painter, Pos2::new(disp.min.x + 12.0, disp.center().y), Align2::LEFT_CENTER, "Presets", 12.0, BG);
            text(painter, Pos2::new(disp.max.x - 24.0, disp.center().y), Align2::RIGHT_CENTER, &format!("{n}"), 11.0, DOT);
        }
    }
    // Aufklapp-Dreieck
    let tc = Pos2::new(disp.max.x - 12.0, disp.center().y);
    painter.add(egui::Shape::convex_polygon(
        vec![Pos2::new(tc.x - 4.0, tc.y - 2.0), Pos2::new(tc.x + 4.0, tc.y - 2.0), Pos2::new(tc.x, tc.y + 3.0)],
        DOT,
        Stroke::NONE,
    ));
    if resp.clicked() {
        st.menu = !st.menu;
    }
    if button(ui, b(588.0, 30.0), "›", false, "next") {
        let i = st.preset.map(|i| (i + 1) % n).unwrap_or(0);
        load_preset(params, setter, st, i);
    }

    text(painter, Pos2::new(900.0, y + 15.0), Align2::RIGHT_CENTER, "OVERSAMPLING", 10.0, LABEL);
    let os = params.oversampling.value();
    for (x, l, v) in [(910.0, "1x", Oversampling::X1), (946.0, "2x", Oversampling::X2), (982.0, "4x", Oversampling::X4)] {
        if button(ui, Rect::from_min_size(Pos2::new(x, y + 2.0), Vec2::new(32.0, 26.0)), l, os == v, l) {
            setter.begin_set_parameter(&params.oversampling);
            setter.set_parameter(&params.oversampling, v);
            setter.end_set_parameter(&params.oversampling);
        }
    }
    text(painter, Pos2::new(1100.0, y + 15.0), Align2::RIGHT_CENTER, &format!("v{}", env!("CARGO_PKG_VERSION")), 10.0, LABEL);

    if st.menu {
        preset_menu(ui, params, setter, st, resp.clicked());
    }
}

fn preset_menu(ui: &mut Ui, params: &CseqParams, setter: &ParamSetter, st: &mut UiState, just_opened: bool) {
    let ctx = ui.ctx().clone();
    let mut chosen = None;
    let area = egui::Area::new(egui::Id::new("cseq-preset-menu"))
        .fixed_pos(Pos2::new(282.0, 70.0))
        .order(egui::Order::Foreground)
        .show(&ctx, |ui| {
            egui::Frame::NONE
                .fill(KEY)
                .stroke(Stroke::new(1.0, LINE))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(300.0);
                    egui::ScrollArea::vertical().max_height(700.0).show(ui, |ui| {
                        let mut last_cat = "";
                        for (i, pr) in PRESETS.iter().enumerate() {
                            if pr.category != last_cat {
                                last_cat = pr.category;
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(pr.category).size(10.0).color(ORANGE).strong());
                            }
                            let sel = st.preset == Some(i);
                            if ui.selectable_label(sel, egui::RichText::new(pr.name).size(12.0).color(TEXT)).clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
                });
        });
    if let Some(i) = chosen {
        load_preset(params, setter, st, i);
        st.menu = false;
    } else if !just_opened && ctx.input(|i| i.pointer.any_click()) && !area.response.contains_pointer() {
        st.menu = false;
    }
}
