//! Phase 3B: the KLM-129 external signal processor at HI (`hi::esp`), against the drawn circuit.
//!
//! 1. The SIGNAL LEVEL preamplifier's 1 kHz gain against an independent ideal-amplifier nodal
//!    solution of R51/VR7/R53/C17/C16/C15/R50/R49 (and the lab's ngspice table of `esp.md`), the
//!    AMP OUT divider, and overdrive clipping at the OA4558 card's rails.
//! 2. The band pass's magnitude at several LOW CUT / HIGH CUT settings and both C5 readings
//!    against the continuous-time circuit (complex nodal analysis of R55/R56, the Sallen-Key
//!    sections and R39/R40), and the high cut's composite -3 dB points and complex J17
//!    response against ngspice.
//! 3. The envelope follower's tone burst against the lab's ngspice burst (peak, attack,
//!    R3 C1 discharge, TRIG OUT levels), THRESHOLD's firing and release levels against VR3's
//!    divider with R19's hysteresis, and the PEAK LED's onset.
//! 4. The F-V converter: 110, 220, 440 and 880 Hz octaves, and the ngspice points of `esp.md`.
//! 5. Live knob sweeps (finite, bounded, no allocation), reset, CPU cost.

#![allow(clippy::needless_range_loop)]

use ms20::hi::esp;

use esp::{C5, Esp, EspNodes, EspOutput};
use ms20::calibration::Calibration;
use ms20_circuit::Panel;
use std::f64::consts::TAU;
use std::hint::black_box;
use std::ops::{Add, Div, Mul, Neg, Sub};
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

const RATE: f64 = 48_000.0;
const CAL: Calibration = Calibration::REFERENCE_2026_11_23;

fn panel(gain: f64, low: f64, high: f64, cv: f64, threshold: f64) -> Panel {
    Panel {
        esp_gain: gain,
        esp_low_cut: low,
        esp_high_cut: high,
        esp_cv_adjust: cv,
        esp_threshold: threshold,
        ..Panel::default()
    }
}

