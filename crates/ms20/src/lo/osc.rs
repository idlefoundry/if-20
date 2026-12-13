//! LO's two VCOs: phase accumulators at the frequency HI's own core map gives each converter's
//! current (`CoreMap::period`), so pitch, portamento, MG / EG1 modulation, pitch bend, the
//! patchbay's CV inputs, `TOTAL` and the calibration's trims track HI exactly; HI's output
//! levels; 2-point polyBLEP on every discontinuity (saw resets, pulse edges, hard-sync resets,
//! the ring's XOR edges) with one sample of latency. VCO 1's PW (and `PWM IN`), VCO 2's
//! square/narrow pulse, K-2 MK II `SYNC` (VCO 1 resets VCO 2) and `FM` (VCO 1's saw sweeps VCO 2
//! exponentially, as HI's ~1.5 octaves at full swing). Allocates nothing.

/// The waveforms of both VCOs this sample (V), as HI's waveshapers give them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Waves {
    pub saw: [f64; 2],
    /// VCO 1 only.
    pub triangle: f64,
    pub pulse: [f64; 2],
    /// The ring modulator's output (XOR of VCO 1's pulse and VCO 2's square).
    pub ring: f64,
}

/// The output levels, V: HI's measured swings on `Calibration::REFERENCE_2026_11_23`, the
/// triangle and pulses trimmed so each waveform's level through the mixer and filters meets HI's
/// (`examples/lo_voice_compare.rs`).
pub mod level {
    /// Each saw's half swing, V (a falling ramp, reset upward).
    pub const SAW: [f64; 2] = [2.52, 2.52];
    /// VCO 1's triangle centre and half swing, V.
    pub const TRIANGLE: (f64, f64) = (0.4636, 1.08);
    /// VCO 1's pulse, VCO 2's square: high, low (V).
    pub const PULSE: (f64, f64) = (0.86, -0.86);
    /// VCO 2's narrow pulse (PULSE and SAW positions): high, low (V), and its high fraction.
    pub const NARROW: (f64, f64, f64) = (0.835, -0.813, 0.947);
}

const CH_SAW1: usize = 0;
const CH_PULSE1: usize = 1;
const CH_SAW2: usize = 2;
const CH_PULSE2: usize = 3;
const CH_RING: usize = 4;
const CHANNELS: usize = 5;

/// Both LO VCOs.
#[derive(Debug, Clone)]
pub struct Oscillators {
    phase: [f64; 2],
    /// Each band-limited channel's previous sample, awaiting its share of this sample's steps.
    pend: [f64; CHANNELS],
    /// VCO 1's pulse high; VCO 2's pulse high.
    high: [bool; 2],
    duty: [f64; 2],
    narrow: bool,
    ring_levels: [f64; 2],
    last_saw1: f64,
    inv_rate: f64,
    /// Steps due at the start of the next sample (a phase moved by [`Oscillators::rephase`]).
    pre: Steps,
}

/// One step: channel, height (V), and its distance before this sample in samples (0, 1].
#[derive(Debug, Clone, Copy, Default)]
struct Step {
    ch: usize,
    h: f64,
    x: f64,
}

#[derive(Debug, Clone, Default)]
struct Steps {
    s: [Step; 24],
    n: usize,
}

impl Steps {
    #[inline(always)]
    fn push(&mut self, ch: usize, h: f64, x: f64) {
        if self.n < self.s.len() && h != 0.0 {
            self.s[self.n] = Step {
                ch,
                h,
                x: x.clamp(1e-9, 1.0),
            };
            self.n += 1;
        }
    }
}

impl Oscillators {
    pub fn new(rate: f64) -> Oscillators {
        let mut o = Oscillators {
            phase: [0.0, 0.0],
            pend: [0.0; CHANNELS],
            high: [true, true],
            duty: [0.5, level::NARROW.2],
            narrow: true,
            ring_levels: [-0.5, 0.5],
            last_saw1: 0.0,
            inv_rate: 1.0 / rate,
            pre: Steps::default(),
        };
        o.pend = o.naive();
        o
    }

    /// VCO 1's pulse width (`0..=1`, the panel's PW or `PWM IN`'s effective one).
    #[inline]
    pub fn set_pw(&mut self, pw: f64) {
        self.duty[0] = (0.5 + 0.5 * pw.clamp(0.0, 1.0)).min(1.0);
    }

    /// VCO 2's pulse: the square (SQUARE and RING) or the narrow pulse.
    #[inline]
    pub fn set_vco2_square(&mut self, square: bool) {
        self.narrow = !square;
        self.duty[1] = if square { 0.5 } else { level::NARROW.2 };
    }

    /// The ring's two output levels (HI's `Ring::levels` at its present load).
    #[inline]
    pub fn set_ring_levels(&mut self, levels: [f64; 2]) {
        self.ring_levels = levels;
    }

    /// Each VCO's phase now (`0..1`, from its reset; the saw falls as it grows).
    pub fn phases(&self) -> [f64; 2] {
        self.phase
    }

