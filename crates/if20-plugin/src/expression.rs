//! Musical expression on the audio thread: the mod wheel (CC 1) and channel aftertouch, each
//! with a short smoother (moved out of `midi_learn.rs`, which is now MIDI Learn alone).

/// Smoothing time constant for the mod wheel and aftertouch.
pub const EXPRESSION_SMOOTH_SEC: f32 = 0.005;

/// Mod wheel (CC 1) and channel aftertouch, each with a 5 ms one-pole smoother. Plain `Copy`
/// state for the audio thread: no allocation.
#[derive(Clone, Copy, Debug)]
pub struct ExpressionState {
    sample_rate: f32,
    mod_wheel: f32,
    aftertouch: f32,
    mod_wheel_s: f32,
    aftertouch_s: f32,
}

impl Default for ExpressionState {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl ExpressionState {
    pub fn new(sample_rate: f32) -> Self {
        let mut s = Self {
            sample_rate: 48_000.0,
            mod_wheel: 0.0,
            aftertouch: 0.0,
            mod_wheel_s: 0.0,
            aftertouch_s: 0.0,
        };
        s.set_sample_rate(sample_rate);
        s
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = if sr.is_finite() && sr > 0.0 {
            sr
        } else {
            48_000.0
        };
    }

    /// Mod wheel target, `0..=1` (CC 1 value as nih-plug gives it).
    pub fn set_mod_wheel(&mut self, v: f32) {
        self.mod_wheel = clamp01(v);
    }

    /// Channel pressure target, `0..=1`.
    pub fn set_aftertouch(&mut self, v: f32) {
        self.aftertouch = clamp01(v);
    }

    /// Handles CC 1; returns whether `cc` was an expression controller.
    pub fn handle_cc(&mut self, cc: u8, value_0_1: f32) -> bool {
        if cc == 1 {
            self.set_mod_wheel(value_0_1);
            true
        } else {
            false
        }
    }

    /// Advances both smoothers by `n_samples` (exact one-pole step for the whole run).
    pub fn advance(&mut self, n_samples: usize) {
        if n_samples == 0 {
            return;
        }
        let tau = EXPRESSION_SMOOTH_SEC * self.sample_rate;
        let a = 1.0 - (-(n_samples as f32) / tau).exp();
        self.mod_wheel_s += (self.mod_wheel - self.mod_wheel_s) * a;
        self.aftertouch_s += (self.aftertouch - self.aftertouch_s) * a;
        // Settle exactly once within float noise (avoids denormal tails).
        if (self.mod_wheel - self.mod_wheel_s).abs() < 1e-6 {
            self.mod_wheel_s = self.mod_wheel;
        }
        if (self.aftertouch - self.aftertouch_s).abs() < 1e-6 {
            self.aftertouch_s = self.aftertouch;
        }
    }

    /// Jumps the smoothed values to their targets (e.g. on reset).
    pub fn snap(&mut self) {
        self.mod_wheel_s = self.mod_wheel;
        self.aftertouch_s = self.aftertouch;
    }

    /// Zeroes everything (all-notes-off / reset).
    pub fn reset(&mut self) {
        self.mod_wheel = 0.0;
        self.aftertouch = 0.0;
        self.snap();
    }

    pub fn mod_wheel(&self) -> f32 {
        self.mod_wheel
    }

    pub fn aftertouch(&self) -> f32 {
        self.aftertouch
    }

    pub fn mod_wheel_smoothed(&self) -> f32 {
        self.mod_wheel_s
    }

    pub fn aftertouch_smoothed(&self) -> f32 {
        self.aftertouch_s
    }

    /// Velocity → gain: `amount` 0 ignores velocity (1.0), 1 makes gain equal to velocity
    /// (linear), in between blends.
    #[inline]
    pub fn velocity_gain(vel_0_1: f32, amount: f32) -> f32 {
        let v = clamp01(vel_0_1);
        let a = clamp01(amount);
        1.0 - a * (1.0 - v)
    }
}

#[inline]
fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expression_smoothing_converges() {
        let mut e = ExpressionState::new(48_000.0);
        e.set_mod_wheel(1.0);
        e.set_aftertouch(0.5);
        // One time constant (5 ms = 240 samples): ~63%.
        e.advance(240);
        assert!((e.mod_wheel_smoothed() - (1.0 - (-1.0f32).exp())).abs() < 1e-3);
        // Same result in 32-sample steps as in one.
        let mut a = ExpressionState::new(48_000.0);
        let mut b = a;
        a.set_mod_wheel(0.8);
        b.set_mod_wheel(0.8);
        for _ in 0..10 {
            a.advance(32);
        }
        b.advance(320);
        assert!((a.mod_wheel_smoothed() - b.mod_wheel_smoothed()).abs() < 1e-5);
        // Converges.
        for _ in 0..100 {
            e.advance(32);
        }
        assert_eq!(e.mod_wheel_smoothed(), 1.0);
        assert_eq!(e.aftertouch_smoothed(), 0.5);
        assert!(e.handle_cc(1, 0.0));
        assert!(!e.handle_cc(2, 0.0));
        e.advance(48_000);
        assert_eq!(e.mod_wheel_smoothed(), 0.0);
        e.set_aftertouch(f32::NAN);
        assert_eq!(e.aftertouch(), 0.0);
        e.reset();
        assert_eq!(e.aftertouch_smoothed(), 0.0);
        // Velocity
        assert_eq!(ExpressionState::velocity_gain(0.3, 0.0), 1.0);
        assert!((ExpressionState::velocity_gain(0.3, 1.0) - 0.3).abs() < 1e-6);
        assert!((ExpressionState::velocity_gain(0.5, 0.5) - 0.75).abs() < 1e-6);
    }
}
