//! `VoiceQuality::Lo` against HI on `Calibration::REFERENCE_2026_11_23`: audio sanity, RMS and
//! pitch tracking, self-oscillation, the patchbay and external CV, SYNC / FM / PWM / DRIVE, the
//! REV 2 level match's placement, clickless live switching, zero allocations, the construction
//! caches, and the cost of each quality.
#![allow(clippy::field_reassign_with_default)]

use ms20::calibration::Calibration;
use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
use ms20::hi::voice::{QUALITY_XFADE, REV2_LEVEL_MATCH_GAIN, Voice, VoiceQuality};
use ms20_circuit::{
    Panel,
    panel::{WaveformOne, WaveformTwo},
};
use std::time::Instant;

/// Allocations counted per thread (the tests run on several).
#[allow(unsafe_code)]
mod audit {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    thread_local! {
        static COUNT: Cell<u64> = const { Cell::new(0) };
    }
    #[derive(Debug)]
    pub struct Allocator;
    unsafe impl GlobalAlloc for Allocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
            unsafe { System.realloc(ptr, layout, size) }
        }
    }
    /// This thread's allocations so far.
    pub fn count() -> u64 {
        COUNT.with(|c| c.get())
    }
}
#[global_allocator]
static ALLOCATOR: audit::Allocator = audit::Allocator;

const RATE: f64 = 48_000.0;
const CAL: Calibration = Calibration::REFERENCE_2026_11_23;

/// One sawtooth (VCO 1), resonant-ish LPF, HPF open, EG2 sustain 1 (the REV 2 level-match
/// patch family).
fn saw_panel(cutoff: f64, peak: f64) -> Panel {
    let mut p = Panel::default();
    p.high_pass.cutoff = 0.0;
    p.low_pass.cutoff = cutoff;
    p.low_pass.peak = peak;
    p.eg2.sustain = 1.0;
    p.eg2.release = 0.02;
    p.volume = 0.7;
    p.esp_gain = 0.0;
    p.waveform_one = WaveformOne::Saw;
    p.mixer_one = 1.0;
    p.mixer_two = 0.0;
    p
}

fn rms(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
}

/// Rising zero crossings a second of the mean-removed signal (with hysteresis), interpolated.
fn freq(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    let h = 0.2 * rms(x);
    let (mut armed, mut first, mut last, mut n) = (false, None, 0.0, 0usize);
    for i in 1..x.len() {
        let (a, b) = (x[i - 1] - m, x[i] - m);
        if b < -h {
            armed = true;
        } else if armed && a < 0.0 && b >= 0.0 {
            armed = false;
            let t = (i - 1) as f64 + a / (a - b);
            if first.is_none() {
                first = Some(t);
            } else {
                n += 1;
            }
            last = t;
        }
    }
    n as f64 * RATE / (last - first.unwrap_or(0.0))
}

/// The fundamental by autocorrelation: the first lag (40 Hz to 2 kHz) within 2% of the best.
fn period_hz(x: &[f64]) -> f64 {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    let y: Vec<f64> = x.iter().map(|v| v - m).collect();
    let n = y.len() / 2;
    let acf = |lag: usize| -> f64 {
        let (mut s, mut e0, mut e1) = (0.0, 0.0, 0.0);
        for i in 0..n {
            s += y[i] * y[i + lag];
            e0 += y[i] * y[i];
            e1 += y[i + lag] * y[i + lag];
        }
        s / (e0 * e1).sqrt().max(1e-30)
    };
    let (lo, hi) = ((RATE / 2_000.0) as usize, (RATE / 40.0) as usize);
    let r: Vec<f64> = (lo..=hi).map(acf).collect();
    let best = r.iter().cloned().fold(f64::MIN, f64::max);
    let mut k = r.iter().position(|&v| v >= 0.98 * best).unwrap_or(0);
    // The local maximum there, refined by a parabola.
    while k + 1 < r.len() && r[k + 1] > r[k] {
        k += 1;
    }
    let d = if k > 0 && k + 1 < r.len() {
        let (a, b, c) = (r[k - 1], r[k], r[k + 1]);
        0.5 * (a - c) / (a - 2.0 * b + c)
    } else {
        0.0
    };
    RATE / ((lo + k) as f64 + d)
}

