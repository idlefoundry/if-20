//! Upsampling and decimation by two for a block run above the host's rate: Kaiser-windowed
//! linear-phase half-band FIR (pass band to 0.21 of the higher rate, stop band from 0.29,
//! 100 dB), matching `plugin_kit_circuit::over::Half` to machine precision (`< 1e-14`) while
//! exploiting the exact half-band zeros and symmetry in fixed-size stack buffers.

/// The stop band, dB.
const ATTEN: f64 = 100.0;

/// Half-band Kaiser parameters matching `plugin_kit_circuit::over::Half`:
/// `n0 = ceil((100 - 7.95) / (14.36 * 0.08)) + 1 = 82`, `d = ceil(82 / 4) = 21`, `N = 4d + 1 = 85`.
const D: usize = 21;
const N: usize = 4 * D + 1; // 85
const HALF_LEN: usize = 2 * D + 1; // 43 (even phase length)
const ODD_HALF: usize = D; // 21 (half of the 42 symmetric odd taps)

/// Builds the full-rate 85-tap Kaiser half-band impulse response (`fc = 0.25`), with analytical
/// exact zeros at every non-centre even offset (`sin(pi * k) == 0`).
fn halfband_taps() -> [f64; N] {
    let beta = 0.1102 * (ATTEN - 8.7);
    let m = (N - 1) as f64 * 0.5; // 42.0
    let i0 = bessel_i0(beta);
    let mut h = [0.0; N];
    for (i, slot) in h.iter_mut().enumerate() {
        let off = i as isize - (2 * D) as isize;
        if off == 0 {
            *slot = 0.5;
        } else if (off & 1) == 0 {
            // Exact half-band zero: sin(2 * pi * 0.25 * 2k) == 0.
            *slot = 0.0;
        } else {
            let x = off as f64;
            let sign = if ((off - 1) >> 1) & 1 == 0 { 1.0 } else { -1.0 };
            let sinc = sign / (std::f64::consts::PI * x);
            let r = x / m;
            *slot = sinc * bessel_i0(beta * libm::sqrt((1.0 - r * r).max(0.0))) / i0;
        }
    }
    h
}

/// Linear-phase half-band 2x interpolator (fixed-size, zero heap allocation, 21 multiplies/sample).
#[derive(Debug, Clone)]
pub struct Up2 {
    /// First half of the symmetric odd-phase taps (21 taps, normalized to unit DC gain).
    odd_half: [f64; ODD_HALF],
    /// The input, twice over (the last `HALF_LEN` inputs contiguous at `at + 1..at + 1 + HALF_LEN`).
    x: [f64; 2 * HALF_LEN],
    at: usize,
}

impl Default for Up2 {
    fn default() -> Up2 {
        Up2::new()
    }
}

impl Up2 {
    pub fn new() -> Up2 {
        let h = halfband_taps();
        let mut odd_sum = 0.0;
        for k in 0..2 * D {
            odd_sum += h[2 * k + 1];
        }
        let inv = 1.0 / odd_sum;
        let mut odd_half = [0.0; ODD_HALF];
        for (k, slot) in odd_half.iter_mut().enumerate() {
            *slot = h[2 * k + 1] * inv;
        }
        Up2 {
            odd_half,
            x: [0.0; 2 * HALF_LEN],
            at: 0,
        }
    }

    /// The delay, input samples (the output's, in output samples, is twice it).
    pub fn delay(&self) -> f64 {
        D as f64
    }

    /// The inputs its history holds.
    pub fn len(&self) -> usize {
        HALF_LEN
    }

    /// Whether its history holds none (never: it holds its filter's length).
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Its history filled with `v` (a voice at rest).
    pub fn fill(&mut self, v: f64) {
        self.x.fill(v);
    }

    /// One input sample into its history without an output (to load it with inputs it has not
    /// interpolated).
    #[inline]
    pub fn load(&mut self, v: f64) {
        let mut at = self.at + 1;
        if at >= HALF_LEN {
            at = 0;
        }
        self.at = at;
        self.x[at] = v;
        self.x[at + HALF_LEN] = v;
    }