    /// Moves both phases (e.g. onto HI's cores when the quality changes), the jumps in every
    /// waveform band-limited at the start of the next sample. Allocates nothing.
    pub fn rephase(&mut self, phases: [f64; 2]) {
        let mut pre = std::mem::take(&mut self.pre);
        for (k, &to) in phases.iter().enumerate() {
            if !to.is_finite() {
                continue;
            }
            let to = to.rem_euclid(1.0);
            let saw_ch = if k == 0 { CH_SAW1 } else { CH_SAW2 };
            pre.push(saw_ch, 2.0 * level::SAW[k] * (self.phase[k] - to), 1.0);
            self.phase[k] = to;
            let want = to < self.duty[k];
            self.toggle(k, want, 1.0, &mut pre);
        }
        self.pre = pre;
    }

    #[inline(always)]
    fn levels2(&self) -> (f64, f64) {
        if self.narrow {
            (level::NARROW.0, level::NARROW.1)
        } else {
            level::PULSE
        }
    }

    #[inline(always)]
    fn naive(&self) -> [f64; CHANNELS] {
        let (h2, l2) = self.levels2();
        let ring = self.ring_levels[usize::from(self.high[0] ^ self.high[1])];
        [
            level::SAW[0] * (1.0 - 2.0 * self.phase[0]),
            if self.high[0] {
                level::PULSE.0
            } else {
                level::PULSE.1
            },
            level::SAW[1] * (1.0 - 2.0 * self.phase[1]),
            if self.high[1] { h2 } else { l2 },
            ring,
        ]
    }

    /// Toggles VCO `k`'s pulse at `x` (with the ring's edge).
    #[inline(always)]
    fn toggle(&mut self, k: usize, to: bool, x: f64, st: &mut Steps) {
        if self.high[k] == to {
            return;
        }
        let (hi, lo) = if k == 0 { level::PULSE } else { self.levels2() };
        let ring_before = self.ring_levels[usize::from(self.high[0] ^ self.high[1])];
        self.high[k] = to;
        let ring_after = self.ring_levels[usize::from(self.high[0] ^ self.high[1])];
        st.push(
            if k == 0 { CH_PULSE1 } else { CH_PULSE2 },
            if to { hi - lo } else { lo - hi },
            x,
        );
        st.push(CH_RING, ring_after - ring_before, x);
    }

    /// Advances VCO `k` from offset `xs` to `xe` (samples before this sample, `xs >= xe`) at
    /// `inc` a sample; returns the offsets of its resets (at most two).
    #[inline(always)]
    fn run(&mut self, k: usize, inc: f64, xs: f64, xe: f64, st: &mut Steps) -> [Option<f64>; 2] {
        let mut resets = [None, None];
        let mut nr = 0;
        let mut p = self.phase[k];
        let mut left = inc * (xs - xe);
        let mut at = xs;
        let duty = self.duty[k];
        let saw_ch = if k == 0 { CH_SAW1 } else { CH_SAW2 };
        // At most a few crossings a sample (inc <= 0.49).
        for _ in 0..4 {
            let to_duty = if p < duty && duty < 1.0 {
                duty - p
            } else {
                f64::INFINITY
            };
            let to_wrap = 1.0 - p;
            if to_duty <= left && to_duty <= to_wrap {
                at -= to_duty / inc;
                left -= to_duty;
                p = duty;
                self.toggle(k, false, at, st);
            } else if to_wrap <= left {
                at -= to_wrap / inc;
                left -= to_wrap;
                p = 0.0;
                st.push(saw_ch, 2.0 * level::SAW[k], at);
                if duty < 1.0 || !self.high[k] {
                    self.toggle(k, true, at, st);
                }
                if nr < 2 {
                    resets[nr] = Some(at);
                    nr += 1;
                }
            } else {
                p += left;
                break;
            }
        }
        self.phase[k] = p;
        resets
    }

    /// Resets VCO 2 at offset `x` (hard sync).
    #[inline(always)]
    fn sync2(&mut self, x: f64, st: &mut Steps) {
        let p = self.phase[1];
        st.push(CH_SAW2, 2.0 * level::SAW[1] * p, x);
        self.phase[1] = 0.0;
        if self.duty[1] < 1.0 {
            self.toggle(1, true, x, st);
        }
    }