fn voice(panel: &Panel, rev2: bool, q: VoiceQuality) -> Voice {
    let mut v = Voice::new(panel, &CAL, RATE).expect("voice");
    v.enable_rev2().expect("rev 2");
    v.set_switches(false, false, rev2);
    v.set_quality(q);
    v
}

/// Steady output of `note` (0.25 s settle, 0.25 s kept).
fn steady(v: &mut Voice, note: u8) -> Vec<f64> {
    v.note_on(note);
    let mut buf = vec![0.0; 12_000];
    v.process_block(&mut buf).expect("settle");
    v.process_block(&mut buf).expect("steady");
    buf
}

fn db(a: f64, b: f64) -> f64 {
    20.0 * (a / b).log10()
}

#[test]
fn lo_rev1_and_rev2_sound_and_track_hi_level_and_pitch() {
    let mut worst = 0.0f64;
    for rev2 in [false, true] {
        for (cutoff, peak) in [(0.7, 0.2), (0.78, 0.3), (0.85, 0.45), (0.6, 0.6)] {
            for note in [48u8, 60, 69] {
                let p = saw_panel(cutoff, peak);
                let hi = steady(&mut voice(&p, rev2, VoiceQuality::Hi), note);
                let mut lo_v = voice(&p, rev2, VoiceQuality::Lo);
                assert_eq!(lo_v.quality(), VoiceQuality::Lo);
                let lo = steady(&mut lo_v, note);
                assert!(lo.iter().all(|x| x.is_finite()), "LO non-finite");
                let (rh, rl) = (rms(&hi), rms(&lo));
                assert!(rl > 0.02, "LO silent: {rl} V");
                let (fh, fl) = (period_hz(&hi), period_hz(&lo));
                let d = db(rl, rh);
                println!(
                    "REV {} cutoff {cutoff} peak {peak} note {note}: HI {rh:.4} V {fh:.2} Hz, LO {rl:.4} V {fl:.2} Hz, {d:+.2} dB",
                    if rev2 { 2 } else { 1 }
                );
                assert!(d.abs() <= 1.5, "LO level off HI by {d:+.2} dB");
                assert!(
                    (fl / fh - 1.0).abs() < 0.003,
                    "LO pitch {fl} Hz, HI {fh} Hz"
                );
                assert_eq!(lo_v.counters().total_caps(), 0);
                worst = worst.max(d.abs());
            }
        }
    }
    println!("worst LO/HI level difference {worst:.2} dB");
}

#[test]
fn lo_waveforms_noise_ring_and_hpf_track_hi() {
    let mut cases: Vec<(&str, Panel)> = Vec::new();
    let mut p = saw_panel(0.78, 0.3);
    p.waveform_one = WaveformOne::Pulse;
    p.pulse_width = 0.4;
    cases.push(("pulse", p));
    let mut p = saw_panel(0.78, 0.3);
    p.waveform_one = WaveformOne::Triangle;
    cases.push(("triangle", p));
    let mut p = saw_panel(0.78, 0.3);
    (p.mixer_one, p.mixer_two, p.waveform_two) = (0.0, 1.0, WaveformTwo::Square);
    cases.push(("square", p));
    let mut p = saw_panel(0.78, 0.3);
    (p.mixer_one, p.mixer_two, p.waveform_two) = (0.0, 1.0, WaveformTwo::Pulse);
    cases.push(("narrow pulse", p));
    let mut p = saw_panel(0.78, 0.3);
    (p.mixer_two, p.waveform_two) = (0.8, WaveformTwo::Ring);
    cases.push(("ring", p));
    let mut p = saw_panel(0.78, 0.3);
    p.waveform_one = WaveformOne::Noise;
    cases.push(("noise", p));
    let mut p = saw_panel(0.78, 0.3);
    (p.high_pass.cutoff, p.high_pass.peak) = (0.45, 0.5);
    cases.push(("resonant HPF", p));
    let mut p = saw_panel(0.78, 0.3);
    p.volume = 0.3;
    cases.push(("volume 0.3", p));
    let mut p = saw_panel(0.78, 0.3);
    p.eg2.sustain = 0.5;
    cases.push(("sustain 0.5", p));
    for rev2 in [false, true] {
        for (name, p) in &cases {
            for note in [48u8, 69] {
                let rh = rms(&steady(&mut voice(p, rev2, VoiceQuality::Hi), note));
                let lo = steady(&mut voice(p, rev2, VoiceQuality::Lo), note);
                assert!(lo.iter().all(|x| x.is_finite()));
                let rl = rms(&lo);
                let d = db(rl, rh);
                println!(
                    "REV {} {name} note {note}: HI {rh:.4} V, LO {rl:.4} V, {d:+.2} dB",
                    if rev2 { 2 } else { 1 }
                );
                assert!(d.abs() <= 1.5, "{name}: LO level off HI by {d:+.2} dB");
            }
        }
    }
}

