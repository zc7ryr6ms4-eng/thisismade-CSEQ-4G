//! Signalprüfungen des CSEQ-4G-Klangteils.

use cseq_dsp::biquad::Coefs;
use cseq_dsp::dynamics::{CompSettings, GateSettings, DBU_TO_DBFS};
use cseq_dsp::eq::{EqSettings, FilterSettings, Filters, Eq};
use cseq_dsp::oversampling::{halfband, Oversampler};
use cseq_dsp::{Processor, Settings};
use std::f64::consts::PI;

const RATES: [f64; 4] = [44100.0, 48000.0, 96000.0, 192000.0];

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a:.4} statt {b:.4} (±{tol})");
}

/// Pegel (dB) eines Sinus nach der Verarbeitung, eingeschwungen gemessen.
fn sine_gain(p: &mut Processor, f: f64, amp: f64, ch: usize) -> f64 {
    let fs = p.sample_rate();
    let n_settle = (fs * 0.5) as usize;
    let n = (fs * 0.2) as usize;
    let mut acc_in = 0.0;
    let mut acc_out = 0.0;
    for i in 0..(n_settle + n) {
        let x = amp * (2.0 * PI * f * i as f64 / fs).sin();
        let y = p.frame([x, x], [0.0; 2], ch);
        if i >= n_settle {
            acc_in += x * x;
            acc_out += y[0] * y[0];
        }
    }
    10.0 * (acc_out / acc_in).log10()
}

fn proc_with(fs: f64, os: usize, f: impl FnOnce(&mut Settings)) -> Processor {
    let mut s = Settings::default();
    f(&mut s);
    let mut p = Processor::new(fs, os);
    p.set(&s);
    p
}

// ---------- Grundsätzliches ----------

#[test]
fn neutral_is_bit_exact() {
    for fs in RATES {
        let mut p = Processor::new(fs, 1);
        for i in 0..5000 {
            let x = ((i * 7919) % 2000) as f64 / 1000.0 - 1.0;
            let y = p.frame([x, -x * 0.5], [0.0; 2], 2);
            assert_eq!(y[0], x);
            assert_eq!(y[1], -x * 0.5);
        }
    }
}

#[test]
fn bypass_is_bit_exact_without_oversampling() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.bypass = true;
        s.eq.hf_gain = 10.0;
        s.comp.ratio = 10.0;
        s.comp.threshold_dbu = -20.0;
    });
    for i in 0..2000 {
        let x = (i as f64 * 0.013).sin() * 0.9;
        assert_eq!(p.frame([x, x], [0.0; 2], 2)[0], x);
    }
}

#[test]
fn nan_and_inf_are_removed() {
    let mut p = proc_with(48000.0, 2, |s| {
        s.eq.lf_gain = 6.0;
        s.comp.ratio = 4.0;
        s.comp.threshold_dbu = -10.0;
    });
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let y = p.frame([v, v], [0.0; 2], 2);
        assert!(y[0].is_finite() && y[1].is_finite());
    }
    let mut last = 0.0;
    for i in 0..48000 {
        last = p.frame([(i as f64 * 0.05).sin() * 0.1; 2], [0.0; 2], 2)[0];
    }
    assert!(last.is_finite());
}

// ---------- Filter ----------

#[test]
fn hpf_is_18db_per_octave_butterworth() {
    for fs in RATES {
        let mut f = Filters::default();
        f.update(fs, &FilterSettings { hpf_hz: 100.0, lpf_hz: 22000.0 });
        close(db(f.magnitude(fs, 100.0)), -3.01, 0.05, "HPF −3 dB bei fc");
        close(db(f.magnitude(fs, 25.0)), -36.1, 0.3, "HPF 2 Oktaven darunter");
        close(db(f.magnitude(fs, 1000.0)), 0.0, 0.01, "HPF Durchlass");
    }
}

#[test]
fn lpf_is_12db_per_octave() {
    for fs in [192000.0] {
        let mut f = Filters::default();
        f.update(fs, &FilterSettings { hpf_hz: 16.0, lpf_hz: 3000.0 });
        close(db(f.magnitude(fs, 3000.0)), -3.01, 0.05, "LPF −3 dB bei fc");
        close(db(f.magnitude(fs, 12000.0)), -24.1, 0.6, "LPF 2 Oktaven darüber");
        close(db(f.magnitude(fs, 200.0)), 0.0, 0.01, "LPF Durchlass");
    }
}

