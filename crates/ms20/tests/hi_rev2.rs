//! FILTER TYPE REV 2 (the KLM-307's LM13600 filters) and either VCA at HI (`hi::rev2`): its
//! exponential converters and cutoff sums against the kit's own operating point, its real-time pot
//! bases against fresh reductions, and the path against ngspice 47 on the lab's own bench (the
//! cutoff responses, the self-oscillation, the takes' drive through LP OUT and SIGNAL OUT). Every
//! solve must converge within [`MOST`] iterations; the live sweep allocates nothing.
//!
//! `rev2.rs` is compiled here by path until the lead wires it into `ms20::hi` (its `crate::` and
//! `super::` paths reach `ms20`'s through the re-exports below).
mod common;

use ms20::hi::rev2;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::rev1::{Controls, Options, Rate, Read};
use ms20_circuit::Panel;
use ms20_circuit::circuit::Filters;
use rev2::{Path, Rev2, operating_bias};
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

/// The 2026-11-23 calibration with FILTER TYPE REV 2 (the KLM-307's VCA).
const REV2_23: Calibration = Calibration::REFERENCE_2026_11_23.with_filters(Filters::Klm307);
/// The 2026-11-06 calibration with FILTER TYPE REV 2 (the early VCA).
const REV2_06: Calibration = Calibration::REFERENCE_2026_11_06.with_filters(Filters::Klm307);

/// HI's rate on a 48 kHz host.
const HI: f64 = 96_000.0;

/// The most Newton iterations any one solve may take (of [`ms20::hi::rev1::CAP`]'s 40): the
/// device-by-device limits (`rev2::Devs::limit`) solve a drive's edge, where a PEAK string swings
/// 2.4 V in a step, in at most 13.
const MOST: usize = 22;

fn cal_name(cal: &Calibration) -> &'static str {
    if *cal == REV2_23 {
        "2026-11-23 REV 2"
    } else {
        "2026-11-06 REV 2"
    }
}

fn panel(hp: (f64, f64), lp: (f64, f64), volume: f64) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = hp;
    (p.low_pass.cutoff, p.low_pass.peak) = lp;
    p.volume = volume;
    p
}

fn model(cal: Calibration, rate: f64, p: &Panel, c: Controls, input: f64) -> Rev2 {
    Rev2::on(cal, rate, p, c, input, Options::DEFAULT).expect("REV 2 model")
}

// --- 1. The converters and cutoff sums ---------------------------------------------------------

/// Each filter's bias current and converter base voltage from the closed-form cutoff sum and the
/// converter's table, against the kit's operating point of the three sections (each LM13600
/// amplifier as `adapt::LM13600_OTA`), over CUTOFF, both depths and both controls, on both REV 2
/// calibrations.
#[test]
fn converters_and_cutoff_sums_match_the_operating_point() {
    let mut worst = (0.0f64, 0.0f64);
    for cal in [REV2_23, REV2_06] {
        for (cut, eg, mg, eg2, tv) in [
            (0.0, 0.0, 0.0, 0.0, 0.0),
            (0.25, 0.0, 0.0, 0.0, 0.0),
            (0.5, 0.0, 0.0, 0.0, 0.0),
            (0.75, 0.0, 0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0, 0.0, 0.0),
            (0.3, 1.0, 0.0, 5.0, 0.0),
            (0.3, 0.5, 0.7, 8.0, -3.0),
            (0.6, 0.2, 1.0, 2.0, 5.0),
            (0.1, 1.0, 1.0, 10.0, 10.0),
            (0.9, 0.8, 0.4, 0.0, -10.0),
        ] {
            let mut p = panel((cut, 0.3), (1.0 - cut, 0.6), 0.7);
            p.high_pass.eg_depth = eg;
            p.low_pass.eg_depth = 1.0 - eg;
            p.high_pass.modulation_depth = mg;
            p.low_pass.modulation_depth = 0.5 * mg;
            let c = Controls {
                eg2_vcf: eg2,
                to_vcf: tv,
                eg2_vca: 5.0,
            };
            let m = model(cal, HI, &p, c, 0.0);
            let op = operating_bias(cal, &p, c).expect("operating point");
            let (ids, bases) = (m.ids(), m.bases());
            for k in 0..2 {
                let di = (ids[k] / op[k].0 - 1.0).abs();
                let dv = (bases[k] - op[k].1).abs();
                worst = (worst.0.max(di), worst.1.max(dv));
                eprintln!(
                    "{} {} cutoff {cut} eg {eg} mg {mg} eg2 {eg2} V to_vcf {tv} V: bias {:.6e} A (point {:.6e}, {:+.2e}), base {:+.6} mV (point {:+.6}, {:+.2e} V)",
                    cal_name(&cal),
                    ["HP", "LP"][k],
                    ids[k],
                    op[k].0,
                    ids[k] / op[k].0 - 1.0,
                    1e3 * bases[k],
                    1e3 * op[k].1,
                    bases[k] - op[k].1
                );
            }
        }
    }
    eprintln!(
        "converters: bias within {:.3e} of the operating point's, base within {:.3e} V",
        worst.0, worst.1
    );
    assert!(worst.0 < 2e-4 && worst.1 < 5e-6, "{worst:?}");
}