#[test]
fn lo_self_oscillates_at_high_peak_like_hi() {
    for rev2 in [false, true] {
        let mut p = saw_panel(0.5, 1.0);
        p.mixer_one = 0.0;
        let hi = steady(&mut voice(&p, rev2, VoiceQuality::Hi), 60);
        let lo = steady(&mut voice(&p, rev2, VoiceQuality::Lo), 60);
        let (rh, rl, fh, fl) = (rms(&hi), rms(&lo), freq(&hi), freq(&lo));
        println!(
            "REV {} PEAK 1 self-oscillation: HI {rh:.4} V {fh:.1} Hz, LO {rl:.4} V {fl:.1} Hz",
            if rev2 { 2 } else { 1 }
        );
        assert!(rl > 0.05, "LO did not self-oscillate: {rl} V");
        assert!(
            db(rl, rh).abs() <= 1.5,
            "self-oscillation level {:+.2} dB",
            db(rl, rh)
        );
        assert!(
            (fl / fh - 1.0).abs() < 0.03,
            "self-oscillation at {fl} Hz, HI {fh} Hz"
        );
        // Below the threshold the ring dies away.
        p.low_pass.peak = 0.55;
        let quiet = steady(&mut voice(&p, rev2, VoiceQuality::Lo), 60);
        assert!(rms(&quiet) < 1e-3, "PEAK 0.55 rings on: {}", rms(&quiet));
    }
}

#[test]
fn lo_rev2_level_match_is_the_same_post_vca_scalar() {
    let p = saw_panel(0.78, 0.3);
    let mut a = voice(&p, true, VoiceQuality::Lo);
    let mut b = voice(&p, true, VoiceQuality::Lo);
    b.set_rev2_level_match(true);
    a.note_on(60);
    b.note_on(60);
    let (mut ya, mut yb) = (vec![0.0; 9_600], vec![0.0; 9_600]);
    a.process_block(&mut ya).expect("a");
    b.process_block(&mut yb).expect("b");
    // Once the ~5 ms trim has settled, the matched output is the raw one times the gain, exactly
    // (nothing upstream of the VCA sees it).
    for (k, (&ra, &rb)) in ya.iter().zip(&yb).enumerate().skip(4_800) {
        let want = ra * REV2_LEVEL_MATCH_GAIN;
        assert!(
            (rb - want).abs() <= 1e-12 * (1.0 + want.abs()),
            "sample {k}: {rb} vs {want}"
        );
    }
    // And, as on HI, it brings LO's REV 2 onto LO's REV 1.
    let mut r1 = voice(&p, false, VoiceQuality::Lo);
    let mut r2 = voice(&p, true, VoiceQuality::Lo);
    r2.set_rev2_level_match(true);
    let d = db(rms(&steady(&mut r2, 60)), rms(&steady(&mut r1, 60)));
    println!("LO REV 2 matched vs LO REV 1: {d:+.2} dB");
    assert!(
        d.abs() <= 1.5,
        "LO REV 2 matched level {d:+.2} dB off REV 1"
    );
}

