//! The noise source at HI (KLM-128: the avalanche junction, TR2's amplifier with R33 and C7, the
//! coupling capacitors, IC4.b's WHITE amplifier with VR3, and IC4.a's PINK filter with R28 and
//! C2), from the transcription's parts through plugin-kit's circuit engine.
//!
//! The circuit is linear about its operating point at the noise's level: the reference's source
//! is 3.5 mV rms (`ms20-lab`'s `aux::noise_voltage`), which moves the avalanche junction's
//! current by about half a per cent and TR2's base by a fraction of a millivolt, so what its
//! devices add beyond their slopes lies some 70 dB down (`docs/work/rt-voice-audio-report.md`
//! measures it against ngspice's transient). So the model is the network linearised at its DC
//! operating point (the engine's own, from the device cards: `ss::System` with each junction's
//! capacitance in the linear part), as modes (`ss::Modal`), stepped exactly for its input:
//!
//! - with the reference's source ([`Source::Reference`]), the lab's very knots (the seeded
//!   Gaussian sequence through its 63-tap low-pass, piecewise linear at 192 kHz): each step is
//!   the exact response to the knots inside it, so the model meets ngspice sample by sample;
//! - with the playing source ([`Source::White`]), a white Gaussian sequence at the model's rate
//!   with the reference's in-band level, held over each step, each output then through a short
//!   symmetric FIR of its own that undoes the hold's spectral tilt (a step-invariant integrator
//!   gains up to 3 dB in the top octave, PINK's double integrator loses as much), so the
//!   outputs' spectra are the circuit's response to a flat source below half the rate.
//!
//! Modes whose step multiplier is below 1e-15 are folded into taps on the step's knots (the
//! op-amps' and junctions' poles at a 48 kHz step); a mode carrying nothing to either output is
//! dropped. The outputs are WHITE and PINK as their jacks reach them (`@white`, `@pink`,
//! unloaded); SW-1's NOISE position takes WHITE through R37 (the mixer's Thevenin source).
//! Building is not for the audio thread; stepping allocates nothing.

use crate::adapt;
use crate::calibration::Calibration;
use ms20_circuit::Panel;
use ms20_circuit::part::Section;
use plugin_kit_circuit::la::{C64, Lu, Mat};
use plugin_kit_circuit::{dc, net::Net, ss};

/// The lab's noise generator (`ms20-lab`'s `aux`): its seed, knot rate and level.
pub const NOISE_SEED: u64 = 19_800_120;
pub const NOISE_RATE: f64 = 192_000.0;
pub const NOISE_STD_VOLTS: f64 = 3.5e-3;
/// Its low-pass: taps and cutoff (a share of the knot rate).
pub const TAPS: usize = 63;
pub const CUTOFF: f64 = 20_000.0 / NOISE_RATE;
/// The playing source's output FIRs: their half length (taps `2 L + 1`) and the band they are
/// fitted over, a share of the rate (the 16 kHz octave's top edge at 48 kHz).
pub const FIR_HALF: usize = 4;
pub const FIR_BAND: f64 = 0.4714;
/// The node the lab's noise voltage drives (in series with the avalanche junction).
pub const JUNCTION: &str = "noise_junction";

/// The lab's low-pass taps (a Hann-windowed sinc at [`CUTOFF`]), as `aux::noise_voltage` makes
/// them.
pub fn taps() -> [f64; TAPS] {
    std::array::from_fn(|i| {
        let x = i as f64 - 31.0;
        let sinc = if x == 0.0 {
            2.0 * CUTOFF
        } else {
            (std::f64::consts::TAU * CUTOFF * x).sin() / (std::f64::consts::PI * x)
        };
        sinc * 0.5 * (1.0 - (std::f64::consts::TAU * i as f64 / 62.0).cos())
    })
}

/// The lab's Gaussian sequence: xorshift64 uniforms in pairs through Box and Muller's transform,
/// each pair giving `r cos` then `r sin`.
#[derive(Debug, Clone)]
pub struct Gauss {
    state: u64,
    spare: Option<f64>,
}