#[test]
fn filters_off_at_end_stops() {
    let s = FilterSettings::default();
    assert!(!s.hpf_on() && !s.lpf_on());
}

// ---------- EQ ----------

#[test]
fn eq_band_gains_at_centre() {
    for fs in RATES {
        for g in [-15.0, -6.0, 3.0, 15.0] {
            let s = EqSettings { hmf_gain: g, hmf_freq: 2000.0, lmf_gain: 0.0, ..Default::default() };
            let mut e = Eq::default();
            e.update(fs, &s);
            close(db(e.magnitude(fs, 2000.0)), g, 0.01, "HMF Mitte");
            let s = EqSettings { lmf_gain: g, lmf_freq: 300.0, ..Default::default() };
            e.update(fs, &s);
            close(db(e.magnitude(fs, 300.0)), g, 0.01, "LMF Mitte");
        }
    }
}

#[test]
fn x3_and_d3_move_centre() {
    let fs = 96000.0;
    let s = EqSettings { hmf_gain: 12.0, hmf_freq: 2000.0, hmf_x3: true, ..Default::default() };
    let mut e = Eq::default();
    e.update(fs, &s);
    close(db(e.magnitude(fs, 6000.0)), 12.0, 0.01, "HMF ×3");
    let s = EqSettings { lmf_gain: -12.0, lmf_freq: 600.0, lmf_d3: true, ..Default::default() };
    e.update(fs, &s);
    close(db(e.magnitude(fs, 200.0)), -12.0, 0.01, "LMF ÷3");
}

#[test]
fn shelves_reach_full_gain() {
    let fs = 96000.0;
    let s = EqSettings { lf_gain: 12.0, lf_freq: 100.0, hf_gain: -9.0, hf_freq: 8000.0, ..Default::default() };
    let mut e = Eq::default();
    e.update(fs, &s);
    close(db(e.magnitude(fs, 15.0)), 12.0, 0.3, "LF Kuhschwanz unten");
    close(db(e.magnitude(fs, 40000.0)), -9.0, 0.5, "HF Kuhschwanz oben");
    close(db(e.magnitude(fs, 1000.0)), 0.0, 0.6, "Mitte fast unverändert");
}

#[test]
fn proportional_q_narrows_with_gain() {
    let fs = 96000.0;
    let bw = |g: f64| {
        let s = EqSettings { hmf_gain: g, hmf_freq: 1000.0, hmf_q: 1.0, ..Default::default() };
        let mut e = Eq::default();
        e.update(fs, &s);
        // Breite bei halber Verstärkung in dB (Oktaven)
        let half = g / 2.0;
        let mut lo = 1000.0;
        while db(e.magnitude(fs, lo)) > half {
            lo /= 1.001;
        }
        2.0 * (1000.0f64 / lo).log2()
    };
    assert!(bw(3.0) > bw(15.0) * 1.5, "Güte wird bei mehr Verstärkung schmaler");
}

#[test]
fn bell_switches_change_shape() {
    let fs = 96000.0;
    let shelf = EqSettings { lf_gain: 10.0, lf_freq: 100.0, ..Default::default() }.coefs(fs)[3];
    let bell = EqSettings { lf_gain: 10.0, lf_freq: 100.0, lf_bell: true, ..Default::default() }.coefs(fs)[3];
    assert!(db(shelf.magnitude(fs, 20.0)) > 9.0);
    assert!(db(bell.magnitude(fs, 20.0)) < 5.0);
    close(db(bell.magnitude(fs, 100.0)), 10.0, 0.01, "LF BELL Mitte");
}

#[test]
fn zero_gain_is_identity() {
    assert!(Coefs::peak(48000.0, 1000.0, 1.0, 0.0).is_identity());
    assert!(Coefs::low_shelf(48000.0, 100.0, 0.9, 0.0).is_identity());
}

// ---------- Kompressor ----------

#[test]
fn compressor_static_curve() {
    for (ratio, tol) in [(2.0, 0.05), (4.0, 0.05), (10.0, 0.05)] {
        let c = CompSettings { ratio, threshold_dbu: 0.0, ..Default::default() };
        let thr = DBU_TO_DBFS;
        close(c.static_gain(thr - 10.0), 0.0, 1e-9, "unter dem Knie");
        close(c.static_gain(thr + 12.0), (1.0 / ratio - 1.0) * 12.0, tol, "über dem Knie");
    }
    let inf = CompSettings { ratio: 21.0, threshold_dbu: 0.0, ..Default::default() };
    assert!(inf.static_gain(DBU_TO_DBFS + 10.0) < -9.9);
}