    /// One input sample in, two output samples out.
    #[inline]
    pub fn push(&mut self, v: f64) -> (f64, f64) {
        let mut at = self.at + 1;
        if at >= HALF_LEN {
            at = 0;
        }
        self.at = at;
        self.x[at] = v;
        self.x[at + HALF_LEN] = v;
        // Newest input at `at + HALF_LEN`, oldest at `at + 1`.
        let x = &self.x[at + 1..at + 1 + HALF_LEN];
        // Even phase of a unit-DC-gain half-band filter is the centre sample alone.
        let even = x[D];
        // Odd phase: 21 symmetric pairs (`x[1 + k] + x[42 - k]`), 4-way accumulated for FMA ILP.
        let t = &self.odd_half;
        let mut s0 = 0.0;
        let mut s1 = 0.0;
        let mut s2 = 0.0;
        let mut s3 = 0.0;
        let mut k = 0;
        while k < 20 {
            s0 = super::rev1::fma(t[k], x[1 + k] + x[42 - k], s0);
            s1 = super::rev1::fma(t[k + 1], x[2 + k] + x[41 - k], s1);
            s2 = super::rev1::fma(t[k + 2], x[3 + k] + x[40 - k], s2);
            s3 = super::rev1::fma(t[k + 3], x[4 + k] + x[39 - k], s3);
            k += 4;
        }
        let odd = super::rev1::fma(t[20], x[21] + x[22], (s0 + s1) + (s2 + s3));
        (even, odd)
    }
}

/// Linear-phase half-band 2x decimator matching `plugin_kit_circuit::over::Half` to `< 1e-14`,
/// exploiting exact half-band zeros and symmetry (22 multiplies/sample instead of 85, zero heap).
#[derive(Debug, Clone)]
pub struct Down2 {
    /// Centre tap `h[42]` (normalized).
    centre: f64,
    /// First half of the 42 symmetric non-zero odd-offset taps (`h[1], h[3], ..., h[41]`).
    odd_half: [f64; ODD_HALF],
    /// Input ring buffer, twice over (last `N` inputs contiguous at `at + 1..at + 1 + N`).
    x: [f64; 2 * N],
    at: usize,
}

impl Default for Down2 {
    fn default() -> Down2 {
        Down2::new()
    }
}

impl Down2 {
    pub fn new() -> Down2 {
        let h = halfband_taps();
        let sum: f64 = h.iter().sum();
        let inv = 1.0 / sum;
        let mut odd_half = [0.0; ODD_HALF];
        for (k, slot) in odd_half.iter_mut().enumerate() {
            *slot = h[2 * k + 1] * inv;
        }
        Down2 {
            centre: h[2 * D] * inv,
            odd_half,
            x: [0.0; 2 * N],
            at: 0,
        }
    }

    /// The output's delay, output samples.
    pub fn delay(&self) -> usize {
        D
    }

    /// Its history filled with `v` (a voice at rest).
    pub fn fill(&mut self, v: f64) {
        self.x.fill(v);
    }

