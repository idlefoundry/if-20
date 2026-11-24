//! The filters' ngspice bench and its measurements, shared by the HI filter tests: the lab's
//! own bench (`ms20-lab`'s `filters::deck_with` of the high-pass, low-pass and VCA) driven by
//! the calibration's repeating period, as `filter_drive` and `scripts/realtime/compare_drive.py`
//! drive and measure it (the last 0.2 s at 400 kHz, a Hann window, harmonics 1 to 20).
#![allow(dead_code)]

use ms20::calibration::Calibration;
use ms20_circuit::{Panel, part::Section};
use plugin_kit_spice::{Ngspice, Plot};
use std::fmt::Write;

pub const PERIOD: &str = include_str!("../fixtures/rt-filter-hi-period.txt");
pub const FFT_RATE: f64 = 400_000.0;
/// The measured window's length at [`FFT_RATE`].
pub const WINDOW: usize = 79920;

pub fn knots() -> Vec<(f64, f64)> {
    let rows: Vec<_> = PERIOD
        .lines()
        .map(|s| {
            let v: Vec<f64> = s
                .split_whitespace()
                .map(|v| v.parse().expect("fixture number"))
                .collect();
            assert_eq!(v.len(), 2);
            assert!(v.iter().all(|v| v.is_finite()));
            (v[0], v[1])
        })
        .collect();
    assert!(rows.len() >= 3 && rows[0].0 == 0.0);
    assert!(rows.windows(2).all(|w| w[1].0 > w[0].0));
    rows
}

pub fn f0(knots: &[(f64, f64)]) -> f64 {
    1.0 / knots.last().expect("period").0
}

/// The repeating drive at `t`, linear between its knots as ngspice's PWL is.
pub fn drive(knots: &[(f64, f64)], t: f64) -> f64 {
    let t = t % knots.last().expect("period").0;
    let k = knots
        .partition_point(|k| k.0 <= t)
        .clamp(1, knots.len() - 1);
    let ((t0, v0), (t1, v1)) = (knots[k - 1], knots[k]);
    v0 + (v1 - v0) * (t - t0) / (t1 - t0)
}

/// Columns `[time, a, b, ...]` resampled at [`FFT_RATE`] over the window from `start` (0.1 ms
/// in from the window's ends, as compare_drive.py takes it).
pub fn resample<const N: usize>(rows: &[[f64; N]], start: f64) -> Result<Vec<Vec<f64>>, String> {
    if rows.len() < 100
        || rows.iter().flatten().any(|v| !v.is_finite())
        || rows.windows(2).any(|w| w[1][0] <= w[0][0])
        || rows[0][0] > start + 1e-4
        || rows.last().expect("rows")[0] < start + 0.2 - 1e-9
    {
        return Err("short, non-finite or non-increasing filter data".into());
    }
    let mut out: Vec<Vec<f64>> = (1..N).map(|_| Vec::with_capacity(WINDOW)).collect();
    let mut k = 1;
    for n in 0..WINDOW {
        let t = start + 1e-4 + n as f64 / FFT_RATE;
        while k < rows.len() - 1 && rows[k][0] <= t {
            k += 1;
        }
        let (a, b) = (rows[k - 1], rows[k]);
        let f = (t - a[0]) / (b[0] - a[0]);
        if !(0.0..=1.0).contains(&f) {
            return Err("filter data does not cover the common window".into());
        }
        for c in 1..N {
            out[c - 1].push(a[c] + f * (b[c] - a[c]));
        }
    }
    Ok(out)
}

/// Harmonics 1 to 20 of `f0` (Hann window, mean removed), of the comparison's window at
/// [`FFT_RATE`].
pub fn harmonics(x: &[f64], f0: f64) -> Result<[f64; 20], String> {
    if x.len() != WINDOW {
        return Err("short harmonic input".into());
    }
    harmonics_at(x, FFT_RATE, f0)
}

/// Harmonics 1 to 20 of `f0` of samples `x` at `rate` (Hann window, mean removed): a model's
/// own samples, with no resampling.
pub fn harmonics_at(x: &[f64], rate: f64, f0: f64) -> Result<[f64; 20], String> {
    if x.len() < 1000 || x.iter().any(|v| !v.is_finite()) || !f0.is_finite() || f0 <= 0.0 {
        return Err("short or non-finite harmonic input".into());
    }
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let w: Vec<f64> = (0..x.len())
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (x.len() - 1) as f64).cos())
        .collect();
    let sum = w.iter().sum::<f64>();
    let result = std::array::from_fn(|h| {
        let mut re = 0.0;
        let mut im = 0.0;
        for (i, (&x, &w)) in x.iter().zip(&w).enumerate() {
            let phase = std::f64::consts::TAU * (h + 1) as f64 * f0 * i as f64 / rate;
            let (s, c) = phase.sin_cos();
            re += (x - mean) * w * c;
            im += (x - mean) * w * s;
        }
        2.0 * re.hypot(im) / sum
    });
    if result.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return Err("unmeasurable harmonic".into());
    }
    Ok(result)
}