    /// One sample at each VCO's frequency `hz` (Hz, before FM), with `SYNC` and `FM`.
    #[inline]
    pub fn tick(&mut self, hz: [f64; 2], sync: bool, fm: bool) -> Waves {
        let inc1 = (hz[0] * self.inv_rate).clamp(1e-9, 0.49);
        let mut f2 = hz[1];
        if fm {
            let oct = (self.last_saw1 * 0.35).clamp(-3.0, 3.0);
            f2 *= super::filter::fast_exp(oct * std::f64::consts::LN_2);
        }
        let inc2 = (f2 * self.inv_rate).clamp(1e-9, 0.49);
        // Fast path (~95% of samples): no pending rephase steps and neither VCO crosses its
        // wrap or pulse-width threshold, avoiding the 584-byte `Steps` stack buffer entirely.
        if self.pre.n == 0 {
            let p0 = self.phase[0];
            let p1 = self.phase[1];
            let d0 = self.duty[0];
            let d1 = self.duty[1];
            let next0 = p0 + inc1;
            let next1 = p1 + inc2;
            let no_ev0 = 1.0 - p0 > inc1
                && (p0 >= d0 || d0 >= 1.0 || d0 - p0 > inc1)
                && ((next0 < d0) == self.high[0]);
            let no_ev1 = 1.0 - p1 > inc2
                && (p1 >= d1 || d1 >= 1.0 || d1 - p1 > inc2)
                && ((next1 < d1) == self.high[1]);
            if no_ev0 && no_ev1 {
                self.phase[0] = next0;
                self.phase[1] = next1;
                let cur = self.naive();
                let prev = self.pend;
                self.pend = cur;
                self.last_saw1 = level::SAW[0] * (1.0 - 2.0 * next0);
                let p1_tri = (next0 - inc1).rem_euclid(1.0);
                let tri =
                    level::TRIANGLE.0 + level::TRIANGLE.1 * (4.0 * (p1_tri - 0.5).abs() - 1.0);
                return Waves {
                    saw: [prev[CH_SAW1], prev[CH_SAW2]],
                    triangle: tri,
                    pulse: [prev[CH_PULSE1], prev[CH_PULSE2]],
                    ring: prev[CH_RING],
                };
            }
        }
        self.tick_events(inc1, inc2, sync)
    }

    #[inline(never)]
    fn tick_events(&mut self, inc1: f64, inc2: f64, sync: bool) -> Waves {
        let mut st = if self.pre.n > 0 {
            std::mem::take(&mut self.pre)
        } else {
            Steps::default()
        };
        let resets = self.run(0, inc1, 1.0, 0.0, &mut st);
        if sync && resets[0].is_some() {
            let mut from = 1.0;
            for r in resets.into_iter().flatten() {
                self.run(1, inc2, from, r, &mut st);
                self.sync2(r, &mut st);
                from = r;
            }
            self.run(1, inc2, from, 0.0, &mut st);
        } else {
            self.run(1, inc2, 1.0, 0.0, &mut st);
        }
        // A pulse width or mode moved under a pulse: its new level now.
        for k in 0..2 {
            let want = self.phase[k] < self.duty[k];
            if want != self.high[k] {
                self.toggle(k, want, 1e-3, &mut st);
            }
        }
        let mut cur = self.naive();
        let mut prev = self.pend;
        for s in &st.s[..st.n] {
            prev[s.ch] += s.h * 0.5 * s.x * s.x;
            let r = 1.0 - s.x;
            cur[s.ch] -= s.h * 0.5 * r * r;
        }
        self.pend = cur;
        self.last_saw1 = level::SAW[0] * (1.0 - 2.0 * self.phase[0]);
        // The triangle (no discontinuities), aligned with the delayed channels.
        let p1 = (self.phase[0] - inc1).rem_euclid(1.0);
        let tri = level::TRIANGLE.0 + level::TRIANGLE.1 * (4.0 * (p1 - 0.5).abs() - 1.0);
        Waves {
            saw: [prev[CH_SAW1], prev[CH_SAW2]],
            triangle: tri,
            pulse: [prev[CH_PULSE1], prev[CH_PULSE2]],
            ring: prev[CH_RING],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone_rms(x: &[f64]) -> f64 {
        let m = x.iter().sum::<f64>() / x.len() as f64;
        (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn saw_has_its_pitch_level_and_little_alias() {
        let rate = 48_000.0;
        let mut o = Oscillators::new(rate);
        let hz = 234.5;
        let y: Vec<f64> = (0..48_000)
            .map(|_| o.tick([hz, 300.0], false, false).saw[0])
            .collect();
        // Ideal saw RMS: A / sqrt(3).
        let rms = tone_rms(&y[1000..]);
        assert!(
            (rms / (level::SAW[0] / 3f64.sqrt()) - 1.0).abs() < 0.02,
            "rms {rms}"
        );
        // Rising zero crossings over 1 s.
        let n = y.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((n as f64 - hz).abs() <= 2.0, "crossings {n}");
        // Hard sync and FM stay finite and bounded.
        let mut o = Oscillators::new(rate);
        o.set_vco2_square(true);
        for k in 0..48_000 {
            let w = o.tick(
                [220.0, 220.0 * (1.0 + k as f64 / 10_000.0)],
                true,
                k > 24_000,
            );
            for v in [
                w.saw[0], w.saw[1], w.pulse[0], w.pulse[1], w.ring, w.triangle,
            ] {
                assert!(v.is_finite() && v.abs() < 4.0, "{v}");
            }
        }
    }
}
