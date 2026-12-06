//! Per-voice analog component spread & living thermal drift for IF-20 ENTROPY,
//! matching Idle Foundry's CA-72 / CA-74 character model:
//! - `0%`: strictly matched digital calibration
//! - `5%` (default knee): subtle living analog thermal drift & micro-waver
//! - `5%..=100%`: full discrete vintage multi-card MS-20 pitch & filter cutoff spread.

/// ENTROPY constants at 100% unit depth (scaled by `ENTROPY_DEPTH = 2.0` at full travel).
pub mod entropy {
    /// Static per-voice tuning tolerance, cents.
    pub const CENTS: f64 = 4.0;
    /// Slow thermal pitch drift, cents, wandering with `DRIFT_TAU` seconds.
    pub const DRIFT_CENTS: f64 = 3.0;
    pub const DRIFT_TAU: f64 = 4.0;
    /// Subtle high-frequency pitch waver, cents, low-passed at `WAVER_HZ`.
    pub const WAVER_CENTS: f64 = 0.4;
    pub const WAVER_HZ: f64 = 30.0;
    /// Static per-voice filter cutoff tolerance and slow drift (normalized panel units).
    /// (~0.015 panel units ~ 0.04 octaves on the MS-20 cutoff dial.)
    pub const CUTOFF: f64 = 0.015;
    pub const CUTOFF_DRIFT: f64 = 0.006;
    /// Samples between thermal drift random-walk updates.
    pub const STEP: u32 = 64;
}

/// How far ENTROPY goes at 100% (CA-72 / CA-74 parity).
pub const ENTROPY_DEPTH: f64 = 2.0;
/// Subtle living analog floor at the 5% knee.
pub const ENTROPY_FLOOR: f64 = 0.75;
/// ENTROPY knob position (0..1) where the full spread begins above the subtle analog floor.
pub const ENTROPY_KNEE: f64 = 0.05;

/// Full per-voice spread depth for ENTROPY `amount` (`0..=1`): `0` at or below `5%`,
/// rising linearly to `ENTROPY_DEPTH` at `100%`.
pub fn entropy_depth(amount: f64) -> f64 {
    if amount <= ENTROPY_KNEE + 1e-6 {
        return 0.0;
    }
    let old = (amount * 100.0 - 5.0) * 20.0 / 19.0 / 100.0;
    old.clamp(0.0, 1.0) * ENTROPY_DEPTH
}

/// Living analog drift floor for ENTROPY `amount` (`0..=1`): rises linearly from `0` at `0%`
/// to `ENTROPY_FLOOR` at `5%`, then stays constant above the knee.
pub fn entropy_floor(amount: f64) -> f64 {
    ENTROPY_FLOOR * (amount / ENTROPY_KNEE).clamp(0.0, 1.0)
}

/// One voice slot's deterministic analog tolerances and live Ornstein-Uhlenbeck thermal drift.
#[derive(Debug, Clone)]
pub struct Character {
    tune: f64,
    cutoff: f64,
    drift_pitch: f64,
    drift_cutoff: f64,
    waver: f64,
    rng: u64,
    count: u32,
    rate: f64,
    drift_ab: (f64, f64),
    waver_ws: (f64, f64),
}