#[test]
fn lo_patchbay_external_cv_sync_fm_pwm_and_drive() {
    // The LPF's EG depth up: its CUTOFF FREQ jack is the EG input that depth scales.
    let mut p = saw_panel(0.6, 0.3);
    p.low_pass.eg_depth = 0.6;
    let base = rms(&steady(&mut voice(&p, false, VoiceQuality::Lo), 60));

    // External CV on the LPF CUTOFF FREQ jack moves the filter as on HI; dropping the mask
    // restores the normal (EG2).
    let mut volts = [0.0; InJack::COUNT];
    volts[InJack::LpCv as usize] = -2.0;
    let mut hi = voice(&p, false, VoiceQuality::Hi);
    hi.set_external_inputs(1 << (InJack::LpCv as u8), volts);
    let moved_hi = rms(&steady(&mut hi, 60));
    let mut v = voice(&p, false, VoiceQuality::Lo);
    v.set_external_inputs(1 << (InJack::LpCv as u8), volts);
    let moved = rms(&steady(&mut v, 60));
    println!("LP CV -2 V: HI {moved_hi:.4} V, LO {moved:.4} V, unpatched LO {base:.4} V");
    assert!(
        db(moved, base).abs() > 1.0,
        "LP CV did nothing: {moved} vs {base}"
    );
    assert!(
        db(moved, moved_hi).abs() <= 1.5,
        "LP CV: LO {:+.2} dB off HI",
        db(moved, moved_hi)
    );
    v.set_external_inputs(0, [0.0; InJack::COUNT]);
    let mut buf = vec![0.0; 12_000];
    v.process_block(&mut buf).expect("restore");
    assert!((db(rms(&buf), base)).abs() < 0.5, "normal not restored");

    // V/Oct IN: +1 V is an octave.
    let mut v = voice(&saw_panel(0.85, 0.0), false, VoiceQuality::Lo);
    let mut volts = [0.0; InJack::COUNT];
    volts[InJack::VOctIn as usize] = 0.0;
    v.set_external_inputs(1 << (InJack::VOctIn as u8), volts);
    let f0 = freq(&steady(&mut v, 60));
    volts[InJack::VOctIn as usize] = 1.0;
    v.set_external_inputs(1 << (InJack::VOctIn as u8), volts);
    let f1 = freq(&steady(&mut v, 60));
    assert!((f1 / f0 - 2.0).abs() < 0.01, "V/Oct: {f0} -> {f1} Hz");

    // A cable: MG triangle into the LPF CUTOFF FREQ jack moves LO as it moves HI.
    let mut patch = PatchMatrix::new();
    patch.connect(OutJack::MgTri, InJack::LpCv);
    let mut pm = p;
    pm.mg_rate = 0.7;
    let mut lo = voice(&pm, false, VoiceQuality::Lo);
    let mut hi = voice(&pm, false, VoiceQuality::Hi);
    lo.set_patch(patch);
    hi.set_patch(patch);
    let (yl, yh) = (steady(&mut lo, 60), steady(&mut hi, 60));
    assert!(yl.iter().all(|x| x.is_finite()));
    assert!(
        db(rms(&yl), rms(&yh)).abs() <= 1.5,
        "patched LO {:+.2} dB",
        db(rms(&yl), rms(&yh))
    );
    assert!(lo.jacks().get(OutJack::SigOut).is_finite());

    // SYNC: VCO 2 alone, synced, repeats at VCO 1's period (as HI).
    let mut ps = saw_panel(0.85, 0.0);
    (ps.mixer_one, ps.mixer_two, ps.interval) = (0.0, 1.0, 0.8);
    let f1 = period_hz(&steady(
        &mut voice(&saw_panel(0.85, 0.0), false, VoiceQuality::Lo),
        48,
    ));
    for q in [VoiceQuality::Hi, VoiceQuality::Lo] {
        let mut free = voice(&ps, false, q);
        let mut synced = voice(&ps, false, q);
        synced.set_switches(true, false, false);
        let ff = period_hz(&steady(&mut free, 48));
        let fs = period_hz(&steady(&mut synced, 48));
        println!("{q:?}: VCO 1 {f1:.2} Hz, VCO 2 free {ff:.2} Hz, synced {fs:.2} Hz");
        assert!(
            (fs / f1 - 1.0).abs() < 0.01,
            "{q:?} synced VCO 2 at {fs} Hz, VCO 1 {f1} Hz"
        );
        assert!(
            (ff / f1 - 1.0).abs() > 0.05,
            "{q:?}: interval did not move VCO 2"
        );
    }

    // FM: VCO 1 sweeps VCO 2; the sound changes and stays bounded.
    let mut v = voice(&ps, false, VoiceQuality::Lo);
    let plain = steady(&mut v, 48);
    let mut v = voice(&ps, false, VoiceQuality::Lo);
    v.set_switches(false, true, false);
    let fm = steady(&mut v, 48);
    assert!(fm.iter().all(|x| x.is_finite() && x.abs() < 10.0));
    let diff = plain
        .iter()
        .zip(&fm)
        .filter(|(a, b)| (*a - *b).abs() > 1e-3)
        .count();
    assert!(diff > 6_000, "FM changed {diff} samples");

    // PWM IN moves VCO 1's pulse width.
    let mut pp = saw_panel(0.85, 0.0);
    pp.waveform_one = WaveformOne::Pulse;
    let r_square = rms(&steady(&mut voice(&pp, false, VoiceQuality::Lo), 60));
    let mut v = voice(&pp, false, VoiceQuality::Lo);
    let mut volts = [0.0; InJack::COUNT];
    volts[InJack::PwmIn as usize] = 8.0;
    v.set_external_inputs(1 << (InJack::PwmIn as u8), volts);
    let r_narrow = rms(&steady(&mut v, 60));
    assert!(
        r_narrow < 0.8 * r_square,
        "PWM IN: {r_narrow} vs {r_square}"
    );

    // DRIVE: louder and saturating, as HI.
    for rev2 in [false, true] {
        for d in [12.0, 24.0] {
            let mut lo = voice(&p, rev2, VoiceQuality::Lo);
            let mut hi = voice(&p, rev2, VoiceQuality::Hi);
            lo.set_drive_db(d);
            hi.set_drive_db(d);
            let (rl, rh) = (rms(&steady(&mut lo, 60)), rms(&steady(&mut hi, 60)));
            println!(
                "REV {} DRIVE {d} dB: HI {rh:.4} V, LO {rl:.4} V ({:+.2} dB)",
                if rev2 { 2 } else { 1 },
                db(rl, rh)
            );
            assert!(rl > base * 1.5, "DRIVE did not raise LO");
            assert!(
                db(rl, rh).abs() <= 1.5,
                "DRIVE {d}: LO {:+.2} dB",
                db(rl, rh)
            );
        }
    }
}

