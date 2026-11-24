//! The ring modulator at HI (`ms20::hi::ring`) against ngspice 47 on the ring section as drawn
//! (`.temp 25`, the lab's cards): its thresholds and output levels against ngspice's DC sweeps,
//! and its output's harmonics 1 to 20 against ngspice's transient with both comparators' outputs
//! driven as the comparators make them (trapezoids between their clamps at their slew), at
//! several interval pairs and duties, on 2026-11-23 and 2026-11-06. Without ngspice: the VCOs'
//! shapers report each crossing of a watched level once, at its place, and watching changes none
//! of their outputs.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::pitch::PitchPath;
use ms20::hi::ring::{Character, Ring};
use ms20::hi::shapers::Crossings;
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, circuit};
use plugin_kit_spice::Ngspice;
use std::fmt::Write;

fn deck_head(cal: &Calibration) -> String {
    let mut s = String::from("MS-20 ring modulator at HI against ngspice\n.temp 25\n");
    s.push_str(&ms20_lab::models::library());
    for (name, v) in circuit::RAILS {
        writeln!(s, "v_rail_{name} {name} 0 {v}").expect("string");
    }
    let parts = circuit::section_with(Section::Ring, &Panel::default(), &cal.trims, cal.build)
        .expect("ring");
    s.push_str(&ms20_lab::netlist::elements(&parts).expect("elements"));
    s
}

/// The thresholds against ngspice's DC sweeps (each input swept 1 mV at a time near its
/// threshold, the other at its clamp), and the output's levels with no load and with the mixer's
/// VCO 2 LEVEL at marks 10 and 5 (its load as `Mixer::source_loads` gives it).
#[test]
fn thresholds_and_levels_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    for cal in [NEW, OLD] {
        let c = Character::of(&cal).expect("character");
        let mut worst = 0.0f64;
        for i in 0..2 {
            for other in 0..2 {
                let th = c.thresholds[i][other];
                let o = 1 - i;
                let mut d = deck_head(&cal);
                writeln!(
                    d,
                    "v_in_{i} {} 0 DC 0\nv_in_{o} {} 0 DC {:.9}",
                    ms20::hi::ring::INPUTS[i],
                    ms20::hi::ring::INPUTS[o],
                    c.rails[o][other]
                )
                .expect("string");
                d.push_str(".save ring_ring_logic\n");
                let sweep = format!("dc v_in_{i} {:.6} {:.6} 1e-5", th - 0.02, th + 0.02);
                let plots = ms20_lab::power::run_cached(&ng, &d, &[&sweep], &cache()).expect("dc");
                let x = plots[0].real[0].clone();
                let y = plots[0].get("ring_ring_logic").expect("logic").to_vec();
                assert!(x.len() > 1000 && x.len() == y.len());
                let k = (1..y.len())
                    .find(|&k| (y[k - 1] - 7.5) * (y[k] - 7.5) <= 0.0)
                    .expect("ngspice's gates switch within 20 mV of the model's threshold");
                let at = x[k - 1] + (7.5 - y[k - 1]) / (y[k] - y[k - 1]) * (x[k] - x[k - 1]);
                eprintln!(
                    "input {} with the other {}: model {th:.6} V, ngspice {at:.6} V",
                    i + 1,
                    ["low", "high"][other]
                );
                worst = worst.max((at - th).abs());
            }
        }
        assert!(worst < 1e-3, "thresholds: {worst} V");
        // Levels.
        let mixer_panel = |mark: f64| {
            cal.panel(&Panel {
                waveform_two: ms20_circuit::panel::WaveformTwo::Ring,
                mixer_two: mark,
                master_tune: 0.0,
                interval: 0.0,
                ..Panel::default()
            })
            .expect("panel")
        };
        let mut ring = Ring::new(&cal, 48_000.0).expect("ring");
        let mut worst = 0.0f64;
        for mark in [None, Some(10.0), Some(5.0)] {
            let g = match mark {
                None => 0.0,
                Some(m) => ms20::hi::mixer::Mixer::new(&cal, &mixer_panel(m), 192_000.0)
                    .expect("mixer")
                    .source_loads()[1],
            };
            ring.set_load(g);
            for high in [false, true] {
                // The gates' output high: exactly one input high.
                let mut d = deck_head(&cal);
                writeln!(
                    d,
                    "v_in_0 {} 0 DC {:.9}\nv_in_1 {} 0 DC {:.9}",
                    ms20::hi::ring::INPUTS[0],
                    c.rails[0][usize::from(high)],
                    ms20::hi::ring::INPUTS[1],
                    c.rails[1][0]
                )
                .expect("string");
                if g > 0.0 {
                    writeln!(d, "r_load ring_wave 0 {:.12e}", 1.0 / g).expect("string");
                }
                d.push_str(".save ring_wave\n");
                let plots = ms20_lab::power::run_cached(&ng, &d, &["op"], &cache()).expect("op");
                let v = plots[0].get("ring_wave").expect("ring_wave")[0];
                let m = ring.levels[usize::from(high)];
                eprintln!(
                    "load {g:.3e} S, gates' output {}: model {m:.7} V, ngspice {v:.7} V",
                    ["low", "high"][usize::from(high)]
                );
                assert!(v.is_finite() && m.is_finite());
                worst = worst.max((m - v).abs());
            }
        }
        assert!(worst < 1e-5, "levels: {worst} V");
    }
}