impl Character {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            tune: 0.0,
            cutoff: 0.0,
            drift_pitch: 0.0,
            drift_cutoff: 0.0,
            waver: 0.0,
            rng: (seed ^ 0x5EED_0FA1_A106_0000) | 1,
            count: 0,
            rate: f64::NAN,
            drift_ab: (0.0, 0.0),
            waver_ws: (0.0, 0.0),
        };
        c.tune = c.normal();
        c.cutoff = c.normal();
        c.drift_pitch = c.normal();
        c.drift_cutoff = c.normal();
        c
    }

    #[inline]
    fn uniform(&mut self) -> f64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let x = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (x >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    }

    fn normal(&mut self) -> f64 {
        let a = self.uniform() + 0.5;
        let b = self.uniform() + 0.5;
        (-2.0 * a.max(1e-300).ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }

    /// Advances `samples` audio samples and returns `(detune_cents, cutoff_panel_offset)`
    /// for ENTROPY knob `amount` (`0..=1`) at sample rate `rate` Hz.
    pub fn advance(&mut self, samples: u32, amount: f64, rate: f64) -> (f64, f64) {
        if amount <= 1e-6 {
            return (0.0, 0.0);
        }
        if rate.to_bits() != self.rate.to_bits() && rate > 0.0 {
            self.rate = rate;
            let a = (-f64::from(entropy::STEP) / (rate * entropy::DRIFT_TAU)).exp();
            self.drift_ab = (a, (1.0 - a * a).max(0.0).sqrt());
            let w = (-std::f64::consts::TAU * entropy::WAVER_HZ / rate).exp();
            self.waver_ws = (
                w,
                entropy::WAVER_CENTS * (12.0 * (1.0 + w) / (1.0 - w)).sqrt(),
            );
        }
        let (a, b) = self.drift_ab;
        let (w, scale) = self.waver_ws;
        for _ in 0..samples {
            if self.count == 0 {
                self.count = entropy::STEP;
                let g1 = (self.uniform() + self.uniform() + self.uniform() + self.uniform())
                    * 3.0_f64.sqrt();
                let g2 = (self.uniform() + self.uniform() + self.uniform() + self.uniform())
                    * 3.0_f64.sqrt();
                self.drift_pitch = a * self.drift_pitch + b * g1;
                self.drift_cutoff = a * self.drift_cutoff + b * g2;
            }
            self.count -= 1;
            let x = self.uniform() * scale;
            self.waver = w * self.waver + (1.0 - w) * x;
        }

        let depth = entropy_depth(amount);
        let floor = entropy_floor(amount);
        let pitch_spread = depth.max(floor);
        let cents = pitch_spread
            * (entropy::CENTS * self.tune + entropy::DRIFT_CENTS * self.drift_pitch + self.waver);
        let cutoff =
            depth * (entropy::CUTOFF * self.cutoff + entropy::CUTOFF_DRIFT * self.drift_cutoff);
        (cents, cutoff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_maps_the_floor_and_spread_across_the_knob() {
        for (amount, floor, depth) in [
            (-0.25, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.025, 0.375, 0.0),
            (0.05, 0.75, 0.0),
            (0.050_000_5, 0.75, 0.0),
            (0.525, 0.75, 1.0),
            (1.0, 0.75, 2.0),
            (1.25, 0.75, 2.0),
        ] {
            assert!(
                (entropy_floor(amount) - floor).abs() < 1e-12,
                "floor at {amount}"
            );
            assert!(
                (entropy_depth(amount) - depth).abs() < 1e-12,
                "depth at {amount}"
            );
        }
    }

    #[test]
    fn disabled_entropy_returns_zero_and_preserves_the_sequence() {
        let mut character = Character::new(42);
        character.advance(97, 1.0, 48_000.0);
        let mut uninterrupted = character.clone();

        assert_eq!(character.advance(256, 0.0, 96_000.0), (0.0, 0.0));
        assert_eq!(character.advance(256, 1e-6, 96_000.0), (0.0, 0.0));
        assert_eq!(
            character.advance(128, 1.0, 48_000.0),
            uninterrupted.advance(128, 1.0, 48_000.0)
        );
    }

    #[test]
    fn entropy_knee_moves_pitch_before_cutoff_spread_starts() {
        let mut character = Character::new(42);
        let (knee_pitch, knee_cutoff) = character.advance(97, 0.05, 48_000.0);
        let (half_pitch, half_cutoff) = character.advance(0, 0.525, 48_000.0);
        let (full_pitch, full_cutoff) = character.advance(0, 1.0, 48_000.0);

        assert_eq!(knee_cutoff, 0.0);
        assert!(half_pitch.is_finite() && half_pitch != 0.0);
        assert!(half_cutoff.is_finite() && half_cutoff != 0.0);
        assert!((knee_pitch - half_pitch * 0.75).abs() < 1e-12);
        assert!((full_pitch - half_pitch * 2.0).abs() < 1e-12);
        assert!((full_cutoff - half_cutoff * 2.0).abs() < 1e-12);
    }

    #[test]
    fn seeded_character_advances_the_same_across_block_boundaries() {
        let mut whole = Character::new(42);
        let mut split = Character::new(42);
        let rate = 48_000.0;

        let expected = whole.advance(193, 1.0, rate);
        split.advance(7, 1.0, rate);
        split.advance(57, 1.0, rate);
        split.advance(64, 1.0, rate);
        assert_eq!(split.advance(65, 1.0, rate), expected);
        assert_eq!(split.advance(67, 1.0, rate), whole.advance(67, 1.0, rate));
    }

    #[test]
    fn character_varies_by_seed_and_evolves_at_the_current_sample_rate() {
        let mut first = Character::new(42);
        let mut second = Character::new(84);
        let initial = first.advance(0, 1.0, 48_000.0);
        let other = second.advance(0, 1.0, 48_000.0);
        assert!(initial.0.is_finite() && initial.1.is_finite());
        assert!(other.0.is_finite() && other.1.is_finite());
        assert_ne!(initial.0, other.0);
        assert_ne!(initial.1, other.1);

        let mut same_rate = first.clone();
        let moved = first.advance(193, 1.0, 96_000.0);
        let slower = same_rate.advance(193, 1.0, 48_000.0);
        assert!(moved.0.is_finite() && moved.1.is_finite());
        assert_ne!(moved.0, initial.0);
        assert_ne!(moved.1, initial.1);
        assert_ne!(moved.0, slower.0);
        assert_ne!(moved.1, slower.1);
    }
}