impl Gauss {
    pub fn new(seed: u64) -> Gauss {
        Gauss {
            state: seed,
            spare: None,
        }
    }

    #[inline]
    fn uniform(&mut self) -> f64 {
        let mut s = self.state;
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        self.state = s;
        ((s >> 11) as f64 + 0.5) / 9_007_199_254_740_992.0
    }

    #[inline]
    pub fn sample(&mut self) -> f64 {
        if let Some(v) = self.spare.take() {
            return v;
        }
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let angle = std::f64::consts::TAU * self.uniform();
        let (s, c) = angle.sin_cos();
        self.spare = Some(radius * s);
        radius * c
    }
}

/// The lab's knots at [`NOISE_RATE`], one by one: knot `i` is the low-pass's taps on Gaussians
/// `i` to `i + 62`, scaled to [`NOISE_STD_VOLTS`] over the taps' root sum of squares.
#[derive(Debug, Clone)]
pub struct Knots {
    gauss: Gauss,
    taps: [f64; TAPS],
    buf: [f64; TAPS],
    at: usize,
    scale: f64,
}

impl Knots {
    pub fn new() -> Knots {
        let taps = taps();
        let rms = taps.iter().map(|v| v * v).sum::<f64>().sqrt();
        let mut gauss = Gauss::new(NOISE_SEED);
        let buf = std::array::from_fn(|_| gauss.sample());
        Knots {
            gauss,
            taps,
            buf,
            at: 0,
            scale: NOISE_STD_VOLTS / rms,
        }
    }

    #[inline]
    pub fn knot(&mut self) -> f64 {
        let (a, b) = self.buf.split_at(self.at);
        let (ta, tb) = self.taps.split_at(TAPS - self.at);
        let s: f64 = ta.iter().zip(b).map(|(t, g)| t * g).sum::<f64>()
            + tb.iter().zip(a).map(|(t, g)| t * g).sum::<f64>();
        self.buf[self.at] = self.gauss.sample();
        self.at = (self.at + 1) % TAPS;
        s * self.scale
    }
}

impl Default for Knots {
    fn default() -> Self {
        Knots::new()
    }
}

/// The source driving the junction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The lab's knots, exact: the model's rate must divide [`NOISE_RATE`].
    Reference,
    /// A white Gaussian sequence at the model's rate, the playing source.
    White,
}

// The playing source's FIRs and histories are its working state, stepped every sample: kept in
// place rather than behind a pointer.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
enum Generator {
    Reference(Box<Knots>),
    White {
        gauss: Gauss,
        sigma: f64,
        /// Each output's FIR and its doubled history of the outputs' departures from the operating point.
        fir: [[f64; 2 * FIR_HALF + 1]; 2],
        hist: [[f64; 2 * (2 * FIR_HALF + 1)]; 2],
        at: usize,
    },
}

/// The linearised noise section as modes, built once from a calibration.
#[derive(Debug, Clone)]
pub struct Linear {
    /// Each mode's rate, its input weight (from the junction) and its outputs' weights (WHITE,
    /// PINK): a mode's response to `u` is `Re(c b / (s - mu))`, with its conjugate implied
    /// where the mode is complex (the kit's pairs).
    pub mu: Vec<C64>,
    pub b: Vec<C64>,
    pub c: Vec<[C64; 2]>,
    /// The direct feedthrough and the operating point's outputs, V.
    pub d: [f64; 2],
    pub y0: [f64; 2],
}

