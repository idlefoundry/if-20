//! LO against HI, whole voice: steady RMS (dB) and pitch over typical patches, both revisions.
#![allow(
    clippy::unwrap_used,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default,
    clippy::too_many_arguments
)]
use ms20::calibration::Calibration;
use ms20::hi::voice::{Voice, VoiceQuality};
use ms20::lo::cal::{self, RevParams};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use std::time::Instant;

const RATE: f64 = 48_000.0;

fn rms(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
}

fn freq(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    let h = 0.2 * rms(x);
    let (mut armed, mut first, mut last, mut n) = (false, None, 0usize, 0usize);
    for (i, &v) in x.iter().enumerate() {
        let v = v - m;
        if v < -h {
            armed = true;
        } else if armed && v > 0.0 {
            armed = false;
            if first.is_none() {
                first = Some(i);
            } else {
                n += 1;
            }
            last = i;
        }
    }
    if n == 0 {
        return 0.0;
    }
    n as f64 * RATE / (last - first.unwrap_or(0)) as f64
}

fn run(p: &Panel, note: u8, rev2: bool, q: VoiceQuality, drive: f64) -> (f64, f64, f64) {
    run_with(p, note, rev2, q, drive, None)
}

fn run_with(
    p: &Panel,
    note: u8,
    rev2: bool,
    q: VoiceQuality,
    drive: f64,
    lo: Option<(RevParams, RevParams)>,
) -> (f64, f64, f64) {
    let cal = Calibration::REFERENCE_2026_11_23;
    let mut v = Voice::new(p, &cal, RATE).unwrap();
    if let Some((a, b)) = lo {
        v.set_lo_params(a, b);
    }
    v.enable_rev2().unwrap();
    v.set_switches(false, false, rev2);
    v.set_rev2_level_match(true);
    v.set_quality(q);
    v.set_drive_db(drive);
    v.note_on(note);
    let mut buf = vec![0.0; 12_000];
    v.process_block(&mut buf).unwrap();
    let t = Instant::now();
    v.process_block(&mut buf).unwrap();
    let us = t.elapsed().as_secs_f64() * 1e6 / buf.len() as f64;
    (rms(&buf), freq(&buf), us)
}

fn main() {
    let base = || {
        let mut p = Panel::default();
        p.high_pass.cutoff = 0.0;
        p.low_pass.cutoff = 0.78;
        p.low_pass.peak = 0.3;
        p.eg2.sustain = 1.0;
        p.eg2.release = 0.02;
        p.volume = 0.7;
        p.esp_gain = 0.0;
        p.waveform_one = WaveformOne::Saw;
        p.mixer_one = 1.0;
        p.mixer_two = 0.0;
        p
    };
    let mut cases: Vec<(&str, Panel, f64)> = Vec::new();
    cases.push(("saw", base(), 0.0));
    let mut p = base();
    p.low_pass.cutoff = 0.6;
    p.low_pass.peak = 0.6;
    cases.push(("saw res", p, 0.0));
    let mut p = base();
    p.low_pass.cutoff = 1.0;
    p.low_pass.peak = 0.0;
    cases.push(("saw open", p, 0.0));
    let mut p = base();
    p.waveform_one = WaveformOne::Pulse;
    p.pulse_width = 0.4;
    cases.push(("pulse", p, 0.0));
    let mut p = base();
    p.waveform_one = WaveformOne::Triangle;
    cases.push(("triangle", p, 0.0));
    let mut p = base();
    p.mixer_one = 0.0;
    p.mixer_two = 1.0;
    p.waveform_two = WaveformTwo::Square;
    cases.push(("square2", p, 0.0));
    let mut p = base();
    p.mixer_one = 0.0;
    p.mixer_two = 1.0;
    p.waveform_two = WaveformTwo::Pulse;
    cases.push(("pulse2", p, 0.0));
    let mut p = base();
    p.mixer_two = 0.8;
    p.waveform_two = WaveformTwo::Ring;
    cases.push(("ring", p, 0.0));
    let mut p = base();
    p.waveform_one = WaveformOne::Noise;
    cases.push(("noise", p, 0.0));
    let mut p = base();
    p.high_pass.cutoff = 0.45;
    p.high_pass.peak = 0.5;
    cases.push(("hp res", p, 0.0));
    let mut p = base();
    p.mixer_two = 1.0;
    cases.push(("2 saws", p, 0.0));
    cases.push(("saw drive 12", base(), 12.0));
    cases.push(("saw drive 24", base(), 24.0));
    let mut p = base();
    p.low_pass.cutoff = 0.5;
    p.low_pass.peak = 1.0;
    p.mixer_one = 0.0;
    cases.push(("self-osc", p, 0.0));
    let mut p = base();
    p.volume = 0.3;
    cases.push(("vol .3", p, 0.0));
    let mut p = base();
    p.eg2.sustain = 0.5;
    cases.push(("sus .5", p, 0.0));
    if std::env::var("MODE").as_deref() == Ok("drive") {
        let p = base();
        for rev2 in [false, true] {
            let (target, _, _) = run(&p, 48, rev2, VoiceQuality::Hi, 24.0);
            let (mut a, mut b) = (0.2f64.ln(), 200.0f64.ln());
            for _ in 0..22 {
                let m = 0.5 * (a + b);
                let (mut r1, mut r2) = (cal::REV1, cal::REV2);
                if rev2 {
                    r2.sat_v = [m.exp(), m.exp()];
                } else {
                    r1.in_sat = m.exp();
                }
                let (got, _, _) = run_with(&p, 48, rev2, VoiceQuality::Lo, 24.0, Some((r1, r2)));
                if got > target { b = m } else { a = m }
            }
            let v = (0.5 * (a + b)).exp();
            let (mut r1, mut r2) = (cal::REV1, cal::REV2);
            if rev2 {
                r2.sat_v = [v, v];
            } else {
                r1.in_sat = v;
            }
            for d in [0.0, 6.0, 12.0, 18.0, 24.0] {
                let (h, _, _) = run(&p, 48, rev2, VoiceQuality::Hi, d);
                let (l, _, _) = run_with(&p, 48, rev2, VoiceQuality::Lo, d, Some((r1, r2)));
                let (h2, _, _) = run(&p, 69, rev2, VoiceQuality::Hi, d);
                let (l2, _, _) = run_with(&p, 69, rev2, VoiceQuality::Lo, d, Some((r1, r2)));
                println!(
                    "REV{} clip {v:.4} V drive {d}: n48 {:+.2} dB, n69 {:+.2} dB",
                    if rev2 { 2 } else { 1 },
                    20.0 * (l / h).log10(),
                    20.0 * (l2 / h2).log10()
                );
            }
        }
        return;
    }
    for rev2 in [false, true] {
        for (name, p, drive) in &cases {
            for note in [48u8, 69] {
                let (rh, fh, th) = run(p, note, rev2, VoiceQuality::Hi, *drive);
                let (rl, fl, tl) = run(p, note, rev2, VoiceQuality::Lo, *drive);
                println!(
                    "REV{} {name:<13} n{note}: HI {rh:.4} V {fh:7.1} Hz {th:.2} us | LO {rl:.4} V {fl:7.1} Hz {tl:.2} us | {:+.2} dB",
                    if rev2 { 2 } else { 1 },
                    20.0 * (rl / rh).log10()
                );
            }
        }
    }
}
