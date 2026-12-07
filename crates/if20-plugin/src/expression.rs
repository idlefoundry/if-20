//! Musical expression on the audio thread (the CA-72's decisions.md R-MPE, R-VELOCITY and
//! R-MODWHEEL-SOURCE, as IF-20 has them):
//!
//! - [`ExpressionState`]: what every voice shares — the mod wheel (CC 1), channel pressure and
//!   CC 74 timbre outside an MPE zone — each with a 5 ms smoother.
//! - [`Expressions`]: each note's own — MPE member channels' pitch bend (over the zone's bend
//!   range, RPN 0, 48 semitones by default), channel pressure and CC 74, after the MPE
//!   Configuration Message (RPN 6) on channel 1 (lower zone) or 16 (upper zone); polyphonic
//!   aftertouch on any channel. Fixed storage, nothing allocated after it is made.
//! - [`Velocity`]: a note's velocity through CURVE and FLOOR (the CA-72's `lfo::Response`).
//! - [`Routing`]: where the wheel, pressure, timbre and velocity go (the MS-20's modulation
//!   wheel, the low-pass cutoff dial, the voice's level), from the plug-in's parameters.
//!
//! Without MPE, polyphonic aftertouch or CC 74, and with every new parameter at its default,
//! a voice sounds exactly as before: the mod wheel moves the MS-20's wheel, channel pressure
//! lifts the low-pass cutoff by 1.5 divisions at most, pitch bend spans 2 semitones and
//! velocity is ignored.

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
    timbre: f32,
    timbre_s: f32,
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
            timbre: 0.0,
            timbre_s: 0.0,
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

    /// The timbre every voice shares (CC 74 outside a zone, measured from its rest, -1..1).
    pub fn set_timbre(&mut self, v: f32) {
        self.timbre = if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        };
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
        self.timbre_s += (self.timbre - self.timbre_s) * a;
        if (self.timbre - self.timbre_s).abs() < 1e-6 {
            self.timbre_s = self.timbre;
        }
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
        self.timbre_s = self.timbre;
    }

    /// Zeroes everything (all-notes-off / reset).
    pub fn reset(&mut self) {
        self.mod_wheel = 0.0;
        self.aftertouch = 0.0;
        self.timbre = 0.0;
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

    pub fn timbre_smoothed(&self) -> f32 {
        self.timbre_s
    }

    /// Reset All Controllers (CC 121): the wheel, pressure and timbre at rest.
    pub fn reset_controllers(&mut self) {
        self.mod_wheel = 0.0;
        self.aftertouch = 0.0;
        self.timbre = 0.0;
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

// ----- Velocity -----

/// CURVE's exponent at its ends: 1/3 at SOFT, 3 at HARD (the CA-72's `lfo::CURVE_REACH`).
pub const CURVE_REACH: f32 = 3.0;

/// How a note's velocity becomes what it gives (the CA-72's `lfo::Response`, decisions.md
/// R-VELOCITY): CURVE, -1 (SOFT) to 1 (HARD), 0 a straight line; FLOOR, 0..1, the least a note
/// gives. The value is FLOOR + (1 - FLOOR) × velocity ^ (3 ^ CURVE).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Velocity {
    pub curve: f32,
    pub floor: f32,
}

impl Velocity {
    /// What velocity `v` (0..1) gives (0..1).
    pub fn at(&self, v: f32) -> f32 {
        let v = clamp01(v);
        let curve = if self.curve.is_finite() {
            self.curve.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let floor = clamp01(self.floor);
        let shaped = if curve == 0.0 {
            v
        } else {
            v.powf(CURVE_REACH.powf(curve))
        };
        floor + (1.0 - floor) * shaped
    }
}

// ----- Routing -----

/// Where the wheel, pressure, timbre and velocity go, from the plug-in's parameters (each
/// -1..1 unless said; the filter's in the LPF CUTOFF dial's travel, 1 its whole ten divisions).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Routing {
    /// Pitch bend's span either way, semitones (MIDI BEND RANGE).
    pub bend_range: f32,
    /// The mod wheel on the MS-20's modulation wheel (0..1; 1 as before).
    pub wheel_mod: f32,
    /// The mod wheel on the low-pass cutoff.
    pub wheel_filter: f32,
    /// Pressure on the MS-20's modulation wheel.
    pub pressure_mod: f32,
    /// Pressure on the low-pass cutoff (0.15 as before: 1.5 divisions at full pressure).
    pub pressure_filter: f32,
    /// Timbre (CC 74) on the MS-20's modulation wheel.
    pub timbre_mod: f32,
    /// Timbre on the low-pass cutoff.
    pub timbre_filter: f32,
    /// Velocity on the voice's level (0..1; 0 as before: velocity ignored).
    pub velocity_level: f32,
    /// Velocity on the low-pass cutoff, from the middle velocity (0 as before).
    pub velocity_filter: f32,
    pub velocity: Velocity,
}

impl Default for Routing {
    /// Every route as IF-20 0.1.0 played: the sound of a session saved before them.
    fn default() -> Self {
        Self {
            bend_range: 2.0,
            wheel_mod: 1.0,
            wheel_filter: 0.0,
            pressure_mod: 0.0,
            pressure_filter: 0.15,
            timbre_mod: 0.0,
            timbre_filter: 0.0,
            velocity_level: 0.0,
            velocity_filter: 0.0,
            velocity: Velocity::default(),
        }
    }
}

/// A voice's expression as the routing applies it: the MS-20 wheel's MIDI share (0..1, as
/// `Voice::set_midi_controllers` takes it) and the low-pass cutoff dial's offset.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Applied {
    pub wheel: f32,
    pub cutoff: f32,
}

