//! HI's change of rate (D115, `docs/realtime/fidelity.md`): the path at twice the host's rate
//! and at four times where the high-pass's least damped pair asks, the state carried across.
//! Each figure is held by a ceiling a little above it; every solve must converge.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::rev1::{Controls, Path, Rate, Read, SWITCH_DOWN, SWITCH_UP};
use ms20_circuit::Panel;
use ms20_circuit::circuit::Vca;
use plugin_kit_circuit::over::Half;

const HOST: f64 = 48_000.0;

/// The high-pass alone (the low-pass open, VOLUME 10) at CUTOFF 9.5, its EG depth 3, with EG2
/// rising from 0 to 4 V over half of `seconds` and falling back: its pair passes 22 to 42 kHz.
fn sweep_panel(peak: f64) -> Panel {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak, p.high_pass.eg_depth) = (0.95, peak, 0.3);
    (p.low_pass.cutoff, p.low_pass.peak) = (1.0, 0.0);
    p.volume = 1.0;
    p
}

fn eg2(t: f64, seconds: f64) -> f64 {
    4.0 * (1.0 - (2.0 * t / seconds - 1.0).abs()).max(0.0)
}

/// HI's output, and HI held at twice and at four times, at the time each stands for, with the
/// sample of each change of rate.
struct Run {
    y: [Vec<f64>; 3],
    changes: Vec<usize>,
    to_four: Vec<bool>,
    pairs: Vec<f64>,
    latency: usize,
}

#[derive(Clone, Copy)]
enum Changes {
    Automatic,
    Periodic(usize),
    Scheduled { up: usize, down: usize },
}

