use nih_plug::prelude::*;
use nih_plug_egui::EguiState;
use std::sync::Arc;

use crate::editor::{WINDOW_H, WINDOW_W};

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Oversampling {
    #[id = "1x"]
    #[name = "1x"]
    X1,
    #[id = "2x"]
    #[name = "2x"]
    X2,
    #[id = "4x"]
    #[name = "4x"]
    X4,
}

impl Oversampling {
    pub fn factor(self) -> usize {
        match self {
            Oversampling::X1 => 1,
            Oversampling::X2 => 2,
            Oversampling::X4 => 4,
        }
    }
}

fn db_param(name: &str, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, 0.0, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_step_size(0.1)
        .with_unit(" dB")
        .with_value_to_string(Arc::new(|v| {
            if v.abs() < 0.05 { "0.0".to_string() } else { format!("{v:+.1}") }
        }))
}

fn hz_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-1.5) })
        .with_smoother(SmoothingStyle::Logarithmic(30.0))
        .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
        .with_string_to_value(formatters::s2v_f32_hz_then_khz())
}

fn time_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-1.2) })
        .with_unit(" s")
        .with_value_to_string(Arc::new(|v| if v < 1.0 { format!("{v:.2}") } else { format!("{v:.1}") }))
}

/// Werte 0 … `max` (1.0 = 100 %).
fn pct_param(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

#[derive(Params)]
pub struct CseqParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    // 01 Input / Filter
    #[id = "in"]
    pub input: FloatParam,
    #[id = "drive"]
    pub drive: FloatParam,
    #[id = "phase"]
    pub phase: BoolParam,
    #[id = "hpf"]
    pub hpf: FloatParam,
    #[id = "lpf"]
    pub lpf: FloatParam,
    #[id = "fltsc"]
    pub flt_sc: BoolParam,

    // 02 EQ
    #[id = "hfg"]
    pub hf_gain: FloatParam,
    #[id = "hff"]
    pub hf_freq: FloatParam,
    #[id = "hfb"]
    pub hf_bell: BoolParam,
    #[id = "hmg"]
    pub hmf_gain: FloatParam,
    #[id = "hmf"]
    pub hmf_freq: FloatParam,
    #[id = "hmq"]
    pub hmf_q: FloatParam,
    #[id = "hmx3"]
    pub hmf_x3: BoolParam,
    #[id = "lmg"]
    pub lmf_gain: FloatParam,
    #[id = "lmf"]
    pub lmf_freq: FloatParam,
    #[id = "lmq"]
    pub lmf_q: FloatParam,
    #[id = "lmd3"]
    pub lmf_d3: BoolParam,
    #[id = "lfg"]
    pub lf_gain: FloatParam,
    #[id = "lff"]
    pub lf_freq: FloatParam,
    #[id = "lfb"]
    pub lf_bell: BoolParam,
    #[id = "eqin"]
    pub eq_in: BoolParam,
    #[id = "eqsc"]
    pub eq_sc: BoolParam,

    // 03 Dynamics
    #[id = "cra"]
    pub c_ratio: FloatParam,
    #[id = "cth"]
    pub c_thr: FloatParam,
    #[id = "crl"]
    pub c_rel: FloatParam,
    #[id = "cmx"]
    pub c_mix: FloatParam,
    #[id = "cfa"]
    pub c_fast: BoolParam,
    #[id = "cpk"]
    pub c_peak: BoolParam,
    #[id = "gra"]
    pub g_range: FloatParam,
    #[id = "gth"]
    pub g_thr: FloatParam,
    #[id = "grl"]
    pub g_rel: FloatParam,
    #[id = "gho"]
    pub g_hold: FloatParam,
    #[id = "gfa"]
    pub g_fast: BoolParam,
    #[id = "gex"]
    pub g_exp: BoolParam,
    #[id = "dynin"]
    pub dyn_in: BoolParam,
    #[id = "dynpre"]
    pub dyn_pre: BoolParam,
    #[id = "extsc"]
    pub ext_sc: BoolParam,

    // 04 Output
    #[id = "out"]
    pub output: FloatParam,
    #[id = "width"]
    pub width: FloatParam,
    #[id = "auto"]
    pub auto_gain: BoolParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "os"]
    pub oversampling: EnumParam<Oversampling>,
}