impl Routing {
    /// The wheel and cutoff a voice gets from the shared wheel `wheel` (0..1), its pressure
    /// (0..1) and timbre (-1..1), and its note's shaped velocity `vel` (0..1).
    pub fn apply(&self, wheel: f32, pressure: f32, timbre: f32, vel: f32) -> Applied {
        let w = self.wheel_mod * wheel + self.pressure_mod * pressure + self.timbre_mod * timbre;
        let cutoff = self.wheel_filter * wheel
            + self.pressure_filter * pressure
            + self.timbre_filter * timbre
            + self.velocity_filter * (vel - 0.5) * 2.0;
        Applied {
            wheel: clamp01(w),
            cutoff: if cutoff.is_finite() {
                cutoff.clamp(-1.0, 1.0)
            } else {
                0.0
            },
        }
    }

    /// The level a note of shaped velocity `vel` plays at (1.0 with VELOCITY → LEVEL at 0).
    pub fn level(&self, vel: f32) -> f32 {
        ExpressionState::velocity_gain(vel, self.velocity_level)
    }
}

// ----- MPE and polyphonic aftertouch -----

/// A member channel's bend range until RPN 0 says otherwise, semitones (MPE's default).
pub const MEMBER_BEND: f32 = 48.0;
/// The most a note's own bend reaches, semitones.
pub const BEND_MOST: f32 = 96.0;
/// The MPE Configuration Message's RPN, and the pitch bend range's.
const MCM: u16 = 6;
const BEND_RANGE: u16 = 0;
/// No RPN chosen (MIDI's null RPN, 127/127).
const NULL: u16 = 0x3fff;
/// The timbre's control change (MPE's third dimension; a keyboard's brightness).
pub const TIMBRE_CC: u8 = 74;
/// No timbre received.
pub const UNHEARD: f32 = -1.0;

/// Where MPE's zones come from (the CA-72's `expression::Mode`): `Auto`, the MPE Configuration
/// Message (the default: without one, ordinary MIDI); `Lower`, a lower zone of fifteen member
/// channels whatever the controller says; `Off`, none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Auto,
    Lower,
    Off,
}

impl Mode {
    pub fn code(self) -> u8 {
        match self {
            Mode::Auto => 0,
            Mode::Lower => 1,
            Mode::Off => 2,
        }
    }

    pub fn of_code(code: u8) -> Mode {
        match code {
            1 => Mode::Lower,
            2 => Mode::Off,
            _ => Mode::Auto,
        }
    }
}

/// A timbre 0..1 about its centre, -1..1 (the CA-72's `TimbreRest::Centred`, its default):
/// CC 74 at 64 rests; 0 is -1, 127 is 1.
pub fn centred(x: f32) -> f32 {
    const MIDDLE: f32 = 64.0 / 127.0;
    if x < 0.0 {
        0.0
    } else if x < 0.5 {
        x * 2.0 - 1.0
    } else if x <= MIDDLE {
        0.0
    } else {
        ((x * 127.0 - 64.0) / 63.0).min(1.0)
    }
}

/// The one of `own` and `shared` farther from rest.
pub fn farther(own: f32, shared: f32) -> f32 {
    if shared.abs() > own.abs() {
        shared
    } else {
        own
    }
}

