//! Kompressor und Gate/Expander im Stil der G-Series-Kanaldynamik.
//!
//! Wie im Vorbild: Feed-forward-Regelung, gemeinsamer RMS-Detektor für Kompressor
//! und Gate, Stereo-Kopplung über den lauteren Kanal, Gate mit Hysterese (Schmitt-Trigger).
//! Pegelbezug: 0 dBu = −18 dBFS.

pub const DBU_TO_DBFS: f64 = -18.0;
/// Ratio-Werte ab diesem Wert gelten als ∞:1.
pub const RATIO_INF: f64 = 20.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompSettings {
    /// 1 … 20, ab RATIO_INF ∞:1
    pub ratio: f64,
    /// +10 … −20 dBu
    pub threshold_dbu: f64,
    /// 0,1 … 4 s
    pub release_s: f64,
    /// 0 … 1
    pub mix: f64,
    pub fast_attack: bool,
    pub peak: bool,
}

impl Default for CompSettings {
    fn default() -> Self {
        Self { ratio: 1.0, threshold_dbu: 10.0, release_s: 0.3, mix: 1.0, fast_attack: false, peak: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSettings {
    /// 0 … 40 dB; 0 = aus
    pub range_db: f64,
    /// −30 … +10 dBu
    pub threshold_dbu: f64,
    /// 0,1 … 4 s
    pub release_s: f64,
    /// 0 … 4 s
    pub hold_s: f64,
    pub fast_attack: bool,
    /// Expander 1:2 statt Gate
    pub expander: bool,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self { range_db: 0.0, threshold_dbu: -30.0, release_s: 0.4, hold_s: 0.05, fast_attack: false, expander: false }
    }
}

pub const KNEE_DB: f64 = 6.0;
pub const GATE_HYST_DB: f64 = 3.0;
pub const EXP_RATIO: f64 = 2.0;
pub const RMS_TAU: f64 = 0.005;

impl CompSettings {
    pub fn ratio_eff(&self) -> f64 {
        if self.ratio >= RATIO_INF { 1000.0 } else { self.ratio.max(1.0) }
    }

    /// Statische Kennlinie: Pegel (dBFS) → Verstärkungsänderung (dB, ≤ 0).
    pub fn static_gain(&self, level_db: f64) -> f64 {
        let r = self.ratio_eff();
        if r <= 1.0 {
            return 0.0;
        }
        let over = level_db - (self.threshold_dbu + DBU_TO_DBFS);
        let w = KNEE_DB;
        let slope = 1.0 / r - 1.0;
        if 2.0 * over < -w {
            0.0
        } else if 2.0 * over.abs() <= w {
            slope * (over + w / 2.0).powi(2) / (2.0 * w)
        } else {
            slope * over
        }
    }

    /// Eigene Festlegung für AUTO GAIN: gleicht die Absenkung bei −10 dBFS zur Hälfte aus.
    pub fn auto_makeup_db(&self) -> f64 {
        -0.5 * self.static_gain(-10.0)
    }
}

impl GateSettings {
    pub fn active(&self) -> bool {
        self.range_db > 0.01
    }
}

fn coeff(fs: f64, tau: f64) -> f64 {
    if tau <= 0.0 { 0.0 } else { (-1.0 / (tau * fs)).exp() }
}

#[derive(Clone, Debug)]
pub struct Dynamics {
    fs: f64,
    ms: f64,
    rms_c: f64,
    comp_gr: f64,
    gate_gr: f64,
    gate_open: bool,
    hold_left: f64,
    pub last_comp_gr: f64,
    pub last_gate_gr: f64,
}

impl Dynamics {
    pub fn new(fs: f64) -> Self {
        Self {
            fs,
            ms: 0.0,
            rms_c: coeff(fs, RMS_TAU),
            comp_gr: 0.0,
            gate_gr: 0.0,
            gate_open: true,
            hold_left: 0.0,
            last_comp_gr: 0.0,
            last_gate_gr: 0.0,
        }
    }

    pub fn reset(&mut self) {
        let fs = self.fs;
        *self = Self::new(fs);
    }

    /// Detektorpegel in dBFS aus dem (gekoppelten) Sidechain-Wert `x`.
    #[inline]
    fn detect(&mut self, x: f64, peak: bool) -> (f64, f64) {
        let x = x.abs().min(63.0); // +36 dBFS begrenzen
        self.ms = self.rms_c * self.ms + (1.0 - self.rms_c) * x * x;
        let rms = (2.0 * self.ms).sqrt(); // Sinus-RMS auf Spitzenwert bezogen
        let to_db = |v: f64| if v > 1e-9 { 20.0 * v.log10() } else { -180.0 };
        let comp_level = if peak { x } else { rms };
        (to_db(comp_level), to_db(rms))
    }

    /// Liefert (Kompressor-, Gate-)Verstärkung (linear) für den aktuellen Abtastwert.
    #[inline]
    pub fn process(&mut self, sc: f64, comp: &CompSettings, gate: &GateSettings, comp_on: bool) -> (f64, f64) {
        let (comp_db, rms_db) = self.detect(sc, comp.peak);

        // Kompressor
        let target = if comp_on { comp.static_gain(comp_db) } else { 0.0 };
        if target < self.comp_gr {
            // Attack: normal programmabhängig 3 … 30 ms, FAST ATK 0,1 ms
            let tau = if comp.fast_attack {
                0.0001
            } else {
                let delta = self.comp_gr - target;
                (0.030 / (1.0 + delta / 3.0)).clamp(0.003, 0.030)
            };
            let c = coeff(self.fs, tau);
            self.comp_gr = c * self.comp_gr + (1.0 - c) * target;
        } else {
            let c = coeff(self.fs, comp.release_s / 3.0);
            self.comp_gr = c * self.comp_gr + (1.0 - c) * target;
        }

        // Gate / Expander
        let mut gate_target = 0.0;
        if gate.active() {
            let thr = gate.threshold_dbu + DBU_TO_DBFS;
            if gate.expander {
                if rms_db >= thr {
                    self.hold_left = gate.hold_s;
                } else if self.hold_left > 0.0 {
                    self.hold_left -= 1.0 / self.fs;
                } else {
                    gate_target = ((rms_db - thr) * (EXP_RATIO - 1.0)).max(-gate.range_db);
                }
            } else {
                if rms_db >= thr {
                    self.gate_open = true;
                } else if rms_db < thr - GATE_HYST_DB {
                    self.gate_open = false;
                }
                if self.gate_open {
                    self.hold_left = gate.hold_s;
                } else if self.hold_left > 0.0 {
                    self.hold_left -= 1.0 / self.fs;
                }
                if !self.gate_open && self.hold_left <= 0.0 {
                    gate_target = -gate.range_db;
                }
            }
            let tau = if gate_target > self.gate_gr {
                if gate.fast_attack { 0.0001 } else { 0.0015 }
            } else {
                gate.release_s / 3.0
            };
            let c = coeff(self.fs, tau);
            self.gate_gr = c * self.gate_gr + (1.0 - c) * gate_target;
        } else {
            self.gate_gr = 0.0;
            self.gate_open = true;
        }

        // Ausklingende Restwerte auf 0 setzen (keine Denormals, wieder bitgenau)
        if target == 0.0 && self.comp_gr > -1e-7 {
            self.comp_gr = 0.0;
        }
        if gate_target == 0.0 && self.gate_gr > -1e-7 {
            self.gate_gr = 0.0;
        }
        self.last_comp_gr = self.comp_gr;
        self.last_gate_gr = self.gate_gr;
        let lin = |db: f64| if db == 0.0 { 1.0 } else { 10f64.powf(db.max(-120.0) / 20.0) };
        (lin(self.comp_gr), lin(self.gate_gr))
    }
}