/// A comparator's output as it makes it: a trapezoid of period `period`, high for `duty` of it
/// (from each rising ramp's start to the falling ramp's start), from `phase` s, between `rails`
/// at `slew`.
#[derive(Clone, Copy)]
struct Trapezoid {
    period: f64,
    duty: f64,
    phase: f64,
    rails: [f64; 2],
    slew: f64,
}

impl Trapezoid {
    fn ramp(&self) -> f64 {
        (self.rails[1] - self.rails[0]) / self.slew
    }

    fn at(&self, t: f64) -> f64 {
        let u = (t - self.phase).rem_euclid(self.period);
        let (r, hi) = (self.ramp(), self.duty * self.period);
        if u < r {
            self.rails[0] + self.slew * u
        } else if u < hi {
            self.rails[1]
        } else if u < hi + r {
            self.rails[1] - self.slew * (u - hi)
        } else {
            self.rails[0]
        }
    }

    /// Its crossings of `levels` over `[0, end)`: (time, level index, rising), in time order.
    fn crossings(&self, levels: [f64; 2], end: f64) -> Vec<(f64, usize, bool)> {
        let mut out = Vec::new();
        let first = ((0.0 - self.phase) / self.period).floor() as i64 - 1;
        let mut k = first;
        loop {
            let start = self.phase + k as f64 * self.period;
            if start > end {
                break;
            }
            for (j, l) in levels.iter().enumerate() {
                let up = start + (l - self.rails[0]) / self.slew;
                let down = start + self.duty * self.period + (self.rails[1] - l) / self.slew;
                for (t, rising) in [(up, true), (down, false)] {
                    if (0.0..end).contains(&t) {
                        out.push((t, j, rising));
                    }
                }
            }
            k += 1;
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    fn pwl(&self, end: f64) -> String {
        let mut s = String::from("PWL(");
        let mut k = ((0.0 - self.phase) / self.period).floor() as i64 - 1;
        let mut pts = vec![(0.0, self.at(0.0))];
        loop {
            let start = self.phase + k as f64 * self.period;
            if start > end {
                break;
            }
            let r = self.ramp();
            let hi = start + self.duty * self.period;
            for (t, v) in [
                (start, self.rails[0]),
                (start + r, self.rails[1]),
                (hi, self.rails[1]),
                (hi + r, self.rails[0]),
            ] {
                if t > pts.last().expect("points").0 && t < end {
                    pts.push((t, v));
                }
            }
            k += 1;
        }
        pts.push((end, self.at(end)));
        for (t, v) in pts {
            write!(s, "\n+ {t:.15e} {v:.12e}").expect("string");
        }
        s.push(')');
        s
    }
}

/// The model's output at `rate` for the two trapezoids over `[0, end)`, sample `n` at the end of
/// sample `n` less the band-limiting latency.
fn model(cal: &Calibration, rate: f64, a: &Trapezoid, b: &Trapezoid, end: f64) -> Vec<f64> {
    let mut ring = Ring::new(cal, rate).expect("ring");
    ring.start(a.at(0.0), b.at(0.0));
    let ca = a.crossings(ring.thresholds(0), end);
    let cb = b.crossings(ring.thresholds(1), end);
    let n = (end * rate) as usize;
    let h = 1.0 / rate;
    let (mut ia, mut ib) = (0, 0);
    let mut out = Vec::with_capacity(n);
    let fill = |list: &[(f64, usize, bool)], i: &mut usize, k: usize| -> Crossings {
        let mut c = Crossings::default();
        while *i < list.len() && list[*i].0 < (k + 1) as f64 * h {
            let (t, j, rising) = list[*i];
            let at = t / h - k as f64;
            c.at[c.count] = at;
            c.level[c.count] = j as u8;
            c.rising[c.count] = rising;
            c.count += 1;
            *i += 1;
        }
        c
    };
    for k in 0..n {
        let x = fill(&ca, &mut ia, k);
        let y = fill(&cb, &mut ib, k);
        out.push(ring.step(&x, &y));
    }
    assert_eq!(ring.dropped, 0);
    out
}

/// Harmonics 1 to 20 of `f0` of ngspice's output over `[t0, t1]` as the circuit has them: the
/// Fourier integral of its piecewise-linear waveform (its own time points, dense at each edge)
/// under a Hann window, the mean removed, as `harmonics_at` takes a sampled signal's. Resampling
/// onto a uniform grid first would point-sample each edge and move it by up to a grid step.
fn harmonics_continuous(rows: &[[f64; 2]], t0: f64, t1: f64, f0: f64) -> [f64; 20] {
    let at = |t: f64| -> f64 {
        let k = rows.partition_point(|r| r[0] < t).clamp(1, rows.len() - 1);
        let (a, b) = (rows[k - 1], rows[k]);
        a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0])
    };
    let mut pts: Vec<(f64, f64)> = vec![(t0, at(t0))];
    pts.extend(
        rows.iter()
            .filter(|r| r[0] > t0 && r[0] < t1)
            .map(|r| (r[0], r[1])),
    );
    pts.push((t1, at(t1)));
    // Subdivide long segments so the window and the exponential are well resolved.
    let mut fine = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = ((b.0 - a.0) / 2e-7).ceil().max(1.0) as usize;
        for j in 1..=n {
            let f = j as f64 / n as f64;
            fine.push((a.0 + f * (b.0 - a.0), a.1 + f * (b.1 - a.1)));
        }
    }
    let len = t1 - t0;
    let w = |t: f64| 0.5 - 0.5 * (std::f64::consts::TAU * (t - t0) / len).cos();
    let trap = |g: &dyn Fn(f64, f64) -> f64| -> f64 {
        fine.windows(2)
            .map(|p| 0.5 * (g(p[0].0, p[0].1) + g(p[1].0, p[1].1)) * (p[1].0 - p[0].0))
            .sum()
    };
    let mean = trap(&|_, v| v) / len;
    let sum = trap(&|t, _| w(t));
    std::array::from_fn(|h| {
        let om = std::f64::consts::TAU * (h + 1) as f64 * f0;
        let re = trap(&|t, v| (v - mean) * w(t) * (om * (t - t0)).cos());
        let im = trap(&|t, v| (v - mean) * w(t) * (om * (t - t0)).sin());
        2.0 * re.hypot(im) / sum
    })
}