/// A note's own expression: pressure 0..1, timbre -1..1 (0 at rest) and bend in semitones.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct NoteExpression {
    pub pressure: f32,
    pub timbre: f32,
    pub bend: f32,
}

/// What a MIDI event meant here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A note's own (a member channel's bend, pressure or timbre, or polyphonic aftertouch):
    /// nothing else follows it (not the shared pitch bend, pressure or timbre).
    Own,
    /// Not the record's alone: the plug-in's ordinary handling follows.
    Shared,
}

/// Each channel's each key's value, on the heap (16 × 128).
type Keys = Box<[[f32; 128]; 16]>;

fn keys(v: f32) -> Keys {
    Box::new([[v; 128]; 16])
}

fn fill(k: &mut Keys, v: f32) {
    for c in k.iter_mut() {
        c.fill(v);
    }
}

/// Each note's own expression (fixed storage, nothing allocated after it is made).
#[derive(Debug)]
pub struct Expressions {
    pub mode: Mode,
    /// The member channels each zone's MCM gave (lower, upper; 0, none) and each zone's
    /// members' bend range, semitones.
    mcm: [u8; 2],
    range: [f32; 2],
    rpn: [u16; 16],
    /// Each member channel's pitch bend (-1..1), pressure and timbre (0..1, [`UNHEARD`]).
    bend: [f32; 16],
    /// Each zone's master channel's pitch bend (-1..1; lower on channel 1, upper on 16):
    /// heard by that zone's notes alone, never the other zone's or a channel outside both.
    master_bend: [f32; 2],
    pressure: [f32; 16],
    timbre: [f32; 16],
    /// The keys held, by channel, and each note's polyphonic aftertouch.
    held: [u128; 16],
    key_pressure: Keys,
}

impl Default for Expressions {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            mcm: [0; 2],
            range: [MEMBER_BEND; 2],
            rpn: [NULL; 16],
            bend: [0.0; 16],
            master_bend: [0.0; 2],
            pressure: [0.0; 16],
            timbre: [UNHEARD; 16],
            held: [0; 16],
            key_pressure: keys(0.0),
        }
    }
}

impl Expressions {
    /// The member channels of the lower and upper zones (0, no zone), as the mode has them.
    pub fn zones(&self) -> [u8; 2] {
        match self.mode {
            Mode::Auto => self.mcm,
            Mode::Lower => [15, 0],
            Mode::Off => [0, 0],
        }
    }

    /// The zone (0 lower, 1 upper) channel `channel` (0..16) is a member of, if any: the
    /// lower's members are channels 2 up, the upper's 15 down (1 and 16 their masters).
    pub fn zone_of(&self, channel: u8) -> Option<usize> {
        let [lower, upper] = self.zones();
        if channel >= 1 && channel <= lower {
            Some(0)
        } else if upper > 0 && channel <= 14 && channel + upper >= 15 {
            Some(1)
        } else {
            None
        }
    }

    pub fn is_member(&self, channel: u8) -> bool {
        self.zone_of(channel).is_some()
    }

    /// The zone whose master `channel` is (channel 1 the lower's, 16 the upper's), if that
    /// zone has members.
    pub fn master_of(&self, channel: u8) -> Option<usize> {
        let [lower, upper] = self.zones();
        match channel {
            0 if lower > 0 => Some(0),
            15 if upper > 0 => Some(1),
            _ => None,
        }
    }

    /// The master pitch bend (-1..1) a note on `channel` hears: its zone's master channel's, if
    /// `channel` is in a zone (a member or the master); `None` outside every zone, where the
    /// shared wheel's bend applies (all of ordinary MIDI).
    pub fn zone_bend(&self, channel: u8) -> Option<f32> {
        self.zone_of(channel)
            .or_else(|| self.master_of(channel))
            .map(|zone| self.master_bend[zone])
    }

    pub fn held(&self, channel: u8, key: u8) -> bool {
        channel < 16 && key < 128 && self.held[usize::from(channel)] & (1 << key) != 0
    }

    /// The note `key` on `channel`'s own expression (the shared wheel, pressure and timbre
    /// apart).
    pub fn of(&self, channel: u8, key: u8) -> NoteExpression {
        if channel >= 16 || key >= 128 {
            return NoteExpression::default();
        }
        let (c, k) = (usize::from(channel), usize::from(key));
        let mut e = NoteExpression {
            pressure: self.key_pressure[c][k],
            timbre: 0.0,
            bend: 0.0,
        };
        if let Some(zone) = self.zone_of(channel) {
            e.pressure = e.pressure.max(self.pressure[c]);
            e.timbre = centred(self.timbre[c]);
            e.bend = (self.bend[c] * self.range[zone]).clamp(-BEND_MOST, BEND_MOST);
        }
        e
    }

