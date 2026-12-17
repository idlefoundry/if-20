//! The VCO cores in real time (D116) against ngspice's reset subtotals, at the currents that give
//! the keyboard's C-1 to C-4 at every scale (32.7 Hz to 2093 Hz; the core sees only its current,
//! so the scales' sixteen notes are seven pitches).
//!
//! ngspice runs the network `vco_reset::parts` reads (Q2, Q3, Q4, D4, R16, R17, C2 and the
//! declared ESR) with an ideal current drawn from the ramp, at RELTOL 1e-6, CHGTOL 1e-18 and TRTOL
//! 1, its longest step a 2000th of the period. The convergence study
//! (`docs/realtime/rt-vco-hi-2/`): with the default CHGTOL (1e-14 C, coarse beside the floating
//! nodes' charges) the period followed the longest step by 0.02 to 0.05 cent and differed between
//! ngspice's builds; with these options a 2000th, a 20,000th and a 200,000th of the period agree
//! within 0.004 cent at 32.7 and 2093 Hz.
//!
//! On both hardware references' calibrations. The cores' networks are the same on both
//! (`the_cores_networks_are_the_same_on_both_builds`), so 2026-11-23's decks are 2026-11-06's; its
//! maps are prepared again from its own parts.

mod common;

use common::{NEW, OLD};
use ms20::calibration::Calibration;
use ms20::hi::{
    vco_core::{Blep, Core, CoreMap},
    vco_prep::{self, Boundary, Net},
};
use ms20_circuit::part::Section;
use plugin_kit_spice::{Ngspice, Plot};
use std::{fmt::Write, path::PathBuf, sync::Arc};

/// The keyboard's C-1 at 8' (the calibration's convention, A = 440 Hz).
const LOW_C: f64 = 130.812_782_650_299_3;
/// Periods measured, after the periods let settle.
const PERIODS: usize = 8;
const SETTLE: usize = 3;

/// The seven pitches of C-1 to C-4 at every scale: VCO 1's 32' to 4', VCO 2's 16' to 2'.
fn pitches(section: Section) -> Vec<f64> {
    let low = if section == Section::Vco1 {
        LOW_C / 4.0
    } else {
        LOW_C / 2.0
    };
    (0..7).map(|k| low * f64::from(1u32 << k)).collect()
}

fn map(cal: &Calibration, section: Section, boundary: Boundary) -> Arc<CoreMap> {
    CoreMap::shared_at(section, cal, boundary).expect("core map")
}

fn ramp(section: Section) -> String {
    format!("{}_ramp", section.id())
}

