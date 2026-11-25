//! The noise source at HI (`ms20::hi::noise`) against ngspice 47 on the noise section as the lab
//! draws it (`aux`'s seeded source in series with the avalanche junction): the lab's knots
//! reproduced; the linearised section's responses at WHITE and PINK against ngspice's
//! small-signal analysis; with the reference's source, the model sample by sample against
//! ngspice's transient at 48 and 192 kHz, and their octave bands; with the playing source, its
//! spectrum in octave bands, 31 Hz to 16 kHz, against the circuit's (ngspice's response times the
//! reference's in-band level), within 0.5 dB, on 2026-11-23 and 2026-11-06.
mod common;

use common::*;
use ms20::calibration::Calibration;
use ms20::hi::noise::{Knots, Linear, Noise, Source};
use ms20_circuit::part::Section;
use ms20_circuit::{Panel, circuit};
use plugin_kit_spice::Ngspice;
use std::fmt::Write;

/// The octave bands' centres, 31.25 Hz to 16 kHz.
fn bands() -> Vec<f64> {
    (0..10).map(|k| 31.25 * 2f64.powi(k)).collect()
}

fn edges(fc: f64) -> (f64, f64) {
    (fc / std::f64::consts::SQRT_2, fc * std::f64::consts::SQRT_2)
}

/// An in-place radix-2 FFT of `re`, `im` (length a power of two).
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f64::consts::TAU / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

/// The octave bands' powers of `x` (mean removed, Hann window, zero-padded), at `rate`.
fn band_powers(x: &[f64], rate: f64) -> Vec<f64> {
    assert!(x.len() > 1000 && x.iter().all(|v| v.is_finite()));
    let n = x.len().next_power_of_two();
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (x.len() - 1) as f64).cos();
        re[i] = (v - mean) * w;
    }
    fft(&mut re, &mut im);
    bands()
        .into_iter()
        .map(|fc| {
            let (lo, hi) = edges(fc);
            (0..n / 2)
                .filter(|&k| {
                    let f = k as f64 * rate / n as f64;
                    f >= lo && f < hi
                })
                .map(|k| re[k] * re[k] + im[k] * im[k])
                .sum()
        })
        .collect()
}

/// The integral of `density` over each octave band (to `top` Hz at most), log-spaced.
fn band_integrals(density: &dyn Fn(f64) -> f64, top: f64) -> Vec<f64> {
    bands()
        .into_iter()
        .map(|fc| {
            let (lo, hi) = edges(fc);
            let hi = hi.min(top);
            let n = 400;
            let (a, b) = (lo.ln(), hi.ln());
            (0..n)
                .map(|k| {
                    let (x0, x1) = (
                        a + (b - a) * k as f64 / n as f64,
                        a + (b - a) * (k + 1) as f64 / n as f64,
                    );
                    let (f0, f1) = (x0.exp(), x1.exp());
                    0.5 * (density(f0) + density(f1)) * (f1 - f0)
                })
                .sum()
        })
        .collect()
}

fn db(x: f64) -> f64 {
    10.0 * x.log10()
}

/// The lab's noise section on `cal` with `source` (an element line) and WHITE and PINK saved.
fn deck(cal: &Calibration, source: &str) -> String {
    let mut s = String::from(
        "MS-20 noise section at HI against ngspice\n.temp 25\n.options method=gear maxord=2\n",
    );
    s.push_str(&ms20_lab::models::library());
    for (name, v) in circuit::RAILS {
        writeln!(s, "v_rail_{name} {name} 0 {v}").expect("string");
    }
    let parts = circuit::section_with(Section::Noise, &Panel::default(), &cal.trims, cal.build)
        .expect("noise");
    s.push_str(&ms20_lab::netlist::elements(&parts).expect("elements"));
    s.push_str(source);
    s.push_str(".save white pink\n");
    s
}