// --- 2. The real-time pots ---------------------------------------------------------------------

/// PEAK (VR19, VR22) and VOLUME by the Schur-complement bases against each block rebuilt and
/// reduced at the same panel, at 0, 0.25, 0.5, 0.85 and 1; CUTOFF and the depths in real time
/// against a fresh model's bias (the same closed form and table).
///
/// A fresh model also re-solves its operating point, which the PEAK pots move a little (HP PEAK
/// moves HP OUT's DC by about 0.2 mV over its travel through IC-2.a's offset, the low-pass follows
/// it at DC, and its Darlington buffers' bias moves by about 4e-5 of itself), so against a fresh
/// model the bases hold to about 2e-5; against the same blocks linearised at the bases' own
/// operating point (`Rev2::on_at_point`) they are exact to the reduction's rounding.
#[test]
fn pot_bases_match_fresh_reductions() {
    let positions = [0.0, 0.25, 0.5, 0.85, 1.0];
    let c = Controls {
        eg2_vcf: 3.0,
        to_vcf: -2.0,
        eg2_vca: 5.0,
    };
    for cal in [REV2_23, REV2_06] {
        let start = panel((0.4, 0.5), (0.6, 0.5), 0.5);
        let mut m = model(cal, HI, &start, c, 0.0);
        m.enable_realtime_pots(&start).expect("bases");
        let (mut worst, mut worst_same): (f64, f64) = (0.0, 0.0);
        for (knob, &x) in [0, 1, 2]
            .iter()
            .flat_map(|k| positions.iter().map(move |x| (*k, x)))
        {
            let mut p = start;
            match knob {
                0 => p.high_pass.peak = x,
                1 => p.low_pass.peak = x,
                _ => p.volume = x,
            }
            let t0 = Instant::now();
            m.set_panel_realtime(&p).expect("real-time panel");
            let us = t0.elapsed().as_secs_f64() * 1e6;
            let fresh = model(cal, HI, &p, c, 0.0);
            let same = Rev2::on_at_point(cal, HI, &p, &start, c, Options::DEFAULT)
                .expect("REV 2 model at the bases' operating point");
            let a = m.equations();
            // Each entry against its own size, or the matrices' where it is tiny.
            let within = |b: &[f64]| {
                assert_eq!(a.len(), b.len());
                let scale = b.iter().fold(0.0f64, |s, v| s.max(v.abs()));
                a.iter().zip(b).fold(0.0f64, |e, (u, v)| {
                    e.max((u - v).abs() / v.abs().max(1e-9 * scale))
                })
            };
            let (e, e_same) = (within(&fresh.equations()), within(&same.equations()));
            eprintln!(
                "{} {} {x}: {} entries within {e:.3e} of a fresh reduction, {e_same:.3e} of one at the bases' operating point (the update {us:.2} us)",
                cal_name(&cal),
                ["VR19", "VR22", "VOLUME"][knob],
                a.len()
            );
            worst = worst.max(e);
            worst_same = worst_same.max(e_same);
        }
        let mut worst_bias: f64 = 0.0;
        for &x in &positions {
            let mut p = start;
            p.high_pass.cutoff = x;
            p.low_pass.cutoff = 1.0 - x;
            p.high_pass.eg_depth = x;
            p.low_pass.modulation_depth = x;
            p.high_pass.modulation_depth = 1.0 - x;
            p.low_pass.eg_depth = 0.5 * x;
            m.set_panel_realtime(&p).expect("real-time panel");
            let fresh = model(cal, HI, &p, c, 0.0);
            let bias = (0..2).fold(0.0f64, |s, k| {
                s.max((m.ids()[k] / fresh.ids()[k] - 1.0).abs())
            });
            eprintln!(
                "{} CUTOFF and depths at {x}: bias {:?} A, within {bias:.3e} of a fresh model's",
                cal_name(&cal),
                m.ids()
            );
            worst_bias = worst_bias.max(bias);
        }
        eprintln!(
            "{}: pot bases within {worst:.3e} of fresh reductions ({worst_same:.3e} at their own operating point), cutoff sums within {worst_bias:.3e}",
            cal_name(&cal)
        );
        assert!(
            worst < 3e-5 && worst_same < 1e-6 && worst_bias < 1e-9,
            "{worst} {worst_same} {worst_bias}"
        );
    }
}