#[test]
fn compressor_measured_on_sine() {
    for fs in [44100.0, 48000.0, 96000.0] {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = 4.0;
            s.comp.threshold_dbu = -10.0;
            s.comp.release_s = 0.1;
        });
        // Sinus-Spitzenwert −8 dBFS → RMS-Detektor (Spitzenbezug) −8 dBFS, 20 dB über −28 dBFS
        let g = sine_gain(&mut p, 1000.0, db_to_lin(-8.0), 2);
        close(g, -15.0, 0.6, "4:1, 20 dB über Einsatzpunkt");
    }
}

fn db_to_lin(d: f64) -> f64 {
    10f64.powf(d / 20.0)
}

#[test]
fn compressor_release_time() {
    let fs = 48000.0;
    for rel in [0.1, 0.4, 1.2] {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = 10.0;
            s.comp.threshold_dbu = -20.0;
            s.comp.release_s = rel;
            s.comp.fast_attack = true;
        });
        for i in 0..(fs as usize) {
            p.frame([0.5 * (i as f64 * 0.1).sin(); 2], [0.0; 2], 2);
        }
        let gr0 = p.take_meters().comp_gr_db;
        // Nach `rel` Sekunden Stille: ≤ 5 % der Absenkung übrig (Zeitkonstante rel/3)
        for _ in 0..((fs * rel) as usize) {
            p.frame([0.0; 2], [0.0; 2], 2);
        }
        p.take_meters();
        p.frame([0.0; 2], [0.0; 2], 2);
        let gr1 = p.take_meters().comp_gr_db;
        assert!(gr0 > 10.0, "Absenkung vorher {gr0}");
        // Toleranz nach oben: der RMS-Detektor (5 ms) braucht etwas, bis er unter den Einsatzpunkt fällt
        assert!(gr1 < gr0 * 0.10 && gr1 > gr0 * 0.03, "Release {rel}: {gr1} von {gr0}");
    }
}

#[test]
fn fast_attack_is_faster() {
    let fs = 48000.0;
    let run = |fast: bool| {
        let mut p = proc_with(fs, 1, |s| {
            s.comp.ratio = 10.0;
            s.comp.threshold_dbu = -20.0;
            s.comp.fast_attack = fast;
            s.comp.peak = true;
        });
        for _ in 0..48 {
            p.frame([0.8; 2], [0.0; 2], 2);
        }
        p.take_meters().comp_gr_db
    };
    assert!(run(true) > run(false) * 2.0);
}

#[test]
fn mix_blends_dry() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = 21.0;
        s.comp.threshold_dbu = -20.0;
        s.comp.mix = 0.0;
    });
    let g = sine_gain(&mut p, 1000.0, 0.5, 2);
    close(g, 0.0, 1e-9, "Mix 0 = trocken");
}

#[test]
fn stereo_link_uses_louder_channel() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = 10.0;
        s.comp.threshold_dbu = -10.0;
        s.comp.fast_attack = true;
    });
    let mut last = [0.0; 2];
    for i in 0..48000 {
        let x = 0.8 * (i as f64 * 0.1).sin();
        last = p.frame([x, 0.01], [0.0; 2], 2);
    }
    assert!(last[1].abs() < 0.01 * 0.5, "leiser Kanal wird mitgeregelt");
}

#[test]
fn external_sidechain_controls_gain() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.comp.ratio = 10.0;
        s.comp.threshold_dbu = -10.0;
        s.ext_sc = true;
    });
    let mut y = 0.0;
    for i in 0..48000 {
        let k = 0.8 * (i as f64 * 0.1).sin();
        y = p.frame([0.01, 0.01], [k, k], 2)[0];
    }
    assert!(y < 0.005);
}

// ---------- Gate / Expander ----------