impl Linear {
    /// The noise section of `cal`, linearised at its operating point.
    pub fn of(cal: &Calibration) -> Result<Linear, String> {
        let parts = cal.parts(&[Section::Noise], &Panel::default())?;
        let kparts = adapt::parts(&parts)?;
        let net = Net::build(&kparts, &adapt::opts(&[JUNCTION]), &adapt::circuit());
        let iu = net
            .inputs
            .iter()
            .position(|n| n == JUNCTION)
            .ok_or("no junction input")?;
        let u0 = vec![1.0, 0.0];
        let op = dc::operating_point(&net, &u0)?;
        let sys = ss::System::with_options(&net, &op, &u0, &["white", "pink"], true);
        let modal = ss::Modal::new(&sys);
        if modal.residual.is_nan() || modal.residual >= 1e-12 {
            return Err(format!("noise modes: residual {:e}", modal.residual));
        }
        let rows = [sys.nv, sys.nv + 1];
        let mut out = Linear {
            mu: Vec::new(),
            b: Vec::new(),
            c: Vec::new(),
            d: [sys.d[(rows[0], iu)], sys.d[(rows[1], iu)]],
            y0: [sys.y0[rows[0]], sys.y0[rows[1]]],
        };
        // A mode carrying nothing measurable to either output (relative to the largest) is
        // dropped: its DC share and its share at high frequency both below 1e-12 of the rest.
        let share = |i: usize| -> (f64, f64) {
            let g = |k: usize| (modal.c[rows[k]][i] * modal.b[i][iu]).abs();
            let hf = g(0).max(g(1));
            (hf / modal.mu[i].abs(), hf)
        };
        let (dc_max, hf_max) = (0..modal.mu.len())
            .map(share)
            .fold((0.0f64, 0.0f64), |a, s| (a.0.max(s.0), a.1.max(s.1)));
        for i in 0..modal.mu.len() {
            let (dc, hf) = share(i);
            if dc < 1e-12 * dc_max && hf < 1e-12 * hf_max {
                continue;
            }
            if modal.mu[i].re >= 0.0 {
                return Err(format!("unstable noise mode {:?}", modal.mu[i]));
            }
            out.mu.push(modal.mu[i]);
            out.b.push(modal.b[i][iu]);
            out.c.push([modal.c[rows[0]][i], modal.c[rows[1]][i]]);
        }
        if out.mu.is_empty() || !out.y0.iter().all(|v| v.is_finite()) {
            return Err("no noise modes".into());
        }
        Ok(out)
    }

    /// The circuit's response from the junction to WHITE (`k` 0) or PINK (1) at `hz`.
    pub fn response(&self, k: usize, hz: f64) -> C64 {
        let s = C64::new(0.0, std::f64::consts::TAU * hz);
        let mut h = C64::new(self.d[k], 0.0);
        for i in 0..self.mu.len() {
            let g = self.c[i][k] * self.b[i];
            let one = g / (s - self.mu[i]);
            h = h + if self.mu[i].im == 0.0 {
                one
            } else {
                // The pair: half of this mode and half of its conjugate.
                (one + g.conj() / (s - self.mu[i].conj())).scale(0.5)
            };
        }
        h
    }
}

/// `x^n` for a complex `x`.
fn powc(x: C64, n: usize) -> C64 {
    let mut p = C64::ONE;
    for _ in 0..n {
        p = p * x;
    }
    p
}

/// The noise source at HI.
#[derive(Debug, Clone)]
pub struct Noise {
    pub linear: Linear,
    pub source: Source,
    rate: f64,
    /// Knots a step (the reference's), so `r + 1` knots enter each step, the first the last
    /// step's end.
    r: usize,
    /// The modes kept as states: their step multipliers, their knot weights (`r + 1` each,
    /// with `b`), their outputs' weights.
    e: Vec<C64>,
    w: Vec<C64>,
    c: Vec<[C64; 2]>,
    /// The folded modes' and the feedthrough's taps on the knots, per output.
    fast: Vec<[f64; 2]>,
    z: Vec<C64>,
    knots: Vec<f64>,
    generator: Generator,
}

impl Noise {
    /// The noise source of `cal` at `rate`, from `source`. With [`Source::Reference`] the rate
    /// must divide 192 kHz.
    pub fn new(cal: &Calibration, rate: f64, source: Source) -> Result<Noise, String> {
        let linear = Linear::of(cal)?;
        Noise::with_linear(linear, rate, source)
    }

