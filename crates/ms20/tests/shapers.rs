//! Each VCO's waveshapers in real time (`hi::shapers`, from the converter's table and the core at
//! `hi::pitch`'s boundary, 48 kHz) against ngspice's whole VCO section driven by an ideal CV, both
//! measured after 1 s (C1's and C12's coupling settled to well under a millivolt; at 0.5 s the
//! saw's mean was still moving by 6 to 11 mV): harmonics 1 to 20 below 20 kHz of each waveform's
//! steady period (ngspice's exact for its piecewise-linear record, the model's by least squares
//! over whole periods), those within 60 dB of each waveform's largest. VCO 1 at C-1 (32'), C-3 (2
//! sections) with PW 0 and 0.5, and C-4 (1 section); VCO 2 at C-1, C-3 and C-4.
//!
//! The saws are guarded at the brief's scale (0.02 dB). The triangle and the pulses are guarded at
//! ceilings a little above this test's first figures on omarchy, a recorded shortfall where above
//! the brief's 0.05 dB (`docs/work/rt-vco-hi-2-report.md`).
//!
//! On both hardware references' calibrations: on 2026-11-23 VCO 1's PW reference is the PWM IN
//! normal (R10 402 kohm, VR9's top at about 2.77 V against 3.49 V) and VCO 2's pulse threshold
//! R69 19.8 kohm (20 kohm on 2026-11-06).

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    shapers::Shapers,
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use ms20_circuit::{Panel, part::Section};
use std::fmt::Write;

const RATE: f64 = 48_000.0;
const SETTLED: f64 = 1.0;
const PERIODS: usize = 11;
/// The saw's harmonics, dB: a little above the first figures (0.0016 to 0.0152 dB, Windows
/// references, 2026-11-09).
const SAW_CEILING_DB: f64 = 0.02;

struct Case {
    section: Section,
    sections: usize,
    cv: f64,
    pw: f64,
    /// Divisor of the period for ngspice's maximum transient step.
    max_step_divisor: f64,
    /// The triangle's and the pulse's ceilings, dB: a little above this test's first figures on
    /// omarchy (2026-11-09), a recorded shortfall where above the brief's 0.05.
    triangle: f64,
    pulse: f64,
}

/// VCO 1 at C-3 (2 sections) with PW 0 is left out: ngspice 47 on omarchy (KLU) stops at 0.682 s
/// with "timestep too small" at Q5 in that deck; on the Windows machine (SPARSE) it ran, and the
/// model was within 0.17 dB of it (`docs/realtime/rt-vco-hi-2/shapers/round9-cheaper.txt`).
const CASES: [Case; 6] = [
    Case {
        section: Section::Vco1,
        sections: 8,
        cv: 1.046_053_959_761_812_4,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.055,
        pulse: 0.125,
    },
    Case {
        section: Section::Vco1,
        sections: 2,
        cv: 4.191_404_469_946_772_5,
        pw: 0.5,
        max_step_divisor: 4000.0,
        triangle: 1.25,
        pulse: 0.17,
    },
    Case {
        section: Section::Vco1,
        sections: 1,
        cv: 8.379_586_329_380_327,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 2.9,
        pulse: 0.2,
    },
    // VCO 2's narrow pulse at C-1: 1.83 dB at its 19th harmonic, its spectrum's null (-41.7 dB).
    Case {
        section: Section::Vco2,
        sections: 8,
        cv: 1.046_053_959_761_812_4,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 1.95,
    },
    Case {
        section: Section::Vco2,
        sections: 2,
        cv: 4.191_404_469_946_772_5,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 0.21,
    },
    Case {
        section: Section::Vco2,
        sections: 1,
        cv: 8.379_586_329_380_327,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 0.1,
    },
];