fn build(p: &Panel, rate: f64, c5: C5) -> Esp {
    Esp::with_c5(p, &CAL, rate, c5).expect("ESP builds")
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

// ---------------------------------------------------------------------------------------------
// An independent continuous-time reference: complex nodal analysis of the drawing.

#[derive(Debug, Clone, Copy)]
struct Cx {
    re: f64,
    im: f64,
}
impl Cx {
    const ZERO: Cx = Cx { re: 0.0, im: 0.0 };
    fn real(re: f64) -> Cx {
        Cx { re, im: 0.0 }
    }
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
}
impl Add for Cx {
    type Output = Cx;
    fn add(self, o: Cx) -> Cx {
        Cx {
            re: self.re + o.re,
            im: self.im + o.im,
        }
    }
}
impl Sub for Cx {
    type Output = Cx;
    fn sub(self, o: Cx) -> Cx {
        Cx {
            re: self.re - o.re,
            im: self.im - o.im,
        }
    }
}
impl Mul for Cx {
    type Output = Cx;
    fn mul(self, o: Cx) -> Cx {
        Cx {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
}
impl Div for Cx {
    type Output = Cx;
    fn div(self, o: Cx) -> Cx {
        let d = o.re * o.re + o.im * o.im;
        Cx {
            re: (self.re * o.re + self.im * o.im) / d,
            im: (self.im * o.re - self.re * o.im) / d,
        }
    }
}
impl Neg for Cx {
    type Output = Cx;
    fn neg(self) -> Cx {
        Cx {
            re: -self.re,
            im: -self.im,
        }
    }
}

/// Gaussian elimination with partial pivoting.
fn solve<const N: usize>(mut a: [[Cx; N]; N], mut b: [Cx; N]) -> [Cx; N] {
    for col in 0..N {
        let mut p = col;
        for r in col + 1..N {
            if a[r][col].abs() > a[p][col].abs() {
                p = r;
            }
        }
        a.swap(col, p);
        b.swap(col, p);
        for r in col + 1..N {
            let f = a[r][col] / a[col][col];
            for j in col..N {
                a[r][j] = a[r][j] - f * a[col][j];
            }
            b[r] = b[r] - f * b[col];
        }
    }
    let mut x = [Cx::ZERO; N];
    for r in (0..N).rev() {
        let mut acc = b[r];
        for j in r + 1..N {
            acc = acc - a[r][j] * x[j];
        }
        x[r] = acc / a[r][r];
    }
    x
}

/// The drawing's two-terminal tracks: 100 k (C taper) times 1 - fraction, with the netlist's
/// 0.1 ohm end stop (`esp.rs`: `2k + (1 - x) 100k`).
fn track(x: f64) -> f64 {
    (100e3 * (1.0 - x)).max(0.1)
}

/// J9 over J8 with ideal amplifiers: IC7.a's sum and IC7.b's sum at 0 V; unknowns the C16/C15
/// midpoint, IC7.b's feed and IC7.a's output.
fn drawn_preamp(f: f64, gain: f64) -> Cx {
    let s = Cx {
        re: 0.0,
        im: TAU * f,
    };
    let lower = (1e6 * (1.0 - gain)).clamp(0.1, 1e6 - 0.1);
    let (gin, gup) = (
        Cx::real(1.0 / (2.2e3 + lower)),
        Cx::real(1.0 / (1e6 - lower)),
    );
    let (c17, c16, c15) = (Cx::real(100e-12), Cx::real(1e-6), Cx::real(1e-6));
    let (g53, g50, g49) = (
        Cx::real(1.0 / 1e6),
        Cx::real(1.0 / 10e3),
        Cx::real(1.0 / 220e3),
    );
    let a = [
        [gup, Cx::ZERO, g53 + s * c17],
        [s * c16 + gup + s * c15, -(s * c15), -(s * c16)],
        [-(s * c15), s * c15 + g50, Cx::ZERO],
    ];
    let x = solve(a, [-gin, Cx::ZERO, Cx::ZERO]);
    let amplifier = -(x[1] * g50 / g49);
    amplifier * Cx::real(2.7e3 / (22e3 + 2.7e3))
}

/// IC6.a's output over IC7.b's: R55/R56 into C12, C10, R52 + VR6 (middle to output) and
/// R45 + VR6 (plus input to ground).
fn drawn_high_pass(f: f64, low: f64) -> Cx {
    let s = Cx {
        re: 0.0,
        im: TAU * f,
    };
    let (rf, rg) = (2e3 + track(low), 2e3 + track(low));
    let (c12, c10) = (s * Cx::real(33e-9), s * Cx::real(33e-9));
    let g = |r: f64| Cx::real(1.0 / r);
    let a = [
        [g(680.0) + g(1e3) + c12, -c12, Cx::ZERO],
        [-c12, c12 + c10 + g(rf), -(c10 + g(rf))],
        [Cx::ZERO, -c10, c10 + g(rg)],
    ];
    solve(a, [g(680.0), Cx::ZERO, Cx::ZERO])[2]
}

/// A unity Sallen-Key low-pass section's output over its input.
fn drawn_low_pass(f: f64, r1: f64, r2: f64, cf: f64, cg: f64) -> Cx {
    let s = Cx {
        re: 0.0,
        im: TAU * f,
    };
    let g = |r: f64| Cx::real(1.0 / r);
    let a = [
        [
            g(r1) + g(r2) + s * Cx::real(cf),
            -(g(r2) + s * Cx::real(cf)),
        ],
        [-g(r2), g(r2) + s * Cx::real(cg)],
    ];
    solve(a, [g(r1), Cx::ZERO])[1]
}

/// IC5.a's output over IC6.a's: the two high cut sections.
fn drawn_high_cut(f: f64, high: f64, c5: C5) -> Cx {
    let r = 2e3 + track(high);
    let c5 = if c5 == C5::Drawing { 150e-9 } else { 15e-9 };
    drawn_low_pass(f, r, r, 15e-9, 15e-9) * drawn_low_pass(f, r, r, c5, 15e-9)
}

/// J17 over the band pass's input (IC7.b's output).
fn drawn_band_pass(f: f64, low: f64, high: f64, c5: C5) -> Cx {
    drawn_high_pass(f, low) * drawn_high_cut(f, high, c5) * Cx::real(2.7e3 / 12.7e3)
}

// ---------------------------------------------------------------------------------------------
// Measurement.

type Probe = fn(&EspOutput, &EspNodes) -> f64;

/// Drive a sine of `amp` V at `f` Hz into J8 (or the band pass's input) for `settle` s, then
/// return each probe's complex amplitude over a Hann-windowed span of whole cycles.
fn lock_in<const P: usize>(
    esp: &mut Esp,
    f: f64,
    amp: f64,
    via_bpf: bool,
    settle: f64,
    probes: [Probe; P],
) -> [Cx; P] {
    let rate = esp.rate();
    let w = TAU * f / rate;
    let settle_n = (settle * rate) as usize;
    let cycles = (0.08 * f).ceil().max(16.0);
    let n = (cycles * rate / f).round() as usize;
    let mut acc = [Cx::ZERO; P];
    let mut norm = 0.0;
    for i in 0..settle_n + n {
        let x = amp * (w * i as f64).sin();
        let o = if via_bpf {
            esp.step_with_bpf_in(0.0, Some(x))
        } else {
            esp.step(x)
        };
        if i >= settle_n {
            let k = (i - settle_n) as f64;
            let hann = 0.5 - 0.5 * (TAU * k / n as f64).cos();
            let nodes = esp.nodes();
            let (sin, cos) = (w * i as f64).sin_cos();
            for p in 0..P {
                let y = probes[p](&o, &nodes) * hann;
                acc[p] = acc[p]
                    + Cx {
                        re: y * sin,
                        im: y * cos,
                    };
            }
            norm += hann;
        }
    }
    acc.map(|a| Cx {
        re: 2.0 * a.re / (norm * amp),
        im: 2.0 * a.im / (norm * amp),
    })
}

fn log_space(lo: f64, hi: f64, n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| lo * (hi / lo).powf(i as f64 / (n - 1) as f64))
}

// ---------------------------------------------------------------------------------------------
// 1. Preamplifier.

#[test]
fn preamp_gain_divider_and_clipping() {
    println!("== 1. SIGNAL LEVEL preamplifier, AMP OUT divider, overdrive ==");
    // `esp.md`'s ngspice IC7.b gains at 1 kHz (finite-gain OA4558 card).
    let ngspice = [(0.5, 14.2555), (1.0, 4633.57)];
    for gain in [0.1, 0.25, 0.5, 0.75, 1.0] {
        let mut e = build(&panel(gain, 0.0, 1.0, 1.0, 0.5), RATE, C5::Drawing);
        let drawn = drawn_preamp(1000.0, gain).abs();
        // Keep IC7.b at about 2 V peak.
        let amp = 2.0 / (drawn / (2.7 / 24.7));
        let [jack, node] = lock_in(
            &mut e,
            1000.0,
            amp,
            false,
            0.3,
            [|o, _| o.amp_out, |_, n| n.amplifier],
        );
        let ratio = jack.abs() / node.abs();
        let err = jack.abs() / drawn - 1.0;
        println!(
            "gain {gain:.2}: J9/J8 {:.6} V/V, drawn ideal {:.6} ({:+.4} %), IC7.b {:.4} V/V, J9/IC7.b {ratio:.6} (R46/(R47+R46) {:.6})",
            jack.abs(),
            drawn,
            100.0 * err,
            node.abs(),
            2.7 / 24.7
        );
        assert!(err.abs() < 0.005, "gain {gain}: {err}");
        assert!((ratio - 2.7 / 24.7).abs() < 1e-9);
        if let Some((_, spice)) = ngspice.iter().find(|(g, _)| *g == gain) {
            let off = node.abs() / spice - 1.0;
            println!(
                "          ngspice IC7.b {spice} V/V: {:+.3} % (card's finite gain)",
                100.0 * off
            );
            assert!(off.abs() < 0.04, "gain {gain} vs ngspice {off}");
        }
    }
    // Overdrive: 0.2 V at 200 Hz with SIGNAL LEVEL at maximum (about 4700 times).
    let mut e = build(&panel(1.0, 0.0, 1.0, 1.0, 0.5), RATE, C5::Drawing);
    let (mut hi, mut lo, mut first_hi, mut sq, mut jack_hi) =
        (f64::MIN, f64::MAX, f64::MIN, 0.0, 0.0_f64);
    let n = (0.5 * RATE) as usize;
    let mut count = 0.0;
    for i in 0..n {
        let o = e.step(0.2 * (TAU * 200.0 * i as f64 / RATE).sin());
        let nodes = e.nodes();
        assert!(o.amp_out.is_finite() && nodes.amplifier.is_finite());
        if i > n / 2 {
            hi = hi.max(nodes.amplifier);
            lo = lo.min(nodes.amplifier);
            first_hi = first_hi.max(nodes.first.abs());
            jack_hi = jack_hi.max(o.amp_out.abs());
            sq += nodes.amplifier * nodes.amplifier;
            count += 1.0;
        }
    }
    let rms = (sq / count).sqrt();
    println!(
        "overdrive 0.2 V @200 Hz, gain 1: IC7.b {lo:.4}..{hi:.4} V, |IC7.a| <= {first_hi:.4} V, J9 peak {jack_hi:.4} V, IC7.b rms/peak {:.4}",
        rms / hi
    );
    assert!((13.5..=14.0).contains(&hi) && (-14.0..=-13.5).contains(&lo));
    assert!(first_hi <= 14.0);
    assert!(jack_hi < 14.0 * 2.7 / 24.7 + 1e-9);
    assert!(rms / hi > 0.9, "a clipped wave is nearly square");
}

// ---------------------------------------------------------------------------------------------
// 2. Band pass.

#[test]
fn band_pass_matches_the_continuous_time_circuit() {
    println!("== 2. LOW CUT / HIGH CUT magnitude against the continuous-time circuit ==");
    let settings = [
        (0.0, 0.0, C5::Drawing),
        (0.0, 1.0, C5::Drawing),
        (0.5, 0.5, C5::Drawing),
        (0.25, 0.75, C5::Drawing),
        (1.0, 1.0, C5::Drawing),
        (0.0, 1.0, C5::EqualCapacitorAlternative),
        (0.5, 0.5, C5::EqualCapacitorAlternative),
    ];
    for rate in [RATE, 96_000.0] {
        let mut worst_band = 0.0_f64;
        for (low, high, c5) in settings {
            let mut e = build(&panel(0.5, low, high, 1.0, 0.5), rate, c5);
            let freqs: Vec<f64> = log_space(20.0, 10_000.0, 28).collect();
            let drawn: Vec<f64> = freqs
                .iter()
                .map(|f| drawn_band_pass(*f, low, high, c5).abs())
                .collect();
            let peak = drawn.iter().copied().fold(0.0, f64::max);
            let (mut band, mut all) = (0.0_f64, 0.0_f64);
            let mut row = String::new();
            for (f, d) in freqs.iter().zip(&drawn) {
                let [m] = lock_in(&mut e, *f, 0.5, true, 0.25, [|o, _| o.bpf_out]);
                let err = db(m.abs() / d);
                all = all.max(err.abs());
                // Passband and cutoff: within 6 dB of the response's maximum (both -3 dB
                // corners and beyond).
                if *d >= peak * 0.5 {
                    band = band.max(err.abs());
                    row.push_str(&format!(" {f:.0}:{err:+.3}"));
                }
            }
            let [hp, l1, l2, _] = e.section_frequencies();
            println!(
                "rate {rate:.0} low {low:.2} high {high:.2} {c5:?}: sections {hp:.1}/{l1:.1}/{l2:.1} Hz, peak {:.2} dB; max |err| passband+cutoff {band:.4} dB, 20 Hz-10 kHz {all:.4} dB",
                db(peak)
            );
            println!("    Hz:dB error within 6 dB of peak:{row}");
            worst_band = worst_band.max(band);
            assert!(band < 0.5, "{low} {high} {c5:?}: {band} dB");
        }
        println!("rate {rate:.0}: worst passband/cutoff error {worst_band:.4} dB");
    }
    // The high cut's composite -3 dB (IC5.a over IC6.a), `esp.md`'s ngspice AC table: within
    // 2 % at 48 kHz (bilinear warping of 5.3 kHz sections), 0.5 % at 96 kHz.
    for (rate, bound) in [(RATE, 0.02), (96_000.0, 0.005)] {
        for (c5, cut, spice) in [
            (C5::Drawing, 0.0, 44.541_f64),
            (C5::Drawing, 1.0, 2270.127),
            (C5::EqualCapacitorAlternative, 0.0, 45.246),
            (C5::EqualCapacitorAlternative, 1.0, 2308.828),
        ] {
            let mut e = build(&panel(0.5, cut, cut, 1.0, 0.5), rate, c5);
            let gain = |e: &mut Esp, f: f64| {
                let [a, b] = lock_in(e, f, 0.5, true, 0.15, [|_, n| n.lp_two, |_, n| n.hp_out]);
                a.abs() / b.abs()
            };
            let (mut lo, mut hi) = (spice * 0.8, spice * 1.25);
            for _ in 0..18 {
                let mid = (lo * hi).sqrt();
                if gain(&mut e, mid) > 0.5_f64.sqrt() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let edge = (lo * hi).sqrt();
            let drawn = {
                let (mut a, mut b) = (spice * 0.8, spice * 1.25);
                for _ in 0..60 {
                    let m = (a * b).sqrt();
                    if drawn_high_cut(m, cut, c5).abs() > 0.5_f64.sqrt() {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                (a * b).sqrt()
            };
            let off = edge / spice - 1.0;
            println!(
                "rate {rate:.0} high cut {cut} {c5:?}: composite -3 dB {edge:.3} Hz, drawn {drawn:.3} Hz, ngspice {spice} Hz ({:+.3} %)",
                100.0 * off
            );
            assert!(off.abs() < bound);
        }
    }
}

#[test]
fn band_pass_survives_abrupt_automation_and_returns_to_silence() {
    for rate in [
        1_000.0,
        31_999.0,
        32_000.0,
        44_100.0,
        48_000.0,
        192_000.0,
        1_536_000.0,
    ] {
        for c5 in [C5::Drawing, C5::EqualCapacitorAlternative] {
            let mut p = Panel::default();
            let mut e = build(&p, rate, c5);
            let before = audit::count();
            for i in 0..2048 {
                p.esp_low_cut = f64::from(i & 1 == 0);
                p.esp_high_cut = f64::from(i & 2 == 0);
                e.set_panel(&p).expect("valid controls");
                let x = match i % 127 {
                    0 => f64::NAN,
                    1 => f64::INFINITY,
                    2 => f64::NEG_INFINITY,
                    3 => f64::from_bits(1),
                    _ => 12.0 * (0.41 * i as f64).sin(),
                };
                let y = e.step_with_bpf_in(x, Some(x)).bpf_out;
                assert!(y.is_finite() && !y.is_subnormal() && y.abs() <= 14.0 * 2.7 / 12.7);
            }
            assert_eq!(audit::count(), before);
            // Let the widest setting ring down from an impulse, without resetting.
            p.esp_low_cut = 1.0;
            p.esp_high_cut = 1.0;
            e.set_panel(&p).expect("open cuts");
            e.step_with_bpf_in(0.0, Some(1.0));
            for _ in 0..(rate * 0.12) as usize + 16_384 {
                let y = e.step_with_bpf_in(0.0, Some(0.0)).bpf_out;
                assert!(y.is_finite() && !y.is_subnormal());
            }
            assert_eq!(e.nodes().lp_two, 0.0, "{rate} Hz {c5:?}");
        }
    }
}

/// Complex response of the actual sample loop from IC7.b to J17. A 1 V impulse stays well
/// inside the followers' rails. Sum it at the lab's frequencies, without phase or gain fitting.
fn band_pass_esr(panel: &Panel, rate: f64, c5: C5, reference: &plugin_kit_spice::Plot) -> f64 {
    let mut processor = build(panel, rate, c5);
    let impulse: Vec<_> = (0..(rate * 0.5) as usize)
        .map(|i| {
            processor
                .step_with_bpf_in(0.0, Some(f64::from(i == 0)))
                .bpf_out
        })
        .collect();
    assert!(impulse.iter().all(|v| v.is_finite()));
    assert!(
        impulse[impulse.len() - 128..]
            .iter()
            .all(|v| v.abs() < 1e-14)
    );
    let frequencies = reference.get("frequency").expect("AC grid");
    let input = reference.complex_vec("esp_amplifier").expect("IC7.b");
    let output = reference.complex_vec("esp_filter_out").expect("J17");
    let (mut error, mut energy, mut bins) = (0.0, 0.0, 0);
    for (i, &hz) in frequencies.iter().enumerate() {
        if !(20.0..=20_000.0).contains(&hz) {
            continue;
        }
        let at = |(re, im)| Cx { re, im };
        let spice = at(output[i]) / at(input[i]);
        let (im, re) = (-TAU * hz / rate).sin_cos();
        let z = Cx { re, im };
        let dsp = impulse
            .iter()
            .rev()
            .fold(Cx::ZERO, |sum, &v| sum * z + Cx::real(v));
        error += (dsp - spice).abs().powi(2);
        energy += spice.abs().powi(2);
        bins += 1;
    }
    assert_eq!(bins, 600);
    assert!(energy.is_finite() && energy > 0.0 && error.is_finite());
    10.0 * (error / energy).log10()
}

#[test]
fn band_pass_complex_response_matches_ngspice() {
    let Some(ng) = plugin_kit_spice::for_test("ESP band pass") else {
        return;
    };
    let cache = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("ms20-esp-ac");
    let mut worst = f64::NEG_INFINITY;
    for (low, high) in [
        (0.0, 0.0),
        (0.0, 1.0),
        (1.0, 0.0),
        (1.0, 1.0),
        (0.5, 0.5),
        (0.25, 0.75),
        (0.95, 0.98),
        // Held out until the pole and numerator mapping was fixed.
        (0.16, 0.995),
        (0.994, 0.997),
        (0.723, 0.887),
        (0.985, 0.462),
        (0.363, 0.143),
    ] {
        let p = panel(0.5, low, high, 1.0, 0.5);
        for c5 in [C5::Drawing, C5::EqualCapacitorAlternative] {
            let reference = ms20_lab::esp::ac(&ng, &p, c5, &cache).expect("ESP AC sweep");
            for rate in [44_100.0, 48_000.0, 96_000.0] {
                let esr = band_pass_esr(&p, rate, c5, &reference);
                println!("ESP {low} {high} {c5:?} {rate} {esr:.5} dB");
                worst = worst.max(esr);
                if low == 1.0 && high == 1.0 {
                    // Negative control. Raise all four HIGH CUT series resistances by 1% on
                    // the DSP side only (2k fixed plus VR5's 100k track, 0.1 ohm end stop).
                    let mut shifted = p;
                    shifted.esp_high_cut = 1.0 - (1.01 * 2000.1 - 2000.0) / 100_000.0;
                    let shifted_esr = band_pass_esr(&shifted, rate, c5, &reference);
                    println!("Perturbed {c5:?} {rate} {shifted_esr:.5} dB");
                    assert!(shifted_esr > -50.0);
                }
            }
        }
    }
    assert!(worst <= -50.0, "worst sweep {worst} dB");
}

// ---------------------------------------------------------------------------------------------
// 3. Envelope, trigger, PEAK LED.

#[test]
fn envelope_burst_threshold_and_peak_led() {
    println!("== 3. Envelope follower, TRIG OUT / TRIG LED, PEAK LED ==");
    // `esp.md`'s burst: default controls, 500 Hz at 0.4 V peak from 20 to 120 ms, 300 ms run.
    let mut e = build(&Panel::default(), RATE, C5::Drawing);
    let n = (0.3 * RATE) as usize;
    let mut trace = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / RATE;
        let x = if (0.02..0.12).contains(&t) {
            0.4 * (TAU * 500.0 * (t - 0.02)).sin()
        } else {
            0.0
        };
        let o = e.step(x);
        trace.push((t, o, e.nodes()));
    }
    let window = |a: f64, b: f64| trace.iter().filter(move |(t, _, _)| (a..b).contains(t));
    let amp_peak = window(0.1, 0.12)
        .map(|(_, _, n)| n.amplifier)
        .fold(f64::MIN, f64::max);
    let env_peak = window(0.1, 0.12)
        .map(|(_, o, _)| o.env_out)
        .fold(f64::MIN, f64::max);
    let attack = trace
        .iter()
        .find(|(t, o, _)| *t >= 0.02 && o.env_out >= 0.9 * env_peak)
        .map(|(t, _, _)| t - 0.02)
        .expect("attack");
    let at = |time: f64| trace[(time * RATE).round() as usize].1.env_out;
    let tau = 0.022 / (at(0.14) / at(0.162)).ln();
    let mean = |a: f64, b: f64| {
        let v: Vec<f64> = window(a, b).map(|(_, o, _)| o.trig_out).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    let (rest, active, released) = (mean(0.005, 0.015), mean(0.1, 0.12), mean(0.28, 0.3));
    let led_active = window(0.1, 0.12)
        .map(|(_, o, _)| o.trig_led)
        .fold(f64::MAX, f64::min);
    let led_rest = window(0.005, 0.015)
        .map(|(_, o, _)| o.trig_led)
        .fold(f64::MIN, f64::max);
    println!(
        "burst: IC7.b peak {amp_peak:.4} V (ngspice 5.777), ENV OUT peak {env_peak:.4} V (4.059), attack to 90 % {:.3} ms (8.582), discharge tau {:.3} ms (21.958; R3 C1 22)",
        1e3 * attack,
        1e3 * tau
    );
    println!(
        "       TRIG OUT rest/active/released {rest:.4}/{active:.2e}/{released:.4} V (ngspice 5.097/-5.44e-6/5.097), TRIG LED rest {led_rest:.3} active {led_active:.3}"
    );
    assert!((amp_peak / 5.777 - 1.0).abs() < 0.015);
    assert!((env_peak / 4.059 - 1.0).abs() < 0.02);
    assert!((attack / 8.582e-3 - 1.0).abs() < 0.1);
    assert!((tau / 21.958e-3 - 1.0).abs() < 0.02);
    assert!((rest / 5.097 - 1.0).abs() < 0.01 && (released / 5.097 - 1.0).abs() < 0.01);
    assert!(active.abs() < 1e-3);
    assert!(led_rest < 1e-3 && led_active > 0.99);

    // THRESHOLD: VR3 (10 k) between R20 (680) from +15 V and R1 (820), its wiper through R21
    // (3.3 k) against R19 (100 k) from IC1.b's output at its rails (+/-14 V); ENV OUT is half
    // IC1.a's output.
    for x in [0.2_f64, 0.5, 0.8] {
        let lower = (10e3 * x).clamp(0.1, 10e3 - 0.1);
        let (top, bottom) = (680.0 + 10e3 - lower, lower + 820.0);
        let vw = 15.0 * bottom / (top + bottom);
        let g21 = 1.0 / (top * bottom / (top + bottom) + 3.3e3);
        let thr = |d: f64| (vw * g21 + d / 100e3) / (g21 + 1.0 / 100e3) / 2.0;
        let (fire, release) = (thr(14.0), thr(-14.0));
        let mut e = build(&panel(0.5, 0.5, 0.5, 1.0, x), RATE, C5::Drawing);
        let model = e.trigger_levels();
        // A 2 kHz tone swelling to 0.9 V over 1.5 s, then fading over 1.5 s.
        let n = (3.0 * RATE) as usize;
        let (mut fired, mut freed) = (None, None);
        let mut last = 5.0;
        for i in 0..n {
            let t = i as f64 / RATE;
            let level = 0.9 * if t < 1.5 { t / 1.5 } else { (3.0 - t) / 1.5 };
            let o = e.step(level * (TAU * 2000.0 * t).sin());
            if last >= 2.5 && o.trig_out < 2.5 && fired.is_none() {
                fired = Some(o.env_out);
            }
            if last < 2.5 && o.trig_out >= 2.5 && fired.is_some() && freed.is_none() {
                freed = Some(o.env_out);
            }
            last = o.trig_out;
        }
        let (fired, freed) = (fired.expect("fires"), freed.expect("releases"));
        println!(
            "THRESHOLD {x}: fires at ENV {fired:.4} V (drawn {fire:.4}, model {:.4}), releases at {freed:.4} V (drawn {release:.4}, model {:.4})",
            model[0], model[1]
        );
        assert!((fired / fire - 1.0).abs() < 0.015 && (freed / release - 1.0).abs() < 0.015);
        assert!((model[0] / fire - 1.0).abs() < 1e-6 && (model[1] / release - 1.0).abs() < 1e-6);
    }

    // PEAK LED: TR5's base is R5 (100 k) from IC1.a's output against R6 (150 k) to -15 V;
    // it conducts from IC1.a near 11 V (ENV about 5.5 V) and saturates R7's LED by about
    // 12.5 V. A 1 kHz swell at SIGNAL LEVEL 0.5.
    let mut e = build(&panel(0.5, 0.5, 0.5, 1.0, 0.5), RATE, C5::Drawing);
    let n = (2.0 * RATE) as usize;
    let (mut onset, mut full, mut dark_max_env) = (None, None, 0.0_f64);
    for i in 0..n {
        let t = i as f64 / RATE;
        let o = e.step(0.65 * t / 2.0 * (TAU * 1000.0 * t).sin());
        if o.peak_led <= 0.0 {
            dark_max_env = dark_max_env.max(o.env_out);
        }
        if o.peak_led > 0.0 && onset.is_none() {
            onset = Some(o.env_out);
        }
        if o.peak_led >= 1.0 && full.is_none() {
            full = Some(o.env_out);
        }
        assert!((0.0..=1.0).contains(&o.peak_led));
    }
    let (onset, full) = (onset.expect("PEAK lights"), full.expect("PEAK saturates"));
    println!(
        "PEAK LED: dark up to ENV {dark_max_env:.4} V, lights at {onset:.4} V, full at {full:.4} V (drawn ~5.54 / ~6.27 V)"
    );
    assert!((5.3..5.8).contains(&onset) && (6.0..6.6).contains(&full));
}

// ---------------------------------------------------------------------------------------------
// 4. F-V converter.

/// CV OUT's mean over whole cycles after a 0.5 s settle (LOW CUT 0, HIGH CUT 1, CV ADJUST 1,
/// SIGNAL LEVEL 0.5, 0.4 V peak: `esp.md`'s converter fixture).
fn cv_mean(f: f64, rate: f64) -> (f64, f64) {
    let mut e = build(&panel(0.5, 0.0, 1.0, 1.0, 0.5), rate, C5::Drawing);
    let settle = (0.5 * rate) as usize;
    let cycles = (0.3 * f).ceil().max(3.0);
    let n = (cycles * rate / f).round() as usize;
    let (mut sum, mut lo, mut hi) = (0.0, f64::MAX, f64::MIN);
    for i in 0..settle + n {
        let o = e.step(0.4 * (TAU * f * i as f64 / rate).sin());
        if i >= settle {
            sum += o.cv_out;
            lo = lo.min(o.cv_out);
            hi = hi.max(o.cv_out);
        }
    }
    (sum / n as f64, hi - lo)
}

#[test]
fn fv_converter_tracks_octaves_in_hertz_per_volt() {
    println!("== 4. F-V converter ==");
    let e = build(&panel(0.5, 0.0, 1.0, 1.0, 0.5), RATE, C5::Drawing);
    let [rise, fall] = e.fv_pulse_seconds();
    println!(
        "pulse after a rising / falling IC2.a edge: {:.3} / {:.3} us (ngspice logic mean 0.7703 V at 100 Hz: 256.8 us)",
        1e6 * rise,
        1e6 * fall
    );
    for rate in [RATE, 96_000.0] {
        let points: Vec<(f64, f64, f64)> = [110.0, 220.0, 440.0, 880.0]
            .iter()
            .map(|f| {
                let (cv, ripple) = cv_mean(*f, rate);
                (*f, cv, ripple)
            })
            .collect();
        for (f, cv, ripple) in &points {
            println!(
                "rate {rate:.0}: {f:.0} Hz -> CV OUT {cv:.5} V ({:.4} mV/Hz, ripple {:.1} mV p-p)",
                1e3 * cv / f,
                1e3 * ripple
            );
            assert!((cv / f / 7.3867e-3 - 1.0).abs() < 0.02, "slope at {f} Hz");
        }
        for w in points.windows(2) {
            let ratio = w[1].1 / w[0].1;
            println!(
                "rate {rate:.0}: CV({:.0}) / CV({:.0}) = {ratio:.5} ({:+.3} % from 2)",
                w[1].0,
                w[0].0,
                100.0 * (ratio / 2.0 - 1.0)
            );
            assert!((ratio / 2.0 - 1.0).abs() < 0.02);
        }
    }
    // `esp.md`'s ngspice whole-processor converter table (D38/D39), CV OUT means.
    for (f, spice) in [
        (50.0, 0.369344855),
        (100.0, 0.738671345),
        (500.0, 3.690194359),
        (1000.0, 7.344386545),
    ] {
        let (cv, _) = cv_mean(f, RATE);
        let off = cv / spice - 1.0;
        println!(
            "ngspice point {f:.0} Hz: CV OUT {cv:.5} V vs {spice:.5} V ({:+.3} %)",
            100.0 * off
        );
        assert!(off.abs() < 0.015);
    }
    // The following boundary: ngspice brackets it at 10.5..10.6 Hz (IC5.a's negative peak
    // against IC2.a's -67.4 mV threshold).
    for f in [8.0, 10.0, 10.5, 10.6, 11.0, 13.0] {
        let (cv, _) = cv_mean(f, RATE);
        println!("tracking boundary scan {f:.1} Hz: CV OUT {cv:.5} V");
    }
    let (cv_low, _) = cv_mean(8.0, RATE);
    let (cv_high, _) = cv_mean(13.0, RATE);
    assert!(cv_low.abs() < 1e-3 && (cv_high / 13.0 / 7.3867e-3 - 1.0).abs() < 0.05);
}

// ---------------------------------------------------------------------------------------------
// 5. Sweeps, allocation, reset, CPU.

#[test]
fn live_sweeps_are_stable_allocation_free_and_cheap() {
    println!("== 5. Live knob sweeps, allocations, reset, CPU ==");
    let mut e = build(&Panel::default(), RATE, C5::Drawing);
    let mut p = Panel::default();
    let n = (4.0 * RATE) as usize;
    let mut noise = 0x2545_f491_4f6c_dd1d_u64;
    let (mut amp_max, mut bpf_max, mut env_max, mut cv_max) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let before = audit::count();
    let t0 = Instant::now();
    for i in 0..n {
        let t = i as f64 / RATE;
        let tri = |rate: f64| 0.5 - 0.5 * (TAU * rate * t).cos();
        p.esp_gain = tri(0.37);
        p.esp_low_cut = tri(1.3);
        p.esp_high_cut = tri(2.1);
        p.esp_cv_adjust = tri(0.9);
        p.esp_threshold = tri(0.6);
        e.set_panel(&p).expect("valid panel");
        noise ^= noise << 13;
        noise ^= noise >> 7;
        noise ^= noise << 17;
        let white = (noise >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        // From silence to heavy overdrive: a swept tone, a bass note and noise.
        let level = 2.0 * tri(0.25);
        let x = level
            * (0.5 * (TAU * (100.0 + 3000.0 * tri(0.2)) * t).sin()
                + 0.3 * (TAU * 55.0 * t).sin()
                + 0.2 * white);
        let o = e.step(x);
        let fields = [
            o.amp_out, o.bpf_out, o.env_out, o.trig_out, o.cv_out, o.peak_led, o.trig_led,
        ];
        assert!(fields.iter().all(|v| v.is_finite()), "non-finite at {t}");
        amp_max = amp_max.max(o.amp_out.abs());
        bpf_max = bpf_max.max(o.bpf_out.abs());
        env_max = env_max.max(o.env_out.abs());
        cv_max = cv_max.max(o.cv_out.abs());
        assert!(o.amp_out.abs() <= 14.0 * 2.7 / 24.7 + 1e-9);
        assert!(o.bpf_out.abs() <= 14.0 * 2.7 / 12.7 + 1e-9);
        assert!((-0.5..=7.0).contains(&o.env_out));
        assert!((-1e-3..=5.2).contains(&o.trig_out));
        assert!((-0.1..=13.5).contains(&o.cv_out));
        assert!((0.0..=1.0).contains(&o.peak_led) && (0.0..=1.0).contains(&o.trig_led));
    }
    let sweep_ns = t0.elapsed().as_secs_f64() * 1e9 / n as f64;
    let allocations = audit::count() - before;
    println!(
        "sweep: 4 s, set_panel + step every sample: {allocations} allocations, {sweep_ns:.1} ns/sample; |J9| <= {amp_max:.3}, |J17| <= {bpf_max:.3}, ENV <= {env_max:.3}, CV <= {cv_max:.3} V"
    );
    assert_eq!(allocations, 0);

    // Non-finite input reads as silence; bad controls are rejected without touching the state.
    let o = e.step(f64::NAN);
    assert!(o.amp_out.is_finite() && o.cv_out.is_finite());
    assert!(
        e.set_panel(&Panel {
            esp_gain: 1.5,
            ..Panel::default()
        })
        .is_err()
    );
    assert!(Esp::new(&Panel::default(), &CAL, 1.0).is_err());

    // Reset returns to a fresh processor's rest.
    e.set_panel(&Panel::default()).expect("valid");
    e.reset();
    let mut fresh = build(&Panel::default(), RATE, C5::Drawing);
    for i in 0..4800 {
        let x = 0.3 * (TAU * 330.0 * i as f64 / RATE).sin();
        assert_eq!(e.step(x), fresh.step(x));
    }

    // CPU: default controls with a tone (the converter pulsing), then set_panel alone.
    let mut e = build(&panel(0.6, 0.0, 1.0, 1.0, 0.5), RATE, C5::Drawing);
    let n = 4_000_000;
    let t0 = Instant::now();
    let mut acc = 0.0;
    for i in 0..n {
        let o = e.step(0.4 * (TAU * 440.0 * i as f64 / RATE).sin());
        acc += o.cv_out + o.bpf_out;
    }
    black_box(acc);
    let step_ns = t0.elapsed().as_secs_f64() * 1e9 / n as f64;
    let m = 200_000;
    let t0 = Instant::now();
    for i in 0..m {
        let x = (i % 1000) as f64 / 1000.0;
        e.set_panel(black_box(&panel(x, 1.0 - x, x, x, x)))
            .expect("valid");
    }
    let panel_ns = t0.elapsed().as_secs_f64() * 1e9 / m as f64;
    println!(
        "CPU: step {step_ns:.1} ns/sample ({:.3} % of one core at 48 kHz); set_panel (all five moved) {panel_ns:.0} ns",
        100.0 * step_ns * 1e-9 * RATE
    );
    // Shared CI runners set IF20_NO_TIMING_LIMITS=1: measured and printed, not enforced.
    assert!(std::env::var_os("IF20_NO_TIMING_LIMITS").is_some() || step_ns < 1000.0);
    assert_eq!(e.c5(), C5::Drawing);
}
