//! A bounded smoke comparison for the rejected cost-first candidate, not a HI acceptance
//! matrix. The spectrum uses the same 400 kHz interpolation and Hann window as
//! scripts/realtime/compare_drive.py, including the drive's own interpolation error.
use ms20::hi::filter::{Controls, Prototype};
use ms20_circuit::{Panel, Trims, circuit::Build, part::Section};
use plugin_kit_spice::Ngspice;
use std::fmt::Write;

const PERIOD: &str = include_str!("fixtures/rt-filter-hi-period.txt");
const RATE: f64 = 192_000.0;
const STOP: f64 = 0.45;
const FFT_RATE: f64 = 400_000.0;

fn knots() -> Vec<(f64, f64)> {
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

fn drive(knots: &[(f64, f64)], t: f64) -> f64 {
    let t = t % knots.last().expect("period").0;
    let k = knots
        .partition_point(|k| k.0 <= t)
        .clamp(1, knots.len() - 1);
    let ((t0, v0), (t1, v1)) = (knots[k - 1], knots[k]);
    v0 + (v1 - v0) * (t - t0) / (t1 - t0)
}

fn resample(rows: &[[f64; 4]]) -> Result<[Vec<f64>; 3], String> {
    if rows.len() < 100
        || rows.iter().flatten().any(|v| !v.is_finite())
        || rows.windows(2).any(|w| w[1][0] <= w[0][0])
        || rows[0][0] > 0.2501
        || rows.last().expect("rows")[0] < STOP - 1e-9
    {
        return Err("short, non-finite or non-increasing filter data".into());
    }
    let mut out = std::array::from_fn(|_| Vec::with_capacity(79920));
    let mut k = 1;
    for n in 0..79920 {
        let t = 0.2501 + n as f64 / FFT_RATE;
        while k < rows.len() - 1 && rows[k][0] <= t {
            k += 1;
        }
        let (a, b) = (rows[k - 1], rows[k]);
        let f = (t - a[0]) / (b[0] - a[0]);
        if !(0.0..=1.0).contains(&f) {
            return Err("filter data does not cover the common window".into());
        }
        for c in 0..3 {
            out[c].push(a[c + 1] + f * (b[c + 1] - a[c + 1]));
        }
    }
    Ok(out)
}

fn harmonics(x: &[f64], f0: f64) -> Result<[f64; 20], String> {
    if x.len() != 79920 || x.iter().any(|v| !v.is_finite()) || !f0.is_finite() || f0 <= 0.0 {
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
            let phase = std::f64::consts::TAU * (h + 1) as f64 * f0 * i as f64 / FFT_RATE;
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

#[test]
fn lp_seven_peak_seven_drive_one_has_bounded_harmonic_error_against_ngspice() {
    let ng = match Ngspice::find() {
        Ok(ng) => ng,
        Err(e) if std::env::var("REQUIRE_NGSPICE").is_ok_and(|v| v == "1") => {
            panic!("ngspice required: {e}")
        }
        Err(e) => {
            eprintln!("skipped without ngspice: {e}");
            return;
        }
    };
    let mut panel = Panel::default();
    panel.high_pass.cutoff = 0.0;
    panel.low_pass.cutoff = 0.7;
    panel.low_pass.peak = 0.7;
    panel.volume = 1.0;
    let base = ms20_lab::filters::deck_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        false,
        &panel,
        &Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06,
    )
    .expect("lab filter bench");
    let k = knots();
    let mut pwl = String::from("v_fixture_high_pass mixed 0 PWL(");
    for &(t, x) in &k {
        write!(pwl, "\n+ {t:.12e} {x:.9e}").expect("string");
    }
    pwl.push_str("\n+ r=0)");
    let source = "v_fixture_high_pass mixed 0 SIN(0 .001 500)";
    assert_eq!(base.matches(source).count(), 1, "the bench source changed");
    let deck = format!(
        "{}.save v(mixed) v(lp_out) v(signal_output)\n",
        base.replace(source, &pwl)
    );
    // Under the build's target directory (`CARGO_TARGET_DIR` where set).
    let cache = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
        .join("rt-filter-hi/test-cache");
    let plots = ms20_lab::power::run_cached(&ng, &deck, &["tran 1u 0.45 0.25 1u"], &cache)
        .expect("ngspice 47 filter transient");
    assert_eq!(plots.len(), 1);
    let columns: Vec<_> = ["time", "v(mixed)", "v(lp_out)", "v(signal_output)"]
        .iter()
        .map(|name| {
            plots[0]
                .get(name)
                .unwrap_or_else(|| panic!("missing {name}"))
        })
        .collect();
    assert!(columns[0].len() > 100_000);
    assert!(columns.iter().all(|c| c.len() == columns[0].len()));
    assert!(columns.iter().flat_map(|c| c.iter()).all(|v| v.is_finite()));
    let mut reference = Vec::<[f64; 4]>::new();
    for (i, &time) in columns[0].iter().enumerate() {
        if let Some(last) = reference.last() {
            assert!(time >= last[0]);
            if time == last[0] {
                continue;
            }
        }
        reference.push(std::array::from_fn(|c| columns[c][i]));
    }
    let mut model = Prototype::new(48_000.0, &panel, Controls::default()).expect("candidate");
    let mut rows = Vec::new();
    for n in 1..=(STOP * RATE).round() as usize {
        let t = n as f64 / RATE;
        let x = drive(&k, t);
        let y = model.step_native(x).expect("uncapped finite filter step");
        if t >= 0.25 {
            rows.push([t, x, y[1], y[2]]);
        }
    }
    assert_eq!(model.counters().capped, 0);
    assert_eq!(model.counters().rounds_capped, 0);
    let a = resample(&rows).expect("complete model window");
    let b = resample(&reference).expect("complete ngspice window");
    for (c, (name, ceiling)) in [
        ("mixed", 0.024),
        ("lp_out", 0.041),
        ("signal_output", 0.038),
    ]
    .iter()
    .enumerate()
    {
        let f0 = 1.0 / k.last().expect("period").0;
        let ha = harmonics(&a[c], f0).expect("model harmonics");
        let hb = harmonics(&b[c], f0).expect("ngspice harmonics");
        let mut worst = 0.0_f64;
        for h in 0..20 {
            let db = 20.0 * (ha[h] / hb[h]).log10();
            assert!(db.is_finite());
            worst = worst.max(db.abs());
        }
        eprintln!("{name}: harmonic 1 to 20 maximum {worst:.9} dB; ceiling {ceiling} dB");
        assert!(worst <= *ceiling, "{name}: {worst} dB > {ceiling} dB");
    }
}

#[test]
fn filter_fidelity_measurements_reject_short_nonfinite_and_silent_inputs() {
    assert!(resample(&[]).is_err());
    let mut rows: Vec<_> = (0..1000)
        .map(|i| [0.25 + i as f64 * 0.00021, 1.0, 1.0, 1.0])
        .collect();
    rows[900][1] = f64::NAN;
    assert!(resample(&rows).is_err());
    assert!(harmonics(&[0.0; 10], 259.84).is_err());
    assert!(harmonics(&vec![f64::NAN; 79920], 259.84).is_err());
    assert!(harmonics(&vec![0.0; 79920], 259.84).is_err());
    let sine: Vec<_> = (0..79920)
        .map(|i| 0.25 * (std::f64::consts::TAU * 1000.0 * i as f64 / FFT_RATE).sin())
        .collect();
    let h = harmonics(&sine, 1000.0).expect("known sine");
    assert!((h[0] - 0.25).abs() < 1e-6);
}
