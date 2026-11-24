//! The REV 1 filters and VCA at HI (`ms20::hi::rev1`) against ngspice 47 on the lab's own bench
//! (`docs/realtime/fidelity.md`, "HI: the REV 1 filters from their own equations"). Each figure
//! is held by a ceiling a little above it, so a regression fails; every solve must converge.
//! The four-times model (the higher quality) and HI at twice the rate each have their own.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::rev1::{Controls, Quality, Rev1, models_vca};
use ms20_circuit::Panel;

const NATIVE: f64 = 192_000.0;

/// HI's rate on a 48 kHz host.
const HI: f64 = 48_000.0 * Quality::Hi.factor() as f64;

/// The native rate, overridable for studies (`MS20_HI_NATIVE`).
fn native() -> f64 {
    std::env::var("MS20_HI_NATIVE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(NATIVE)
}

fn panel(hp: (f64, f64), lp: (f64, f64), volume: f64) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = hp;
    (p.low_pass.cutoff, p.low_pass.peak) = lp;
    p.volume = volume;
    p
}

/// The outputs compared on `cal`: the drive, LP OUT and SIGNAL OUT (every REV 1 build's VCA has
/// an HI model, `models_vca`).
fn channels(cal: &Calibration) -> usize {
    if models_vca(cal) { 3 } else { 2 }
}

/// The model on `cal` driven by the period times `scale` at `rate` to `stop`, rows of
/// `[t, mixed, lp_out, signal_output]` from `stop - 0.2 s` (SIGNAL OUT 0, not compared, where
/// the build's VCA has no HI model).
fn model_drive(
    cal: Calibration,
    panel: &Panel,
    scale: f64,
    stop: f64,
    rate: f64,
) -> (Vec<[f64; 4]>, ms20::hi::rev1::Counters) {
    let k = knots();
    let mut m = Rev1::on(
        cal,
        rate,
        None,
        panel,
        Controls::default(),
        true,
        scale * drive(&k, 0.0),
        options(),
    )
    .expect("model");
    let vca = models_vca(&cal);
    let mut rows = Vec::new();
    for n in 1..=(stop * rate).round() as usize {
        let t = n as f64 / rate;
        let x = scale * drive(&k, t);
        let y = m.step(x);
        let y2 = if vca { y[2] } else { 0.0 };
        assert!(
            [y[0], y[1], y2].iter().all(|v| v.is_finite()),
            "non-finite output at {t}"
        );
        if t >= stop - 0.2 - 2e-4 {
            rows.push([t, x, y[1], y2]);
        }
    }
    (rows, m.total())
}

struct Case {
    name: &'static str,
    hp: (f64, f64),
    lp: (f64, f64),
    volume: f64,
    scale: f64,
    /// Ceilings, dB, on harmonics 1 to 20 of [the drive, LP OUT, SIGNAL OUT]: through the
    /// harness's 400 kHz resampling (`compare_drive.py`'s, whose own floor is the drive's
    /// figure), then on the model's own samples. `None`: the filter oscillates by itself
    /// beside the drive, so the output is not periodic in it, and only the first harmonic is
    /// held (its ceiling the last of the three).
    ceilings: Option<([f64; 3], [f64; 3])>,
    first: [f64; 2],
}