/// The harmonics 1 to 20 of `f0` of the model at `rate` and of ngspice, each over the same 0.2 s
/// from `start`: the largest difference over the harmonics within 60 dB of the strongest, and
/// how many were left out.
fn compare(
    ng: &Ngspice,
    cal: &Calibration,
    rate: f64,
    f0: f64,
    a: Trapezoid,
    b: Trapezoid,
) -> (f64, usize) {
    let end = 0.3;
    let start = 0.05;
    let mut d = deck_head(cal);
    writeln!(
        d,
        "v_in_0 {} 0 {}\nv_in_1 {} 0 {}",
        ms20::hi::ring::INPUTS[0],
        a.pwl(end),
        ms20::hi::ring::INPUTS[1],
        b.pwl(end)
    )
    .expect("string");
    d.push_str(".save ring_wave\n");
    // The reference converged at the edges (the convergence study, f0 110 Hz at 3:2 on
    // 2026-11-23): ngspice's defaults with a 1 us step leave the edges' timing up to 0.39 dB
    // off in the even harmonics; RELTOL 1e-6 with Gear's second order at 200 ns and at 50 ns
    // agree with each other and with the model within 0.0006 dB.
    d.push_str(".options reltol=1e-6 method=gear maxord=2\n");
    let rows = run(
        ng,
        &d,
        &format!("tran 200n {end} 0 200n"),
        ["time", "ring_wave"],
    );
    // The model's sample k is the value at (k + 1 - latency) / rate.
    let lat = ms20::hi::vco_core::Blep::LATENCY;
    let n = (0.2 * rate).round() as usize;
    let k0 = (start * rate).round() as usize + lat - 1;
    let t0 = (k0 + 1 - lat) as f64 / rate;
    let t1 = t0 + (n - 1) as f64 / rate;
    let reference = harmonics_continuous(&rows, t0, t1, f0);
    let m = model(cal, rate, &a, &b, end);
    let own = harmonics_at(&m[k0..k0 + n], rate, f0).expect("model harmonics");
    let top = reference.iter().copied().fold(0.0, f64::max);
    let mut worst = 0.0f64;
    let mut left = 0;
    let mut diffs = Vec::new();
    for (r, o) in reference.iter().zip(&own) {
        if *r < top * 1e-3 {
            left += 1;
            diffs.push(f64::NAN);
            continue;
        }
        let d = 20.0 * (o / r).log10();
        diffs.push(d);
        worst = worst.max(d.abs());
    }
    if std::env::var("MS20_RING_DETAIL").is_ok() {
        eprintln!(
            "  per harmonic, dB: {:?}",
            diffs.iter().map(|d| format!("{d:+.4}")).collect::<Vec<_>>()
        );
    }
    (worst, left)
}