/// The largest harmonic difference, dB, of `a` against `b`.
pub fn worst_db(a: &[f64; 20], b: &[f64; 20]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (20.0 * (a / b).log10()).abs())
        .fold(0.0, f64::max)
}

/// The solve's options under study (`MS20_HI_OPTIONS`; the defaults without it).
pub fn options() -> ms20::hi::rev1::Options {
    ms20::hi::rev1::Options::from_env().expect("MS20_HI_OPTIONS")
}

/// ngspice 47, or `None` (a skip) when it is missing and `REQUIRE_NGSPICE=1` is not set.
pub fn ngspice() -> Option<Ngspice> {
    match Ngspice::find() {
        Ok(ng) => Some(ng),
        Err(e) if std::env::var("REQUIRE_NGSPICE").is_ok_and(|v| v == "1") => {
            panic!("ngspice required: {e}")
        }
        Err(e) => {
            eprintln!("skipped without ngspice: {e}");
            None
        }
    }
}

/// The 2026-11-06 calibration, on which the REV 1 HI model was accepted (D109 to D117).
pub const OLD: Calibration = Calibration::REFERENCE_2026_11_06;
/// The 2026-11-23 calibration, re-verified with the same figures and ceilings.
pub const NEW: Calibration = Calibration::REFERENCE_2026_11_23;

/// The lab's bench of the three sections at `panel` on `cal` (a REV 1 build, with its own VCA),
/// with its high-pass source replaced by `source` (an ngspice source's value) and the vectors
/// `save`.
pub fn deck(cal: Calibration, panel: &Panel, source: &str, extra: &str, save: &[&str]) -> String {
    let base = ms20_lab::filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        false,
        panel,
        &cal.trims,
        cal.build,
    )
    .expect("lab filter bench");
    let bench = "v_fixture_high_pass mixed 0 SIN(0 .001 500)";
    assert_eq!(base.matches(bench).count(), 1, "the bench source changed");
    let mut deck = base.replace(bench, &format!("v_fixture_high_pass mixed 0 {source}"));
    deck.push_str(extra);
    writeln!(deck, ".save {}", save.join(" ")).expect("string");
    deck
}

/// The calibration's drive times `scale` as an ngspice PWL source's value.
pub fn pwl(knots: &[(f64, f64)], scale: f64) -> String {
    let mut s = String::from("PWL(");
    for &(t, x) in knots {
        write!(s, "\n+ {t:.12e} {:.9e}", x * scale).expect("string");
    }
    s.push_str("\n+ r=0)");
    s
}

/// The build's target directory (`CARGO_TARGET_DIR` where set), where the tests cache ngspice runs.
pub fn target_dir() -> std::path::PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
}

/// The ngspice run cache, under the build's target directory.
pub fn cache() -> std::path::PathBuf {
    target_dir().join("rt-filter-hi/test-cache")
}

/// One transient's columns as rows `[time, v(a), v(b), ...]`, duplicate times dropped.
pub fn run<const N: usize>(
    ng: &Ngspice,
    deck: &str,
    tran: &str,
    names: [&str; N],
) -> Vec<[f64; N]> {
    let plots: Vec<Plot> =
        ms20_lab::power::run_cached(ng, deck, &[tran], &cache()).expect("ngspice 47 transient");
    assert_eq!(plots.len(), 1);
    let columns: Vec<_> = names
        .iter()
        .map(|name| {
            plots[0]
                .get(name)
                .unwrap_or_else(|| panic!("missing {name}"))
        })
        .collect();
    assert!(columns[0].len() > 1000);
    assert!(columns.iter().all(|c| c.len() == columns[0].len()));
    assert!(columns.iter().flat_map(|c| c.iter()).all(|v| v.is_finite()));
    let mut rows = Vec::<[f64; N]>::new();
    for (i, &time) in columns[0].iter().enumerate() {
        if let Some(last) = rows.last() {
            assert!(time >= last[0]);
            if time == last[0] {
                continue;
            }
        }
        rows.push(std::array::from_fn(|c| columns[c][i]));
    }
    rows
}