    pub fn with_linear(linear: Linear, rate: f64, source: Source) -> Result<Noise, String> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err("invalid rate".into());
        }
        let h = 1.0 / rate;
        let r = match source {
            Source::Reference => {
                let r = (NOISE_RATE / rate).round();
                if r < 1.0 || (r * rate - NOISE_RATE).abs() > 1e-6 {
                    return Err(format!(
                        "the reference source needs a rate dividing 192 kHz, not {rate}"
                    ));
                }
                r as usize
            }
            Source::White => 1,
        };
        let mut s = Noise {
            linear,
            source,
            rate,
            r,
            e: Vec::new(),
            w: Vec::new(),
            c: Vec::new(),
            fast: vec![[0.0; 2]; r + 1],
            z: Vec::new(),
            knots: vec![0.0; r + 1],
            generator: Generator::White {
                gauss: Gauss::new(NOISE_SEED),
                sigma: 0.0,
                fir: [[0.0; 2 * FIR_HALF + 1]; 2],
                hist: [[0.0; 2 * (2 * FIR_HALF + 1)]; 2],
                at: 0,
            },
        };
        for i in 0..s.linear.mu.len() {
            let (mu, b) = (s.linear.mu[i], s.linear.b[i]);
            let weights: Vec<C64> = match source {
                Source::Reference => {
                    let (e, g0, g1, _) = ss::weights(mu, h / r as f64);
                    (0..=r)
                        .map(|k| {
                            let mut w = C64::ZERO;
                            if k < r {
                                w = w + powc(e, r - 1 - k) * g0;
                            }
                            if k >= 1 {
                                w = w + powc(e, r - k) * g1;
                            }
                            w * b
                        })
                        .collect()
                }
                // Held: the step's first knot over the whole step.
                Source::White => {
                    let (_, _, _, ga) = ss::weights(mu, h);
                    vec![ga * b, C64::ZERO]
                }
            };
            let e = (mu.scale(h)).exp();
            if e.abs() < 1e-15 {
                // Folded: its state is its last step's knots alone; a pair's output is Re(c z),
                // its conjugate implied.
                for (k, w) in weights.iter().enumerate() {
                    for o in 0..2 {
                        s.fast[k][o] += (s.linear.c[i][o] * *w).re;
                    }
                }
            } else {
                s.e.push(e);
                s.w.extend(weights);
                s.c.push(s.linear.c[i]);
                s.z.push(C64::ZERO);
            }
        }
        // The feedthrough on the knot the outputs are read at (the step's end; the held knot).
        let at = match source {
            Source::Reference => r,
            Source::White => 0,
        };
        for o in 0..2 {
            s.fast[at][o] += s.linear.d[o];
        }
        s.generator = match source {
            Source::Reference => Generator::Reference(Box::default()),
            Source::White => {
                let fir = [s.correction(0)?, s.correction(1)?];
                Generator::White {
                    gauss: Gauss::new(NOISE_SEED),
                    sigma: Noise::white_sigma(rate),
                    fir,
                    hist: [[0.0; 2 * (2 * FIR_HALF + 1)]; 2],
                    at: 0,
                }
            }
        };
        s.start();
        Ok(s)
    }

    /// The playing source's standard deviation at `rate`: the reference's in-band level (its
    /// two-sided density `sigma^2 / (sum of taps squared x 192 kHz)`) held over a step of `1 /
    /// rate`.
    pub fn white_sigma(rate: f64) -> f64 {
        let t = taps();
        let sum2: f64 = t.iter().map(|v| v * v).sum();
        let density = NOISE_STD_VOLTS * NOISE_STD_VOLTS / (sum2 * NOISE_RATE);
        (density * rate).sqrt()
    }

    /// The reference's in-band two-sided density at the junction, V^2/Hz.
    pub fn density() -> f64 {
        Noise::white_sigma(1.0).powi(2)
    }

    /// The held source's response to WHITE (`k` 0) or PINK at `hz`, without the FIR (the model's
    /// own, a step late).
    pub fn held_response(&self, k: usize, hz: f64) -> C64 {
        let h = 1.0 / self.rate;
        let ph = -std::f64::consts::TAU * hz * h;
        let zi = C64::new(ph.cos(), ph.sin());
        let mut out = C64::new(self.linear.d[k], 0.0);
        for i in 0..self.linear.mu.len() {
            let (mu, b, c) = (self.linear.mu[i], self.linear.b[i], self.linear.c[i][k]);
            let (e, _, _, ga) = ss::weights(mu, h);
            let one = c * b * ga * zi / (C64::ONE - e * zi);
            out = out
                + if mu.im == 0.0 {
                    one
                } else {
                    let (ec, gac) = (e.conj(), ga.conj());
                    (one + (c * b).conj() * gac * zi / (C64::ONE - ec * zi)).scale(0.5)
                };
        }
        out
    }

    /// Output `k`'s FIR with the playing source: symmetric, `2 L + 1` taps, fitted by least
    /// squares in relative error to the circuit's response over the held model's, on 0 to
    /// [`FIR_BAND`] of the rate on a logarithmic grid (so the held model's spectrum is the
    /// circuit's), unity at DC.
    fn correction(&self, k: usize) -> Result<[f64; 2 * FIR_HALF + 1], String> {
        let n = FIR_HALF + 1;
        let mut ata = Mat::zeros(n, n);
        let mut atb = vec![0.0; n];
        let points = 400;
        let low: f64 = 20.0;
        for j in 0..=points {
            let f = low * (FIR_BAND * self.rate / low).powf(j as f64 / points as f64);
            let want = self.linear.response(k, f).abs() / self.held_response(k, f).abs();
            let w = std::f64::consts::TAU * f / self.rate;
            // Relative error: each row over its target, so every octave counts alike.
            let row: Vec<f64> = (0..n)
                .map(|k| if k == 0 { 1.0 } else { 2.0 * (k as f64 * w).cos() } / want)
                .collect();
            for a in 0..n {
                atb[a] += row[a];
                for b in 0..n {
                    ata[(a, b)] += row[a] * row[b];
                }
            }
        }
        let p = Lu::new(&ata).solve(&atb);
        let dc = p[0] + 2.0 * p[1..].iter().sum::<f64>();
        if !p.iter().all(|v| v.is_finite()) || !(dc > 0.5 && dc < 2.0) {
            return Err(format!("noise FIR fit failed: {p:?}"));
        }
        let mut fir = [0.0; 2 * FIR_HALF + 1];
        for k in 0..n {
            fir[FIR_HALF + k] = p[k] / dc;
            fir[FIR_HALF - k] = p[k] / dc;
        }
        Ok(fir)
    }

    /// Output `k`'s FIR with the playing source (empty with the reference source).
    pub fn fir(&self, k: usize) -> Vec<f64> {
        match &self.generator {
            Generator::White { fir, .. } => fir[k].to_vec(),
            Generator::Reference(_) => Vec::new(),
        }
    }

    /// The model's own output density at `hz` with the playing source, WHITE (`k` 0) or PINK,
    /// two-sided, V^2/Hz.
    pub fn white_density(&self, k: usize, hz: f64) -> f64 {
        let fir = self.fir(k);
        let w = std::f64::consts::TAU * hz / self.rate;
        let p: f64 = fir
            .iter()
            .enumerate()
            .map(|(j, t)| t * ((j as f64 - FIR_HALF as f64) * w).cos())
            .sum();
        let sigma = Noise::white_sigma(self.rate);
        let h = self.held_response(k, hz);
        sigma * sigma / self.rate * p * p * (h.re * h.re + h.im * h.im)
    }

    /// Back to the start: the generator from its seed, the modes at rest at its first input.
    pub fn start(&mut self) {
        let first = match &mut self.generator {
            Generator::Reference(k) => {
                *k.as_mut() = Knots::new();
                k.knot()
            }
            Generator::White {
                gauss, hist, at, ..
            } => {
                *gauss = Gauss::new(NOISE_SEED);
                *hist = [[0.0; 2 * (2 * FIR_HALF + 1)]; 2];
                *at = 0;
                0.0
            }
        };
        let mut k = 0;
        for i in 0..self.linear.mu.len() {
            let e = (self.linear.mu[i].scale(1.0 / self.rate)).exp();
            if e.abs() >= 1e-15 {
                self.z[k] = -(self.linear.b[i].scale(first)) / self.linear.mu[i];
                k += 1;
            }
        }
        self.knots.fill(first);
    }

    /// Reseeds the playing source's Gaussian generator (`Source::White`) so cloned polyphonic
    /// voices draw decorrelated sequences; the modes, FIR histories and output level are left
    /// where they are, so the change is seamless. `seed` is mixed through SplitMix64 (a zero
    /// xorshift state is never produced). The reference source (`Source::Reference`) is the
    /// lab's fixed sequence and is left untouched. Allocates nothing.
    pub fn reseed(&mut self, seed: u64) {
        if let Generator::White { gauss, .. } = &mut self.generator {
            let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            *gauss = Gauss::new(if z == 0 { NOISE_SEED } else { z });
        }
    }

    /// One step: `[white, pink]` at its end (with the playing source, a step after its input
    /// and its FIRs' `L` steps later still).
    #[inline]
    pub fn step(&mut self) -> [f64; 2] {
        let r = self.r;
        self.knots[0] = self.knots[r];
        let u = match &mut self.generator {
            Generator::Reference(k) => {
                for j in 1..=r {
                    self.knots[j] = k.knot();
                }
                return self.advance();
            }
            Generator::White { gauss, sigma, .. } => gauss.sample() * *sigma,
        };
        self.step_input(u)
    }

    /// With the playing source, one step with the junction's source held at `u` volts over it
    /// (its generator not drawn); with the reference source, an error's NaN.
    #[inline]
    pub fn step_input(&mut self, u: f64) -> [f64; 2] {
        if self.source != Source::White {
            return [f64::NAN; 2];
        }
        self.knots[0] = u;
        let mut y = self.advance();
        if let Generator::White { fir, hist, at, .. } = &mut self.generator {
            const N: usize = 2 * FIR_HALF + 1;
            let idx = *at;
            for o in 0..2 {
                let d = y[o] - self.linear.y0[o];
                hist[o][idx] = d;
                hist[o][idx + N] = d;
                let h = &hist[o][idx + 1..idx + 1 + N];
                let f = &fir[o];
                let mut v = self.linear.y0[o];
                for j in 0..N {
                    v += f[j] * h[j];
                }
                y[o] = v;
            }
            let next = idx + 1;
            *at = if next == N { 0 } else { next };
        }
        y
    }

    /// The modes over this step's knots; the outputs at its end.
    #[inline]
    fn advance(&mut self) -> [f64; 2] {
        let mut y = self.linear.y0;
        for (k, &u) in self.knots.iter().enumerate() {
            y[0] += self.fast[k][0] * u;
            y[1] += self.fast[k][1] * u;
        }
        let m = self.r + 1;
        for i in 0..self.e.len() {
            let mut z = self.e[i] * self.z[i];
            for (k, &u) in self.knots.iter().enumerate() {
                z = z + self.w[i * m + k].scale(u);
            }
            self.z[i] = z;
            let c = &self.c[i];
            y[0] += c[0].re * z.re - c[0].im * z.im;
            y[1] += c[1].re * z.re - c[1].im * z.im;
        }
        y
    }

    /// The modes kept as states, and the knots each step takes.
    pub fn shape(&self) -> (usize, usize) {
        (self.e.len(), self.r + 1)
    }
}