/// The current at which the map's core plays `hz` (bisection in ln i).
fn current_for(map: &CoreMap, hz: f64) -> f64 {
    let (mut lo, mut hi) = (libm::log(1e-7), libm::log(4e-4));
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if 1.0 / map.period(libm::exp(mid)) > hz {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    libm::exp(0.5 * (lo + hi))
}

fn deck(cal: &Calibration, section: Section, boundary: Boundary, current: f64) -> String {
    let typed = match boundary {
        Boundary::Reset => ms20::hi::vco_reset::parts(section, cal),
        Boundary::Core => vco_prep::core_parts(section, cal),
        Boundary::Loaded => panic!("the loaded core is tested in vco_pitch"),
    }
    .expect("core parts");
    let name = if section == Section::Vco1 {
        "VCO 1"
    } else {
        "VCO 2"
    };
    let what = match boundary {
        Boundary::Reset => "core subtotal",
        Boundary::Core => "core with its buffer and cascode",
        Boundary::Loaded => panic!("the loaded core is tested in vco_pitch"),
    };
    let mut deck = format!(
        "MS-20 {name} {what}, ideal current; Linux workstation\n.temp 25\n.options method=gear maxord=2 reltol=1e-6 abstol=1e-15 vntol=1e-9 chgtol=1e-18 trtol=1\n"
    );
    deck.push_str(&ms20_lab::models::library());
    for (rail, volts) in ms20_circuit::circuit::RAILS {
        writeln!(deck, "v_{rail} {rail} 0 {volts}").expect("string");
    }
    deck.push_str(&ms20_lab::netlist::elements(&typed).expect("typed netlist"));
    // A 1 uA, 20 ns kick at 1 us starts the oscillation from the latched operating point.
    // The current is drawn where the converter connects: the cascode's source, or the ramp.
    let ramp = ramp(section);
    let sink = match boundary {
        Boundary::Reset => ramp.clone(),
        Boundary::Core => format!("{}_sink_source", section.id()),
        Boundary::Loaded => panic!("the loaded core is tested in vco_pitch"),
    };
    writeln!(
        deck,
        "i_sink {sink} 0 {current:.12e}\ni_kick 0 {ramp} PWL(0 0 1u 0 1.01u 1u 1.02u 1u 1.03u 0)\n.save v({ramp})"
    )
    .expect("string");
    deck
}

/// A time as the analysis line writes it.
fn rounded(v: f64) -> f64 {
    format!("{v:.6e}").parse().expect("a number")
}

/// ngspice's ramp at `current`, for SETTLE + PERIODS + 1 periods of `period`.
fn reference(
    ng: &Ngspice,
    cal: &Calibration,
    section: Section,
    boundary: Boundary,
    current: f64,
    period: f64,
) -> (Plot, f64) {
    // Both as the analysis writes them, so that the validation asks for what was run.
    let stop = rounded(period * (SETTLE + PERIODS + 1) as f64 + 1e-4);
    let step = rounded(period / 2000.0);
    let cache = std::env::var_os("MS20_CORE_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| common::target_dir().join("rt-vco-hi-2/core"));
    let plot = ms20_lab::power::run_cached(
        ng,
        &deck(cal, section, boundary, current),
        &[&format!("tran {step:.6e} {stop:.6e} 0 {step:.6e}")],
        &cache,
    )
    .expect("ngspice core subtotal")
    .remove(0);
    (plot, stop)
}

/// The ramp's falling crossings of `level` (exact on its linear fall).
fn falling(t: &[f64], y: &[f64], level: f64) -> Vec<f64> {
    plugin_kit_spice::crossings(t, y, level, false)
}

/// Periods of the last PERIODS falling crossings, mean, s.
fn mean_period(c: &[f64]) -> f64 {
    assert!(c.len() > PERIODS + SETTLE, "{} crossings, too few", c.len());
    let c = &c[c.len() - PERIODS - 1..];
    (c[PERIODS] - c[0]) / PERIODS as f64
}

struct Measured {
    hz: f64,
    current: f64,
    ngspice: f64,
    bottom: f64,
    top: f64,
    rise: f64,
}

fn measure(ng: &Ngspice, cal: &Calibration, section: Section, map: &CoreMap, hz: f64) -> Measured {
    let current = current_for(map, hz);
    let (plot, stop) = reference(ng, cal, section, map.boundary, current, 1.0 / hz);
    ms20_lab::audio::validate_with_step(&plot, stop, rounded(1.0 / hz / 2000.0))
        .expect("finite complete ngspice core");
    let t = plot.get("time").expect("time");
    let y = plot.get(&ramp(section)).expect("ramp");
    let ngspice = mean_period(&falling(t, y, vco_prep::MID));
    // The last whole cycle's extremes and its 10 to 90 % rise.
    let c = falling(t, y, vco_prep::MID);
    let (a, b) = (c[c.len() - 2], c[c.len() - 1]);
    let (i0, i1) = (t.partition_point(|x| *x < a), t.partition_point(|x| *x < b));
    let seg = &y[i0..i1];
    let bottom = seg.iter().copied().fold(f64::INFINITY, f64::min);
    let top = seg.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let up = |l: f64| {
        plugin_kit_spice::crossings(&t[i0..i1], seg, l, true)
            .first()
            .copied()
            .expect("the reset's rise")
    };
    Measured {
        hz,
        current,
        ngspice,
        bottom,
        top,
        rise: up(vco_prep::RISE.1) - up(vco_prep::RISE.0),
    }
}

/// The real-time core's period at a steady current: from its resets' instants, and from its
/// band-limited output's falling crossings, each the mean over every whole period after the first
/// three of at least two seconds (the band-limited step's ripple at the crossings averages out
/// over many periods, not over the reference's eight), s.
fn played(map: Arc<CoreMap>, current: f64, period: f64) -> (f64, f64) {
    let rate = 48_000.0;
    let mut core = Core::new(map, rate).expect("core");
    let n = (((SETTLE + PERIODS + 2) as f64 * period).max(2.0) * rate) as usize + Blep::LATENCY;
    let mut out = Vec::with_capacity(n);
    let mut resets = Vec::new();
    let mut seen = 0;
    for _ in 0..n {
        out.push(core.tick(current));
        assert!(out.last().is_some_and(|v| v.is_finite()));
        if core.resets != seen {
            seen = core.resets;
            resets.push(core.last_reset / rate);
        }
    }
    let t: Vec<f64> = (0..n).map(|k| (k + 1) as f64 / rate).collect();
    let whole = |c: &[f64]| {
        assert!(c.len() > PERIODS + SETTLE, "{} crossings, too few", c.len());
        (c[c.len() - 1] - c[SETTLE]) / (c.len() - 1 - SETTLE) as f64
    };
    (whole(&resets), whole(&falling(&t, &out, vco_prep::MID)))
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * libm::log2(a / b)
}

/// Ceilings a little above the first figures (2026-11-08, Linux workstation, ngspice 47 with these decks:
/// pitch within 0.0077 cent for VCO 1 and 0.0068 for VCO 2, threshold within 0.029 mV, top within
/// 0.0094 mV, the reset's rise within 0.22 ns), so that a regression fails. The brief's figure for
/// pitch is 0.1 cent; the reference itself moves 0.004 to 0.010 cent between a 2000th and a
/// 20,000th of the period as its longest step.
const PITCH_CEILING_CENTS: f64 = 0.01;
const BOTTOM_CEILING_V: f64 = 4e-5;
const TOP_CEILING_V: f64 = 1.5e-5;
const RISE_CEILING_S: f64 = 3e-10;

/// The same with the buffer and cascode in the network, the current at the cascode's source
/// (first figures, 2026-11-09, Linux workstation: pitch within 0.0077 cent for VCO 1 and 0.0069 for VCO 2,
/// threshold within 0.029 mV, top within 0.0097 mV, rise within 0.22 ns).
const CORE_PITCH_CEILING_CENTS: f64 = 0.01;
const CORE_BOTTOM_CEILING_V: f64 = 4e-5;
const CORE_TOP_CEILING_V: f64 = 1.5e-5;
const CORE_RISE_CEILING_S: f64 = 3e-10;

#[test]
fn vco1_core_pitch_and_reset_match_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(OLD, Section::Vco1, Boundary::Reset);
}

#[test]
fn vco2_core_pitch_and_reset_match_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(OLD, Section::Vco2, Boundary::Reset);
}