fn harmonics_on(cal: Calibration) {
    let Some(ng) = ngspice() else { return };
    let c = Character::of(&cal).expect("character");
    let mut worst = 0.0f64;
    for f0 in [110.0, 440.0] {
        // (VCO 1's multiple of f0, its duty; VCO 2's multiple, its duty: square in RING).
        for (m1, d1, m2) in [
            (3.0, 0.5, 2.0),
            (5.0, 0.5, 4.0),
            (2.0, 0.5, 1.0),
            (1.0, 0.3, 3.0),
            (4.0, 0.2, 5.0),
        ] {
            let a = Trapezoid {
                period: 1.0 / (m1 * f0),
                duty: d1,
                phase: 0.13e-3,
                rails: c.rails[0],
                slew: c.slew[0],
            };
            let b = Trapezoid {
                period: 1.0 / (m2 * f0),
                duty: 0.5,
                phase: 0.71e-3,
                rails: c.rails[1],
                slew: c.slew[1],
            };
            for rate in [48_000.0, 192_000.0] {
                let (w, left) = compare(&ng, &cal, rate, f0, a, b);
                eprintln!(
                    "{} f0 {f0} Hz, VCO 1 x{m1} at duty {d1}, VCO 2 x{m2}, at {rate} Hz: {w:.4} dB ({left} harmonics below -60 dB left out)",
                    if cal == NEW {
                        "2026-11-23"
                    } else {
                        "2026-11-06"
                    }
                );
                assert!(w.is_finite());
                worst = worst.max(w);
            }
        }
    }
    eprintln!("worst {worst:.4} dB");
    assert!(worst < 0.05, "{worst} dB");
}

#[test]
fn harmonics_against_ngspice_on_2026_11_23() {
    harmonics_on(NEW);
}

#[test]
fn harmonics_against_ngspice_on_2026_11_06() {
    harmonics_on(OLD);
}