/// The lab's knots are the model's: `aux::noise_voltage`'s PWL against [`Knots`].
#[test]
fn knots_are_the_labs() {
    let text = ms20_lab::aux::noise_voltage(0.003).expect("noise");
    let lab: Vec<(f64, f64)> = text
        .lines()
        .filter_map(|l| l.strip_prefix("+ "))
        .filter(|l| !l.starts_with(')'))
        .map(|l| {
            let v: Vec<f64> = l
                .split_whitespace()
                .map(|x| x.parse().expect("number"))
                .collect();
            (v[0], v[1])
        })
        .collect();
    assert!(lab.len() > 500, "{} knots", lab.len());
    let mut k = Knots::new();
    let mut worst = 0.0f64;
    for (i, &(t, v)) in lab.iter().enumerate() {
        assert!((t - i as f64 / ms20::hi::noise::NOISE_RATE).abs() < 1e-15);
        let m = k.knot();
        worst = worst.max((m - v).abs());
    }
    eprintln!("{} knots, largest difference {worst:.2e} V", lab.len());
    assert!(worst < 1e-17, "{worst}");
    assert_eq!(ms20::hi::noise::NOISE_SEED, ms20_lab::aux::NOISE_SEED);
    assert_eq!(ms20::hi::noise::NOISE_RATE, ms20_lab::aux::NOISE_RATE);
    assert_eq!(
        ms20::hi::noise::NOISE_STD_VOLTS,
        ms20_lab::aux::NOISE_STD_VOLTS
    );
}

/// ngspice's responses from the junction to WHITE and PINK, as (Hz, complex).
fn ac(ng: &Ngspice, cal: &Calibration) -> [Vec<(f64, (f64, f64))>; 2] {
    let d = deck(cal, "v_noise_series noise_junction 0 DC 0 AC 1\n");
    let plots =
        ms20_lab::power::run_cached(ng, &d, &["ac dec 20 10 30k"], &cache()).expect("ngspice AC");
    let f = plots[0].get("frequency").expect("frequency").to_vec();
    assert!(f.len() > 60);
    ["white", "pink"].map(|n| {
        let c = plots[0].complex_vec(n).expect(n).to_vec();
        assert_eq!(c.len(), f.len());
        assert!(c.iter().all(|c| c.0.is_finite() && c.1.is_finite()));
        f.iter().copied().zip(c).collect()
    })
}

fn linear_on(cal: Calibration) {
    let Some(ng) = ngspice() else { return };
    let lin = Linear::of(&cal).expect("linear");
    let mut worst = [0.0f64; 2];
    for (k, sweep) in ac(&ng, &cal).iter().enumerate() {
        for &(f, c) in sweep {
            let m = lin.response(k, f);
            let dm = (20.0 * (m.abs() / c.0.hypot(c.1)).log10()).abs();
            let dp = ((m.im.atan2(m.re) - c.1.atan2(c.0)).to_degrees() + 180.0).rem_euclid(360.0)
                - 180.0;
            assert!(dm.is_finite() && dp.is_finite());
            worst = [worst[0].max(dm), worst[1].max(dp.abs())];
        }
    }
    eprintln!(
        "{:?}: the linearised section against ngspice's AC, 10 Hz to 30 kHz: {:.2e} dB, {:.2e} deg; {} modes",
        cal.build.pink,
        worst[0],
        worst[1],
        lin.mu.len()
    );
    assert!(worst[0] < 0.01 && worst[1] < 0.1, "{worst:?}");
}

#[test]
fn the_linearised_section_is_ngspices_on_2026_11_23() {
    linear_on(NEW);
}

#[test]
fn the_linearised_section_is_ngspices_on_2026_11_06() {
    linear_on(OLD);
}

/// The transient's length, s.
const SPAN: f64 = 0.5;