fn run_paths(
    cal: Calibration,
    read: Read,
    p: &Panel,
    seconds: f64,
    controls: impl Fn(f64) -> Controls,
    timing: Changes,
) -> Run {
    let k = knots();
    let mut paths: Vec<Path> = (0..3)
        .map(|_| Path::on(cal, read, HOST, Rate::Hi, p, controls(0.0), options()).expect("path"))
        .collect();
    paths[1].force(Some(false));
    paths[2].force(Some(true));
    let n = (seconds * HOST) as usize;
    let lat = paths[0].latency().round() as usize;
    assert!(paths.iter().all(|q| q.latency().round() as usize == lat));
    let mut y: [Vec<f64>; 3] = std::array::from_fn(|_| Vec::with_capacity(n));
    let (mut changes, mut to_four, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen = 0;
    for i in 0..n {
        let t = i as f64 / HOST;
        if i % 16 == 0 {
            for q in &mut paths {
                q.set_controls(controls(t)).expect("controls");
            }
        }
        match timing {
            Changes::Periodic(f) if i % f == 0 => paths[0].force(Some((i / f) % 2 == 1)),
            Changes::Scheduled { up, down } if i == 0 || i == up || i == down => {
                paths[0].force(Some(i == up));
            }
            _ => {}
        }
        let x = drive(&k, t);
        for (j, q) in paths.iter_mut().enumerate() {
            let v = q.process(x);
            assert!(v.is_finite(), "non-finite output at {t}");
            y[j].push(v);
        }
        if paths[0].switches() > seen {
            seen = paths[0].switches();
            // The change's effect reaches the output after the path's latency.
            changes.push(i.saturating_sub(lat));
            to_four.push(paths[0].four());
            pairs.push(paths[0].model.predicted_pairs()[0].unwrap_or(0.0));
        }
    }
    for q in &paths {
        assert_eq!(q.model.total().capped, 0, "capped solves");
    }
    for v in &mut y {
        v.drain(..lat);
    }
    Run {
        y,
        changes,
        to_four,
        pairs,
        latency: lat,
    }
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

/// Each change's effect: HI's difference from HI held at the new rate over 10 to 30 ms after
/// it, dB under the held path's level; and the largest second difference of HI's output within
/// 1 ms after it over the largest in the 10 ms before (a step or click raises it), against the
/// same ratio of the held path.
fn effects(r: &Run) -> Vec<(f64, f64, f64)> {
    let d2 = |x: &[f64], a: usize, b: usize| {
        (a..b)
            .map(|i| (x[i + 1] - 2.0 * x[i] + x[i - 1]).abs())
            .fold(0.0, f64::max)
    };
    r.changes
        .iter()
        .zip(&r.to_four)
        .filter(|&(&i, _)| i > 600 && i + 1500 < r.y[0].len())
        .map(|(&i, &four)| {
            let held = &r.y[if four { 2 } else { 1 }];
            let w = i + 480..i + 1440;
            let diff: Vec<f64> = w.clone().map(|j| r.y[0][j] - held[j]).collect();
            let after_db = 20.0 * (rms(&diff) / rms(&held[w])).log10();
            let jump = d2(&r.y[0], i, i + 48) / d2(&r.y[0], i - 480, i);
            let held_jump = d2(held, i, i + 48) / d2(held, i - 480, i);
            (after_db, jump, held_jump)
        })
        .collect()
}

/// Forced changes every 30 ms at LP 7 PEAK 7 under the takes' drive: after each, HI follows
/// HI held at the new rate, and its output jumps no more than the held path's does.
#[test]
fn hi_rate_change_carries_the_state_without_a_step() {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = (0.0, 0.0);
    (p.low_pass.cutoff, p.low_pass.peak) = (0.7, 0.7);
    p.volume = 1.0;
    let r = run_paths(
        OLD,
        Read::SignalOut,
        &p,
        0.3,
        |_| Controls::default(),
        Changes::Periodic(1440),
    );
    let e = effects(&r);
    assert!(e.len() >= 6, "{} changes", e.len());
    for (i, (after, jump, held)) in e.iter().enumerate() {
        eprintln!(
            "change {i}: from the held rate {after:.1} dB after 10 ms; second difference {jump:.3} (held {held:.3})"
        );
    }
    let after = e.iter().map(|x| x.0).fold(f64::NEG_INFINITY, f64::max);
    let excess = e
        .iter()
        .map(|x| x.1 - x.2)
        .fold(f64::NEG_INFINITY, f64::max);
    eprintln!("largest: {after:.1} dB; second difference over the held path's by {excess:.4}");
    // Found -99.2 dB and 0.0043.
    assert!(after < -95.0 && excess < 0.01, "{after} {excess}");
}

/// The same forced changes on the 2026-11-23 calibration, at SIGNAL OUT through the low-pass
/// joined to the KLM-307's VCA. Found -91.3 dB and 0.0097: between 2026-11-06's -99.2 dB at
/// SIGNAL OUT and the -84.6 dB both builds give at LP OUT, because the KLM-307's VCA passes what
/// the change leaves at LP OUT that the early stage rolls off (relative to 1 kHz, about 10 dB more
/// at 30 kHz and 15 dB more at 1 Hz). The ceiling is the node's and the circuit's, -90 dB.
#[test]
fn ref23_hi_rate_change_carries_the_state_without_a_step() {
    let mut p = Panel::default();
    (p.high_pass.cutoff, p.high_pass.peak) = (0.0, 0.0);
    (p.low_pass.cutoff, p.low_pass.peak) = (0.7, 0.7);
    p.volume = 1.0;
    let r = run_paths(
        NEW,
        Read::SignalOut,
        &p,
        0.3,
        |_| Controls::default(),
        Changes::Periodic(1440),
    );
    let e = effects(&r);
    assert!(e.len() >= 6, "{} changes", e.len());
    let after = e.iter().map(|x| x.0).fold(f64::NEG_INFINITY, f64::max);
    let excess = e
        .iter()
        .map(|x| x.1 - x.2)
        .fold(f64::NEG_INFINITY, f64::max);
    eprintln!(
        "2026-11-23, SIGNAL OUT: largest {after:.1} dB; second difference over the held path's by {excess:.4}"
    );
    assert!(after < -90.0 && excess < 0.01, "{after} {excess}");
}

/// Both calibrations' paths read SIGNAL OUT at HI and at a fixed rate, and LP OUT stays
/// selectable.
#[test]
fn signal_out_renders_on_both_calibrations() {
    let p = Panel::default();
    let c = Controls::default();
    let o = options();
    for cal in [OLD, NEW] {
        for rate in [Rate::Hi, Rate::Fixed(4)] {
            let mut path = Path::on(cal, Read::SignalOut, HOST, rate, &p, c, o).expect("path");
            assert_eq!(path.read(), Read::SignalOut);
            let mut peak = 0.0f64;
            for i in 0..4800 {
                let y = path.process(0.3 * (std::f64::consts::TAU * 500.0 * i as f64 / HOST).sin());
                assert!(y.is_finite());
                peak = peak.max(y.abs());
            }
            assert!(peak > 1e-3, "{peak}");
            assert_eq!(path.model.total().capped, 0);
        }
        let path = Path::on(cal, Read::LpOut, HOST, Rate::Fixed(4), &p, c, o).expect("LP OUT");
        assert_eq!(path.read(), Read::LpOut);
    }
}

/// The high-pass swept through the threshold at PEAK 7 and PEAK 10: HI changes rate where the
/// predicted pair crosses it, once up and once down. At PEAK 7 it follows HI held at the new rate
/// with no step. At PEAK 10, oscillating, the two rates' oscillations hold different means inside
/// the filter (63 mV at its gain stage), so a change leaves a step that the coupling capacitors
/// take tens of milliseconds to remove. The automatic sweep keeps its 0.19 V ceiling for
/// that thump. The forced offsets exercise the immediate handoff at different sample phases.
#[test]
fn hi_rate_follows_the_high_pass_pair_through_a_sweep() {
    for peak in [0.7, 1.0] {
        let seconds = 1.0;
        let r = run_paths(
            OLD,
            Read::SignalOut,
            &sweep_panel(peak),
            seconds,
            |t| Controls {
                eg2_vcf: eg2(t, seconds),
                ..Controls::default()
            },
            Changes::Automatic,
        );
        eprintln!(
            "PEAK {}: changes at {:?} s, to four {:?}, the pair {:?} Hz",
            peak * 10.0,
            r.changes
                .iter()
                .map(|&i| i as f64 / HOST)
                .collect::<Vec<_>>(),
            r.to_four,
            r.pairs
        );
        assert_eq!(r.to_four, [true, false], "one change up and one down");
        assert!(r.pairs[0] >= SWITCH_UP && r.pairs[1] < SWITCH_DOWN);
        let largest = |y: &[f64]| y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let (span, held2, held4) = (
            &r.y[0][r.changes[0]..r.changes[1] + 2400],
            &r.y[1][r.changes[0]..r.changes[1] + 2400],
            &r.y[2][r.changes[0]..r.changes[1] + 2400],
        );
        for (i, (after, jump, held)) in effects(&r).iter().enumerate() {
            eprintln!(
                "  change {i}: from the held rate {after:.1} dB after 10 ms; second difference {jump:.3} (held {held:.3})"
            );
        }
        eprintln!(
            "  largest output from the first change to 50 ms after the second: HI {:.4} V, held at twice {:.4}, at four times {:.4}",
            largest(span),
            largest(held2),
            largest(held4)
        );
        let e = effects(&r);
        assert_eq!(e.len(), 2);
        if peak < 0.9 {
            // Found -74.9 dB, and no jump over the held path's.
            assert!(e.iter().all(|x| x.0 < -70.0 && x.1 <= x.2 + 0.01), "{e:?}");
        } else {
            assert!(largest(span) < 0.19, "{}", largest(span));
            assert!(e.iter().all(|x| x.1 < 11.0), "{e:?}");
            check_switch_phases(&r);
        }
    }
}

fn check_switch_phases(automatic: &Run) {
    let [up, down] = std::array::from_fn(|j| automatic.changes[j] + automatic.latency);
    let seconds = 1.0;
    for (direction, to_four) in [true, false].into_iter().enumerate() {
        // Move only the edge under study. The three-sample pattern on the rising sweep
        // repeats several times within this 0.5 ms interval.
        for offset in 0..24 {
            let timing = Changes::Scheduled {
                up: up + if to_four { offset } else { 0 },
                down: down + if to_four { 0 } else { offset },
            };
            let r = run_paths(
                OLD,
                Read::SignalOut,
                &sweep_panel(1.0),
                seconds,
                |t| Controls {
                    eg2_vcf: eg2(t, seconds),
                    ..Controls::default()
                },
                timing,
            );
            assert_eq!(r.to_four, [true, false]);
            assert_eq!(r.changes[direction], automatic.changes[direction] + offset);
            let e = effects(&r);
            assert_eq!(e.len(), 2);
            let (_, jump, held) = e[direction];
            eprintln!(
                "to 4x {to_four}, offset {offset}: second difference {jump:.3}, held {held:.3}"
            );
            assert!(jump < 11.0, "to 4x {to_four}, offset {offset}: {jump}");
        }
    }
}

/// The two sweeps against ngspice 47: each output band-limited to 48 kHz as the path is (the
/// kit's decimator, twice, from 192 kHz), each 10 ms window's level against ngspice's.
#[test]
fn hi_rate_change_sweep_follows_ngspice() {
    rate_change_sweep(OLD, Read::SignalOut);
}

/// The same sweeps on the 2026-11-23 calibration, at SIGNAL OUT, with 2026-11-06's ceilings at
/// PEAK 7. At PEAK 10 D117's recorded shortfall is 36.3 dB here (34.4 on 2026-11-06): the
/// high-pass's oscillation above the band, which no rate follows, reaches SIGNAL OUT through the
/// KLM-307's wider VCA (about 10 dB more at 30 kHz); ceiling 37 dB.
#[test]
fn ref23_hi_rate_change_sweep_follows_ngspice() {
    rate_change_sweep(NEW, Read::SignalOut);
}

fn rate_change_sweep(cal: Calibration, read: Read) {
    let Some(ng) = ngspice() else { return };
    let k = knots();
    let seconds = 1.0;
    let (v, sweep_ceiling) = match read {
        Read::LpOut => ("v(lp_out)", 1.25),
        Read::SignalOut => ("v(signal_output)", 1.0),
        Read::HpOut => panic!("this sweep qualifies LP OUT and SIGNAL OUT"),
    };
    for peak in [0.7, 1.0] {
        let p = sweep_panel(peak);
        let base = deck(cal, &p, &pwl(&k, 1.0), "", &[v]);
        let fixture = "v_fixture_filter_envelope eg2_vcf 0 0";
        assert_eq!(base.matches(fixture).count(), 1);
        let d = base.replace(
            fixture,
            "v_fixture_filter_envelope eg2_vcf 0 PWL(0 0 0.5 4 1 0)",
        );
        let reference = run(&ng, &d, "tran 1u 1 0 1u", ["time", v]);
        // ngspice at 192 kHz (linear between its points), decimated twice.
        let (mut h1, mut h2) = (Half::new(), Half::new());
        let mut j = 1;
        let mut at = |t: f64| {
            while j < reference.len() - 1 && reference[j][0] <= t {
                j += 1;
            }
            let (a, b) = (reference[j - 1], reference[j]);
            a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0])
        };
        let n = (seconds * HOST) as usize;
        let ng48: Vec<f64> = (0..n)
            .map(|i| {
                let s: [f64; 4] = std::array::from_fn(|q| at((4 * i + q) as f64 / (4.0 * HOST)));
                h2.push(h1.push(s[0], s[1]), h1.push(s[2], s[3]))
            })
            .collect();
        let delay = (h1.delay() as f64 / 2.0 + h2.delay() as f64).round() as usize;
        let r = run_paths(
            cal,
            read,
            &p,
            seconds,
            |t| Controls {
                eg2_vcf: eg2(t, seconds),
                ..Controls::default()
            },
            Changes::Automatic,
        );
        let mut worst = [0.0f64; 3];
        let mut levels = (f64::INFINITY, 0.0f64);
        for w in 5..(seconds / 0.01) as usize - 2 {
            let span = w * 480..(w + 1) * 480;
            let g = rms(&ng48[span.start + delay..span.end + delay]);
            levels = (levels.0.min(g), levels.1.max(g));
            for (c, y) in r.y.iter().enumerate() {
                worst[c] = worst[c].max((20.0 * (rms(&y[span.clone()]) / g).log10()).abs());
            }
        }
        eprintln!(
            "{v}, PEAK {}: ngspice's 10 ms windows {:.2e} to {:.2e} V; levels against ngspice within {:.2} dB (HI), {:.2} (held at twice), {:.2} (held at four times)",
            peak * 10.0,
            levels.0,
            levels.1,
            worst[0],
            worst[1],
            worst[2]
        );
        // Found 0.95 dB at PEAK 7. At PEAK 10 the filter oscillates above the band (33 kHz in
        // ngspice, locked to the step at either rate) and no rate follows ngspice's level (34.4
        // dB, 32.9 held at twice, 20.4 at four times): a recorded shortfall, held at its size.
        let ceiling = if peak < 0.9 {
            sweep_ceiling
        } else if cal.build.vca == Vca::Klm307 {
            37.0
        } else {
            35.0
        };
        assert!(worst[0] < ceiling, "{worst:?}");
    }
}