const CASES: [Case; 5] = [
    Case {
        name: "default panel, drive 1",
        hp: (0.5, 0.0),
        lp: (0.5, 0.0),
        volume: 0.5,
        scale: 1.0,
        ceilings: Some(([0.024, 0.065, 0.072], [5e-5, 0.045, 0.052])),
        first: [0.02, 0.02],
    },
    Case {
        name: "HP 0, LP 7 PEAK 7, drive 1",
        hp: (0.0, 0.0),
        lp: (0.7, 0.7),
        volume: 1.0,
        scale: 1.0,
        ceilings: Some(([0.024, 0.056, 0.066], [5e-5, 0.035, 0.046])),
        first: [0.02, 0.02],
    },
    Case {
        name: "HP 3 PEAK 7, LP 6 PEAK 7, drive 2",
        hp: (0.3, 0.7),
        lp: (0.6, 0.7),
        volume: 1.0,
        scale: 2.0,
        ceilings: Some(([0.024, 0.034, 0.040], [5e-5, 0.012, 0.018])),
        first: [0.02, 0.02],
    },
    Case {
        name: "HP 0, LP 5 PEAK 10, drive 2",
        hp: (0.0, 0.0),
        lp: (0.5, 1.0),
        volume: 1.0,
        scale: 2.0,
        ceilings: None,
        first: [0.012, 0.013],
    },
    Case {
        name: "both CUTOFF and PEAK 10, drive 2",
        hp: (1.0, 1.0),
        lp: (1.0, 1.0),
        volume: 1.0,
        scale: 2.0,
        // Its oscillation (33 kHz in ngspice) is above the band and the prewarping; only its
        // solves are held here.
        ceilings: None,
        first: [f64::INFINITY, f64::INFINITY],
    },
];

/// HI's: the same cases at twice the rate. Its harness figure for the drive is the
/// resampling's from 96 kHz.
const HI_CASES: [Case; 5] = [
    Case {
        ceilings: Some(([0.09, 0.26, 0.29], [1.5e-4, 0.17, 0.2])),
        ..CASES[0]
    },
    Case {
        ceilings: Some(([0.09, 0.24, 0.28], [1.5e-4, 0.15, 0.195])),
        ..CASES[1]
    },
    Case {
        ceilings: Some(([0.09, 0.17, 0.195], [1.5e-4, 0.085, 0.11])),
        ..CASES[2]
    },
    Case {
        first: [0.003, 0.005],
        ..CASES[3]
    },
    Case { ..CASES[4] },
];

#[test]
fn harmonics_at_the_takes_drive_match_ngspice() {
    harmonics_match(OLD, native(), &CASES);
}

#[test]
fn hi_harmonics_at_the_takes_drive_match_ngspice() {
    harmonics_match(OLD, HI, &HI_CASES);
}

/// The same cases and ceilings on the 2026-11-23 calibration: the same electrical panels, LP OUT
/// and SIGNAL OUT through the low-pass joined to the KLM-307's VCA.
#[test]
fn ref23_harmonics_at_the_takes_drive_match_ngspice() {
    harmonics_match(NEW, native(), &CASES);
}

/// HI's on 2026-11-23. LP 5 PEAK 10's first harmonic is 0.0161 dB from ngspice's at LP OUT and
/// 0.0173 dB at SIGNAL OUT (2026-11-06's ceilings 0.003 and 0.005; four times keeps its 0.012), a
/// recorded shortfall of twice the rate, not of the VCA: with the VCA's control at 0 V, Q3 cut
/// off, the same case is 0.0263 dB at HI and 0.0005 dB at four times, and on 2026-11-06 the figure
/// moves from 0.0022 to 0.0068 dB with the control (docs/work/reference-2026-11-23-vca-report.md).
#[test]
fn ref23_hi_harmonics_at_the_takes_drive_match_ngspice() {
    let mut cases = HI_CASES;
    cases[3].first = [0.018, 0.019];
    harmonics_match(NEW, HI, &cases);
}

