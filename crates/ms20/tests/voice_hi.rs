#![allow(clippy::field_reassign_with_default)]
//! Whole-voice REV 1 fidelity tests (`hi::voice::Voice`) against ngspice (`ms20_lab::voice`)
//! on `Calibration::REFERENCE_2026_11_23`:
//! 1. Basic saw note (pitch in cents, envelope contour, harmonics 1..=20 relative dB),
//! 2. Resonant EG2 filter sweep (LP 7 PEAK 7, EG2 -> LP cutoff contour),
//! 3. Modulation active (MG vibrato + filter mod + EG1 pitch envelope),
//! 4. Noise + Ring patch (`WaveformOne::Noise` with `Source::Reference`, `WaveformTwo::Ring`).

mod common;

use common::NEW;
use ms20::hi::{noise, rev1, voice::Voice};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use ms20_lab::{audio, voice as lab_voice};
use std::f64::consts::TAU;

const HI_RATE: f64 = 48_000.0;
const SPICE_RATE: f64 = audio::RATE as f64;

enum ReferenceStep {
    Fixed(f64),
    RetryVco2Reset,
}

fn run_pair(
    panel: Panel,
    key: usize,
    key_on: f64,
    key_dur: f64,
    duration: f64,
    noise_source: noise::Source,
    reference: ReferenceStep,
) -> Option<(Vec<f64>, Vec<f64>, ms20::hi::voice::Counters)> {
    let ng = common::ngspice()?;
    let setup = lab_voice::Setup {
        panel,
        trims: NEW.trims,
        key,
        key_on_seconds: key_on,
        key_duration_seconds: key_dur,
        vco_kick_seconds: [None, None],
        build: NEW.build,
    };
    let root = common::cache().join("voice-hi-2026-11-23");
    let deck = lab_voice::deck_for_duration(&setup, duration).expect("ngspice voice deck");
    let maximum_step = match reference {
        ReferenceStep::Fixed(step) => step,
        ReferenceStep::RetryVco2Reset => 2e-6,
    };
    let result = lab_voice::run_cached_deck(&ng, &deck, duration, maximum_step, &root);
    let plot = match (reference, result) {
        (ReferenceStep::RetryVco2Reset, Err(error))
            if error.contains("Timestep too small") && error.contains("j_vco2_q8") =>
        {
            eprintln!("ngspice lost convergence at VCO 2's reset; retrying with a 0.5 us cap");
            lab_voice::run_cached_deck(&ng, &deck, duration, 0.5e-6, &root)
                .map_err(|retry| format!("{error}\nretry at 0.5 us: {retry}"))
        }
        (_, result) => result,
    }
    .expect("ngspice voice run");
    let fn0 = plot.get("filter_negative").expect("filter_negative")[0];
    assert!(
        fn0 < -12.0,
        "ngspice .op fell back to broken pseudo-transient (filter_negative[0] = {fn0:.3} V)"
    );
    let spice_f32 =
        audio::from_plot(&plot, "signal_output", duration).expect("resample signal_output");
    let spice: Vec<f64> = spice_f32.iter().map(|&x| f64::from(x)).collect();

    let mut v =
        Voice::with_options(&panel, &NEW, HI_RATE, noise_source, rev1::Rate::Hi).expect("Voice");
    let n_total = (duration * HI_RATE).round() as usize;
    let mut hi = vec![0.0; n_total];
    // Replay the exact same key timeline as ms20_lab::voice::deck_with_cables:
    // key 24 held 0..PREVIOUS_NOTE_HOLD, released until key_on, then `key` held for key_dur.
    v.hold_key_at(24);
    v.key_on(24);
    let mut state = 0u8;
    for (idx, out) in hi.iter_mut().enumerate() {
        let t = idx as f64 / HI_RATE;
        if state == 0 && t >= lab_voice::PREVIOUS_NOTE_HOLD {
            v.key_off();
            state = 1;
        } else if state == 1 && t >= key_on {
            v.key_on(key);
            state = 2;
        } else if state == 2 && t >= key_on + key_dur {
            v.key_off();
            state = 3;
        }
        *out = v.step().expect("voice step");
    }
    let counters = v.counters();
    assert_eq!(counters.total_caps(), 0, "solver caps: {counters:?}");
    Some((spice, hi, counters))
}