// --- 3. Against ngspice ------------------------------------------------------------------------

/// A model's samples at `rate` over `[t0, t0 + len)`, or ngspice's resampled at 400 kHz: the
/// complex amplitude at `f` (rectangular window, the tones whole periods of it).
fn tone(x: &[f64], rate: f64, t0: f64, f: f64) -> (f64, f64) {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let ph = std::f64::consts::TAU * f * (t0 + i as f64 / rate);
        re += v * ph.sin();
        im += v * ph.cos();
    }
    let n = x.len() as f64;
    (2.0 * re / n, 2.0 * im / n)
}

/// ngspice's rows `[t, v]` resampled at `rate` over `[t0, t0 + len)`.
fn resample_at(rows: &[[f64; 2]], rate: f64, t0: f64, len: f64) -> Vec<f64> {
    let n = (len * rate).round() as usize;
    let mut out = Vec::with_capacity(n);
    let mut k = 1;
    for i in 0..n {
        let t = t0 + i as f64 / rate;
        while k < rows.len() - 1 && rows[k][0] <= t {
            k += 1;
        }
        let (a, b) = (rows[k - 1], rows[k]);
        assert!(a[0] <= t && t <= b[0], "ngspice data does not cover {t}");
        out.push(a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]));
    }
    out
}

const TONES: [f64; 9] = [
    50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0,
];
const TONE_AMP: f64 = 2e-3;