#[test]
fn vco1_core_with_buffer_and_cascode_matches_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(OLD, Section::Vco1, Boundary::Core);
}

#[test]
fn vco2_core_with_buffer_and_cascode_matches_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(OLD, Section::Vco2, Boundary::Core);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_vco1_core_pitch_and_reset_match_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(NEW, Section::Vco1, Boundary::Reset);
}

#[test]
fn ref23_vco2_core_pitch_and_reset_match_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(NEW, Section::Vco2, Boundary::Reset);
}

#[test]
fn ref23_vco1_core_with_buffer_and_cascode_matches_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(NEW, Section::Vco1, Boundary::Core);
}

#[test]
fn ref23_vco2_core_with_buffer_and_cascode_matches_ngspice_at_the_keyboards_cs() {
    pitch_and_reset(NEW, Section::Vco2, Boundary::Core);
}

/// Every core network (the reset, the core with its buffer and cascode, VCO 2's loaded core) reads
/// the same parts on both hardware references' calibrations: the parts 2026-11-23 changes for the
/// VCOs (R55, R69, R10 and the PWM IN normal, the tapers) are outside them.
#[test]
fn the_cores_networks_are_the_same_on_both_builds() {
    for section in [Section::Vco1, Section::Vco2] {
        assert_eq!(
            ms20::hi::vco_reset::parts(section, &OLD).expect("reset"),
            ms20::hi::vco_reset::parts(section, &NEW).expect("reset"),
        );
        assert_eq!(
            vco_prep::core_parts(section, &OLD).expect("core"),
            vco_prep::core_parts(section, &NEW).expect("core"),
        );
    }
    assert_eq!(
        vco_prep::loaded_parts(Section::Vco2, &OLD).expect("loaded"),
        vco_prep::loaded_parts(Section::Vco2, &NEW).expect("loaded"),
    );
}