impl Default for CseqParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(WINDOW_W, WINDOW_H),

            input: db_param("Input", -20.0, 20.0),
            drive: pct_param("Drive", 0.0, 1.0),
            phase: BoolParam::new("Phase Invert", false),
            hpf: hz_param("HPF", 16.0, 16.0, 350.0).with_value_to_string(Arc::new(|v| {
                if v <= 16.01 { "off".into() } else { format!("{v:.0} Hz") }
            })),
            lpf: hz_param("LPF", 22000.0, 3000.0, 22000.0).with_value_to_string(Arc::new(|v| {
                if v >= 21999.0 { "off".into() } else { format!("{:.1} kHz", v / 1000.0) }
            })),
            flt_sc: BoolParam::new("Filters to Sidechain", false),

            hf_gain: db_param("HF Gain", -15.0, 15.0),
            hf_freq: hz_param("HF Freq", 8000.0, 1500.0, 16000.0),
            hf_bell: BoolParam::new("HF Bell", false),
            hmf_gain: db_param("HMF Gain", -15.0, 15.0),
            hmf_freq: hz_param("HMF Freq", 2000.0, 600.0, 7000.0),
            hmf_q: FloatParam::new("HMF Q", 1.0, FloatRange::Skewed { min: 0.5, max: 2.5, factor: FloatRange::skew_factor(-0.5) })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            hmf_x3: BoolParam::new("HMF x3", false),
            lmf_gain: db_param("LMF Gain", -15.0, 15.0),
            lmf_freq: hz_param("LMF Freq", 600.0, 200.0, 2500.0),
            lmf_q: FloatParam::new("LMF Q", 1.0, FloatRange::Skewed { min: 0.5, max: 2.5, factor: FloatRange::skew_factor(-0.5) })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_value_to_string(formatters::v2s_f32_rounded(2)),
            lmf_d3: BoolParam::new("LMF /3", false),
            lf_gain: db_param("LF Gain", -15.0, 15.0),
            lf_freq: hz_param("LF Freq", 100.0, 30.0, 450.0),
            lf_bell: BoolParam::new("LF Bell", false),
            eq_in: BoolParam::new("EQ In", true),
            eq_sc: BoolParam::new("EQ to Sidechain", false),

            c_ratio: FloatParam::new("Comp Ratio", 1.0, FloatRange::Skewed { min: 1.0, max: 21.0, factor: FloatRange::skew_factor(-1.5) })
                .with_value_to_string(Arc::new(|v| {
                    if v >= cseq_dsp::dynamics::RATIO_INF as f32 { "∞:1".into() } else { format!("{v:.1}:1") }
                })),
            c_thr: FloatParam::new("Comp Threshold", 10.0, FloatRange::Linear { min: -20.0, max: 10.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            c_rel: time_param("Comp Release", 0.3, 0.1, 4.0),
            c_mix: pct_param("Comp Mix", 1.0, 1.0),
            c_fast: BoolParam::new("Comp Fast Attack", false),
            c_peak: BoolParam::new("Comp Peak", false),
            g_range: FloatParam::new("Gate Range", 0.0, FloatRange::Linear { min: 0.0, max: 40.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            g_thr: FloatParam::new("Gate Threshold", -30.0, FloatRange::Linear { min: -30.0, max: 10.0 })
                .with_step_size(0.1)
                .with_unit(" dB")
                .with_value_to_string(formatters::v2s_f32_rounded(1)),
            g_rel: time_param("Gate Release", 0.4, 0.1, 4.0),
            g_hold: time_param("Gate Hold", 0.05, 0.0, 4.0),
            g_fast: BoolParam::new("Gate Fast Attack", false),
            g_exp: BoolParam::new("Expander", false),
            dyn_in: BoolParam::new("Dynamics In", true),
            dyn_pre: BoolParam::new("Dynamics pre EQ", false),
            ext_sc: BoolParam::new("External Sidechain", false),

            output: db_param("Output", -20.0, 20.0),
            width: pct_param("Width", 1.0, 2.0),
            auto_gain: BoolParam::new("Auto Gain", false),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            oversampling: EnumParam::new("Oversampling", Oversampling::X1),
        }
    }
}
