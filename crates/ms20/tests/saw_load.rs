//! The mixer's load on each saw node (`Shapers::set_saw_load`, the conductance
//! `Mixer::source_loads` gives at VCO 1 LEVEL and VCO 2 LEVEL 10, the heaviest) against ngspice's
//! whole VCO section with that load on its saw node: the saw's harmonics 1 to 20 within the
//! shapers' own guard (0.02 dB), and the same model without the load beyond it (so the check
//! sees the load), VCO 1 at C-3 (2 sections, PW 0.5) and VCO 2 at C-3, on 2026-11-23 and
//! 2026-11-06. The measurement is the shapers test's (`tests/shapers.rs`): ngspice's exact
//! Fourier coefficients of its piecewise-linear record, the model's by least squares over whole
//! periods, after 1 s.

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    mixer::Mixer,
    shapers::Shapers,
    vco_core::{Core, CoreMap},
    vco_expo::Table,
    vco_prep::Boundary,
};
use ms20_circuit::panel::{WaveformOne, WaveformTwo};
use ms20_circuit::{Panel, part::Section};
use std::fmt::Write;

const RATE: f64 = 48_000.0;
const SETTLED: f64 = 1.0;
const PERIODS: usize = 11;
const SAW_CEILING_DB: f64 = 0.02;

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

/// The saw's harmonics of ngspice and of the model at `section` C-3 with load `g` S on the saw
/// node (in the model, `set_saw_load(g_model)`).
fn saw_harmonics(
    cal: &Calibration,
    section: Section,
    g: f64,
    g_model: f64,
) -> (Vec<f64>, Vec<f64>) {
    let ng = plugin_kit_spice::for_test("the saw's load against ngspice").expect("ngspice");
    let cache = common::target_dir().join("rt-voice-audio/saw-load");
    let id = section.id();
    let cv = 4.191_404_469_946_772_5;
    let mut panel = Panel {
        pulse_width: 0.5,
        ..Panel::default()
    };
    if section == Section::Vco1 {
        panel.range_one = 2;
    } else {
        panel.range_two = 2;
    }
    let current = Table::new(section, &panel, cal)
        .expect("table")
        .current(cv, 0.0);
    let boundary = if section == Section::Vco2 {
        Boundary::Loaded
    } else {
        Boundary::Core
    };
    let map = CoreMap::shared_at(section, cal, boundary).expect("map");
    let period = map.period(current);
    let saw = format!("{id}_saw");
    let typed = ms20_circuit::circuit::section_with(section, &panel, &cal.trims, cal.build)
        .expect("section");
    let mut deck = format!(
        "MS-20 {id} section with the mixer's load on its saw, ideal CV; Linux workstation\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-14 vntol=1e-9 chgtol=1e-18 trtol=1\n"
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in ms20_circuit::circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
    }
    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("netlist"));
    if g > 0.0 {
        writeln!(deck, "r_mixer_load {saw} 0 {:.15e}", 1.0 / g).expect("string");
    }
    writeln!(
        deck,
        "v_cv {id}_cv 0 {cv:.15e}\nv_exp exp_control 0 0\ni_kick 0 {id}_ramp PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save v({id}_ramp) v({saw})"
    )
    .expect("string");
    let stop = rounded(SETTLED + period * (PERIODS + 1) as f64);
    let step = rounded(period / 2000.0);
    let plot = ms20_lab::power::run_cached(
        &ng,
        &deck,
        &[&format!(
            "tran {step:.6e} {stop:.6e} {SETTLED:.6e} {step:.6e}"
        )],
        &cache,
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
    let mut core = Core::new(map.clone(), RATE).expect("core");
    let mut sh = Shapers::new(section, &panel, cal, RATE).expect("shapers");
    sh.prepare_glitch(&panel, cal, &map)
        .expect("triangle glitch");
    sh.set_saw_load(g_model);
    let e = map.at(current);
    sh.start_between(e.threshold, map.end + current / e.capacitance * e.event);
    let pre = (SETTLED * RATE) as usize;
    let span = (0.25 * RATE) as usize;
    let (mut mt, mut ms) = (vec![], vec![]);
    for k in 0..pre + span {
        core.tick(current);
        let o = sh.tick(&core);
        if k >= pre {
            assert!(o.saw.is_finite(), "not finite");
            mt.push((k + 1) as f64 / RATE);
            ms.push(o.saw);
        }
    }
    assert_eq!(sh.newton_caps, 0, "the follower's Newton capped");
    let whole = ((mt[mt.len() - 1] - mt[0]) / period).floor() * period + mt[0];
    let keep = mt.partition_point(|&x| x < whole);
    let reference = plot.get(&saw).expect("saw").to_vec();
    (
        fourier_pl(&t, &reference, a, ng_period, n),
        fourier_ls(&mt[..keep], &ms[..keep], period, n),
    )
}

fn worst_db(a: &[f64], b: &[f64]) -> f64 {
    let top = a.iter().cloned().fold(0.0, f64::max);
    a.iter()
        .zip(b)
        .filter(|(r, _)| **r > top * 1e-3)
        .map(|(r, m)| (20.0 * libm::log10(m / r)).abs())
        .fold(0.0, f64::max)
}

fn check(cal: Calibration) {
    if plugin_kit_spice::for_test("the saw's load against ngspice").is_none() {
        return;
    }
    let marks = Panel {
        waveform_one: WaveformOne::Saw,
        waveform_two: WaveformTwo::Saw,
        mixer_one: 10.0,
        mixer_two: 10.0,
        master_tune: 0.0,
        interval: 0.0,
        ..Panel::default()
    };
    let mixer = Mixer::new(&cal, &cal.panel(&marks).expect("panel"), 192_000.0).expect("mixer");
    let loads = mixer.source_loads();
    let results: Vec<(f64, f64)> = std::thread::scope(|s| {
        let hs: Vec<_> = [(Section::Vco1, loads[0]), (Section::Vco2, loads[1])]
            .into_iter()
            .map(|(section, g)| {
                let cal = &cal;
                s.spawn(move || {
                    let (loaded_ng, loaded_model) = saw_harmonics(cal, section, g, g);
                    let (_, unloaded_model) = saw_harmonics(cal, section, g, 0.0);
                    let fit = worst_db(&loaded_ng, &loaded_model);
                    let without = worst_db(&loaded_ng, &unloaded_model);
                    eprintln!(
                        "{} C-3 with {:.4e} S on its saw ({:.1} kohm): model within {fit:.4} dB of ngspice; without the load {without:.4} dB",
                        section.id(),
                        g,
                        1e-3 / g
                    );
                    (fit, without)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("case")).collect()
    });
    for (fit, without) in results {
        assert!(fit.is_finite() && fit <= SAW_CEILING_DB, "{fit} dB");
        // The check sees the load: the model without it misses ngspice beyond the guard.
        assert!(without > SAW_CEILING_DB, "without the load {without} dB");
    }
}

#[test]
fn the_saws_carry_the_mixers_load_on_2026_11_23() {
    check(NEW);
}

#[test]
fn the_saws_carry_the_mixers_load_on_2026_11_06() {
    check(OLD);
}