    /// Two input samples in, one output sample out (centred `delay` output samples back).
    #[inline]
    pub fn push(&mut self, a: f64, b: f64) -> f64 {
        let mut at = self.at + 1;
        if at >= N {
            at = 0;
        }
        self.x[at] = a;
        self.x[at + N] = a;
        at += 1;
        if at >= N {
            at = 0;
        }
        self.x[at] = b;
        self.x[at + N] = b;
        self.at = at;

        let x = &self.x[at + 1..at + 1 + N];
        let t = &self.odd_half;
        let mut s0 = self.centre * x[42];
        let mut s1 = 0.0;
        let mut s2 = 0.0;
        let mut s3 = 0.0;
        let mut k = 0;
        while k < 20 {
            let i0 = 2 * k + 1;
            let i1 = i0 + 2;
            let i2 = i0 + 4;
            let i3 = i0 + 6;
            s0 = super::rev1::fma(t[k], x[i0] + x[84 - i0], s0);
            s1 = super::rev1::fma(t[k + 1], x[i1] + x[84 - i1], s1);
            s2 = super::rev1::fma(t[k + 2], x[i2] + x[84 - i2], s2);
            s3 = super::rev1::fma(t[k + 3], x[i3] + x[84 - i3], s3);
            k += 4;
        }
        super::rev1::fma(t[20], x[41] + x[43], (s0 + s1) + (s2 + s3))
    }
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, q, mut k) = (1.0, 1.0, x * x / 4.0, 1.0);
    loop {
        term *= q / (k * k);
        sum += term;
        if term < 1e-17 * sum {
            return sum;
        }
        k += 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat to 20 kHz at 48 kHz in, its image (above 28 kHz) down by the stop band.
    #[test]
    fn the_interpolator() {
        // f a fraction of the input rate: the output's amplitude at f / 2 and at its image
        // 1/2 - f/2 of the output rate.
        let level = |f: f64| {
            let mut u = Up2::new();
            let mut y = Vec::new();
            for j in 0..8192 {
                let (a, b) = u.push(libm::cos(std::f64::consts::TAU * f * j as f64));
                if j >= 1024 {
                    y.push(a);
                    y.push(b);
                }
            }
            // Hann-windowed, so the tone's leakage stays under the image.
            let amp = |g: f64| {
                let (mut re, mut im, mut sum) = (0.0, 0.0, 0.0);
                let len = y.len() as f64;
                for (n, v) in y.iter().enumerate() {
                    let w = 0.5 - 0.5 * libm::cos(std::f64::consts::TAU * n as f64 / len);
                    let (s, c) = libm::sincos(std::f64::consts::TAU * g * n as f64);
                    re += w * v * c;
                    im += w * v * s;
                    sum += w;
                }
                2.0 * re.hypot(im) / sum
            };
            (amp(f / 2.0), amp(0.5 - f / 2.0))
        };
        for f in [0.01, 0.1, 0.2, 0.4] {
            let (g, image) = level(f);
            assert!((g - 1.0).abs() < 2e-3, "pass band at {f}: {g}");
            assert!(20.0 * image.log10() < -94.0, "image of {f}: {image:e}");
        }
        let mut u = Up2::new();
        let d = u.delay();
        assert_eq!(d.fract(), 0.0, "a whole number of input samples");
        let mut out = Vec::new();
        for j in 0..64 {
            let (a, b) = u.push(if j == 10 { 1.0 } else { 0.0 });
            out.push(a);
            out.push(b);
        }
        let peak = (0..out.len())
            .max_by(|&i, &j| out[i].total_cmp(&out[j]))
            .expect("one");
        assert_eq!(peak, 20 + 2 * d as usize, "the delay");
    }

    /// `Down2` matches `plugin_kit_circuit::over::Half` to machine precision across a broadband drive.
    #[test]
    fn down2_matches_kit_half() {
        let mut fast = Down2::new();
        let mut kit = plugin_kit_circuit::over::Half::new();
        assert_eq!(fast.delay(), kit.delay());
        fast.fill(0.123);
        kit.fill(0.123);
        let mut max_diff = 0.0f64;
        for j in 0..4096 {
            let a = libm::sin(0.13 * j as f64) + 0.5 * libm::cos(1.7 * j as f64);
            let b = libm::sin(0.13 * (j as f64 + 0.5)) + 0.5 * libm::cos(1.7 * (j as f64 + 0.5));
            let y_fast = fast.push(a, b);
            let y_kit = kit.push(a, b);
            max_diff = max_diff.max((y_fast - y_kit).abs());
        }
        assert!(
            max_diff < 1e-14,
            "Down2 vs over::Half max_diff = {max_diff:e}"
        );
    }
}