/// The shapers report each crossing of a watched level once and in order, consistent with the
/// comparator's output at the samples' ends, and watching changes none of their outputs; with
/// VCO 2 at RING (its comparator a square) on both builds.
#[test]
fn the_shapers_report_their_crossings() {
    for cal in [NEW, OLD] {
        let panel = Panel {
            waveform_two: ms20_circuit::panel::WaveformTwo::Ring,
            pulse_width: 0.4,
            ..Panel::default()
        };
        let rate = 48_000.0;
        let mut watched = PitchPath::new(&panel, &cal, rate)
            .expect("path")
            .with_shapers(&panel, &cal, rate)
            .expect("shapers");
        let mut plain = watched.clone();
        let ring = Ring::new(&cal, rate).expect("ring");
        {
            let sh = watched.shapers_mut().expect("shapers");
            sh[0].watch(ring.thresholds(0));
            sh[1].watch(ring.thresholds(1));
        }
        for p in [&mut watched, &mut plain] {
            p.key(36);
        }
        let mut counts = [0usize; 2];
        let mut last = [0.0f64; 2];
        {
            let sh = watched.shapers_mut().expect("shapers");
            for k in 0..2 {
                last[k] = sh[k].comparator_output();
            }
        }
        for _ in 0..(0.3 * rate) as usize {
            let a = watched.tick_outputs();
            let b = plain.tick_outputs();
            for k in 0..2 {
                for (x, y) in [(a[k].saw, b[k].saw), (a[k].pulse, b[k].pulse)] {
                    assert!(x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()));
                }
            }
            let sh = watched.shapers_mut().expect("shapers");
            for k in 0..2 {
                let now = sh[k].comparator_output();
                let c = *sh[k].crossings();
                assert_eq!(c.dropped, 0);
                for j in 0..2 {
                    let level = ring.thresholds(k)[j];
                    let was = last[k] > level;
                    let is = now > level;
                    let ups = (0..c.count)
                        .filter(|&i| c.level[i] as usize == j && c.rising[i])
                        .count();
                    let downs = (0..c.count)
                        .filter(|&i| c.level[i] as usize == j && !c.rising[i])
                        .count();
                    // Net crossings match the change across the sample, alternating.
                    assert_eq!(
                        ups as i64 - downs as i64,
                        i64::from(is) - i64::from(was),
                        "VCO {} level {j}",
                        k + 1
                    );
                    counts[k] += ups + downs;
                }
                for i in 1..c.count {
                    assert!(c.at[i] >= c.at[i - 1] && (0.0..=1.0).contains(&c.at[i]));
                }
                last[k] = now;
            }
        }
        eprintln!("crossings seen: VCO 1 {}, VCO 2 {}", counts[0], counts[1]);
        assert!(counts[0] > 20 && counts[1] > 20);
    }
}

/// Each input's delay, rising and falling, with the other low and high, against ngspice's
/// transient of a ramp through the threshold at the comparator's slew (1 ns steps, RELTOL 1e-6):
/// the gates' output crossing mid-rail after the input crosses its threshold, within 2 ns.
#[test]
fn delays_against_ngspice() {
    let Some(ng) = ngspice() else { return };
    let cal = NEW;
    let c = Character::of(&cal).expect("character");
    let mut worst = 0.0f64;
    for i in 0..2 {
        for other in 0..2 {
            for dir in 0..2 {
                let o = 1 - i;
                let th = c.thresholds[i][other];
                let sign = if dir == 1 { 1.0 } else { -1.0 };
                let window = 1.5;
                let t_cross = 1e-6 + window / c.slew[i];
                let end = 1e-6 + 2.0 * window / c.slew[i];
                let mut d = deck_head(&cal);
                writeln!(
                    d,
                    ".options reltol=1e-6 method=gear maxord=2\nv_in_{i} {} 0 PWL(0 {:.9} 1u {:.9} {end:.9e} {:.9})\nv_in_{o} {} 0 DC {:.9}\n.save ring_ring_logic",
                    ms20::hi::ring::INPUTS[i],
                    th - sign * window,
                    th - sign * window,
                    th + sign * window,
                    ms20::hi::ring::INPUTS[o],
                    c.rails[o][other]
                )
                .expect("string");
                let rows = run(
                    &ng,
                    &d,
                    &format!("tran 1n {end:.9e} 0 1n"),
                    ["time", "ring_ring_logic"],
                );
                let k = (1..rows.len())
                    .find(|&k| {
                        rows[k][0] > 1e-6 && (rows[k - 1][1] - 7.5) * (rows[k][1] - 7.5) <= 0.0
                    })
                    .expect("the gates switch");
                let (a, b) = (rows[k - 1], rows[k]);
                let tc = a[0] + (7.5 - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                let ng_delay = tc - t_cross;
                let model = c.delays[i][other][dir];
                eprintln!(
                    "input {} with the other {}, {}: model {:.2} ns, ngspice {:.2} ns",
                    i + 1,
                    ["low", "high"][other],
                    ["falling", "rising"][dir],
                    model * 1e9,
                    ng_delay * 1e9
                );
                worst = worst.max((model - ng_delay).abs());
            }
        }
    }
    assert!(worst < 2e-9, "{worst} s");
}
