//! Signalverarbeitung des **thisismade CSEQ-4G** – Kanalzug im Stil der G-Series-Konsole.
//!
//! Kette: Input → Drive → Phase → Filter → EQ ⇄ Dynamik → Width → Output.
//! Eigene digitale Umsetzung nach öffentlich dokumentierten Eigenschaften, keine Schaltungsemulation.

pub mod biquad;
pub mod dynamics;
pub mod eq;
pub mod oversampling;

use dynamics::{CompSettings, Dynamics, GateSettings};
use eq::{Eq, EqSettings, FilterSettings, Filters};
use oversampling::Oversampler;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub input_db: f64,
    /// 0 … 1
    pub drive: f64,
    pub phase_invert: bool,
    pub filters: FilterSettings,
    pub flt_to_sc: bool,
    pub eq: EqSettings,
    pub eq_in: bool,
    pub eq_to_sc: bool,
    pub comp: CompSettings,
    pub gate: GateSettings,
    pub dyn_in: bool,
    pub dyn_pre_eq: bool,
    pub ext_sc: bool,
    pub output_db: f64,
    /// 0 … 2 (1 = unverändert)
    pub width: f64,
    pub auto_gain: bool,
    pub bypass: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            drive: 0.0,
            phase_invert: false,
            filters: FilterSettings::default(),
            flt_to_sc: false,
            eq: EqSettings::default(),
            eq_in: true,
            eq_to_sc: false,
            comp: CompSettings::default(),
            gate: GateSettings::default(),
            dyn_in: true,
            dyn_pre_eq: false,
            ext_sc: false,
            output_db: 0.0,
            width: 1.0,
            auto_gain: false,
            bypass: false,
        }
    }
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Eingangsstufe: weiche, leicht unsymmetrische Sättigung, Kleinsignal-Verstärkung 1.
#[inline]
pub fn drive_shape(x: f64, drive: f64) -> f64 {
    if drive <= 0.0 {
        return x;
    }
    let k = drive * 2.5;
    let b = 0.15;
    let tb = (k * b).tanh();
    ((k * (x + b)).tanh() - tb) / (k * (1.0 - tb * tb))
}

#[derive(Clone, Debug)]
struct Strip {
    fs: f64,
    filt: [Filters; 2],
    filt_sc: [Filters; 2],
    eq: [Eq; 2],
    eq_sc: [Eq; 2],
    dynamics: Dynamics,
    in_gain: f64,
    out_gain: f64,
}

impl Strip {
    fn new(fs: f64) -> Self {
        Self {
            fs,
            filt: [Filters::default(); 2],
            filt_sc: [Filters::default(); 2],
            eq: [Eq::default(); 2],
            eq_sc: [Eq::default(); 2],
            dynamics: Dynamics::new(fs),
            in_gain: 1.0,
            out_gain: 1.0,
        }
    }

    fn update(&mut self, s: &Settings, coefs: bool) {
        if coefs {
            for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
                f.update(self.fs, &s.filters);
            }
            for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
                e.update(self.fs, &s.eq);
            }
        }
        self.in_gain = db_to_lin(s.input_db);
        let makeup = if s.auto_gain && s.dyn_in { s.comp.auto_makeup_db() } else { 0.0 };
        self.out_gain = db_to_lin(s.output_db + makeup);
    }

    fn reset(&mut self) {
        for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
            f.reset();
        }
        for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
            e.reset();
        }
        self.dynamics.reset();
    }

    fn sanitize(&mut self) {
        for f in self.filt.iter_mut().chain(self.filt_sc.iter_mut()) {
            f.sanitize();
        }
        for e in self.eq.iter_mut().chain(self.eq_sc.iter_mut()) {
            e.sanitize();
        }
    }

    #[inline]
    fn frame(&mut self, s: &Settings, x: [f64; 2], ext: [f64; 2], ch: usize) -> [f64; 2] {
        let mut a = [0.0; 2];
        for c in 0..ch {
            let mut v = x[c] * self.in_gain;
            v = drive_shape(v, s.drive);
            if s.phase_invert {
                v = -v;
            }
            if !s.flt_to_sc {
                v = self.filt[c].process(v);
            }
            a[c] = v;
        }
        let eq_audio = s.eq_in && !s.eq_to_sc;
        if eq_audio && !s.dyn_pre_eq {
            for c in 0..ch {
                a[c] = self.eq[c].process(a[c]);
            }
        }
        if s.dyn_in {
            let mut det: f64 = 0.0;
            for c in 0..ch {
                let mut v = if s.ext_sc { ext[c] } else { a[c] };
                if s.flt_to_sc {
                    v = self.filt_sc[c].process(v);
                }
                if s.eq_in && s.eq_to_sc {
                    v = self.eq_sc[c].process(v);
                }
                det = det.max(v.abs());
            }
            let comp_on = s.comp.ratio_eff() > 1.0;
            let (cg, gg) = self.dynamics.process(det, &s.comp, &s.gate, comp_on);
            let mix = s.comp.mix.clamp(0.0, 1.0);
            let cmix = 1.0 - mix + mix * cg;
            for c in 0..ch {
                a[c] *= cmix * gg;
            }
        }
        if eq_audio && s.dyn_pre_eq {
            for c in 0..ch {
                a[c] = self.eq[c].process(a[c]);
            }
        }
        if ch == 2 && s.width != 1.0 {
            let m = 0.5 * (a[0] + a[1]);
            let d = 0.5 * (a[0] - a[1]) * s.width;
            a = [m + d, m - d];
        }
        for v in a.iter_mut().take(ch) {
            *v *= self.out_gain;
        }
        a
    }
}