/// With the reference's source, sample by sample against ngspice's transient at `rate`: each
/// output's residual over its signal (rms, dB), and its octave bands' largest difference (dB).
fn reference_on(cal: Calibration, rate: f64) -> ([f64; 2], [f64; 2]) {
    let ng = ngspice().expect("checked by the caller");
    let src = ms20_lab::aux::noise_voltage(SPAN).expect("noise");
    let d = deck(&cal, &src);
    let rows = run(
        &ng,
        &d,
        &format!("tran 2u {SPAN} 0 2u"),
        ["time", "white", "pink"],
    );
    let mut noise = Noise::new(&cal, rate, Source::Reference).expect("noise");
    let n = (SPAN * rate) as usize;
    let mut model = [Vec::with_capacity(n), Vec::with_capacity(n)];
    let mut reference = [Vec::with_capacity(n), Vec::with_capacity(n)];
    // Step i ends at i / rate; the model starts at the operating point with the first knot.
    let mut k = 1;
    for i in 1..n {
        let y = noise.step();
        let t = i as f64 / rate;
        while k < rows.len() - 1 && rows[k][0] < t {
            k += 1;
        }
        let (a, b) = (rows[k - 1], rows[k]);
        let f = (t - a[0]) / (b[0] - a[0]);
        assert!((0.0..=1.0).contains(&f), "ngspice does not cover {t}");
        for o in 0..2 {
            model[o].push(y[o]);
            reference[o].push(a[o + 1] + f * (b[o + 1] - a[o + 1]));
        }
    }
    let mut residual = [0.0; 2];
    let mut bands_worst = [0.0; 2];
    for o in 0..2 {
        let (m, r) = (&model[o], &reference[o]);
        let mean = r.iter().sum::<f64>() / r.len() as f64;
        let signal = (r.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / r.len() as f64).sqrt();
        let err =
            (m.iter().zip(r).map(|(a, b)| (a - b).powi(2)).sum::<f64>() / r.len() as f64).sqrt();
        residual[o] = 20.0 * (err / signal).log10();
        let (pm, pr) = (band_powers(m, rate), band_powers(r, rate));
        // The residual within the bands (22 Hz to 22.6 kHz) over the signal there.
        let diff: Vec<f64> = m.iter().zip(r).map(|(a, b)| a - b).collect();
        let pd = band_powers(&diff, rate);
        let in_band = db(pd.iter().sum::<f64>() / pr.iter().sum::<f64>());
        bands_worst[o] = pm
            .iter()
            .zip(&pr)
            .map(|(a, b)| (db(*a) - db(*b)).abs())
            .fold(0.0, f64::max);
        eprintln!(
            "{:?} at {rate} Hz, {}: residual {:.1} dB of {:.3} mV rms ({in_band:.1} dB within the bands); bands within {:.4} dB; mean {:.6} V against {:.6} V",
            cal.build.pink,
            ["WHITE", "PINK"][o],
            residual[o],
            signal * 1e3,
            bands_worst[o],
            m.iter().sum::<f64>() / m.len() as f64,
            mean
        );
    }
    (residual, bands_worst)
}

fn reference_both(cal: Calibration) {
    if ngspice().is_none() {
        return;
    }
    for rate in [48_000.0, 192_000.0] {
        let (residual, bands) = reference_on(cal, rate);
        assert!(bands.iter().all(|b| b.is_finite() && *b < 0.5), "{bands:?}");
        // Bounded: ceilings a little above the first figures (WHITE -55.6 dB, PINK -45.3 dB,
        // ngspice's own steps and the linearisation's sub-audio share).
        assert!(
            residual[0].is_finite() && residual[0] < -54.0,
            "{residual:?}"
        );
        assert!(
            residual[1].is_finite() && residual[1] < -44.0,
            "{residual:?}"
        );
    }
}

#[test]
fn the_reference_source_meets_ngspice_sample_by_sample_on_2026_11_23() {
    reference_both(NEW);
}

#[test]
fn the_reference_source_meets_ngspice_sample_by_sample_on_2026_11_06() {
    reference_both(OLD);
}