fn harmonics_match(cal: Calibration, rate: f64, cases: &[Case]) {
    let Some(ng) = ngspice() else { return };
    let k = knots();
    let stop = 0.45;
    let mut failures = Vec::new();
    std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|c| {
                let (ng, k) = (&ng, &k);
                s.spawn(move || {
                    let p = panel(c.hp, c.lp, c.volume);
                    let deck = deck(
                        cal,
                        &p,
                        &pwl(k, c.scale),
                        "",
                        &["v(mixed)", "v(lp_out)", "v(signal_output)"],
                    );
                    let reference = run(
                        ng,
                        &deck,
                        "tran 1u 0.45 0.25 1u",
                        ["time", "v(mixed)", "v(lp_out)", "v(signal_output)"],
                    );
                    let (rows, n) = model_drive(cal, &p, c.scale, stop, rate);
                    (reference, rows, n)
                })
            })
            .collect();
        for (c, h) in cases.iter().zip(handles) {
            let (reference, rows, n) = h.join().expect("case");
            assert_eq!(n.capped, 0, "{}: capped solves {n:?}", c.name);
            let a = resample(&rows, stop - 0.2).expect("model window");
            let b = resample(&reference, stop - 0.2).expect("ngspice window");
            let mut line = format!(
                "{} {rate} Hz, {}: iterations {:.3} a solve, most {};",
                cal_name(&cal),
                c.name,
                n.iterations as f64 / n.steps as f64,
                n.most
            );
            // The model's own samples over the same 0.2 s, without resampling.
            let own: Vec<&[f64; 4]> = rows
                .iter()
                .filter(|r| r[0] > stop - 0.2 + 0.5 / rate && r[0] <= stop + 0.5 / rate)
                .collect();
            let names = ["mixed", "lp_out", "signal_output"];
            for (i, name) in names.iter().enumerate().take(channels(&cal)) {
                let ha = harmonics(&a[i], f0(&k)).expect("model harmonics");
                let hb = harmonics(&b[i], f0(&k)).expect("ngspice harmonics");
                let x: Vec<f64> = own.iter().map(|r| r[i + 1]).collect();
                let hn = harmonics_at(&x, rate, f0(&k)).expect("native harmonics");
                let (w, wn) = (worst_db(&ha, &hb), worst_db(&hn, &hb));
                let first = (20.0 * (hn[0] / hb[0]).log10()).abs();
                line.push_str(&format!(
                    " {name} {w:.6} dB, own samples {wn:.6} dB, first {first:.6} dB;"
                ));
                if std::env::var_os("MS20_HI_DETAIL").is_some() {
                    let d: Vec<String> = hn
                        .iter()
                        .zip(&hb)
                        .map(|(a, b)| format!("{:+.4}", 20.0 * (a / b).log10()))
                        .collect();
                    line.push_str(&format!("\n    {name}: {}", d.join(" ")));
                }
                match c.ceilings {
                    Some((harness, native)) => {
                        if w > harness[i] || wn > native[i] {
                            failures.push(format!(
                                "{} {name}: {w} dB (ceiling {}), own samples {wn} dB (ceiling {})",
                                c.name, harness[i], native[i]
                            ));
                        }
                    }
                    None if i > 0 && first > c.first[i - 1] => {
                        failures.push(format!("{} {name}: first harmonic {first} dB", c.name));
                    }
                    None => {}
                }
            }
            eprintln!("{line}");
        }
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The KLM-307's VCA on 2026-11-23 under the takes' drive at EG2 levels from 0 to 5 V (the low-pass
/// open, LP OUT solved with the VCA): SIGNAL OUT's harmonics 1 to 20 against ngspice's on the
/// model's own samples, and its first harmonic's level; at 0 V (the gate off) the first harmonic
/// only. Ceilings (dB) by EG2 volts: harmonics 1 to 20, first harmonic.
fn vca_drive(rate: f64, ceilings: fn(f64) -> (f64, f64)) {
    let Some(ng) = ngspice() else { return };
    let k = knots();
    let stop = 0.45;
    let volts = [0.0, 0.28, 0.84, 1.44, 2.46, 5.07];
    let p = panel((0.0, 0.0), (1.0, 0.0), 1.0);
    let results: Vec<(f64, f64, f64, f64)> = std::thread::scope(|s| {
        let hs: Vec<_> = volts
            .iter()
            .map(|&v| {
                let (ng, k, p) = (&ng, &k, &p);
                s.spawn(move || {
                    let base = deck(NEW, p, &pwl(k, 1.0), "", &["v(signal_output)"]);
                    let fixture = "v_fixture_vca_envelope eg2_vca 0 5";
                    assert_eq!(base.matches(fixture).count(), 1);
                    let d = base.replace(fixture, &format!("v_fixture_vca_envelope eg2_vca 0 {v}"));
                    let reference: Vec<[f64; 2]> =
                        run(ng, &d, "tran 1u 0.45 0.25 1u", ["time", "v(signal_output)"]);
                    let c = Controls {
                        eg2_vca: v,
                        ..Controls::default()
                    };
                    let mut m = Rev1::on(NEW, rate, None, p, c, true, drive(k, 0.0), options())
                        .expect("model");
                    let mut own = Vec::new();
                    for n in 1..=(stop * rate).round() as usize {
                        let t = n as f64 / rate;
                        let y = m.step(drive(k, t))[2];
                        assert!(y.is_finite(), "non-finite at {t}");
                        if t > stop - 0.2 + 0.5 / rate && t <= stop + 0.5 / rate {
                            own.push(y);
                        }
                    }
                    assert_eq!(m.total().capped, 0, "capped solves at {v} V");
                    let b = resample(&reference, stop - 0.2).expect("ngspice window");
                    let hb = harmonics(&b[0], f0(k)).expect("ngspice harmonics");
                    let hn = harmonics_at(&own, rate, f0(k)).expect("model harmonics");
                    (
                        v,
                        worst_db(&hn, &hb),
                        20.0 * (hn[0] / hb[0]).log10(),
                        20.0 * hb[0].log10(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    let mut failures = Vec::new();
    for (v, worst, first, level) in results {
        eprintln!(
            "| 2026-11-23 | {rate} | {v} V | ngspice's first harmonic {level:.2} dBV | harmonics 1 to 20 within {worst:.4} dB | first {first:+.4} dB |"
        );
        let (cw, cf) = ceilings(v);
        if (v > 0.0 && worst > cw) || first.abs() > cf {
            failures.push(format!("{v} V: {worst} dB, first {first} dB"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// Found: harmonics 1 to 20 within 0.0108 dB from 0.84 V up and 0.0657 dB at 0.28 V (its upper
/// harmonics near -200 dBV); the first harmonic within 0.0005 dB above 0 V and 0.0117 dB at 0 V,
/// the gate-off level (-156.3 dBV).
#[test]
fn ref23_vca_at_the_takes_drive_matches_ngspice() {
    vca_drive(native(), |v| {
        if v == 0.0 {
            (f64::INFINITY, 0.013)
        } else if v < 0.5 {
            (0.075, 0.001)
        } else {
            (0.012, 0.001)
        }
    });
}

/// HI's: harmonics within 0.0396 dB from 0.84 V up and 0.2804 dB at 0.28 V; the first harmonic
/// within 0.0019 dB above 0 V and 0.0116 dB at 0 V.
#[test]
fn ref23_hi_vca_at_the_takes_drive_matches_ngspice() {
    vca_drive(HI, |v| {
        if v == 0.0 {
            (f64::INFINITY, 0.013)
        } else if v < 0.5 {
            (0.31, 0.0025)
        } else {
            (0.045, 0.0025)
        }
    });
}

/// The pitch of the rising zero crossings of `y - mean` over rows `(t, y)`.
fn pitch(rows: &[(f64, f64)]) -> f64 {
    let mean = rows.iter().map(|r| r.1).sum::<f64>() / rows.len() as f64;
    let mut cross = Vec::new();
    for w in rows.windows(2) {
        let (a, b) = ((w[0].0, w[0].1 - mean), (w[1].0, w[1].1 - mean));
        if a.1 < 0.0 && b.1 >= 0.0 {
            cross.push(a.0 + (b.0 - a.0) * (-a.1) / (b.1 - a.1));
        }
    }
    assert!(cross.len() > 4, "no oscillation");
    (cross.len() - 1) as f64 / (cross[cross.len() - 1] - cross[0])
}

/// Each filter at PEAK 10 and CUTOFF marks 2, 4, 6 and 8 oscillates by itself after a 10 mV,
/// 10 us kick at 1 ms; its pitch over 0.4 to 0.5 s against ngspice's, in cents.
#[test]
fn self_oscillation_pitch_matches_ngspice() {
    // Ceilings a little above the figures found: marks 2 to 6 within 0.31 cent and 0.01 dB; at
    // mark 8 the oscillation's clipped harmonics (17 kHz and up) are warped past the
    // prewarping, and its pitch is 7.4 cents sharp low-pass, 5.5 high-pass.
    self_oscillation(OLD, native(), ceiling_native);
}

fn ceiling_native(hp: bool, m: f64) -> (f64, f64) {
    match (hp, m > 0.7) {
        (_, false) => (0.4, 0.012),
        (false, true) => (8.0, 0.17),
        (true, true) => (6.0, 0.15),
    }
}

fn ceiling_hi(hp: bool, m: f64) -> (f64, f64) {
    match (hp, m > 0.7) {
        (_, false) => (1.0, 0.012),
        (false, true) => (27.0, 0.24),
        (true, true) => (20.0, 0.27),
    }
}

/// The same on the 2026-11-23 calibration, with 2026-11-06's ceilings: the low-pass oscillates at
/// LP OUT loaded by the KLM-307's VCA, solved with it.
#[test]
fn ref23_self_oscillation_pitch_matches_ngspice() {
    self_oscillation(NEW, native(), ceiling_native);
}

#[test]
fn ref23_hi_self_oscillation_pitch_matches_ngspice() {
    self_oscillation(NEW, HI, ceiling_hi);
}

#[test]
fn hi_self_oscillation_pitch_matches_ngspice() {
    // HI's: marks 2 to 6 within 0.92 cent and 0.009 dB; mark 8 25.3 cents sharp low-pass and
    // 18.2 high-pass, 0.22 and 0.25 dB.
    self_oscillation(OLD, HI, ceiling_hi);
}

/// Ceilings (cents, dB) by (high-pass, mark).
fn self_oscillation(cal: Calibration, rate: f64, ceiling: fn(bool, f64) -> (f64, f64)) {
    let Some(ng) = ngspice() else { return };
    let cases: Vec<(bool, f64)> = [false, true]
        .into_iter()
        .flat_map(|hp| [0.2, 0.4, 0.6, 0.8].map(|m| (hp, m)))
        .collect();
    let results: Vec<(bool, f64, f64, f64, f64)> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|&(hp, m)| {
                let ng = &ng;
                s.spawn(move || {
                    let p = if hp {
                        panel((m, 1.0), (1.0, 0.0), 1.0)
                    } else {
                        panel((0.0, 0.0), (m, 1.0), 1.0)
                    };
                    let v = if hp { "v(hp_out)" } else { "v(lp_out)" };
                    let deck = deck(
                        cal,
                        &p,
                        "PWL(0 0 1m 0 1.0001m 10m 1.01m 10m 1.0101m 0)",
                        "",
                        &[v],
                    );
                    let reference: Vec<(f64, f64)> =
                        run(ng, &deck, "tran 1u 0.5 0.4 1u", ["time", v])
                            .into_iter()
                            .map(|r| (r[0], r[1]))
                            .collect();
                    let mut model = Rev1::on(
                        cal,
                        rate,
                        None,
                        &p,
                        Controls::default(),
                        true,
                        0.0,
                        options(),
                    )
                    .expect("model");
                    let k = usize::from(!hp);
                    let mut rows = Vec::new();
                    for n in 1..=(0.5 * rate) as usize {
                        let t = n as f64 / rate;
                        let x = if (0.001..0.00101).contains(&t) {
                            0.01
                        } else {
                            0.0
                        };
                        let y = model.step(x)[k];
                        assert!(y.is_finite());
                        if t >= 0.4 {
                            rows.push((t, y));
                        }
                    }
                    assert_eq!(model.total().capped, 0, "capped solves");
                    let amp = |r: &[(f64, f64)]| r.iter().fold(0.0f64, |m, x| m.max(x.1.abs()));
                    (
                        hp,
                        m,
                        pitch(&rows),
                        pitch(&reference),
                        20.0 * (amp(&rows) / amp(&reference)).log10(),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("case"))
            .collect()
    });
    let mut failures = Vec::new();
    for (hp, m, fm, fg, ddb) in results {
        let cents = 1200.0 * (fm / fg).log2();
        eprintln!(
            "| {} | {rate} | {} | {:.0} | {fg:.3} | {cents:+.3} | {ddb:+.3} |",
            cal_name(&cal),
            if hp { "HP" } else { "LP" },
            m * 10.0
        );
        let (cmax, dmax) = ceiling(hp, m);
        if cents.abs() > cmax || ddb.abs() > dmax {
            failures.push(format!("{hp} {m}: {cents} cents, {ddb} dB"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

/// Controls moving: EG2 sweeps the low-pass (LP 3, PEAK 7, its EG depth full) from 0 to 8 V
/// over 0.3 s under the takes' drive; each 10 ms window's level against ngspice's, and the
/// difference's level relative to the window's.
#[test]
fn a_cutoff_sweep_follows_ngspice() {
    // Found 0.0442 dB and -23.6 dB.
    if let Some((level, first, diff)) = sweep(OLD, native()) {
        let level = level.max(first);
        assert!(level < 0.05 && diff < -22.0, "{level} {diff}");
    }
}

#[test]
fn hi_cutoff_sweep_follows_ngspice() {
    // Found 0.0393 dB and -16.7 dB.
    if let Some((level, first, diff)) = sweep(OLD, HI) {
        let level = level.max(first);
        assert!(level < 0.042 && diff < -16.0, "{level} {diff}");
    }
}

/// The same sweep on the 2026-11-23 calibration, at LP OUT and SIGNAL OUT, with 2026-11-06's
/// ceilings, but for HI's first window (50 to 60 ms): 0.0816 dB at LP OUT, against 0.0324 dB or
/// less in every later window. That window holds the low-pass's start ringing (about 125 Hz), and
/// HI's error in it is the same size on 2026-11-06 (about 6e-4 V at LP OUT); it falls differently
/// against the build's signal. A recorded shortfall of twice the rate, ceiling 0.09 dB.
#[test]
fn ref23_a_cutoff_sweep_follows_ngspice() {
    if let Some((level, first, diff)) = sweep(NEW, native()) {
        let level = level.max(first);
        assert!(level < 0.05 && diff < -22.0, "{level} {diff}");
    }
}

#[test]
fn ref23_hi_cutoff_sweep_follows_ngspice() {
    if let Some((level, first, diff)) = sweep(NEW, HI) {
        assert!(
            level < 0.042 && first < 0.09 && diff < -16.0,
            "{level} {first} {diff}"
        );
    }
}

/// A calibration's name in the figures printed.
fn cal_name(cal: &Calibration) -> &'static str {
    if *cal == NEW {
        "2026-11-23"
    } else {
        "2026-11-06"
    }
}

/// The largest window level's difference, dB, and the difference's largest level under its
/// window, dB.
fn sweep(cal: Calibration, rate: f64) -> Option<(f64, f64, f64)> {
    let ng = ngspice()?;
    let k = knots();
    let mut p = panel((0.0, 0.0), (0.3, 0.7), 1.0);
    p.low_pass.eg_depth = 1.0;
    let ramp = |t: f64| 8.0 * ((t - 0.05) / 0.3).clamp(0.0, 1.0);
    let base = deck(
        cal,
        &p,
        &pwl(&k, 1.0),
        "",
        &["v(lp_out)", "v(signal_output)"],
    );
    let fixture = "v_fixture_filter_envelope eg2_vcf 0 0";
    assert_eq!(base.matches(fixture).count(), 1);
    let deck = base.replace(
        fixture,
        "v_fixture_filter_envelope eg2_vcf 0 PWL(0 0 0.05 0 0.35 8)",
    );
    let reference = run(
        &ng,
        &deck,
        "tran 1u 0.36 0.04 1u",
        ["time", "v(lp_out)", "v(signal_output)"],
    );
    let mut m = Rev1::on(
        cal,
        rate,
        None,
        &p,
        Controls::default(),
        true,
        drive(&k, 0.0),
        options(),
    )
    .expect("model");
    // Each output at the time it stands for (a look-ahead discretisation lags the input).
    let d = m.delays();
    let mut outs = Vec::new();
    for n in 1..=(0.36 * rate) as usize + 4 {
        let t = n as f64 / rate;
        m.set_controls(Controls {
            eg2_vcf: ramp(t),
            ..Controls::default()
        })
        .expect("controls");
        outs.push(m.step(drive(&k, t)));
    }
    let mut rows = Vec::new();
    for n in 1..=(0.36 * rate) as usize {
        let t = n as f64 / rate;
        if t >= 0.04 {
            rows.push([t, outs[n - 1 + d[1]][1], outs[n - 1 + d[2]][2]]);
        }
    }
    assert_eq!(m.total().capped, 0, "capped solves");
    if let Some(path) = std::env::var_os("MS20_HI_DUMP") {
        use std::io::Write;
        let mut f = std::fs::File::create(&path).expect("dump");
        for r in &rows {
            writeln!(f, "m {} {} {}", r[0], r[1], r[2]).expect("dump");
        }
        for r in &reference {
            writeln!(f, "n {} {} {}", r[0], r[1], r[2]).expect("dump");
        }
    }
    // Both at 400 kHz over 0.05 to 0.35 s.
    let at = |r: &[[f64; 3]], c: usize| -> Vec<f64> {
        let mut out = Vec::new();
        let mut j = 1;
        for i in 0..120_000 {
            let t = 0.05 + i as f64 / FFT_RATE;
            while j < r.len() - 1 && r[j][0] <= t {
                j += 1;
            }
            let (a, b) = (r[j - 1], r[j]);
            out.push(a[c] + (b[c] - a[c]) * (t - a[0]) / (b[0] - a[0]));
        }
        out
    };
    let (mut level, mut first, mut diff) = (0.0f64, 0.0f64, f64::NEG_INFINITY);
    for c in 1..channels(&cal) {
        let (a, b) = (at(&rows, c), at(&reference, c));
        for w in 0..30 {
            let r = w * 4000..(w + 1) * 4000;
            let rms = |x: &[f64]| (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
            let d: Vec<f64> = a[r.clone()]
                .iter()
                .zip(&b[r.clone()])
                .map(|(x, y)| x - y)
                .collect();
            let (lw, dw) = (
                20.0 * (rms(&a[r.clone()]) / rms(&b[r.clone()])).log10(),
                20.0 * (rms(&d) / rms(&b[r.clone()])).log10(),
            );
            if std::env::var_os("MS20_HI_DETAIL").is_some() {
                eprintln!(
                    "  output {c} window {w}: {lw:+.4} dB, difference {dw:.1} dB (eg2_vcf {:.2} V)",
                    ramp(0.05 + (w as f64 + 0.5) * 0.01)
                );
            }
            if w == 0 {
                first = first.max(lw.abs());
            } else {
                level = level.max(lw.abs());
            }
            diff = diff.max(dw);
        }
    }
    eprintln!(
        "{} cutoff sweep at {rate} Hz: window levels within {level:.4} dB after the first, {first:.4} dB in it; difference at most {diff:.1} dB under the window",
        cal_name(&cal)
    );
    Some((level, first, diff))
}