/// The small-signal responses from the high-pass's input to HP OUT and LP OUT, from nine tones
/// of 2 mV each (50 Hz to 12.8 kHz, an octave apart) together, against ngspice's on the same
/// drive: each tone's level (dB) and phase (degrees).
#[test]
fn cutoff_responses_match_ngspice() {
    let Some(ng) = ngspice() else { return };
    let cases: Vec<(&str, Panel, &str, usize)> = vec![
        ("HP 3", panel((0.3, 0.0), (1.0, 0.0), 1.0), "v(hp_out)", 0),
        ("HP 6", panel((0.6, 0.0), (1.0, 0.0), 1.0), "v(hp_out)", 0),
        (
            "HP 4 PEAK 5",
            panel((0.4, 0.5), (1.0, 0.0), 1.0),
            "v(hp_out)",
            0,
        ),
        ("LP 3", panel((0.0, 0.0), (0.3, 0.0), 1.0), "v(lp_out)", 1),
        ("LP 6", panel((0.0, 0.0), (0.6, 0.0), 1.0), "v(lp_out)", 1),
        (
            "LP 5 PEAK 5",
            panel((0.0, 0.0), (0.5, 0.5), 1.0),
            "v(lp_out)",
            1,
        ),
    ];
    let (t0, len, stop) = (0.05, 0.1, 0.15);
    type ToneRows = Vec<(f64, f64, f64)>;
    let results: Vec<(String, ToneRows, u64)> = std::thread::scope(|s| {
        let hs: Vec<_> = cases
            .iter()
            .map(|(name, p, v, read)| {
                let ng = &ng;
                s.spawn(move || {
                    let base = deck(REV2_23, p, "DC 0", "", &[v]);
                    let bench = "v_fixture_high_pass mixed 0 DC 0";
                    assert_eq!(base.matches(bench).count(), 1);
                    let mut chain = String::new();
                    for (i, f) in TONES.iter().enumerate() {
                        let (a, b) = (
                            if i == 0 {
                                "mixed".to_string()
                            } else {
                                format!("tone{i}")
                            },
                            if i + 1 == TONES.len() {
                                "0".to_string()
                            } else {
                                format!("tone{}", i + 1)
                            },
                        );
                        chain.push_str(&format!("v_tone{i} {a} {b} SIN(0 {TONE_AMP} {f})\n"));
                    }
                    let d = base.replace(bench, chain.trim_end());
                    let reference: Vec<[f64; 2]> = run(ng, &d, "tran 1u 0.15 0.04 1u", ["time", v]);
                    let ys = resample_at(&reference, 400_000.0, t0, len);
                    let mut m = model(REV2_23, HI, p, Controls::default(), 0.0);
                    let mut own = Vec::new();
                    for n in 1..=(stop * HI).round() as usize {
                        let t = n as f64 / HI;
                        let x: f64 = TONES
                            .iter()
                            .map(|f| TONE_AMP * (std::f64::consts::TAU * f * t).sin())
                            .sum();
                        let y = m.step(x)[*read];
                        assert!(y.is_finite(), "non-finite at {t}");
                        if t >= t0 - 0.5 / HI && own.len() < (len * HI).round() as usize {
                            own.push(y);
                        }
                    }
                    let tm0 = (t0 * HI).round() / HI;
                    let rows = TONES
                        .iter()
                        .map(|&f| {
                            let a = tone(&own, HI, tm0, f);
                            let b = tone(&ys, 400_000.0, t0, f);
                            let db = 20.0 * (a.0.hypot(a.1) / b.0.hypot(b.1)).log10();
                            let ph = (a.1.atan2(a.0) - b.1.atan2(b.0)).to_degrees();
                            let ph = (ph + 540.0) % 360.0 - 180.0;
                            (f, db, ph)
                        })
                        .collect();
                    (name.to_string(), rows, m.total().capped)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    let mut failures = Vec::new();
    for (name, rows, capped) in results {
        let line: Vec<String> = rows
            .iter()
            .map(|(f, db, ph)| format!("{f:.0} Hz {db:+.3} dB {ph:+.2} deg"))
            .collect();
        eprintln!("{name} at {HI} Hz: {}", line.join("; "));
        if capped != 0 {
            failures.push(format!("{name}: {capped} capped solves"));
        }
        for (f, db, ph) in rows {
            if db.abs() > 1.1 || ph.abs() > 4.5 {
                failures.push(format!("{name} {f} Hz: {db} dB, {ph} deg"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The pitch of the rising zero crossings of `y - mean` over rows `(t, y)`, or `None`.
fn pitch(rows: &[(f64, f64)]) -> Option<f64> {
    let mean = rows.iter().map(|r| r.1).sum::<f64>() / rows.len() as f64;
    let mut cross = Vec::new();
    for w in rows.windows(2) {
        let (a, b) = ((w[0].0, w[0].1 - mean), (w[1].0, w[1].1 - mean));
        if a.1 < 0.0 && b.1 >= 0.0 {
            cross.push(a.0 + (b.0 - a.0) * (-a.1) / (b.1 - a.1));
        }
    }
    (cross.len() > 4).then(|| (cross.len() - 1) as f64 / (cross[cross.len() - 1] - cross[0]))
}

/// Each filter at PEAK 10 and CUTOFF 2, 4, 6 and 8 after a 10 mV, 10 us kick at 1 ms: its
/// self-oscillation's pitch (cents) and peak amplitude (dB) over 0.4 to 0.5 s against ngspice's.
#[test]
fn self_oscillation_matches_ngspice() {
    let Some(ng) = ngspice() else { return };
    let cases: Vec<(bool, f64)> = [false, true]
        .into_iter()
        .flat_map(|hp| [0.2, 0.4, 0.6, 0.8].map(|m| (hp, m)))
        .collect();
    let results: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = cases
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
                    let d = deck(
                        REV2_23,
                        &p,
                        "PWL(0 0 1m 0 1.0001m 10m 1.01m 10m 1.0101m 0)",
                        "",
                        &[v],
                    );
                    let reference: Vec<(f64, f64)> = run(ng, &d, "tran 1u 0.5 0.4 1u", ["time", v])
                        .into_iter()
                        .map(|r| (r[0], r[1]))
                        .collect();
                    let mut mo = model(REV2_23, HI, &p, Controls::default(), 0.0);
                    let k = usize::from(!hp);
                    let mut rows = Vec::new();
                    for n in 1..=(0.5 * HI) as usize {
                        let t = n as f64 / HI;
                        let x = if (0.001..0.00101).contains(&t) {
                            0.01
                        } else {
                            0.0
                        };
                        let y = mo.step(x)[k];
                        assert!(y.is_finite());
                        if t >= 0.4 {
                            rows.push((t, y));
                        }
                    }
                    let amp = |r: &[(f64, f64)]| {
                        let mean = r.iter().map(|x| x.1).sum::<f64>() / r.len() as f64;
                        r.iter().fold(0.0f64, |a, x| a.max((x.1 - mean).abs()))
                    };
                    (
                        hp,
                        m,
                        pitch(&rows),
                        pitch(&reference),
                        amp(&rows),
                        amp(&reference),
                        mo.total(),
                        mo.naturals(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    let mut failures = Vec::new();
    for (hp, m, fm, fg, am, ag, n, nat) in results {
        let name = format!("{} CUTOFF {}", if hp { "HP" } else { "LP" }, m * 10.0);
        let ddb = 20.0 * (am / ag).log10();
        match (fm, fg) {
            (Some(fm), Some(fg)) => {
                let cents = 1200.0 * (fm / fg).log2();
                eprintln!(
                    "| {} | {HI} | {name} | ngspice {fg:.3} Hz, {ag:.4} V | model {fm:.3} Hz {cents:+.3} cents, {ddb:+.3} dB | natural {:.1} Hz | {:.3} iterations a solve, most {} |",
                    cal_name(&REV2_23),
                    nat[usize::from(!hp)].0,
                    n.iterations as f64 / n.steps as f64,
                    n.most
                );
                let cmax = if m > 0.7 { 30.0 } else { 22.0 };
                if cents.abs() > cmax || ddb.abs() > 1.0 {
                    failures.push(format!("{name}: {cents} cents, {ddb} dB"));
                }
            }
            (a, b) => {
                eprintln!("{name}: model {a:?} ({am} V), ngspice {b:?} ({ag} V)");
                if a.is_some() != b.is_some() {
                    failures.push(format!("{name}: oscillation model {a:?}, ngspice {b:?}"));
                }
            }
        }
        if n.capped != 0 || n.most > MOST {
            failures.push(format!(
                "{name}: {} capped solves, most {}",
                n.capped, n.most
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The takes' drive (the calibration's repeating period) through both filters and the VCA at
/// HI, on both REV 2 calibrations (the KLM-307's VCA and the early one): harmonics 1 to 20 of LP
/// OUT and SIGNAL OUT against ngspice's, on the model's own samples, and the first harmonic's level
/// (the VCA's gain and drive). EG2's VCA control at 5 V and at 1.44 V.
#[test]
fn takes_drive_through_the_vca_matches_ngspice() {
    let Some(ng) = ngspice() else { return };
    let k = knots();
    let stop = 0.45;
    struct Case {
        name: &'static str,
        hp: (f64, f64),
        lp: (f64, f64),
        scale: f64,
        eg2_vca: f64,
    }
    let cases = [
        Case {
            name: "default panel, drive 1",
            hp: (0.5, 0.0),
            lp: (0.5, 0.0),
            scale: 1.0,
            eg2_vca: 5.0,
        },
        Case {
            name: "HP 0, LP 7 PEAK 7, drive 1",
            hp: (0.0, 0.0),
            lp: (0.7, 0.7),
            scale: 1.0,
            eg2_vca: 5.0,
        },
        Case {
            name: "HP 3 PEAK 7, LP 6 PEAK 7, drive 2",
            hp: (0.3, 0.7),
            lp: (0.6, 0.7),
            scale: 2.0,
            eg2_vca: 5.0,
        },
        Case {
            name: "HP 0, LP 8 PEAK 3, drive 1, EG2 1.44 V",
            hp: (0.0, 0.0),
            lp: (0.8, 0.3),
            scale: 1.0,
            eg2_vca: 1.44,
        },
    ];
    let jobs: Vec<(Calibration, &Case)> = [REV2_23, REV2_06]
        .into_iter()
        .flat_map(|cal| cases.iter().map(move |c| (cal, c)))
        .collect();
    let results: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(cal, c)| {
                let (ng, k) = (&ng, &k);
                s.spawn(move || {
                    let p = panel(c.hp, c.lp, 1.0);
                    let mut d = deck(
                        cal,
                        &p,
                        &pwl(k, c.scale),
                        "",
                        &["v(mixed)", "v(lp_out)", "v(signal_output)"],
                    );
                    let fixture = "v_fixture_vca_envelope eg2_vca 0 5";
                    assert_eq!(d.matches(fixture).count(), 1);
                    d = d.replace(
                        fixture,
                        &format!("v_fixture_vca_envelope eg2_vca 0 {}", c.eg2_vca),
                    );
                    let reference = run(
                        ng,
                        &d,
                        "tran 1u 0.45 0.25 1u",
                        ["time", "v(mixed)", "v(lp_out)", "v(signal_output)"],
                    );
                    let ctl = Controls {
                        eg2_vca: c.eg2_vca,
                        ..Controls::default()
                    };
                    let mut m = model(cal, HI, &p, ctl, c.scale * drive(k, 0.0));
                    let mut own: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
                    for n in 1..=(stop * HI).round() as usize {
                        let t = n as f64 / HI;
                        let y = m.step(c.scale * drive(k, t));
                        assert!(y.iter().all(|v| v.is_finite()), "non-finite at {t}");
                        if t > stop - 0.2 + 0.5 / HI && t <= stop + 0.5 / HI {
                            own[0].push(y[1]);
                            own[1].push(y[2]);
                        }
                    }
                    let b = resample(&reference, stop - 0.2).expect("ngspice window");
                    let f0 = f0(k);
                    let out: Vec<(f64, f64, f64)> = (0..2)
                        .map(|i| {
                            let hb = harmonics(&b[i + 1], f0).expect("ngspice harmonics");
                            let hn = harmonics_at(&own[i], HI, f0).expect("model harmonics");
                            (
                                worst_db(&hn, &hb),
                                20.0 * (hn[0] / hb[0]).log10(),
                                20.0 * hb[0].log10(),
                            )
                        })
                        .collect();
                    (cal, c.name, out, m.total())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    let mut failures = Vec::new();
    for (cal, name, out, n) in results {
        eprintln!(
            "| {} | {HI} | {name} | LP OUT harmonics within {:.4} dB, first {:+.4} dB ({:.2} dBV) | SIGNAL OUT within {:.4} dB, first {:+.4} dB ({:.2} dBV) | {:.3} iterations, most {} |",
            cal_name(&cal),
            out[0].0,
            out[0].1,
            out[0].2,
            out[1].0,
            out[1].1,
            out[1].2,
            n.iterations as f64 / n.steps as f64,
            n.most
        );
        if n.capped != 0 || n.most > MOST {
            failures.push(format!(
                "{name}: {} capped solves, most {}",
                n.capped, n.most
            ));
        }
        for (i, o) in out.iter().enumerate() {
            if o.0 > 2.0 || o.1.abs() > 0.3 {
                failures.push(format!("{} {name} output {i}: {o:?}", cal_name(&cal)));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// --- 4. The live sweep and its cost ------------------------------------------------------------

/// Every knob the REV 2 path has (both CUTOFFs, PEAKs, MG and EG depths, VOLUME) swept together
/// through their whole travel with EG2 and TO VCF moving, a sample at a time: no allocation, no
/// capped solve, at most [`MOST`] iterations a solve, a finite output without clicks; and the
/// costs a 48 kHz sample and a real-time panel take, release build.
///
/// A click is told from the circuit's own steps by the largest step's setting held still: the
/// sweep's largest step (about 1.47 V on 2026-11-23, where the high-pass at PEAK 8.6 rings at
/// about 22 kHz, so the 48 kHz output alternates; 1.47 V held) must be about the panel's own,
/// held (a resonance swept into rings a little more than it settles to, so within 25%).
#[test]
fn live_sweep_allocates_nothing_and_costs() {
    /// The panel and controls the sweep has at host sample `i` of `n`.
    fn at(i: usize, n: usize) -> (Panel, Controls) {
        let t = i as f64 / 48_000.0;
        let f = i as f64 / n as f64;
        let tri = 1.0 - (2.0 * f - 1.0).abs();
        let mut p = panel((0.0, 0.2), (0.7, 0.6), 0.7);
        p.high_pass.cutoff = f;
        p.high_pass.peak = 0.2 + 0.75 * tri;
        p.high_pass.modulation_depth = tri;
        p.high_pass.eg_depth = f;
        p.low_pass.cutoff = 1.0 - 0.9 * f;
        p.low_pass.peak = 0.1 + 0.85 * tri;
        p.low_pass.modulation_depth = f;
        p.low_pass.eg_depth = tri;
        p.volume = 0.2 + 0.8 * f;
        let c = Controls {
            eg2_vcf: 5.0 + 5.0 * (std::f64::consts::TAU * 3.0 * t).sin(),
            to_vcf: 2.0 * (std::f64::consts::TAU * 5.0 * t).sin(),
            eg2_vca: 5.0,
        };
        (p, c)
    }
    let saw = |i: usize| 0.4 * (2.0 * (i as f64 / 48_000.0 * 220.0).fract() - 1.0);
    for cal in [REV2_23, REV2_06] {
        let n = 96_000;
        let p0 = panel((0.0, 0.2), (0.7, 0.6), 0.7);
        let c = Controls {
            eg2_vca: 5.0,
            ..Controls::default()
        };
        let mut path = Path::on(
            cal,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &p0,
            c,
            Options::DEFAULT,
        )
        .expect("path");
        path.enable_realtime_pots(&p0).expect("bases");
        let before = audit::count();
        let mut last = 0.0f64;
        let mut jump = (0.0f64, 0usize);
        let mut peak: f64 = 0.0;
        let t_all = Instant::now();
        let mut t_panel = std::time::Duration::ZERO;
        let mut panels = 0u32;
        for i in 0..n {
            let (p, c) = at(i, n);
            let t0 = Instant::now();
            path.set_panel_realtime(&p).expect("real-time panel");
            t_panel += t0.elapsed();
            panels += 1;
            path.set_controls(c).expect("controls");
            let y = path.process(saw(i));
            assert!(y.is_finite(), "non-finite sample at {i}: {y}");
            if (y - last).abs() > jump.0 {
                jump = ((y - last).abs(), i);
            }
            peak = peak.max(y.abs());
            last = y;
        }
        let all = t_all.elapsed();
        let allocations = audit::count() - before;
        let total = path.total();
        // The largest step's setting held: the path built there, run 0.5 s on the same saw.
        let (hp, hc) = at(jump.1, n);
        let mut held = Path::on(
            cal,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &hp,
            hc,
            Options::DEFAULT,
        )
        .expect("path");
        let (mut held_jump, mut last) = (0.0f64, 0.0f64);
        for i in 0..24_000 {
            let y = held.process(saw(jump.1 + i));
            if i >= 12_000 {
                held_jump = held_jump.max((y - last).abs());
            }
            last = y;
        }
        eprintln!(
            "{}: live sweep of every knob, {n} samples at 48 kHz (HI, 2x): {allocations} allocations, {total:?}, peak {peak:.3} V, largest step {:.4} V at sample {} (its setting held: {held_jump:.4} V); {:.3} us a sample with a panel and controls each sample, the panel {:.3} us",
            cal_name(&cal),
            jump.0,
            jump.1,
            all.as_secs_f64() * 1e6 / n as f64,
            t_panel.as_secs_f64() * 1e6 / f64::from(panels)
        );
        assert_eq!(allocations, 0, "the sweep allocated");
        assert_eq!(total.capped, 0, "capped solves: {total:?}");
        assert!(total.most <= MOST, "{total:?}");
        assert_eq!(held.total().capped, 0);
        assert!(
            jump.0 <= 1.25 * held_jump + 0.1 && jump.0 < 1.5 && peak < 20.0,
            "{jump:?} (held {held_jump}) {peak}"
        );

        // The steady cost a 48 kHz sample, with the panel fixed.
        let p = panel((0.3, 0.6), (0.6, 0.7), 0.8);
        let mut path = Path::on(
            cal,
            Read::SignalOut,
            48_000.0,
            Rate::Hi,
            &p,
            c,
            Options::DEFAULT,
        )
        .expect("path");
        let n = 480_000;
        let t0 = Instant::now();
        let mut acc = 0.0;
        for i in 0..n {
            let t = i as f64 / 48_000.0;
            acc += path.process(0.4 * (2.0 * (t * 220.0).fract() - 1.0));
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
        let tot = path.total();
        eprintln!(
            "{}: {us:.3} us a 48 kHz sample (HI, 2x; {:.3} iterations a solve, most {}, latency {} samples); checksum {acc:.6}",
            cal_name(&cal),
            tot.iterations as f64 / tot.steps as f64,
            tot.most,
            path.latency()
        );
        assert_eq!(tot.capped, 0);
        assert!(tot.most <= MOST, "{tot:?}");
        assert!(acc.is_finite());
    }
}

/// The model starts at rest: with no input both outputs stay at their operating point.
#[test]
fn the_model_starts_at_rest() {
    for cal in [REV2_23, REV2_06] {
        let p = panel((0.5, 0.5), (0.5, 0.5), 0.8);
        let mut m = model(cal, HI, &p, Controls::default(), 0.0);
        let first = m.step(0.0);
        let mut drift: f64 = 0.0;
        for _ in 0..9600 {
            let y = m.step(0.0);
            for k in 0..3 {
                drift = drift.max((y[k] - first[k]).abs());
            }
        }
        eprintln!(
            "{}: at rest {first:?}, drift {drift:.3e} V over 0.1 s; naturals {:?}; linearised {:?}",
            cal_name(&cal),
            m.naturals(),
            m.linearised_naturals()
        );
        assert!(drift < 1e-3, "{drift}");
        assert_eq!(m.total().capped, 0);
    }
}

/// At `eg2_vca = 0`, the VCA cuts off SIGNAL OUT cleanly (no bleed or DC offset) even with full
/// input drive and high LP cutoff/peak.
#[test]
fn vca_closes_cleanly_at_eg2_zero() {
    for cal in [REV2_23, REV2_06] {
        let p = panel((0.0, 0.2), (0.8, 0.45), 0.7);
        let c_open = Controls {
            eg2_vcf: 4.5,
            to_vcf: 0.0,
            eg2_vca: 5.0,
        };
        let c_closed = Controls {
            eg2_vcf: 0.0,
            to_vcf: 0.0,
            eg2_vca: 0.0,
        };
        let mut m = model(cal, HI, &p, c_open, 0.0);
        m.enable_realtime_pots(&p).expect("rt");
        let mut open_peak = 0.0f64;
        for i in 0..9600 {
            let x = 2.0 * (std::f64::consts::TAU * 220.0 * i as f64 / HI).sin();
            let y = m.step(x)[2];
            if i > 4800 {
                open_peak = open_peak.max(y.abs());
            }
        }
        m.set_controls(c_closed).expect("close");
        let mut tail_min = f64::INFINITY;
        let mut tail_max = f64::NEG_INFINITY;
        let mut tail_sum = 0.0;
        let mut tail_n = 0;
        for i in 0..96_000 {
            let x = 2.0 * (std::f64::consts::TAU * 220.0 * i as f64 / HI).sin();
            let y = m.step(x)[2];
            if i >= 48_000 {
                tail_min = tail_min.min(y);
                tail_max = tail_max.max(y);
                tail_sum += y;
                tail_n += 1;
            }
        }
        let mean = tail_sum / tail_n as f64;
        let ac_peak = (tail_max - mean).abs().max((tail_min - mean).abs());
        eprintln!(
            "{}: open_peak={open_peak:.4} V, closed=[{tail_min:.5}, {tail_max:.5}] mean={mean:.5} ac={ac_peak:.5} V, caps={}",
            cal_name(&cal),
            m.total().capped
        );
        assert!(open_peak > 0.2, "open peak too low: {open_peak}");
        assert!(ac_peak < 0.02, "VCA bleed too high: {ac_peak}");
        assert!(mean.abs() < 0.02, "VCA DC offset too high: {mean}");
        assert_eq!(m.total().capped, 0);
    }
}