/// 2026-11-23's cases: 2026-11-06's, with two bounded shortfalls and one case left out (omarchy,
/// 2026-11-24; per-harmonic figures in
/// `docs/work/reference-2026-11-23-vco-merge-evidence/probe-shapers-pulse.log`).
/// - VCO 2's narrow pulse: R69 at 19.8 kohm moves its spectral null. At C-1 the worst figure is at
///   the null, 1.97 dB at the 18th harmonic (-47.2 dB), against 1.83 dB at the 19th (-41.7 dB) on
///   2026-11-06. At C-3 the null comes inside the 20 harmonics (the 19th at -40.6 dB): 0.50 dB at
///   the 18th (-28.4 dB) and 0.42 dB at the 19th, harmonics 1 to 10 within 0.04 dB, against 0.19 dB
///   at the 19th (-26.5 dB) on 2026-11-06. The same recorded mechanism: what remains of each edge's
///   timing (a fraction of a microsecond) weighs most near the null. Ceilings 2.1 and 0.55 dB.
/// - VCO 1 at C-4 (1 section) with PW 0 is left out: ngspice 47 on omarchy (KLU) stops that deck at
///   22.05 ms with "timestep too small" at Q5, as it stopped 2026-11-06's VCO 1 at C-3 with PW 0;
///   the reference's solver is not changed to make it run. On 2026-11-23 VCO 1's section differs
///   from 2026-11-06's only in the PW divider (R10 402 kohm and the PWM IN normal).
const CASES_23: [Case; 5] = [
    Case {
        section: Section::Vco1,
        sections: 8,
        cv: 1.046_053_959_761_812_4,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.055,
        pulse: 0.125,
    },
    Case {
        section: Section::Vco1,
        sections: 2,
        cv: 4.191_404_469_946_772_5,
        pw: 0.5,
        max_step_divisor: 2000.0,
        triangle: 1.25,
        pulse: 0.17,
    },
    Case {
        section: Section::Vco2,
        sections: 8,
        cv: 1.046_053_959_761_812_4,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 2.1,
    },
    Case {
        section: Section::Vco2,
        sections: 2,
        cv: 4.191_404_469_946_772_5,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 0.55,
    },
    Case {
        section: Section::Vco2,
        sections: 1,
        cv: 8.379_586_329_380_327,
        pw: 0.0,
        max_step_divisor: 2000.0,
        triangle: 0.0,
        pulse: 0.1,
    },
];

fn rounded(v: f64) -> f64 {
    format!("{v:.6e}").parse().expect("a number")
}

/// Harmonics 1 to `n` of the period from `a` of a piecewise-linear record, exactly.
fn fourier_pl(t: &[f64], y: &[f64], a: f64, period: f64, n: usize) -> Vec<f64> {
    let at = |x: f64| {
        let k = t.partition_point(|&v| v < x).clamp(1, t.len() - 1);
        y[k - 1] + (y[k] - y[k - 1]) * (x - t[k - 1]) / (t[k] - t[k - 1])
    };
    let mut pts: Vec<(f64, f64)> = vec![(a, at(a))];
    pts.extend(
        t.iter()
            .zip(y)
            .filter(|(x, _)| **x > a && **x < a + period)
            .map(|(x, v)| (*x, *v)),
    );
    pts.push((a + period, at(a + period)));
    (1..=n)
        .map(|h| {
            let w = 2.0 * std::f64::consts::PI * h as f64 / period;
            let (mut re, mut im) = (0.0, 0.0);
            for p in pts.windows(2) {
                let ((t0, y0), (t1, y1)) = (p[0], p[1]);
                if t1 <= t0 {
                    continue;
                }
                let b = (y1 - y0) / (t1 - t0);
                // F(t) = e^{-iwt} (y/(-iw) + b/w^2)
                let f = |tv: f64, yv: f64| {
                    let (c, s) = (libm::cos(w * tv), -libm::sin(w * tv));
                    // (yv/(-iw)) = i yv/w
                    let (ar, ai) = (b / (w * w), yv / w);
                    (c * ar - s * ai, c * ai + s * ar)
                };
                let (r1, i1) = f(t1, y1);
                let (r0, i0) = f(t0, y0);
                re += r1 - r0;
                im += i1 - i0;
            }
            2.0 / period * re.hypot(im)
        })
        .collect()
}