/// Messwerte eines Blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Meters {
    /// stärkste Kompressor-Absenkung im Block (dB, ≥ 0)
    pub comp_gr_db: f64,
    /// stärkste Gate-Absenkung im Block (dB, ≥ 0)
    pub gate_gr_db: f64,
}

/// Komplette Verarbeitung mit Überabtastung, Bypass und Latenzausgleich.
#[derive(Clone, Debug)]
pub struct Processor {
    fs: f64,
    factor: usize,
    settings: Settings,
    strip: Strip,
    os_main: [Oversampler; 2],
    os_sc: [Oversampler; 2],
    meters: Meters,
}

impl Processor {
    pub fn new(fs: f64, factor: usize) -> Self {
        let factor = match factor {
            2 => 2,
            4 => 4,
            _ => 1,
        };
        let s = Settings::default();
        let mut p = Self {
            fs,
            factor,
            settings: s,
            strip: Strip::new(fs * factor as f64),
            os_main: [Oversampler::new(factor), Oversampler::new(factor)],
            os_sc: [Oversampler::new(factor), Oversampler::new(factor)],
            meters: Meters::default(),
        };
        p.strip.update(&s, true);
        p
    }

    pub fn sample_rate(&self) -> f64 {
        self.fs
    }
    pub fn factor(&self) -> usize {
        self.factor
    }
    pub fn latency(&self) -> usize {
        Oversampler::latency(self.factor)
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set(&mut self, s: &Settings) {
        let coefs = s.filters != self.settings.filters || s.eq != self.settings.eq;
        self.settings = *s;
        self.strip.update(s, coefs);
    }

    pub fn reset(&mut self) {
        self.strip.reset();
        for o in self.os_main.iter_mut().chain(self.os_sc.iter_mut()) {
            o.reset();
        }
        self.meters = Meters::default();
    }

    /// Messwerte seit dem letzten Aufruf holen und zurücksetzen.
    pub fn take_meters(&mut self) -> Meters {
        std::mem::take(&mut self.meters)
    }

    /// Ein Abtastwert (Grundrate). `ch` = 1 (mono) oder 2 (stereo).
    #[inline]
    pub fn frame(&mut self, x: [f64; 2], ext: [f64; 2], ch: usize) -> [f64; 2] {
        let ch = ch.clamp(1, 2);
        let clean = |v: f64| if v.is_finite() { v.clamp(-64.0, 64.0) } else { 0.0 };
        let x = [clean(x[0]), clean(x[1])];
        let ext = [clean(ext[0]), clean(ext[1])];
        let s = self.settings;
        let n = self.factor;
        let mut up = [[0.0f64; 4]; 2];
        let mut up_sc = [[0.0f64; 4]; 2];
        for c in 0..ch {
            self.os_main[c].up(x[c], &mut up[c]);
            if s.ext_sc {
                self.os_sc[c].up(ext[c], &mut up_sc[c]);
            }
        }
        if !s.bypass {
            for i in 0..n {
                let y = self.strip.frame(&s, [up[0][i], up[1][i]], [up_sc[0][i], up_sc[1][i]], ch);
                for c in 0..ch {
                    up[c][i] = y[c];
                }
                self.meters.comp_gr_db = self.meters.comp_gr_db.max(-self.strip.dynamics.last_comp_gr);
                self.meters.gate_gr_db = self.meters.gate_gr_db.max(-self.strip.dynamics.last_gate_gr);
            }
        }
        let mut out = [0.0; 2];
        for c in 0..ch {
            out[c] = self.os_main[c].down(&up[c]);
            if !out[c].is_finite() {
                out[c] = 0.0;
                self.strip.sanitize();
            }
        }
        out
    }
}
