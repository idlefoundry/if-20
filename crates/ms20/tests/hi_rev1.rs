//! The REV 1 filters and VCA at HI (`ms20::hi::rev1`) against ngspice 47 on the lab's own bench
//! (`docs/realtime/fidelity.md`, "HI: the REV 1 filters from their own equations"). Each figure
//! is held by a ceiling a little above it, so a regression fails; every solve must converge.
mod common;

use common::*;
use ms20::hi::rev1::{Controls, Rev1};
use ms20_circuit::Panel;

const NATIVE: f64 = 192_000.0;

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

/// The model driven by the period times `scale` at the native rate to `stop`, rows of
/// `[t, mixed, lp_out, signal_output]` from `stop - 0.2 s`.
fn model_drive(panel: &Panel, scale: f64, stop: f64) -> (Vec<[f64; 4]>, ms20::hi::rev1::Counters) {
    let k = knots();
    let rate = native();
    let mut m = Rev1::new(rate, panel, Controls::default()).expect("model");
    let mut rows = Vec::new();
    for n in 1..=(stop * rate).round() as usize {
        let t = n as f64 / rate;
        let x = scale * drive(&k, t);
        let y = m.step(x);
        assert!(y.iter().all(|v| v.is_finite()), "non-finite output at {t}");
        if t >= stop - 0.2 - 2e-4 {
            rows.push([t, x, y[1], y[2]]);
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
    /// Ceilings, dB: the drive's own resampling, LP OUT, SIGNAL OUT.
    ceilings: [f64; 3],
}

const CASES: [Case; 5] = [
    Case {
        name: "default panel, drive 1",
        hp: (0.5, 0.0),
        lp: (0.5, 0.0),
        volume: 0.5,
        scale: 1.0,
        ceilings: [1.0, 1.0, 1.0],
    },
    Case {
        name: "HP 0, LP 7 PEAK 7, drive 1",
        hp: (0.0, 0.0),
        lp: (0.7, 0.7),
        volume: 1.0,
        scale: 1.0,
        ceilings: [1.0, 1.0, 1.0],
    },
    Case {
        name: "HP 3 PEAK 7, LP 6 PEAK 7, drive 2",
        hp: (0.3, 0.7),
        lp: (0.6, 0.7),
        volume: 1.0,
        scale: 2.0,
        ceilings: [1.0, 1.0, 1.0],
    },
    Case {
        name: "HP 0, LP 5 PEAK 10, drive 2",
        hp: (0.0, 0.0),
        lp: (0.5, 1.0),
        volume: 1.0,
        scale: 2.0,
        ceilings: [1.0, 1.0, 1.0],
    },
    Case {
        name: "both CUTOFF and PEAK 10, drive 2",
        hp: (1.0, 1.0),
        lp: (1.0, 1.0),
        volume: 1.0,
        scale: 2.0,
        ceilings: [1.0, 1.0, 1.0],
    },
];

#[test]
fn harmonics_at_the_takes_drive_match_ngspice() {
    let Some(ng) = ngspice() else { return };
    let k = knots();
    let stop = 0.45;
    let mut failures = Vec::new();
    std::thread::scope(|s| {
        let handles: Vec<_> = CASES
            .iter()
            .map(|c| {
                let (ng, k) = (&ng, &k);
                s.spawn(move || {
                    let p = panel(c.hp, c.lp, c.volume);
                    let deck = deck(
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
                    let (rows, n) = model_drive(&p, c.scale, stop);
                    (reference, rows, n)
                })
            })
            .collect();
        for (c, h) in CASES.iter().zip(handles) {
            let (reference, rows, n) = h.join().expect("case");
            assert_eq!(n.capped, 0, "{}: capped solves {n:?}", c.name);
            let a = resample(&rows, stop - 0.2).expect("model window");
            let b = resample(&reference, stop - 0.2).expect("ngspice window");
            let mut line = format!(
                "{}: iterations {:.3} a solve, most {};",
                c.name,
                n.iterations as f64 / n.steps as f64,
                n.most
            );
            for (i, name) in ["mixed", "lp_out", "signal_output"].iter().enumerate() {
                let ha = harmonics(&a[i], f0(&k)).expect("model harmonics");
                let hb = harmonics(&b[i], f0(&k)).expect("ngspice harmonics");
                let w = worst_db(&ha, &hb);
                line.push_str(&format!(
                    " {name} {w:.6} dB (h1 {:.6} / {:.6})",
                    ha[0], hb[0]
                ));
                if std::env::var_os("MS20_HI_DETAIL").is_some() {
                    let d: Vec<String> = ha
                        .iter()
                        .zip(&hb)
                        .map(|(a, b)| format!("{:+.4}", 20.0 * (a / b).log10()))
                        .collect();
                    line.push_str(&format!("\n    {name}: {}", d.join(" ")));
                }
                if w > c.ceilings[i] {
                    failures.push(format!("{} {name}: {w} dB > {}", c.name, c.ceilings[i]));
                }
            }
            eprintln!("{line}");
        }
    });
    assert!(failures.is_empty(), "{failures:#?}");
}