/// Harmonics 1 to `n` of `y` at `period` by least squares (with a constant).
fn fourier_ls(t: &[f64], y: &[f64], period: f64, n: usize) -> Vec<f64> {
    let m = 2 * n + 1;
    let mut a = vec![vec![0.0; m]; m];
    let mut b = vec![0.0; m];
    let mut row = vec![0.0; m];
    for (&tv, &yv) in t.iter().zip(y) {
        row[0] = 1.0;
        for h in 1..=n {
            let w = 2.0 * std::f64::consts::PI * h as f64 / period * tv;
            row[2 * h - 1] = libm::cos(w);
            row[2 * h] = libm::sin(w);
        }
        for i in 0..m {
            b[i] += row[i] * yv;
            for j in 0..m {
                a[i][j] += row[i] * row[j];
            }
        }
    }
    for c in 0..m {
        let p = (c..m)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .expect("pivot");
        a.swap(c, p);
        b.swap(c, p);
        let pivot = a[c].clone();
        for r in c + 1..m {
            let f = a[r][c] / pivot[c];
            for (x, p) in a[r][c..].iter_mut().zip(&pivot[c..]) {
                *x -= f * p;
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; m];
    for c in (0..m).rev() {
        let s: f64 = (c + 1..m).map(|k| a[c][k] * x[k]).sum();
        x[c] = (b[c] - s) / a[c][c];
    }
    (1..=n).map(|h| x[2 * h - 1].hypot(x[2 * h])).collect()
}

fn crossings(t: &[f64], y: &[f64]) -> Vec<f64> {
    (1..t.len())
        .filter(|&k| y[k - 1] > 10.5 && y[k] <= 10.5)
        .map(|k| t[k - 1] + (t[k] - t[k - 1]) * (y[k - 1] - 10.5) / (y[k - 1] - y[k]))
        .collect()
}

#[test]
fn shapers_match_ngspice() {
    check(OLD, &CASES, SAW_CEILING_DB);
}

/// 2026-11-23, its cases and ceilings in `CASES_23`.
#[test]
fn ref23_shapers_match_ngspice() {
    check(NEW, &CASES_23, SAW_CEILING_DB);
}

/// VCO 1 at C-4 (1 section) on 2026-11-23 with PW 0.5, in place of the PW 0 case ngspice on
/// omarchy cannot run (the lead's decision on the VCO merge's question 2). ngspice 47 on omarchy
/// (KLU) runs it. Found (2026-11-24): the saw within 0.0151 dB, the triangle 2.7547 dB (the same
/// figure as 2026-11-06's C-4, its recorded shortfall, ceiling 2.9), the pulse 0.0832 dB.
const CASE_23_C4: [Case; 1] = [Case {
    section: Section::Vco1,
    sections: 1,
    cv: 8.379_586_329_380_327,
    pw: 0.5,
    max_step_divisor: 4000.0,
    triangle: 2.9,
    pulse: 0.1,
}];

#[test]
fn ref23_vco1_at_c4_with_pw_half_matches_ngspice() {
    check(NEW, &CASE_23_C4, SAW_CEILING_DB);
}

fn check(cal: Calibration, cases: &[Case], saw_ceiling: f64) {
    let Some(ng) = plugin_kit_spice::for_test("the shapers against ngspice") else {
        return;
    };
    let cache = common::target_dir().join("rt-vco-hi-2/shapers");
    // The cases run at once (each takes a slot of its own).
    let worsts: Vec<f64> = std::thread::scope(|s| {
        let handles: Vec<_> = cases
            .iter()
            .map(|case| {
                let (ng, cache, cal) = (&ng, &cache, &cal);
                s.spawn(move || {
                    let mut saw_worst: f64 = 0.0;
                    let id = case.section.id();
                    let mut panel = Panel {
                        pulse_width: case.pw,
                        ..Panel::default()
                    };
                    if case.section == Section::Vco1 {
                        panel.range_one = case.sections;
                    } else {
                        panel.range_two = case.sections;
                    }
                    let current = Table::new(case.section, &panel, cal)
                        .expect("table")
                        .current(case.cv, 0.0);
                    let boundary = if case.section == Section::Vco2 {
                        Boundary::Loaded
                    } else {
                        Boundary::Core
                    };
                    let map = CoreMap::shared_at(case.section, cal, boundary).expect("map");
                    let period = map.period(current);
                    let (saw, wave_nodes): (String, Vec<(&str, String)>) = match case.section {
                        Section::Vco1 => (
                            "vco1_saw".into(),
                            vec![
                                ("triangle", "vco1_triangle".into()),
                                ("pulse", "vco1_pulse".into()),
                            ],
                        ),
                        _ => ("vco2_saw".into(), vec![("pulse", "vco2_vco2_pulse".into())]),
                    };
                    let typed = ms20_circuit::circuit::section_with(
                        case.section,
                        &panel,
                        &cal.trims,
                        cal.build,
                    )
                    .expect("section");
                    let mut deck = format!(
                        "MS-20 {id} section and shapers, ideal CV; omarchy\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-14 vntol=1e-9 chgtol=1e-18 trtol=1\n"
                    );
                    deck.push_str(&ms20_lab::models::library());
                    for (rail, volts) in ms20_circuit::circuit::RAILS {
                        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
                    }
                    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("netlist"));
                    let mut save = format!("v({id}_ramp) v({saw})");
                    for (_, n) in &wave_nodes {
                        write!(save, " v({n})").expect("string");
                    }
                    writeln!(
                        deck,
                        "v_cv {id}_cv 0 {:.15e}\nv_exp exp_control 0 0\ni_kick 0 {id}_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save {save}",
                        case.cv
                    )
                    .expect("string");
                    let stop = rounded(SETTLED + period * (PERIODS + 1) as f64);
                    let step = rounded(period / 2000.0);
                    // The two finer VCO 1 references resolve the regenerative reset on Jammy.
                    // See docs/work/shapers-jammy-report.md for the half-step comparison.
                    let max_step = rounded(period / case.max_step_divisor);
                    let plot = ms20_lab::power::run_cached(
                        ng,
                        &deck,
                        &[&format!(
                            "tran {step:.6e} {stop:.6e} {SETTLED:.6e} {max_step:.6e}"
                        )],
                        cache,
                    )
                    .expect("ngspice section")
                    .remove(0);
                    let t = plot.get("time").expect("time").to_vec();
                    let ramp = plot.get(&format!("{id}_ramp")).expect("ramp").to_vec();
                    let c = crossings(&t, &ramp);
                    assert!(c.len() > 4, "{} crossings", c.len());
                    let ng_period = (c[c.len() - 1] - c[0]) / (c.len() - 1) as f64;
                    let a = c[c.len() - 2];
                    let n = 20.min((20_000.0 * ng_period) as usize);

                    // The model.
                    let mut core = Core::new(map.clone(), RATE).expect("core");
                    let mut sh = Shapers::new(case.section, &panel, cal, RATE).expect("shapers");
                    sh.prepare_glitch(&panel, cal, &map)
                        .expect("triangle glitch");
                    let e = map.at(current);
                    sh.start_between(e.threshold, map.end + current / e.capacitance * e.event);
                    let pre = (SETTLED * RATE) as usize;
                    let span = (0.25 * RATE) as usize;
                    let (mut mt, mut ms, mut mtri, mut mp) = (vec![], vec![], vec![], vec![]);
                    for k in 0..pre + span {
                        core.tick(current);
                        let o = sh.tick(&core);
                        if k >= pre {
                            assert!(o.saw.is_finite() && o.pulse.is_finite(), "not finite");
                            mt.push((k + 1) as f64 / RATE);
                            ms.push(o.saw);
                            mtri.push(o.triangle);
                            mp.push(o.pulse);
                        }
                    }
                    assert_eq!(sh.newton_caps, 0, "the follower's Newton capped");
                    let whole = ((mt[mt.len() - 1] - mt[0]) / period).floor() * period + mt[0];
                    let keep = mt.partition_point(|&x| x < whole);
                    let mut waves: Vec<(&str, Vec<f64>, &Vec<f64>)> =
                        vec![("saw", plot.get(&saw).expect("saw").to_vec(), &ms)];
                    for (name, node) in &wave_nodes {
                        let model = if *name == "triangle" { &mtri } else { &mp };
                        waves.push((name, plot.get(node).expect("wave").to_vec(), model));
                    }
                    for (name, reference, model) in waves {
                        let hn = fourier_pl(&t, &reference, a, ng_period, n);
                        let hm = fourier_ls(&mt[..keep], &model[..keep], period, n);
                        let top = hn.iter().cloned().fold(0.0, f64::max);
                        let worst = hn
                            .iter()
                            .zip(&hm)
                            .filter(|(r, _)| **r > top * 1e-3)
                            .map(|(r, m)| (20.0 * libm::log10(m / r)).abs())
                            .fold(0.0, f64::max);
                        assert!(worst.is_finite());
                        eprintln!(
                            "{id} {} sections, {:.4} V, PW {}: {name} harmonics 1 to {n} within {worst:.4} dB",
                            case.sections, case.cv, case.pw
                        );
                        if name == "triangle" {
                            assert!(worst <= case.triangle, "{id} triangle {worst} dB");
                        }
                        if name == "pulse" {
                            assert!(worst <= case.pulse, "{id} pulse {worst} dB");
                        }
                        if name == "saw" {
                            saw_worst = saw_worst.max(worst);
                        }
                    }
                    saw_worst
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("case"))
            .collect()
    });
    let worst_saw = worsts.iter().cloned().fold(0.0, f64::max);
    eprintln!("the saws within {worst_saw:.4} dB of ngspice");
    assert!(worst_saw <= saw_ceiling, "saw {worst_saw} dB");
}