/// The playing source's spectrum in octave bands, 31 Hz to 16 kHz, against the circuit's: the
/// model's own density (its FIR, its held step) and a long run of it, each against ngspice's
/// response times the reference's in-band level at the junction.
fn white_on(cal: Calibration) {
    let Some(ng) = ngspice() else { return };
    let sweeps = ac(&ng, &cal);
    let level = Noise::density();
    for rate in [48_000.0, 96_000.0] {
        let noise = Noise::new(&cal, rate, Source::White).expect("noise");
        let top = ms20::hi::noise::FIR_BAND * rate;
        for o in 0..2 {
            // ngspice's |H|^2, interpolated in log frequency.
            let sweep = &sweeps[o];
            let h2 = |f: f64| -> f64 {
                let k = sweep.partition_point(|p| p.0 < f).clamp(1, sweep.len() - 1);
                let (a, b) = (sweep[k - 1], sweep[k]);
                let t = (f.ln() - a.0.ln()) / (b.0.ln() - a.0.ln());
                let ma = (a.1.0.powi(2) + a.1.1.powi(2)).ln();
                let mb = (b.1.0.powi(2) + b.1.1.powi(2)).ln();
                (ma + t * (mb - ma)).exp()
            };
            let want = band_integrals(&|f| level * h2(f), top);
            let own = band_integrals(&|f| noise.white_density(o, f), top);
            let worst = own
                .iter()
                .zip(&want)
                .map(|(a, b)| (db(*a) - db(*b)).abs())
                .fold(0.0, f64::max);
            eprintln!(
                "{:?} at {rate} Hz, {}: the playing source's own density within {worst:.3} dB of the circuit's; bands {:?}",
                cal.build.pink,
                ["WHITE", "PINK"][o],
                own.iter()
                    .zip(&want)
                    .map(|(a, b)| format!("{:+.3}", db(*a) - db(*b)))
                    .collect::<Vec<_>>()
            );
            assert!(worst.is_finite() && worst < 0.5, "{worst}");
        }
        // The step realises its density: its impulse response's spectrum is the reported density
        // over the source's (cut at 2^17 steps, the slowest modes' tails leave a few
        // hundred-thousandths of a dB; the FIRs' delay drops out of the power).
        let mut imp = noise.clone();
        let sigma = Noise::white_sigma(rate);
        let base = imp.step_input(0.0);
        let n_imp = 1 << 17;
        let resp: [Vec<f64>; 2] = {
            let first = imp.step_input(1.0);
            let mut r = [vec![first[0] - base[0]], vec![first[1] - base[1]]];
            for _ in 1..n_imp {
                let y = imp.step_input(0.0);
                r[0].push(y[0] - base[0]);
                r[1].push(y[1] - base[1]);
            }
            r
        };
        for o in 0..2 {
            let mut worst = 0.0f64;
            for f in [40.0, 400.0, 4000.0, 12_000.0, 20_000.0] {
                let (mut re, mut im) = (0.0, 0.0);
                for (k, v) in resp[o].iter().enumerate() {
                    let ph = -std::f64::consts::TAU * f * k as f64 / rate;
                    re += v * ph.cos();
                    im += v * ph.sin();
                }
                let got = (re * re + im * im) * sigma * sigma / rate;
                worst = worst.max((db(got) - db(noise.white_density(o, f))).abs());
            }
            eprintln!(
                "{:?} at {rate} Hz, {}: the step's impulse response within {worst:.2e} dB of the density",
                cal.build.pink,
                ["WHITE", "PINK"][o]
            );
            assert!(worst < 1e-4, "{worst}");
        }
        // A run: 2^21 samples in segments of 2^17, their band powers averaged (the seed is
        // fixed, so the figures repeat).
        let mut run_noise = noise.clone();
        let seg = 1 << 17;
        let mut acc = [vec![0.0; 10], vec![0.0; 10]];
        let segments = 16;
        for _ in 0..segments {
            let mut x = [Vec::with_capacity(seg), Vec::with_capacity(seg)];
            for _ in 0..seg {
                let y = run_noise.step();
                x[0].push(y[0]);
                x[1].push(y[1]);
            }
            for o in 0..2 {
                for (a, p) in acc[o].iter_mut().zip(band_powers(&x[o], rate)) {
                    *a += p;
                }
            }
        }
        // A two-sided density S gives E|X(k)|^2 = S rate sum(w^2) a bin, so a band's bins sum to
        // N sum(w^2) times S's integral over the band's positive frequencies.
        let w2: f64 = (0..seg)
            .map(|i| {
                (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (seg - 1) as f64).cos()).powi(2)
            })
            .sum();
        for o in 0..2 {
            let sweep = &sweeps[o];
            let h2 = |f: f64| -> f64 {
                let k = sweep.partition_point(|p| p.0 < f).clamp(1, sweep.len() - 1);
                let (a, b) = (sweep[k - 1], sweep[k]);
                let t = (f.ln() - a.0.ln()) / (b.0.ln() - a.0.ln());
                let ma = (a.1.0.powi(2) + a.1.1.powi(2)).ln();
                let mb = (b.1.0.powi(2) + b.1.1.powi(2)).ln();
                (ma + t * (mb - ma)).exp()
            };
            let want = band_integrals(&|f| level * h2(f), top);
            let got: Vec<f64> = acc[o]
                .iter()
                .map(|p| p / segments as f64 / (seg as f64 * w2))
                .collect();
            let diffs: Vec<f64> = got
                .iter()
                .zip(&want)
                .map(|(a, b)| db(*a) - db(*b))
                .collect();
            let worst = diffs.iter().map(|d| d.abs()).fold(0.0, f64::max);
            eprintln!(
                "{:?} at {rate} Hz, {}: a run of {} samples within {worst:.3} dB; bands {:?}",
                cal.build.pink,
                ["WHITE", "PINK"][o],
                seg * segments,
                diffs.iter().map(|d| format!("{d:+.3}")).collect::<Vec<_>>()
            );
            assert!(worst.is_finite() && worst < 0.5, "{worst}");
        }
    }
}

#[test]
fn the_playing_source_has_the_circuits_spectrum_on_2026_11_23() {
    white_on(NEW);
}

#[test]
fn the_playing_source_has_the_circuits_spectrum_on_2026_11_06() {
    white_on(OLD);
}