    /// A note begins on `channel` (its member channel's expression, as MPE sends it before
    /// the note, stays; its own polyphonic aftertouch starts from nothing).
    pub fn note_on(&mut self, channel: u8, key: u8) {
        if channel < 16 && key < 128 {
            self.held[usize::from(channel)] |= 1 << key;
            self.key_pressure[usize::from(channel)][usize::from(key)] = 0.0;
        }
    }

    /// A note ends (the voice letting it go keeps what it had).
    pub fn note_off(&mut self, channel: u8, key: u8) {
        if channel < 16 && key < 128 {
            self.held[usize::from(channel)] &= !(1 << key);
            self.key_pressure[usize::from(channel)][usize::from(key)] = 0.0;
        }
    }

    /// Polyphonic aftertouch for a held note.
    pub fn poly_pressure(&mut self, channel: u8, key: u8, pressure: f32) {
        if self.held(channel, key) {
            self.key_pressure[usize::from(channel)][usize::from(key)] = clamp01(pressure);
        }
    }

    /// Channel pressure: a member channel's own ([`Heard::Own`]), else every voice's.
    pub fn channel_pressure(&mut self, channel: u8, pressure: f32) -> Heard {
        if channel < 16 && self.is_member(channel) {
            self.pressure[usize::from(channel)] = clamp01(pressure);
            Heard::Own
        } else {
            Heard::Shared
        }
    }