#[test]
fn gate_closes_to_range_and_reopens() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.release_s = 0.1;
        s.gate.hold_s = 0.0;
    });
    let quiet = db_to_lin(-60.0);
    let g = sine_gain(&mut p, 1000.0, quiet, 2);
    close(g, -30.0, 0.2, "Gate zu: Range");
    let g = sine_gain(&mut p, 1000.0, 0.5, 2);
    close(g, 0.0, 0.05, "Gate offen");
}

#[test]
fn gate_hysteresis() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = 0.0;
        s.gate.hold_s = 0.0;
        s.gate.release_s = 0.1;
    });
    // Erst klar offen, dann 1,5 dB unter dem Einsatzpunkt: bleibt offen (Hysterese 3 dB)
    sine_gain(&mut p, 1000.0, 0.5, 2);
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-18.0 - 1.5), 2);
    close(g, 0.0, 0.05, "Hysterese hält offen");
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-18.0 - 6.0), 2);
    close(g, -30.0, 0.2, "deutlich darunter zu");
}

#[test]
fn expander_ratio_1_to_2() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.gate.range_db = 40.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.expander = true;
        s.gate.hold_s = 0.0;
    });
    let g = sine_gain(&mut p, 1000.0, db_to_lin(-28.0 - 10.0), 2);
    close(g, -10.0, 0.5, "10 dB unter Einsatz → −10 dB");
}

#[test]
fn gate_hold_delays_closing() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| {
        s.gate.range_db = 30.0;
        s.gate.threshold_dbu = -10.0;
        s.gate.hold_s = 0.2;
        s.gate.release_s = 0.1;
    });
    for i in 0..24000 {
        p.frame([0.5 * (i as f64 * 0.1).sin(); 2], [0.0; 2], 2);
    }
    p.take_meters();
    for _ in 0..4800 {
        p.frame([0.0; 2], [0.0; 2], 2);
    }
    assert!(p.take_meters().gate_gr_db < 0.5, "innerhalb Hold offen");
    for _ in 0..24000 {
        p.frame([0.0; 2], [0.0; 2], 2);
    }
    p.take_meters();
    p.frame([0.0; 2], [0.0; 2], 2);
    assert!(p.take_meters().gate_gr_db > 25.0, "nach Hold zu");
}

// ---------- Routing, Ausgang ----------

#[test]
fn filters_to_sidechain_leave_audio_unfiltered() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.filters.hpf_hz = 300.0;
        s.flt_to_sc = true;
    });
    close(sine_gain(&mut p, 50.0, 0.1, 2), 0.0, 1e-9, "Audio ungefiltert");
}

#[test]
fn eq_to_sidechain_leaves_audio_flat() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.eq.hmf_gain = 12.0;
        s.eq_to_sc = true;
    });
    close(sine_gain(&mut p, 2000.0, 0.1, 2), 0.0, 1e-9, "Audio ohne EQ");
}

#[test]
fn dyn_pre_eq_order() {
    // Dynamik vor EQ: EQ-Anhebung erhöht die Absenkung nicht
    let run = |pre: bool| {
        let mut p = proc_with(48000.0, 1, |s| {
            s.eq.hmf_gain = 12.0;
            s.eq.hmf_freq = 1000.0;
            s.comp.ratio = 10.0;
            s.comp.threshold_dbu = -10.0;
            s.dyn_pre_eq = pre;
        });
        sine_gain(&mut p, 1000.0, 0.1, 2);
        p.take_meters();
        sine_gain(&mut p, 1000.0, 0.1, 2);
        p.take_meters().comp_gr_db
    };
    assert!(run(false) > run(true) + 5.0);
}

#[test]
fn width_and_output() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.width = 0.0;
        s.output_db = -6.0;
    });
    let y = p.frame([1.0, 0.0], [0.0; 2], 2);
    close(y[0], 0.5 * db_to_lin(-6.0), 1e-12, "Width 0 = mono");
    close(y[1], y[0], 1e-12, "Width 0 = mono R");
}

#[test]
fn phase_invert() {
    let mut p = proc_with(48000.0, 1, |s| s.phase_invert = true);
    assert_eq!(p.frame([0.3, -0.2], [0.0; 2], 2), [-0.3, 0.2]);
}