fn pitch_and_reset(cal: Calibration, section: Section, boundary: Boundary) {
    let Some(ng) = plugin_kit_spice::for_test("VCO core against ngspice") else {
        return;
    };
    let map = map(&cal, section, boundary);
    let net = Net::at(section, &cal, boundary).expect("net");
    let (pitch_ceiling, bottom_ceiling, top_ceiling, rise_ceiling) = match boundary {
        Boundary::Reset => (
            PITCH_CEILING_CENTS,
            BOTTOM_CEILING_V,
            TOP_CEILING_V,
            RISE_CEILING_S,
        ),
        Boundary::Core => (
            CORE_PITCH_CEILING_CENTS,
            CORE_BOTTOM_CEILING_V,
            CORE_TOP_CEILING_V,
            CORE_RISE_CEILING_S,
        ),
        Boundary::Loaded => panic!("the loaded core is tested in vco_pitch"),
    };
    let measured: Vec<Measured> = std::thread::scope(|s| {
        let handles: Vec<_> = pitches(section)
            .into_iter()
            .map(|hz| {
                let (ng, map, cal) = (&ng, &map, &cal);
                s.spawn(move || measure(ng, cal, section, map, hz))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("measure"))
            .collect()
    });
    assert_eq!(measured.len(), 7);
    let mut worst: [f64; 4] = [0.0; 4];
    for m in &measured {
        let (resets, output) = played(map.clone(), m.current, 1.0 / m.hz);
        let solve = vco_prep::cycle(&net, m.current, ms20::hi::vco_core::MAP_TOLERANCE, 1e-9, 16)
            .expect("offline cycle");
        let figures = [
            cents(m.ngspice, resets),
            cents(m.ngspice, output),
            solve.bottom - m.bottom,
            solve.top - m.top,
        ];
        eprintln!(
            "{:9.3} Hz, {:.6e} A: ngspice {:.10e} s; core by resets {:+.5} cents, by output {:+.5} cents; offline bottom {:+.2e} V, top {:+.2e} V, rise {:+.2e} s ({:.4} us)",
            m.hz,
            m.current,
            m.ngspice,
            figures[0],
            figures[1],
            figures[2],
            figures[3],
            solve.rise - m.rise,
            m.rise * 1e6,
        );
        assert!(figures.iter().all(|v| v.is_finite()));
        assert!(figures[0].abs() <= pitch_ceiling, "pitch by resets");
        assert!(figures[1].abs() <= pitch_ceiling, "pitch by output");
        assert!(figures[2].abs() <= bottom_ceiling, "threshold");
        assert!(figures[3].abs() <= top_ceiling, "top");
        assert!(
            (solve.rise - m.rise).abs() <= rise_ceiling,
            "reset duration"
        );
        assert_eq!(solve.stats.capped, 0);
        for (w, f) in worst.iter_mut().zip(figures) {
            *w = w.max(f.abs());
        }
    }
    eprintln!("{} at {boundary:?}: worst {worst:?}", section.id());
}

/// Harmonic `n`'s amplitude over one period [a, a + period] of a piecewise-linear waveform
/// (ngspice's points), integrated exactly segment by segment.
fn fourier(t: &[f64], y: &[f64], a: f64, period: f64, n: usize) -> f64 {
    let w = 2.0 * std::f64::consts::PI * n as f64 / period;
    let (mut re, mut im) = (0.0, 0.0);
    let i0 = t.partition_point(|x| *x < a);
    let at = |x: f64| {
        let k = t.partition_point(|v| *v < x).clamp(1, t.len() - 1);
        y[k - 1] + (y[k] - y[k - 1]) * (x - t[k - 1]) / (t[k] - t[k - 1])
    };
    let mut pts = vec![(a, at(a))];
    let mut k = i0;
    while k < t.len() && t[k] < a + period {
        pts.push((t[k], y[k]));
        k += 1;
    }
    pts.push((a + period, at(a + period)));
    for s in pts.windows(2) {
        let ((t0, y0), (t1, y1)) = (s[0], s[1]);
        let h = t1 - t0;
        if h <= 0.0 {
            continue;
        }
        let b = (y1 - y0) / h;
        // Integral of (y0 + b (t - t0)) e^{-i w t} over [t0, t1].
        let e = |t: f64| (libm::cos(w * t), -libm::sin(w * t));
        let (c0, s0) = e(t0);
        let (c1, s1) = e(t1);
        // F(t) = e^{-iwt} [ (y(t)) / (-i w) + b / w^2 ] ; y(t1) = y1, y(t0) = y0.
        let f = |c: f64, s: f64, yv: f64| {
            // (yv / (-i w)) = i yv / w; times (c + i s): (i yv / w)(c + i s) = (-yv s / w) + i (yv c / w)
            let (ar, ai) = (-yv * s / w, yv * c / w);
            (ar + b * c / (w * w), ai + b * s / (w * w))
        };
        let (r1, i1) = f(c1, s1, y1);
        let (r0, i0) = f(c0, s0, y0);
        re += r1 - r0;
        im += i1 - i0;
    }
    2.0 / period * libm::hypot(re, im)
}

/// Harmonic amplitudes of a sampled signal at `hz` (a Hann-windowed projection).
fn sampled_harmonic(x: &[f64], rate: f64, f: f64) -> f64 {
    let m = x.len() as f64;
    let (mut re, mut im, mut sw) = (0.0, 0.0, 0.0);
    for (k, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * libm::cos(2.0 * std::f64::consts::PI * (k as f64 + 0.5) / m);
        let ph = 2.0 * std::f64::consts::PI * f * k as f64 / rate;
        re += w * v * libm::cos(ph);
        im += w * v * libm::sin(ph);
        sw += w;
    }
    2.0 * libm::hypot(re, im) / sw
}

fn render(map: Arc<CoreMap>, current: f64, seconds: f64, rate: f64) -> Vec<f64> {
    let mut core = Core::new(map, rate).expect("core");
    let warm = (0.05 * rate) as usize;
    let n = (seconds * rate) as usize;
    let mut out = Vec::with_capacity(n);
    for k in 0..warm + n {
        let v = core.tick(current);
        assert!(v.is_finite());
        if k >= warm {
            out.push(v);
        }
    }
    out
}

/// Harmonics 1 to 20 below 20 kHz, against ngspice's exact Fourier series of its steady period:
/// first figures 0.0157 dB for VCO 1 and 0.0036 dB for VCO 2 on the Linux workstation (the brief: 0.05 dB), rising with the
/// harmonic as the reset's 1.27 us (VCO 1) and 0.61 us (VCO 2) shape is left out of the ideal jump.
const HARMONIC_CEILING_DB: f64 = 0.02;

#[test]
fn vco1_core_harmonics_match_ngspice() {
    harmonics(OLD, Section::Vco1, Boundary::Reset);
}

#[test]
fn vco2_core_harmonics_match_ngspice() {
    harmonics(OLD, Section::Vco2, Boundary::Reset);
}

#[test]
fn vco1_core_with_buffer_and_cascode_harmonics_match_ngspice() {
    harmonics(OLD, Section::Vco1, Boundary::Core);
}

#[test]
fn vco2_core_with_buffer_and_cascode_harmonics_match_ngspice() {
    harmonics(OLD, Section::Vco2, Boundary::Core);
}

/// The same figures and ceilings on 2026-11-23.
#[test]
fn ref23_vco1_core_harmonics_match_ngspice() {
    harmonics(NEW, Section::Vco1, Boundary::Reset);
}

#[test]
fn ref23_vco2_core_harmonics_match_ngspice() {
    harmonics(NEW, Section::Vco2, Boundary::Reset);
}

#[test]
fn ref23_vco1_core_with_buffer_and_cascode_harmonics_match_ngspice() {
    harmonics(NEW, Section::Vco1, Boundary::Core);
}

#[test]
fn ref23_vco2_core_with_buffer_and_cascode_harmonics_match_ngspice() {
    harmonics(NEW, Section::Vco2, Boundary::Core);
}

fn harmonics(cal: Calibration, section: Section, boundary: Boundary) {
    let Some(ng) = plugin_kit_spice::for_test("VCO core harmonics against ngspice") else {
        return;
    };
    let map = map(&cal, section, boundary);
    let rate = 48_000.0;
    let mut worst: f64 = 0.0;
    for hz in pitches(section) {
        let current = current_for(&map, hz);
        let (plot, _) = reference(&ng, &cal, section, boundary, current, 1.0 / hz);
        let t = plot.get("time").expect("time");
        let y = plot.get(&ramp(section)).expect("ramp");
        let c = falling(t, y, vco_prep::MID);
        let period = mean_period(&c);
        let a = c[c.len() - 2];
        let f = 1.0 / map.period(current);
        let out = render(map.clone(), current, 1.0, rate);
        let mut line = format!("{hz:9.3} Hz:");
        for n in 1..=20 {
            if n as f64 * f >= 20_000.0 {
                break;
            }
            let reference = fourier(t, y, a, period, n);
            let model = sampled_harmonic(&out, rate, n as f64 * f);
            let db = 20.0 * libm::log10(model / reference);
            assert!(db.is_finite());
            write!(line, " {n}:{db:+.4}").expect("string");
            worst = worst.max(db.abs());
        }
        eprintln!("{line}");
    }
    eprintln!(
        "{} at {boundary:?}: harmonics 1 to 20 below 20 kHz within {worst:.4} dB",
        section.id()
    );
    assert!(worst <= HARMONIC_CEILING_DB);
}

/// The largest alias below 20 kHz, relative to the fundamental: -133.1 dB at 3954 Hz on 2026-11-08
/// (the CA-72's oscillator: -70 dB at
/// 3954 Hz, its two-point polyBLEP at four times and a half-band decimator).
const ALIAS_CEILING_DB: f64 = -130.0;

#[test]
fn band_limited_core_aliases_stay_below_the_ca72s() {
    aliases(OLD);
}

#[test]
fn ref23_band_limited_core_aliases_stay_below_the_ca72s() {
    aliases(NEW);
}

fn aliases(cal: Calibration) {
    let map = map(&cal, Section::Vco1, Boundary::Reset);
    let rate = 48_000.0;
    let current = current_for(&map, 3954.0);
    let f = 1.0 / map.period(current);
    let out = render(map, current, 1.0, rate);
    let fundamental = sampled_harmonic(&out, rate, f);
    let mut worst = f64::NEG_INFINITY;
    let mut at = 0.0;
    for n in 1..400 {
        let h = n as f64 * f;
        if h < rate / 2.0 {
            continue;
        }
        let alias = (h - (h / rate).round() * rate).abs();
        let near = (alias / f).round() * f;
        if alias >= 20_000.0 || (alias - near).abs() < 20.0 {
            continue;
        }
        let db = 20.0 * libm::log10(sampled_harmonic(&out, rate, alias) / fundamental);
        if db > worst {
            worst = db;
            at = alias;
        }
    }
    eprintln!("{f:.3} Hz: largest alias below 20 kHz {worst:.1} dB at {at:.1} Hz");
    assert!(worst.is_finite() && worst <= ALIAS_CEILING_DB);
}