fn rms_window(sig: &[f64], rate: f64, start_s: f64, end_s: f64) -> f64 {
    let i0 = (start_s * rate).round() as usize;
    let i1 = ((end_s * rate).round() as usize).min(sig.len());
    let sl = &sig[i0..i1];
    let mean = sl.iter().sum::<f64>() / sl.len() as f64;
    let var = sl.iter().map(|&x| (x - mean) * (x - mean)).sum::<f64>() / sl.len() as f64;
    var.sqrt()
}

fn dft_mag(sig: &[f64], rate: f64, start_s: f64, end_s: f64, hz: f64) -> f64 {
    let i0 = (start_s * rate).round() as usize;
    let i1 = ((end_s * rate).round() as usize).min(sig.len());
    let n = i1 - i0;
    let mut re = 0.0;
    let mut im = 0.0;
    for (k, &x) in sig[i0..i1].iter().enumerate() {
        let w = 0.5 * (1.0 - (TAU * k as f64 / n as f64).cos());
        let ph = TAU * hz * (k as f64) / rate;
        re += x * w * ph.cos();
        im += x * w * ph.sin();
    }
    2.0 * re.hypot(im) / (0.5 * n as f64)
}

fn pitch_hz(sig: &[f64], rate: f64, start_s: f64, end_s: f64) -> f64 {
    let i0 = (start_s * rate).round() as usize;
    let i1 = ((end_s * rate).round() as usize).min(sig.len());
    let sl = &sig[i0..i1];
    let mean = sl.iter().sum::<f64>() / sl.len() as f64;
    let x: Vec<f64> = sl.iter().map(|&v| v - mean).collect();
    let min_lag = (rate / 2500.0).floor().max(4.0) as usize;
    let max_lag = ((rate / 250.0).ceil() as usize).min(x.len() / 2);
    let ac = |lag: usize| -> f64 {
        let n = x.len() - lag;
        let mut s = 0.0;
        for k in 0..n {
            s += x[k] * x[k + lag];
        }
        s / n as f64
    };
    let vals: Vec<f64> = (min_lag..=max_lag).map(ac).collect();
    let max_r = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // First local peak >= 0.85 * max_r is the fundamental period (avoids 2x/3x subharmonic lags).
    let mut best_idx = 0usize;
    for i in 1..vals.len().saturating_sub(1) {
        if vals[i] >= 0.85 * max_r && vals[i] >= vals[i - 1] && vals[i] >= vals[i + 1] {
            best_idx = i;
            break;
        }
    }
    let best_lag = min_lag + best_idx;
    let best_r = vals[best_idx];
    let rl = ac(best_lag.saturating_sub(1));
    let rr = ac((best_lag + 1).min(max_lag));
    let denom = rl - 2.0 * best_r + rr;
    let frac = if denom.abs() > 1e-18 {
        (0.5 * (rl - rr) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    rate / (best_lag as f64 + frac)
}

#[test]
#[cfg_attr(not(unix), ignore = "Requires the Unix ngspice child CPU limit")]
fn voice_hi_basic_saw_note_matches_ngspice() {
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 1.0;
    panel.mixer_one = 0.8;
    panel.mixer_two = 0.05;
    panel.eg2.sustain = 1.0;
    panel.eg2.release = 0.01;
    panel.volume = 0.5;

    let key_on = 0.05;
    let key_dur = 0.12;
    let duration = 0.25;
    let Some((spice, hi, _)) = run_pair(
        panel,
        24,
        key_on,
        key_dur,
        duration,
        noise::Source::White,
        ReferenceStep::Fixed(2e-6),
    ) else {
        return;
    };

    let f_sp = pitch_hz(&spice, SPICE_RATE, 0.08, 0.16);
    let f_hi = pitch_hz(&hi, HI_RATE, 0.08, 0.16);
    let cents = 1200.0 * (f_hi / f_sp).log2();
    eprintln!("basic_saw: pitch spice={f_sp:.3} Hz, hi={f_hi:.3} Hz ({cents:+.2} cents)");
    assert!(
        cents.abs() < 5.0,
        "basic_saw pitch drift {cents:+.2} cents (spice {f_sp:.3} vs hi {f_hi:.3})"
    );

    let sus_sp = rms_window(&spice, SPICE_RATE, 0.08, 0.16);
    let sus_hi = rms_window(&hi, HI_RATE, 0.08, 0.16);
    let sus_db = 20.0 * (sus_hi / sus_sp).log10();
    let rel_sp = rms_window(&spice, SPICE_RATE, 0.21, 0.245);
    let rel_hi = rms_window(&hi, HI_RATE, 0.21, 0.245);
    eprintln!(
        "basic_saw: sustain rms spice={sus_sp:.5} V, hi={sus_hi:.5} V ({sus_db:+.2} dB); release spice={rel_sp:.5} V, hi={rel_hi:.5} V"
    );
    assert!(sus_db.abs() < 1.0, "sustain RMS diff {sus_db:+.2} dB");
    let rel_db = 20.0 * (rel_hi / rel_sp).log10();
    eprintln!("basic_saw: release RMS diff = {rel_db:+.2} dB");
    assert!(
        rel_hi < sus_hi * 0.75 && rel_db.abs() < 1.5,
        "release mismatch: hi={rel_hi:.5} vs spice={rel_sp:.5} ({rel_db:+.2} dB)"
    );

    let h1_sp = dft_mag(&spice, SPICE_RATE, 0.08, 0.16, f_sp);
    let h1_hi = dft_mag(&hi, HI_RATE, 0.08, 0.16, f_hi);
    let mut worst_h_db = 0.0_f64;
    for h in 2..=20 {
        let sp_db =
            20.0 * (dft_mag(&spice, SPICE_RATE, 0.08, 0.16, f_sp * h as f64) / h1_sp).log10();
        let hi_db = 20.0 * (dft_mag(&hi, HI_RATE, 0.08, 0.16, f_hi * h as f64) / h1_hi).log10();
        if sp_db > -35.0 {
            worst_h_db = worst_h_db.max((hi_db - sp_db).abs());
        }
    }
    eprintln!("basic_saw: worst harmonic 2..=20 rel diff = {worst_h_db:.2} dB");
    assert!(worst_h_db < 3.0, "harmonic mismatch {worst_h_db:.2} dB");
}

#[test]
#[cfg_attr(not(unix), ignore = "Requires the Unix ngspice child CPU limit")]
fn voice_hi_resonant_eg2_filter_sweep_matches_ngspice() {
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 0.7;
    panel.low_pass.peak = 0.5;
    panel.low_pass.eg_depth = 0.6;
    panel.mixer_one = 0.8;
    panel.mixer_two = 0.05;
    panel.eg2.attack = 0.01;
    panel.eg2.decay = 0.04;
    panel.eg2.sustain = 0.3;
    panel.eg2.release = 0.02;
    panel.volume = 0.5;

    let Some((spice, hi, _)) = run_pair(
        panel,
        24,
        0.05,
        0.14,
        0.22,
        noise::Source::White,
        ReferenceStep::RetryVco2Reset,
    ) else {
        return;
    };
    for (label, a, b) in [
        ("early_attack", 0.065, 0.095),
        ("mid_decay", 0.105, 0.140),
        ("late_sustain", 0.150, 0.185),
    ] {
        let r_sp = rms_window(&spice, SPICE_RATE, a, b);
        let r_hi = rms_window(&hi, HI_RATE, a, b);
        let db = 20.0 * (r_hi.max(1e-9) / r_sp.max(1e-9)).log10();
        eprintln!("resonant_sweep {label}: spice={r_sp:.5} V, hi={r_hi:.5} V ({db:+.2} dB)");
        assert!(
            db.abs() < 2.5,
            "resonant sweep {label} RMS diff {db:+.2} dB (spice={r_sp:.5}, hi={r_hi:.5})"
        );
    }
}

#[test]
#[cfg_attr(not(unix), ignore = "Requires the Unix ngspice child CPU limit")]
fn voice_hi_modulation_active_matches_ngspice() {
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 0.75;
    panel.low_pass.peak = 0.0;
    panel.low_pass.modulation_depth = 0.4;
    panel.pitch_mg_depth = 0.0;
    panel.pitch_eg_depth = 0.08;
    panel.mg_rate = 0.7;
    panel.eg1.delay = 0.0;
    panel.eg1.attack = 0.0;
    panel.eg1.release = 0.0;
    panel.eg2.sustain = 1.0;
    panel.eg2.release = 0.02;
    panel.mixer_one = 0.8;
    panel.mixer_two = 0.05;
    panel.volume = 0.5;

    let Some((spice, hi, _)) = run_pair(
        panel,
        24,
        0.05,
        0.15,
        0.22,
        noise::Source::White,
        ReferenceStep::Fixed(0.5e-6),
    ) else {
        return;
    };
    let r_sp = rms_window(&spice, SPICE_RATE, 0.07, 0.19);
    let r_hi = rms_window(&hi, HI_RATE, 0.07, 0.19);
    let db = 20.0 * (r_hi / r_sp).log10();
    eprintln!("mod_active: active RMS spice={r_sp:.5} V, hi={r_hi:.5} V ({db:+.2} dB)");
    assert!(db.abs() < 2.0, "mod_active RMS diff {db:+.2} dB");

    let f1_sp = pitch_hz(&spice, SPICE_RATE, 0.07, 0.12);
    let f2_sp = pitch_hz(&spice, SPICE_RATE, 0.13, 0.18);
    let f1_hi = pitch_hz(&hi, HI_RATE, 0.07, 0.12);
    let f2_hi = pitch_hz(&hi, HI_RATE, 0.13, 0.18);
    let mean_cents = 1200.0 * (((f1_hi + f2_hi) * 0.5) / ((f1_sp + f2_sp) * 0.5)).log2();
    eprintln!(
        "mod_active: pitch early/mid spice=({f1_sp:.2}, {f2_sp:.2}) Hz, hi=({f1_hi:.2}, {f2_hi:.2}) Hz, mean diff={mean_cents:+.1} cents"
    );
    assert!(
        mean_cents.abs() < 40.0,
        "mod_active mean pitch drift {mean_cents:+.1} cents"
    );
}

#[test]
#[cfg_attr(not(unix), ignore = "Requires the Unix ngspice child CPU limit")]
fn voice_hi_noise_and_ring_matches_ngspice() {
    let mut panel = Panel::default();
    panel.waveform_one = WaveformOne::Noise;
    panel.waveform_two = WaveformTwo::Ring;
    panel.interval = 0.65;
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 1.0;
    panel.mixer_one = 0.8;
    panel.mixer_two = 0.8;
    panel.eg2.sustain = 1.0;
    panel.eg2.release = 0.02;
    panel.volume = 0.5;

    let Some((spice, hi, _)) = run_pair(
        panel,
        24,
        0.05,
        0.10,
        0.18,
        noise::Source::Reference,
        ReferenceStep::Fixed(2e-6),
    ) else {
        return;
    };
    let r_sp = rms_window(&spice, SPICE_RATE, 0.07, 0.14);
    let r_hi = rms_window(&hi, HI_RATE, 0.07, 0.14);
    let db = 20.0 * (r_hi / r_sp).log10();
    eprintln!("noise_ring: active RMS spice={r_sp:.5} V, hi={r_hi:.5} V ({db:+.2} dB)");
    assert!(db.abs() < 2.0, "noise_ring RMS diff {db:+.2} dB");
}
