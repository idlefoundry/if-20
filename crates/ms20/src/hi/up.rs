//! Upsampling by two for a block run above the host's rate: zero stuffing and a linear-phase
//! low-pass FIR (Kaiser window), to the same specification as the kit's decimator
//! (`plugin_kit_circuit::over::Half`: pass band to 0.21 of the higher rate, stop band from 0.29,
//! 100 dB), so the two match. The kit has no interpolator at the revision this crate pins; this
//! one is proposed for it (`docs/work/rt-filter-hi-2-report.md`).

/// The stop band, dB.
const ATTEN: f64 = 100.0;

#[derive(Debug, Clone)]
pub struct Up2 {
    /// The even and odd phases' taps, twice the filter's (zero stuffing halves the level).
    even: Vec<f64>,
    odd: Vec<f64>,
    /// The input, twice over (the last `len` inputs contiguous at `at`).
    x: Vec<f64>,
    at: usize,
    /// The even phase's one non-zero tap, when it has only one (a half-band filter).
    centre: (usize, bool),
}

impl Default for Up2 {
    fn default() -> Up2 {
        Up2::new()
    }
}

impl Up2 {
    pub fn new() -> Up2 {
        let (fp, fs) = (0.21, 0.29);
        let n0 = ((ATTEN - 7.95) / (14.36 * (fs - fp))).ceil() as usize + 1;
        let d = n0.div_ceil(4);
        let n = 4 * d + 1;
        let beta = 0.1102 * (ATTEN - 8.7);
        let fc = 0.5 * (fp + fs);
        let m = (n - 1) as f64 / 2.0;
        let i0 = bessel_i0(beta);
        let h: Vec<f64> = (0..n)
            .map(|i| {
                let x = i as f64 - m;
                let sinc = if x == 0.0 {
                    2.0 * fc
                } else {
                    libm::sin(2.0 * std::f64::consts::PI * fc * x) / (std::f64::consts::PI * x)
                };
                let r = x / m;
                sinc * bessel_i0(beta * libm::sqrt((1.0 - r * r).max(0.0))) / i0
            })
            .collect();
        // Each phase normalised to unit gain at DC.
        let phase = |p: usize| -> Vec<f64> {
            let taps: Vec<f64> = h.iter().skip(p).step_by(2).copied().collect();
            let sum: f64 = taps.iter().sum();
            taps.iter().map(|t| t / sum).collect()
        };
        let (even, odd) = (phase(0), phase(1));
        let len = even.len().max(odd.len());
        let nonzero: Vec<usize> = (0..even.len()).filter(|&i| even[i] != 0.0).collect();
        Up2 {
            centre: (nonzero.first().copied().unwrap_or(0), nonzero.len() == 1),
            even,
            odd,
            x: vec![0.0; 2 * len],
            at: 0,
        }
    }

    /// The delay, input samples (the output's, in output samples, is twice it).
    pub fn delay(&self) -> f64 {
        (self.even.len() + self.odd.len() - 1) as f64 / 4.0
    }

    /// The inputs its history holds.
    pub fn len(&self) -> usize {
        self.x.len() / 2
    }

    /// Whether its history holds none (never: it holds its filter's length).
    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// Its history filled with `v` (a voice at rest).
    pub fn fill(&mut self, v: f64) {
        self.x.fill(v);
    }

    /// One input sample into its history without an output (to load it with inputs it has not
    /// interpolated).
    pub fn load(&mut self, v: f64) {
        let len = self.x.len() / 2;
        self.at = (self.at + 1) % len;
        self.x[self.at] = v;
        self.x[self.at + len] = v;
    }

    /// One input sample in, two output samples out.
    #[inline]
    pub fn push(&mut self, v: f64) -> (f64, f64) {
        let len = self.x.len() / 2;
        self.at = (self.at + 1) % len;
        self.x[self.at] = v;
        self.x[self.at + len] = v;
        // The newest input at `at + len`, the oldest at `at + 1`: each phase's taps reversed
        // against the contiguous history.
        let x = &self.x[self.at + 1..self.at + len + 1];
        let dot =
            |taps: &[f64]| -> f64 { taps.iter().zip(x.iter().rev()).map(|(t, x)| t * x).sum() };
        // The even phase of a half-band filter is its centre tap alone.
        let even = if self.centre.1 {
            self.even[self.centre.0] * x[len - 1 - self.centre.0]
        } else {
            dot(&self.even)
        };
        (even, dot(&self.odd))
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
}