/// Largest sample-to-sample move.
fn max_jump(x: &[f64]) -> f64 {
    x.windows(2).fold(0.0, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn lo_to_hi_first_sample_matches_held_lo() {
    let p = saw_panel(0.85, 0.3);
    let mut held = voice(&p, false, VoiceQuality::Lo);
    // E4 has a noninteger sample period at 48 kHz. Let the note settle in LO before switching.
    let sustained = steady(&mut held, 64);
    assert!(sustained.iter().all(|sample| sample.is_finite()));
    assert!(rms(&sustained) > 0.02, "LO silent");
    assert!(!held.quality_switching());

    let mut switched = held.clone();
    switched.set_quality(VoiceQuality::Hi);
    assert!(switched.quality_switching());
    let expected = held.step().expect("held LO");
    let actual = switched.step().expect("first LO-to-HI sample");
    assert!(expected.is_finite() && actual.is_finite());
    assert_eq!(actual, expected);
}

#[test]
fn lo_hi_live_switching_is_clickless() {
    for rev2 in [false, true] {
        // A smooth source (triangle) through a dark LPF, where any click would stand out.
        let mut p = saw_panel(0.55, 0.3);
        p.waveform_one = WaveformOne::Triangle;
        let mut steady_jump = 0.0f64;
        for q in [VoiceQuality::Hi, VoiceQuality::Lo] {
            let y = steady(&mut voice(&p, rev2, q), 60);
            steady_jump = steady_jump.max(max_jump(&y));
        }
        let mut v = voice(&p, rev2, VoiceQuality::Hi);
        v.set_rev2_level_match(true);
        let mut buf = steady(&mut v, 60);
        let mut worst = 0.0f64;
        let mut last = *buf.last().expect("buf");
        for (k, q) in [
            VoiceQuality::Lo,
            VoiceQuality::Hi,
            VoiceQuality::Lo,
            VoiceQuality::Lo,
        ]
        .into_iter()
        .enumerate()
        {
            v.set_quality(q);
            assert!(v.quality_switching());
            // Reverse once, half way through.
            let n = if k == 2 {
                QUALITY_XFADE / 2
            } else {
                2 * QUALITY_XFADE
            };
            buf.resize(n, 0.0);
            v.process_block(&mut buf).expect("switch");
            worst = worst.max((buf[0] - last).abs()).max(max_jump(&buf));
            last = *buf.last().expect("buf");
            if k == 2 {
                v.set_quality(VoiceQuality::Hi);
                buf.resize(2 * QUALITY_XFADE, 0.0);
                v.process_block(&mut buf).expect("reverse");
                worst = worst.max((buf[0] - last).abs()).max(max_jump(&buf));
                last = *buf.last().expect("buf");
            }
            assert!(buf.iter().all(|x| x.is_finite()));
        }
        assert!(!v.quality_switching());
        // The level-match trim scales REV 2's steady jump too.
        let scale = if rev2 { REV2_LEVEL_MATCH_GAIN } else { 1.0 };
        println!(
            "REV {}: steady largest step {:.5} V, largest step while switching {worst:.5} V",
            if rev2 { 2 } else { 1 },
            steady_jump * scale
        );
        assert!(
            worst <= 1.5 * steady_jump * scale + 1e-4,
            "click: {worst} V vs steady {}",
            steady_jump * scale
        );
        assert_eq!(v.counters().total_caps(), 0);
    }
}

#[test]
fn lo_audio_thread_calls_allocate_nothing() {
    let mut p = saw_panel(0.7, 0.4);
    p.waveform_two = WaveformTwo::Ring;
    p.mixer_two = 0.5;
    p.esp_gain = 0.4;
    let mut v = voice(&p, false, VoiceQuality::Hi);
    v.set_rev2_level_match(true);
    let mut patch = PatchMatrix::new();
    patch.connect(OutJack::MgTri, InJack::PwmIn);
    let mut buf = vec![0.0; 512];
    v.note_on(57);
    v.process_block(&mut buf).expect("warm");
    let before = audit::count();
    for i in 0..40 {
        let q = if i % 2 == 0 {
            VoiceQuality::Lo
        } else {
            VoiceQuality::Hi
        };
        v.set_quality(q);
        let mut pi = p;
        pi.low_pass.cutoff = 0.5 + 0.01 * i as f64;
        pi.pulse_width = 0.02 * i as f64;
        v.set_panel_realtime(&pi).expect("panel");
        v.set_switches(i % 3 == 0, i % 5 == 0, i % 4 < 2);
        v.set_drive_db(i as f64 * 0.5);
        let mut volts = [0.0; InJack::COUNT];
        volts[InJack::HpCv as usize] = 0.1 * i as f64;
        v.set_external_inputs(
            if i % 2 == 0 {
                1 << (InJack::HpCv as u8)
            } else {
                0
            },
            volts,
        );
        v.set_patch(if i % 3 == 0 {
            patch
        } else {
            PatchMatrix::new()
        });
        v.process_block(&mut buf).expect("block");
        for _ in 0..64 {
            v.step_with_ext(0.1).expect("ext");
        }
        v.step().expect("step");
        v.set_voice_cutoff_offset(0.001 * i as f64).expect("offset");
        if i == 20 {
            v.note_off();
            v.note_on(64);
        }
    }
    let allocs = audit::count() - before;
    assert_eq!(allocs, 0, "{allocs} allocations on the audio-thread calls");
    assert!(buf.iter().all(|x| x.is_finite()));
}

#[test]
fn cloned_envelopes_swap_hold_independently_without_allocating() {
    use ms20::hi::eg2_events::Envelope;

    let mut p = Panel::default();
    p.eg2.hold = 0.0;
    let mut original = Envelope::new(&p, &CAL.trims, CAL.build, RATE).expect("envelope");
    p.eg2.hold = 0.75;
    let prepared = Envelope::prepare_hold(&p, &CAL.trims, CAL.build).expect("long hold");
    let before = audit::count();
    let mut other = original.clone();
    let old = other.swap_hold(prepared.clone()).expect("replace hold");
    assert_eq!(audit::count(), before);

    let dt = 1.0 / RATE;
    for envelope in [&mut original, &mut other] {
        envelope.advance(5.0, 0.0, dt).expect("key down");
        for _ in 0..480 {
            envelope.advance(0.0, 0.0, dt).expect("sustain");
        }
    }
    let voltage = original.memory_now().expect("original C42").0;
    assert!((voltage - other.memory_now().expect("other C42").0).abs() > 0.01);
    let before = audit::count();
    let returned = other.swap_hold(old).expect("restore hold");
    assert_eq!(audit::count(), before);
    drop(returned);
}

#[test]
fn cached_construction_is_identical_fast_and_unaliased() {
    // A panel no other test builds, so the first build here is fresh.
    let mut p = saw_panel(0.613, 0.271);
    p.eg2.hold = 0.137;
    let t = Instant::now();
    let mut a = Voice::new(&p, &CAL, RATE).expect("a");
    a.enable_rev2().expect("a rev 2");
    let fresh = t.elapsed();
    let t = Instant::now();
    let mut b = Voice::new(&p, &CAL, RATE).expect("b");
    b.enable_rev2().expect("b rev 2");
    let cached = t.elapsed();
    println!(
        "Voice::new + enable_rev2: fresh {:.1} ms, cached {:.3} ms",
        fresh.as_secs_f64() * 1e3,
        cached.as_secs_f64() * 1e3
    );
    // Wall-clock limits hold on the owner's and lab machines; shared CI runners set
    // IF20_NO_TIMING_LIMITS=1, which keeps the measurement (printed above) and skips the limit.
    let timed = std::env::var_os("IF20_NO_TIMING_LIMITS").is_none();
    assert!(
        !timed || cached.as_secs_f64() < 10e-3,
        "cached build took {cached:?}"
    );
    for v in [&mut a, &mut b] {
        v.set_switches(false, false, true);
        v.note_on(60);
    }
    for k in 0..4_800 {
        let (ya, yb) = (a.step().expect("a"), b.step().expect("b"));
        assert_eq!(
            ya.to_bits(),
            yb.to_bits(),
            "cached voice differs at sample {k}"
        );
    }

    // The poly template (REV 2 built alongside REV 1) is the same voice as `new` + `enable_rev2`.
    let d = Panel::default();
    let mut t = Voice::new_poly(&d, &CAL, RATE).expect("template");
    let mut e = Voice::new(&d, &CAL, RATE).expect("exact");
    e.enable_rev2().expect("exact rev 2");
    for v in [&mut t, &mut e] {
        v.set_switches(false, false, true);
        v.note_on(64);
    }
    for k in 0..2_400 {
        let (yt, ye) = (t.step().expect("t"), e.step().expect("e"));
        assert_eq!(yt.to_bits(), ye.to_bits(), "template differs at sample {k}");
    }

    // The poly template: 20 voices in well under 10 ms once warm (template and this HOLD's
    // tables prepared), none aliasing another.
    ms20::hi::voice::warm_voice_template(&CAL, RATE).expect("warm");
    let t = Instant::now();
    drop(Voice::new_poly(&p, &CAL, RATE).expect("first poly"));
    println!(
        "new_poly, HOLD not seen before: {:.1} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    let t = Instant::now();
    let base = Voice::new_poly(&p, &CAL, RATE).expect("poly");
    let mut pool: Vec<Voice> = (0..19u64)
        .map(|i| {
            let mut c = base.clone();
            c.reseed_noise(0x517C_C1B7_2722_0A95_u64.wrapping_mul(i + 2));
            c
        })
        .collect();
    pool.push(base);
    let warm = t.elapsed();
    println!(
        "new_poly + 19 clones (warm): {:.3} ms",
        warm.as_secs_f64() * 1e3
    );
    assert!(
        !timed || warm.as_secs_f64() < 10e-3,
        "20 voices took {warm:?}"
    );
    assert_eq!(pool[19].panel().low_pass.cutoff, p.low_pass.cutoff);
    assert_eq!(pool[19].panel().eg2.hold, p.eg2.hold);
    // Noise voices reseeded apart: different sequences; an untouched pair stays identical.
    let mut pn = p;
    pn.waveform_one = WaveformOne::Noise;
    for v in pool.iter_mut() {
        v.set_panel_realtime(&pn).expect("noise panel");
        v.set_quality(VoiceQuality::Lo);
        v.note_on(60);
    }
    let mut twin = pool[3].clone();
    let mut differ = 0;
    for _ in 0..4_800 {
        let y0 = pool[0].step().expect("0");
        let y1 = pool[1].step().expect("1");
        let y3 = pool[3].step().expect("3");
        let yt = twin.step().expect("twin");
        assert_eq!(y3.to_bits(), yt.to_bits(), "a clone aliases another");
        if (y0 - y1).abs() > 1e-6 {
            differ += 1;
        }
    }
    assert!(differ > 4_000, "reseeded voices share noise: {differ}");
}

/// Wall-clock cost of each quality at 48 kHz, with a note playing on a modulated resonant
/// patch (best of three 1 s runs), and the construction times; printed for the record.
#[test]
fn benchmark_qualities_and_construction() {
    let mut p = saw_panel(0.7, 0.7);
    p.low_pass.eg_depth = 0.6;
    p.low_pass.modulation_depth = 0.4;
    p.pitch_mg_depth = 0.3;
    p.mg_rate = 0.6;
    p.eg2.sustain = 0.6;
    p.eg2.decay = 0.3;
    p.esp_gain = 0.5;
    let mut cost = [[0.0f64; 2]; 2];
    for (qi, q) in [VoiceQuality::Hi, VoiceQuality::Lo].into_iter().enumerate() {
        for (ri, rev2) in [false, true].into_iter().enumerate() {
            let mut v = voice(&p, rev2, q);
            v.set_rev2_level_match(true);
            v.note_on(60);
            let mut buf = vec![0.0; 256];
            let mut best = f64::INFINITY;
            for _ in 0..3 {
                let t = Instant::now();
                for _ in 0..(48_000 / 256) {
                    v.process_block(&mut buf).expect("block");
                }
                best = best.min(t.elapsed().as_secs_f64() * 1e6 / (48_000 / 256 * 256) as f64);
            }
            cost[qi][ri] = best;
            println!("{q:?} REV {}: {best:.3} us/sample", ri + 1);
        }
    }
    println!(
        "LO speed-up: REV 1 {:.1}x, REV 2 {:.1}x",
        cost[0][0] / cost[1][0],
        cost[0][1] / cost[1][1]
    );
    if !cfg!(debug_assertions) {
        assert!(
            cost[1][0] <= 1.2 && cost[1][1] <= 1.2,
            "LO over budget: {cost:?}"
        );
        assert!(
            cost[0][0] / cost[1][0] > 3.0 && cost[0][1] / cost[1][1] > 3.0,
            "LO not 3x faster: {cost:?}"
        );
    }

    // Construction: the plug-in's 20-voice pool.
    let mut pc = Panel::default();
    pc.low_pass.cutoff = 0.4321;
    for round in ["cold", "warm"] {
        let t = Instant::now();
        let mut v = Voice::new(&pc, &CAL, RATE).expect("new");
        v.enable_rev2().expect("rev 2");
        let pool: Vec<Voice> = (0..19).map(|_| v.clone()).collect();
        println!(
            "Voice::new + enable_rev2 + 19 clones ({round}): {:.2} ms",
            t.elapsed().as_secs_f64() * 1e3
        );
        drop(pool);
    }
    for round in ["first", "again"] {
        let t = Instant::now();
        let v = Voice::new_poly(&pc, &CAL, 44_100.0).expect("poly");
        let pool: Vec<Voice> = (0..19).map(|_| v.clone()).collect();
        println!(
            "Voice::new_poly + 19 clones at 44.1 kHz ({round}): {:.2} ms",
            t.elapsed().as_secs_f64() * 1e3
        );
        drop(pool);
    }
}