    /// Pitch bend (nih-plug's 0..1, 0.5 at rest): a member channel's own, a zone's master
    /// channel's for that zone alone, else the shared wheel's.
    pub fn pitch_bend(&mut self, channel: u8, value: f32) -> Heard {
        let v = if value.is_finite() {
            (value * 2.0 - 1.0).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if channel < 16 && self.is_member(channel) {
            self.bend[usize::from(channel)] = v;
            Heard::Own
        } else if let Some(zone) = self.master_of(channel) {
            self.master_bend[zone] = v;
            Heard::Own
        } else {
            Heard::Shared
        }
    }

    /// A control change: RPN 0 and 6 followed (their data entry is the record's alone), CC 74
    /// a member channel's own timbre, CC 121 every controller at rest.
    pub fn cc(&mut self, channel: u8, cc: u8, value: f32) -> Heard {
        if channel >= 16 {
            return Heard::Shared;
        }
        let c = usize::from(channel);
        let seven = (clamp01(value) * 127.0).round() as u16;
        match cc {
            101 => self.rpn[c] = (seven << 7) | (self.rpn[c] & 0x7f),
            100 => self.rpn[c] = (self.rpn[c] & !0x7f) | seven,
            98 | 99 => self.rpn[c] = NULL,
            6 => {
                self.data_entry(channel, seven as u8);
            }
            TIMBRE_CC if self.is_member(channel) => {
                self.timbre[c] = clamp01(value);
                return Heard::Own;
            }
            121 => self.reset_controllers(),
            _ => {}
        }
        Heard::Shared
    }

    fn data_entry(&mut self, channel: u8, value: u8) {
        match self.rpn[usize::from(channel)] {
            MCM if channel == 0 || channel == 15 => {
                let zone = usize::from(channel == 15);
                let n = value.min(15);
                self.mcm[zone] = n;
                // (MPE's: a zone's MCM resets its bend range; the other zone gives way.)
                self.range[zone] = MEMBER_BEND;
                self.master_bend[zone] = 0.0;
                let other = 1 - zone;
                self.mcm[other] = self.mcm[other].min(14u8.saturating_sub(n));
            }
            BEND_RANGE => {
                if let Some(zone) = self.zone_of(channel) {
                    self.range[zone] = f32::from(value.min(96));
                }
            }
            _ => {}
        }
    }

    /// Reset All Controllers: every member's bend, pressure and timbre at rest.
    pub fn reset_controllers(&mut self) {
        self.bend = [0.0; 16];
        self.master_bend = [0.0; 2];
        self.pressure = [0.0; 16];
        self.timbre = [UNHEARD; 16];
        fill(&mut self.key_pressure, 0.0);
    }

    /// Every key let go (All Notes Off, a panic, the host's reset).
    pub fn release(&mut self) {
        self.held = [0; 16];
        fill(&mut self.key_pressure, 0.0);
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

    #[test]
    fn velocity_curve_and_floor_match_the_ca72s_response() {
        let straight = Velocity::default();
        for v in [0.0, 0.3, 1.0] {
            assert_eq!(straight.at(v), v);
        }
        let hard = Velocity {
            curve: 1.0,
            floor: 0.0,
        };
        assert!((hard.at(0.5) - 0.125).abs() < 1e-6);
        let soft = Velocity {
            curve: -1.0,
            floor: 0.0,
        };
        assert!((soft.at(0.125) - 0.5).abs() < 1e-5);
        let floored = Velocity {
            curve: 0.0,
            floor: 0.25,
        };
        assert_eq!(floored.at(0.0), 0.25);
        assert_eq!(floored.at(1.0), 1.0);
        assert_eq!(straight.at(f32::NAN), 0.0);
    }

    #[test]
    fn default_routing_plays_as_0_1_0() {
        let r = Routing::default();
        // The wheel on the MS-20's wheel, pressure 1.5 divisions on the cutoff, velocity ignored.
        let a = r.apply(0.7, 1.0, 0.0, 0.2);
        assert_eq!(a.wheel, 0.7);
        assert!((a.cutoff - 0.15).abs() < 1e-7);
        assert_eq!(r.level(0.2), 1.0);
        assert_eq!(
            r.apply(0.0, 0.0, 0.9, 0.0),
            Applied {
                wheel: 0.0,
                cutoff: 0.0
            }
        );
    }

    #[test]
    fn routes_reach_the_wheel_cutoff_and_level() {
        let r = Routing {
            wheel_mod: 0.5,
            wheel_filter: 0.2,
            pressure_mod: 0.5,
            pressure_filter: -0.4,
            timbre_mod: 0.25,
            timbre_filter: 0.5,
            velocity_level: 1.0,
            velocity_filter: 0.3,
            ..Routing::default()
        };
        let a = r.apply(1.0, 0.5, -0.5, 1.0);
        assert!((a.wheel - (0.5 + 0.25 - 0.125)).abs() < 1e-6);
        assert!((a.cutoff - (0.2 - 0.2 - 0.25 + 0.3)).abs() < 1e-6);
        assert!((r.level(0.25) - 0.25).abs() < 1e-6);
        // Clamped.
        let big = Routing {
            wheel_mod: 1.0,
            pressure_mod: 1.0,
            ..Routing::default()
        };
        assert_eq!(big.apply(1.0, 1.0, 0.0, 0.5).wheel, 1.0);
    }

    fn cc(x: &mut Expressions, channel: u8, cc: u8, value: u8) -> Heard {
        x.cc(channel, cc, f32::from(value) / 127.0)
    }

    fn mcm(x: &mut Expressions, master: u8, members: u8) {
        cc(x, master, 101, 0);
        cc(x, master, 100, 6);
        cc(x, master, 6, members);
    }

    #[test]
    fn ordinary_midi_has_no_note_expression() {
        let mut x = Expressions::default();
        x.note_on(0, 60);
        assert_eq!(x.pitch_bend(0, 1.0), Heard::Shared);
        assert_eq!(x.channel_pressure(3, 0.5), Heard::Shared);
        assert_eq!(cc(&mut x, 2, TIMBRE_CC, 100), Heard::Shared);
        assert_eq!(x.of(0, 60), NoteExpression::default());
        // Polyphonic aftertouch is a held note's own, MPE or not.
        x.poly_pressure(0, 60, 0.75);
        x.poly_pressure(0, 61, 0.75);
        assert_eq!(x.of(0, 60).pressure, 0.75);
        assert_eq!(x.of(0, 61).pressure, 0.0, "not held");
        x.note_off(0, 60);
        assert_eq!(x.of(0, 60).pressure, 0.0);
    }

    #[test]
    fn mpe_lower_zone_gives_each_note_its_own() {
        let mut x = Expressions::default();
        mcm(&mut x, 0, 15);
        assert_eq!(x.zones(), [15, 0]);
        assert!(x.is_member(1) && x.is_member(15) && !x.is_member(0));
        // Bend before the note, as MPE sends it: 48 semitones by default.
        assert_eq!(x.pitch_bend(1, 0.75), Heard::Own);
        x.note_on(1, 60);
        x.note_on(2, 64);
        assert!((x.of(1, 60).bend - 24.0).abs() < 1e-4);
        assert_eq!(x.of(2, 64).bend, 0.0);
        assert_eq!(x.channel_pressure(2, 0.5), Heard::Own);
        assert_eq!(x.of(2, 64).pressure, 0.5);
        assert_eq!(cc(&mut x, 2, TIMBRE_CC, 127), Heard::Own);
        assert_eq!(x.of(2, 64).timbre, 1.0);
        assert_eq!(cc(&mut x, 1, TIMBRE_CC, 64), Heard::Own);
        assert_eq!(x.of(1, 60).timbre, 0.0, "CC 74 at 64 rests");
        // The master channel's bend is the zone's: every member's, and its own notes'.
        assert_eq!(x.pitch_bend(0, 1.0), Heard::Own);
        assert_eq!(x.zone_bend(1), Some(1.0));
        assert_eq!(x.zone_bend(0), Some(1.0));
        assert_eq!(x.pitch_bend(0, 0.5), Heard::Own);
        // RPN 0 on a member: the zone's bend range.
        cc(&mut x, 1, 101, 0);
        cc(&mut x, 1, 100, 0);
        cc(&mut x, 1, 6, 12);
        assert!((x.of(1, 60).bend - 6.0).abs() < 1e-4);
        // Reset All Controllers.
        cc(&mut x, 0, 121, 0);
        assert_eq!(x.of(1, 60), NoteExpression::default());
        // The zone gone.
        mcm(&mut x, 0, 0);
        assert!(!x.is_member(1));
    }

    #[test]
    fn mpe_upper_zone_and_modes() {
        let mut x = Expressions::default();
        mcm(&mut x, 15, 4);
        assert_eq!(x.zones(), [0, 4]);
        assert!(x.is_member(14) && x.is_member(11) && !x.is_member(10));
        x.mode = Mode::Off;
        assert!(!x.is_member(14));
        x.mode = Mode::Lower;
        assert!(x.is_member(1) && x.is_member(15));
        assert_eq!(Mode::of_code(Mode::Lower.code()), Mode::Lower);
        assert_eq!(Mode::of_code(9), Mode::Auto);
    }

    /// Each zone's master bend reaches its own zone only (Gate B P0-3); ordinary MIDI's bend
    /// stays the shared wheel's.
    #[test]
    fn master_bend_is_each_zones_own() {
        let mut x = Expressions::default();
        assert_eq!(
            x.pitch_bend(0, 1.0),
            Heard::Shared,
            "no zone: the shared wheel"
        );
        assert_eq!(x.zone_bend(0), None);
        mcm(&mut x, 0, 7);
        mcm(&mut x, 15, 7);
        assert_eq!(x.zones(), [7, 7]);
        assert_eq!(x.pitch_bend(15, 1.0), Heard::Own);
        assert_eq!(
            x.zone_bend(2),
            Some(0.0),
            "the upper master leaves the lower zone"
        );
        assert_eq!(x.zone_bend(0), Some(0.0));
        assert_eq!(x.zone_bend(10), Some(1.0));
        assert_eq!(x.zone_bend(15), Some(1.0));
        assert_eq!(x.pitch_bend(0, 0.0), Heard::Own);
        assert_eq!(x.zone_bend(2), Some(-1.0));
        assert_eq!(
            x.zone_bend(10),
            Some(1.0),
            "the lower master leaves the upper zone"
        );
        assert_eq!(x.pitch_bend(0, f32::NAN), Heard::Own);
        assert_eq!(x.zone_bend(2), Some(0.0));
        cc(&mut x, 0, 121, 0);
        assert_eq!(x.zone_bend(10), Some(0.0));
        // Only the lower zone: channel 16 is neither a member nor a master.
        mcm(&mut x, 15, 0);
        assert_eq!(x.pitch_bend(15, 1.0), Heard::Shared);
        assert_eq!(x.zone_bend(15), None);
    }

    #[test]
    fn timbre_measured_from_its_centre() {
        assert_eq!(centred(UNHEARD), 0.0);
        assert_eq!(centred(0.0), -1.0);
        assert_eq!(centred(64.0 / 127.0), 0.0);
        assert_eq!(centred(1.0), 1.0);
        assert_eq!(farther(0.2, -0.5), -0.5);
        assert_eq!(farther(0.6, -0.5), 0.6);
    }

    #[test]
    fn shared_timbre_is_smoothed() {
        let mut e = ExpressionState::new(48_000.0);
        e.set_timbre(0.5);
        e.advance(48_000);
        assert_eq!(e.timbre_smoothed(), 0.5);
        e.reset_controllers();
        e.advance(48_000);
        assert_eq!(e.timbre_smoothed(), 0.0);
    }
}