#[test]
fn drive_keeps_small_signals_and_adds_harmonics() {
    let fs = 48000.0;
    let mut p = proc_with(fs, 1, |s| s.drive = 1.0);
    close(sine_gain(&mut p, 1000.0, 0.001, 2), 0.0, 0.05, "Kleinsignal unverändert");
    // 2. Harmonische bei hohem Pegel
    let mut p = proc_with(fs, 1, |s| s.drive = 1.0);
    let n = 48000;
    let (mut re, mut im) = (0.0, 0.0);
    for i in 0..n {
        let t = i as f64 / fs;
        let y = p.frame([0.7 * (2.0 * PI * 1000.0 * t).sin(); 2], [0.0; 2], 2)[0];
        re += y * (2.0 * PI * 2000.0 * t).cos();
        im += y * (2.0 * PI * 2000.0 * t).sin();
    }
    let h2 = 2.0 * (re * re + im * im).sqrt() / n as f64;
    assert!(h2 > 0.001, "2. Harmonische {h2}");
}

#[test]
fn mono_works() {
    let mut p = proc_with(48000.0, 1, |s| {
        s.eq.lf_gain = 6.0;
        s.comp.ratio = 4.0;
    });
    let y = p.frame([0.2, 99.0], [0.0; 2], 1);
    assert!(y[0].is_finite());
    assert_eq!(y[1], 0.0);
}

// ---------- Überabtastung ----------

#[test]
fn halfband_has_unity_dc_and_zero_taps() {
    let h = halfband(95, 8.0);
    close(h.iter().sum::<f64>(), 1.0, 1e-12, "DC");
    let m = 47;
    for k in (2..=46).step_by(2) {
        assert!(h[m + k].abs() < 1e-15, "Halbband-Null bei {k}");
    }
}

#[test]
fn oversampling_latency_matches() {
    for os in [2, 4] {
        let fs = 48000.0;
        let mut p = Processor::new(fs, os);
        let lat = p.latency();
        let mut out = vec![];
        for i in 0..400 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            out.push(p.frame([x, x], [0.0; 2], 2)[0]);
        }
        let peak = out.iter().enumerate().max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap()).unwrap().0;
        assert_eq!(peak, lat, "Latenz {os}x");
        assert_eq!(Oversampler::latency(os), lat);
    }
}

#[test]
fn oversampling_is_flat_in_audio_band() {
    for os in [2, 4] {
        for fs in [44100.0, 48000.0] {
            for f in [100.0, 1000.0, 10000.0, 18000.0] {
                let mut p = Processor::new(fs, os);
                close(sine_gain(&mut p, f, 0.5, 2), 0.0, 0.05, &format!("{os}x {fs} {f} Hz"));
            }
        }
    }
}

#[test]
fn oversampling_reduces_cramping() {
    // HF-Glocke bei 16 kHz und 44,1 kHz: mit 2x näher am Analogwert (+12 dB in der Mitte)
    let s = |st: &mut Settings| {
        st.eq.hf_bell = true;
        st.eq.hf_gain = 12.0;
        st.eq.hf_freq = 16000.0;
    };
    let mut p1 = proc_with(44100.0, 1, s);
    let mut p2 = proc_with(44100.0, 2, s);
    let g1 = sine_gain(&mut p1, 12000.0, 0.05, 2);
    let g2 = sine_gain(&mut p2, 12000.0, 0.05, 2);
    let analog = {
        let fs_hi = 4_000_000.0;
        db(Coefs::peak(fs_hi, 16000.0, 0.8, 12.0).magnitude(fs_hi, 12000.0))
    };
    assert!((g2 - analog).abs() < (g1 - analog).abs(), "1x {g1}, 2x {g2}, analog {analog}");
}

#[test]
fn block_independence() {
    // Ergebnis hängt nicht von der Aufteilung ab (frame-weise Verarbeitung), aber von set()-Zeitpunkt:
    // gleiche Einstellungen → identische Ausgabe in zwei Instanzen
    let s = |st: &mut Settings| {
        st.eq.hmf_gain = 5.0;
        st.comp.ratio = 4.0;
        st.comp.threshold_dbu = -15.0;
        st.gate.range_db = 20.0;
    };
    let mut a = proc_with(48000.0, 2, s);
    let mut b = proc_with(48000.0, 2, s);
    for i in 0..10000 {
        let x = (i as f64 * 0.031).sin() * 0.6;
        assert_eq!(a.frame([x, x], [0.0; 2], 2), b.frame([x, x], [0.0; 2], 2));
    }
}

#[test]
fn gate_settings_default_inactive() {
    assert!(!GateSettings::default().active());
}
