//! IF-20 factory presets: 24 Korg MS-20 patches (front-panel dial marks, switches, patchbay
//! cables, Output / Voices / Stereo stage), with optional preset-scoped CA-72-style LFO slots and
//! routes and an optional drawn `arp-contour` arpeggio.
//!
//! Applying a preset (factory or user) always goes through a [`PresetSink`], so the same code
//! path drives the host (`ParamSetter`, via [`SetterSink`]) and tests (no host, via
//! [`RecordingSink`]). Non-automatable persisted state (cables, LFO routes, arp records) is
//! written straight onto [`Ms20Params`].
//!
//! Preset hygiene (CA-72 workflow), on every apply:
//! - every front-panel dial, detent and switch not named by the preset returns to its default;
//! - all LFO routes are cleared and all 4 LFO slots return to [`LfoSettings::default`] before the
//!   preset's own slots and routes (if any) are applied;
//! - the arpeggiator is switched off, its 13 other parameters returned to their defaults and its
//!   records to [`default_arp_records`], unless the preset carries an [`ArpPreset`].

use crate::arp::{default_arp_records, ArpParam, ArpParamsValues};
use crate::lfo::{LfoDivision, LfoModTarget, LfoMode, LfoSettings, LfoWave, DEFAULT_RATE_HZ, LFOS};
use crate::params::{Ms20Params, SavedCable};
use arp_contour::{Point, Records, StepKind, MAX_STEPS};
use nih_plug::prelude::*;
use std::collections::BTreeMap;

// =============================================================================================
// Parameter id lists (params.rs)
// =============================================================================================

/// Every continuous front-panel dial (MS-20 panel + ESP), plain range `0..=10` (panel units).
pub const DIAL_IDS: [&str; 32] = [
    "pw",
    "porta",
    "pitch",
    "tune",
    "lvl1",
    "lvl2",
    "fm_mg",
    "fm_eg1",
    "hp_cut",
    "hp_peak",
    "hp_mg",
    "hp_eg2",
    "lp_cut",
    "lp_peak",
    "lp_mg",
    "lp_eg2",
    "mg_wave",
    "mg_freq",
    "eg1_delay",
    "eg1_attack",
    "eg1_release",
    "eg2_hold",
    "eg2_attack",
    "eg2_decay",
    "eg2_sustain",
    "eg2_release",
    "volume",
    "esp_level",
    "esp_low",
    "esp_high",
    "esp_cv",
    "esp_thr",
];

/// The four 4-position detent selectors, plain range `0..=3`.
///
/// - `wave1`: 0 Triangle, 1 Saw, 2 Pulse, 3 Noise
/// - `scale1`: 0 32', 1 16', 2 8', 3 4'
/// - `wave2`: 0 Saw, 1 Square, 2 Pulse, 3 Ring
/// - `scale2`: 0 16', 1 8', 2 4', 3 2'
pub const DETENT_IDS: [&str; 4] = ["wave1", "scale1", "wave2", "scale2"];

/// The three slide switches: VCO SYNC, VCO FM, and the filter type (`ftype`: off REV 1 Korg35,
/// on REV 2 LM13600).
pub const SWITCH_IDS: [&str; 3] = ["sync", "fm", "ftype"];

// =============================================================================================
// Preset types
// =============================================================================================

/// Output / Voices / Stereo stage configuration for a preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputPreset {
    pub poly: bool,
    pub unison: bool,
    pub voices: i32,
    pub entropy: f32,       // 0..=1
    pub note_priority: i32, // 0=Low, 1=Last, 2=High
    pub retrigger: bool,
    pub doubled: bool,  // false=SCATTER, true=DOUBLE
    pub placement: i32, // 0=EVEN, 1=CENTER
    pub spread: f32,    // 0..=1
    pub inner: f32,     // 0..=1
    pub double: f32,    // 0..=100 cents
    pub drive: f32,     // 0..=24 dB
    pub auto_gain: bool,
    pub level: f32, // -30..=+12 dB
}

impl OutputPreset {
    pub const POLY_DEFAULT: Self = Self {
        poly: true,
        unison: false,
        voices: 8,
        entropy: 0.05,
        note_priority: 1,
        retrigger: true,
        doubled: false,
        placement: 0,
        spread: 0.60,
        inner: 0.0,
        double: 15.0,
        drive: 0.0,
        auto_gain: true,
        level: 0.0,
    };

    pub const MONO_PUNCH: Self = Self {
        poly: false,
        unison: false,
        voices: 8,
        entropy: 0.05,
        note_priority: 1,
        retrigger: true,
        doubled: false,
        placement: 0,
        spread: 0.0,
        inner: 0.0,
        double: 15.0,
        drive: 4.0,
        auto_gain: true,
        level: 0.0,
    };

    /// Wide stereo poly (DOUBLE mode) for pads and strings.
    pub const POLY_WIDE: Self = Self {
        poly: true,
        unison: false,
        voices: 8,
        entropy: 0.12,
        note_priority: 1,
        retrigger: true,
        doubled: true,
        placement: 0,
        spread: 0.85,
        inner: 0.25,
        double: 16.0,
        drive: 0.0,
        auto_gain: true,
        level: 0.0,
    };

    /// Stacked mono unison lead.
    pub const UNISON_LEAD: Self = Self {
        poly: false,
        unison: true,
        voices: 4,
        entropy: 0.12,
        note_priority: 1,
        retrigger: false,
        doubled: false,
        placement: 0,
        spread: 0.72,
        inner: 0.15,
        double: 15.0,
        drive: 3.5,
        auto_gain: true,
        level: 0.0,
    };
}

/// `LfoSettings::default()` as a `const`, so presets can override single fields with
/// `LfoSettings { rate_hz: 0.2, ..LFO_BASE }` (checked equal to the default by a test).
pub const LFO_BASE: LfoSettings = LfoSettings {
    on: true,
    timed: false,
    cont: false,
    mono: true,
    uni: false,
    rev: false,
    wave: LfoWave::Triangle,
    shape_cont: 0.0,
    rate_hz: DEFAULT_RATE_HZ,
    division: LfoDivision::Quarter,
    phase_deg: 0.0,
    fade_sec: 0.0,
    mode: LfoMode::Free,
    level: 1.0,
};

/// A drawn `arp-contour` arpeggio carried by a preset (the arpeggiator is switched ON).
///
/// Values are `ArpParam` plain units ([`ArpParam::range`]): GATE and SWING are percent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpPreset {
    /// `arp_contour::SHAPES` index 0..=7 (7 = drawn).
    pub shape: usize,
    /// `arp_contour::RATES` index 0..=8 (5 = 1/16).
    pub rate: usize,
    pub steps: usize,
    pub auto_steps: bool,
    pub octaves: usize,
    /// Percent of a step, 10..=150.
    pub gate: f32,
    /// Percent of a step, 0..=60.
    pub swing: f32,
    pub rests_ties: bool,
    pub hold: bool,
    pub pitch_invert: bool,
    pub pitch_reverse: bool,
    pub vel_invert: bool,
    pub vel_reverse: bool,
    /// Freeform drawn pitch contour, source coordinates `(x 0..=1, y 0..=1)`, sorted by x, first
    /// at x = 0 and last at x = 1.
    pub pitch_points: &'static [(f64, f64)],
    /// Drawn velocity contour, `(x 0..=1, y 0.01..=1)`; empty = full velocity.
    pub velocity_points: &'static [(f64, f64)],
    /// Steps that rest or tie instead of playing (`(step, kind)`).
    pub step_states: &'static [(usize, StepKind)],
}

impl ArpPreset {
    /// The 14 arpeggiator parameters, plain, with ON set.
    pub fn values(&self) -> ArpParamsValues {
        ArpParamsValues {
            on: true,
            shape: self.shape,
            rate: self.rate,
            steps: self.steps,
            auto_steps: self.auto_steps,
            octaves: self.octaves,
            gate: self.gate,
            swing: self.swing,
            rests_ties: self.rests_ties,
            hold: self.hold,
            pitch_invert: self.pitch_invert,
            pitch_reverse: self.pitch_reverse,
            vel_invert: self.vel_invert,
            vel_reverse: self.vel_reverse,
        }
    }

    /// The drawn contour as `arp_contour::Records` (an edited "rise", as a drawing over the
    /// default records reads back).
    pub fn records(&self) -> Records {
        let pts = |list: &[(f64, f64)]| -> Vec<Point> {
            list.iter()
                .enumerate()
                .map(|(i, &(x, y))| Point {
                    id: i as i64 + 1,
                    x,
                    y,
                })
                .collect()
        };
        let mut r = default_arp_records();
        if !self.pitch_points.is_empty() {
            r.pitch_points = pts(self.pitch_points);
            r.pitch_edited = true;
        }
        r.velocity_points = pts(self.velocity_points);
        for &(s, k) in self.step_states {
            if s < MAX_STEPS {
                r.step_states[s] = k;
            }
        }
        r
    }
}

/// A complete MS-20 patch (knobs in panel units `0..=10` or detent `0..=3`, switches, cables,
/// output stage, plus optional preset-scoped LFOs and arpeggio).
#[derive(Debug, Clone)]
pub struct Preset {
    pub name: &'static str,
    pub category: &'static str,
    pub knobs: &'static [(&'static str, f32)],
    pub detents: &'static [(&'static str, i32)],
    pub switches: &'static [(&'static str, bool)],
    /// `(out jack id, in jack id, plug colour index)`.
    pub cables: &'static [(&'static str, &'static str, usize)],
    pub output: OutputPreset,
    /// LFO slot overrides `(slot 0..4, settings)`; slots not named stay at the default.
    pub lfo_slots: &'static [(usize, LfoSettings)],
    /// LFO routes `(slot 0..4, target, depth -1..=1)`.
    pub lfo_routes: &'static [(usize, LfoModTarget, f32)],
    /// `Some` switches the arpeggiator on with this drawn arpeggio; `None` switches it off.
    pub arp: Option<ArpPreset>,
}

// =============================================================================================
// Factory presets
// =============================================================================================

const NO_SWITCHES: &[(&str, bool)] = &[("sync", false), ("fm", false), ("ftype", false)];
const REV2: &[(&str, bool)] = &[("sync", false), ("fm", false), ("ftype", true)];

const INIT_KNOBS: &[(&str, f32)] = &[
    ("pw", 5.0),
    ("porta", 0.0),
    ("pitch", 5.0),
    ("tune", 5.0),
    ("lvl1", 7.0),
    ("lvl2", 3.0),
    ("fm_mg", 0.0),
    ("fm_eg1", 0.0),
    ("hp_cut", 0.0),
    ("hp_peak", 2.0),
    ("hp_mg", 0.0),
    ("hp_eg2", 0.0),
    ("lp_cut", 6.8),
    ("lp_peak", 4.5),
    ("lp_mg", 0.0),
    ("lp_eg2", 4.0),
    ("mg_wave", 5.0),
    ("mg_freq", 4.5),
    ("eg1_delay", 0.0),
    ("eg1_attack", 0.0),
    ("eg1_release", 2.0),
    ("eg2_hold", 0.0),
    ("eg2_attack", 0.2),
    ("eg2_decay", 3.5),
    ("eg2_sustain", 6.5),
    ("eg2_release", 2.5),
    ("volume", 7.0),
];
const INIT_DETENTS: &[(&str, i32)] = &[("wave1", 1), ("scale1", 2), ("wave2", 0), ("scale2", 1)];

const ACID_KNOBS: &[(&str, f32)] = &[
    ("pw", 5.0),
    ("porta", 1.2),
    ("pitch", 5.0),
    ("tune", 5.0),
    ("lvl1", 8.5),
    ("lvl2", 6.0),
    ("hp_cut", 1.5),
    ("hp_peak", 6.2),
    ("lp_cut", 3.2),
    ("lp_peak", 7.8),
    ("lp_eg2", 6.8),
    ("eg2_hold", 0.0),
    ("eg2_attack", 0.0),
    ("eg2_decay", 2.8),
    ("eg2_sustain", 1.5),
    ("eg2_release", 1.8),
    ("volume", 7.5),
];
const ACID_DETENTS: &[(&str, i32)] = &[("wave1", 1), ("scale1", 0), ("wave2", 1), ("scale2", 0)];

pub const FACTORY_PRESETS: &[Preset] = &[
    // ---------------------------------------------------------------------------------- Init
    Preset {
        name: "Init Poly REV1",
        category: "Init",
        knobs: INIT_KNOBS,
        detents: INIT_DETENTS,
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset::POLY_DEFAULT,
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        name: "Init Poly REV2",
        category: "Init",
        knobs: INIT_KNOBS,
        detents: INIT_DETENTS,
        switches: REV2,
        cables: &[],
        output: OutputPreset::POLY_DEFAULT,
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    // ---------------------------------------------------------------------------------- Bass
    Preset {
        name: "Korg35 Acid",
        category: "Bass",
        knobs: ACID_KNOBS,
        detents: ACID_DETENTS,
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            drive: 6.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        // Two 16' saws a few cents apart through the LM13600 low-pass, a slow LFO breathing
        // the cutoff: the detune beating does the "Reese" movement.
        name: "REV2 Sub Reese",
        category: "Bass",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.6),
            ("pitch", 5.07),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 8.0),
            ("hp_cut", 0.6),
            ("hp_peak", 1.0),
            ("lp_cut", 3.8),
            ("lp_peak", 3.2),
            ("lp_eg2", 2.6),
            ("eg2_attack", 0.0),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 7.0),
            ("eg2_release", 2.0),
            ("volume", 7.5),
        ],
        detents: &[("wave1", 1), ("scale1", 1), ("wave2", 0), ("scale2", 0)],
        switches: REV2,
        cables: &[],
        output: OutputPreset {
            poly: false,
            unison: true,
            voices: 3,
            entropy: 0.10,
            note_priority: 0,
            retrigger: false,
            spread: 0.45,
            drive: 5.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[(
            0,
            LfoSettings {
                rate_hz: 0.22,
                ..LFO_BASE
            },
        )],
        lfo_routes: &[(0, LfoModTarget::LpCut, 0.06)],
        arp: None,
    },
    Preset {
        // Narrow pulse over a square an octave up, snappy EG2 into a resonant Korg35.
        name: "Funky MS Pluck",
        category: "Bass",
        knobs: &[
            ("pw", 3.4),
            ("porta", 0.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 3.5),
            ("hp_cut", 2.0),
            ("hp_peak", 2.5),
            ("lp_cut", 2.6),
            ("lp_peak", 6.5),
            ("lp_eg2", 7.0),
            ("eg2_attack", 0.0),
            ("eg2_decay", 2.0),
            ("eg2_sustain", 0.0),
            ("eg2_release", 1.5),
            ("volume", 7.5),
        ],
        detents: &[("wave1", 2), ("scale1", 1), ("wave2", 1), ("scale2", 1)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            drive: 3.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        name: "Drive Saw Bass",
        category: "Bass",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.4),
            ("pitch", 4.96),
            ("tune", 5.0),
            ("lvl1", 8.5),
            ("lvl2", 7.0),
            ("hp_cut", 0.8),
            ("hp_peak", 2.0),
            ("lp_cut", 4.0),
            ("lp_peak", 5.5),
            ("lp_eg2", 5.0),
            ("eg2_attack", 0.0),
            ("eg2_decay", 3.5),
            ("eg2_sustain", 5.0),
            ("eg2_release", 1.8),
            ("volume", 7.5),
        ],
        detents: &[("wave1", 1), ("scale1", 1), ("wave2", 0), ("scale2", 0)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            drive: 12.0,
            level: -2.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    // ---------------------------------------------------------------------------------- Lead
    Preset {
        // VCO 2 hard-synced to VCO 1, its pitch swept by EG1 (FM EG1) for the classic rip.
        name: "Hard Sync Lead",
        category: "Lead",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.8),
            ("pitch", 7.4),
            ("tune", 5.0),
            ("lvl1", 2.5),
            ("lvl2", 9.0),
            ("fm_eg1", 4.5),
            ("hp_cut", 0.5),
            ("hp_peak", 1.5),
            ("lp_cut", 8.2),
            ("lp_peak", 4.8),
            ("lp_eg2", 3.5),
            ("eg1_delay", 0.0),
            ("eg1_attack", 1.8),
            ("eg1_release", 3.5),
            ("eg2_attack", 0.0),
            ("eg2_decay", 4.5),
            ("eg2_sustain", 7.5),
            ("eg2_release", 2.2),
            ("volume", 7.2),
        ],
        detents: &[("wave1", 1), ("scale1", 1), ("wave2", 0), ("scale2", 2)],
        switches: &[("sync", true), ("fm", false), ("ftype", false)],
        cables: &[],
        output: OutputPreset {
            poly: false,
            unison: false,
            voices: 6,
            entropy: 0.06,
            note_priority: 1,
            retrigger: true,
            doubled: true,
            placement: 0,
            spread: 0.55,
            inner: 0.0,
            double: 18.0,
            drive: 5.0,
            auto_gain: true,
            level: 0.0,
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        // VCO 1 frequency-modulating VCO 2 at audio rate (FM switch) into both filters' peaks:
        // the MS-20's scream.
        name: "Cross-Mod Screamer",
        category: "Lead",
        knobs: &[
            ("pw", 5.0),
            ("porta", 1.5),
            ("pitch", 6.2),
            ("tune", 5.0),
            ("lvl1", 1.5),
            ("lvl2", 8.5),
            ("fm_eg1", 2.5),
            ("hp_cut", 2.8),
            ("hp_peak", 6.0),
            ("lp_cut", 6.5),
            ("lp_peak", 7.4),
            ("lp_eg2", 4.0),
            ("eg1_attack", 0.8),
            ("eg1_release", 3.0),
            ("eg2_attack", 0.1),
            ("eg2_decay", 4.5),
            ("eg2_sustain", 7.0),
            ("eg2_release", 2.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 0), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: &[("sync", false), ("fm", true), ("ftype", false)],
        cables: &[],
        output: OutputPreset {
            drive: 6.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        // Gliding REV 2 unison lead with a delayed vibrato (LFO 1 fades in on each note).
        name: "Mono Glide Lead",
        category: "Lead",
        knobs: &[
            ("pw", 4.0),
            ("porta", 2.4),
            ("pitch", 5.08),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 7.5),
            ("hp_cut", 2.2),
            ("hp_peak", 5.0),
            ("lp_cut", 5.4),
            ("lp_peak", 8.2),
            ("lp_eg2", 5.2),
            ("mg_wave", 5.0),
            ("mg_freq", 6.2),
            ("eg2_attack", 0.1),
            ("eg2_decay", 4.0),
            ("eg2_sustain", 7.2),
            ("eg2_release", 3.0),
            ("volume", 7.2),
        ],
        detents: &[("wave1", 1), ("scale1", 2), ("wave2", 0), ("scale2", 2)],
        switches: REV2,
        cables: &[],
        output: OutputPreset::UNISON_LEAD,
        lfo_slots: &[(
            0,
            LfoSettings {
                rate_hz: 5.6,
                fade_sec: 1.2,
                mode: LfoMode::Retrig,
                ..LFO_BASE
            },
        )],
        lfo_routes: &[
            (0, LfoModTarget::Pitch, 0.008),
            (0, LfoModTarget::Tune, 0.004),
        ],
        arp: None,
    },
    Preset {
        // FM switch: VCO 1's triangle modulating VCO 2 at a clangorous interval, a fast-decaying
        // EG2 and an open filter for the bell.
        name: "FM Bell Lead",
        category: "Lead",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.3),
            ("pitch", 7.1),
            ("tune", 5.0),
            ("lvl1", 2.0),
            ("lvl2", 8.0),
            ("fm_eg1", 2.0),
            ("hp_cut", 1.5),
            ("hp_peak", 2.0),
            ("lp_cut", 8.0),
            ("lp_peak", 2.0),
            ("lp_eg2", 2.5),
            ("eg1_attack", 0.0),
            ("eg1_release", 4.0),
            ("eg2_attack", 0.0),
            ("eg2_decay", 6.0),
            ("eg2_sustain", 1.5),
            ("eg2_release", 5.0),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 0), ("scale1", 2), ("wave2", 0), ("scale2", 2)],
        switches: &[("sync", false), ("fm", true), ("ftype", false)],
        cables: &[],
        output: OutputPreset {
            poly: false,
            doubled: true,
            spread: 0.6,
            double: 12.0,
            drive: 1.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    // ----------------------------------------------------------------------------------- Pad
    Preset {
        // MG triangle into PWM IN for the ensemble shimmer, REV 2 filter, slow LFO on cutoff.
        name: "Lush REV2 Strings",
        category: "Pad",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.0),
            ("pitch", 5.06),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 5.0),
            ("hp_cut", 1.0),
            ("hp_peak", 1.0),
            ("lp_cut", 6.4),
            ("lp_peak", 3.0),
            ("lp_eg2", 3.2),
            ("mg_wave", 5.0),
            ("mg_freq", 3.8),
            ("eg2_attack", 2.6),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 8.0),
            ("eg2_release", 4.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 2), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: REV2,
        cables: &[("mg_tri", "pwm_in", 0)],
        output: OutputPreset {
            entropy: 0.14,
            ..OutputPreset::POLY_WIDE
        },
        lfo_slots: &[(
            0,
            LfoSettings {
                rate_hz: 0.18,
                ..LFO_BASE
            },
        )],
        lfo_routes: &[(0, LfoModTarget::LpCut, 0.04)],
        arp: None,
    },
    Preset {
        // Two detuned 8' saws, DOUBLE stereo, LFO 1 breathing the width and LFO 2 the inner
        // spread (stereo wobble).
        name: "Wide Double Pad",
        category: "Pad",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.05),
            ("tune", 5.0),
            ("lvl1", 7.5),
            ("lvl2", 7.0),
            ("hp_cut", 1.2),
            ("hp_peak", 1.5),
            ("lp_cut", 5.5),
            ("lp_peak", 2.5),
            ("lp_eg2", 2.0),
            ("eg2_attack", 3.5),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 8.0),
            ("eg2_release", 5.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 1), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            spread: 0.9,
            inner: 0.4,
            double: 22.0,
            ..OutputPreset::POLY_WIDE
        },
        lfo_slots: &[
            (
                0,
                LfoSettings {
                    rate_hz: 0.12,
                    ..LFO_BASE
                },
            ),
            (
                1,
                LfoSettings {
                    rate_hz: 0.35,
                    phase_deg: 90.0,
                    ..LFO_BASE
                },
            ),
        ],
        lfo_routes: &[
            (0, LfoModTarget::Spread, 0.12),
            (1, LfoModTarget::Inner, 0.30),
        ],
        arp: None,
    },
    Preset {
        // Pulse + 4' saw through a resonant high-pass (vowel-ish), every voice drifting on its
        // own slow LFO (MONO off) like worn tape, LFO 2 a shared wow on the cutoff.
        name: "Tape Drift Choir",
        category: "Pad",
        knobs: &[
            ("pw", 4.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 7.5),
            ("lvl2", 3.0),
            ("hp_cut", 2.5),
            ("hp_peak", 3.5),
            ("lp_cut", 5.0),
            ("lp_peak", 5.0),
            ("lp_eg2", 1.0),
            ("eg2_attack", 4.0),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 8.5),
            ("eg2_release", 6.0),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 2), ("scale1", 2), ("wave2", 0), ("scale2", 2)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            entropy: 0.25,
            ..OutputPreset::POLY_WIDE
        },
        lfo_slots: &[
            (
                0,
                LfoSettings {
                    rate_hz: 0.21,
                    mono: false,
                    ..LFO_BASE
                },
            ),
            (
                1,
                LfoSettings {
                    rate_hz: 0.07,
                    wave: LfoWave::Skewed,
                    ..LFO_BASE
                },
            ),
        ],
        lfo_routes: &[
            (0, LfoModTarget::Tune, 0.006),
            (1, LfoModTarget::LpCut, 0.05),
        ],
        arp: None,
    },
    Preset {
        // High 4' / 2' oscillators through a resonant high-pass that LFO 1 sweeps slowly and
        // per-voice LFO 2 shimmers.
        name: "HPF Shimmer Wash",
        category: "Pad",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 6.75),
            ("tune", 5.0),
            ("lvl1", 7.0),
            ("lvl2", 4.0),
            ("hp_cut", 5.5),
            ("hp_peak", 6.5),
            ("lp_cut", 8.5),
            ("lp_peak", 2.0),
            ("lp_eg2", 1.0),
            ("eg2_attack", 5.0),
            ("eg2_decay", 6.0),
            ("eg2_sustain", 7.0),
            ("eg2_release", 7.0),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 1), ("scale1", 3), ("wave2", 1), ("scale2", 3)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            spread: 1.0,
            inner: 0.35,
            double: 20.0,
            ..OutputPreset::POLY_WIDE
        },
        lfo_slots: &[
            (
                0,
                LfoSettings {
                    rate_hz: 0.4,
                    ..LFO_BASE
                },
            ),
            (
                1,
                LfoSettings {
                    rate_hz: 3.1,
                    mono: false,
                    ..LFO_BASE
                },
            ),
        ],
        lfo_routes: &[
            (0, LfoModTarget::HpCut, 0.08),
            (1, LfoModTarget::HpPeak, 0.05),
        ],
        arp: None,
    },
    // ---------------------------------------------------------------------------------- Keys
    Preset {
        // Two saws, a slow-ish EG2 attack opening the Korg35: the brass "blat".
        name: "Poly Brass REV1",
        category: "Keys",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.04),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 6.0),
            ("hp_cut", 0.8),
            ("hp_peak", 1.5),
            ("lp_cut", 3.8),
            ("lp_peak", 3.0),
            ("lp_eg2", 6.5),
            ("eg2_attack", 1.2),
            ("eg2_decay", 4.0),
            ("eg2_sustain", 6.0),
            ("eg2_release", 2.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 1), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            entropy: 0.10,
            spread: 0.7,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        name: "Clavinet Bite",
        category: "Keys",
        knobs: &[
            ("pw", 1.5),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 2.0),
            ("hp_cut", 3.5),
            ("hp_peak", 4.0),
            ("lp_cut", 5.0),
            ("lp_peak", 5.5),
            ("lp_eg2", 5.5),
            ("eg2_attack", 0.0),
            ("eg2_decay", 2.2),
            ("eg2_sustain", 2.5),
            ("eg2_release", 0.8),
            ("volume", 7.2),
        ],
        detents: &[("wave1", 2), ("scale1", 2), ("wave2", 2), ("scale2", 2)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            voices: 6,
            drive: 2.0,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        // Square 8' + square 4', organ gate envelope, MG vibrato on both VCOs.
        name: "Vintage Combo Organ",
        category: "Keys",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 7.0),
            ("lvl2", 6.0),
            ("fm_mg", 0.6),
            ("hp_cut", 1.0),
            ("hp_peak", 1.0),
            ("lp_cut", 7.0),
            ("lp_peak", 1.0),
            ("lp_eg2", 0.0),
            ("mg_wave", 5.0),
            ("mg_freq", 6.5),
            ("eg2_attack", 0.0),
            ("eg2_decay", 0.0),
            ("eg2_sustain", 10.0),
            ("eg2_release", 0.6),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 2), ("scale1", 2), ("wave2", 1), ("scale2", 2)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset::POLY_DEFAULT,
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        name: "Glass Poly Pluck",
        category: "Keys",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 7.0),
            ("lvl2", 4.0),
            ("hp_cut", 2.0),
            ("hp_peak", 3.5),
            ("lp_cut", 6.0),
            ("lp_peak", 6.5),
            ("lp_eg2", 4.5),
            ("eg2_attack", 0.0),
            ("eg2_decay", 3.0),
            ("eg2_sustain", 1.0),
            ("eg2_release", 3.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 0), ("scale1", 3), ("wave2", 2), ("scale2", 2)],
        switches: REV2,
        cables: &[],
        output: OutputPreset {
            doubled: true,
            spread: 0.9,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    // ----------------------------------------------------------------------------------- Arp
    Preset {
        name: "Rising Acid Arp",
        category: "Arp",
        knobs: ACID_KNOBS,
        detents: &[("wave1", 1), ("scale1", 1), ("wave2", 1), ("scale2", 1)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            drive: 6.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: Some(ArpPreset {
            shape: 7,
            rate: 5,
            steps: 16,
            auto_steps: false,
            octaves: 2,
            gate: 55.0,
            swing: 12.0,
            rests_ties: false,
            hold: false,
            pitch_invert: false,
            pitch_reverse: false,
            vel_invert: false,
            vel_reverse: false,
            pitch_points: &[
                (0.0, 0.0),
                (0.22, 0.32),
                (0.38, 0.12),
                (0.6, 0.62),
                (0.76, 0.44),
                (1.0, 1.0),
            ],
            velocity_points: &[
                (0.0, 1.0),
                (0.12, 0.45),
                (0.25, 1.0),
                (0.5, 0.5),
                (1.0, 0.9),
            ],
            step_states: &[(5, StepKind::Tie), (11, StepKind::Rest)],
        }),
    },
    Preset {
        // One cycle of a drawn wave across 12 triplet-eighth steps, LFO 1 synced to a bar on
        // the cutoff.
        name: "Contour Wave Arp",
        category: "Arp",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.04),
            ("tune", 5.0),
            ("lvl1", 7.5),
            ("lvl2", 4.0),
            ("hp_cut", 1.0),
            ("hp_peak", 2.0),
            ("lp_cut", 5.2),
            ("lp_peak", 5.5),
            ("lp_eg2", 4.0),
            ("eg2_attack", 0.0),
            ("eg2_decay", 3.0),
            ("eg2_sustain", 3.0),
            ("eg2_release", 2.5),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 1), ("scale1", 2), ("wave2", 1), ("scale2", 2)],
        switches: REV2,
        cables: &[],
        output: OutputPreset {
            doubled: true,
            spread: 0.8,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[(
            0,
            LfoSettings {
                timed: true,
                division: LfoDivision::Bar,
                ..LFO_BASE
            },
        )],
        lfo_routes: &[(0, LfoModTarget::LpCut, 0.12)],
        arp: Some(ArpPreset {
            shape: 7,
            rate: 3,
            steps: 12,
            auto_steps: false,
            octaves: 2,
            gate: 80.0,
            swing: 0.0,
            rests_ties: false,
            hold: false,
            pitch_invert: false,
            pitch_reverse: false,
            vel_invert: false,
            vel_reverse: false,
            pitch_points: &[
                (0.0, 0.5),
                (0.125, 0.85),
                (0.25, 1.0),
                (0.375, 0.85),
                (0.5, 0.5),
                (0.625, 0.15),
                (0.75, 0.0),
                (0.875, 0.15),
                (1.0, 0.5),
            ],
            velocity_points: &[],
            step_states: &[],
        }),
    },
    Preset {
        // A ball bouncing to rest: falling contour peaks, decaying velocity, short gates.
        name: "Poly Bounce Arp",
        category: "Arp",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 7.0),
            ("lvl2", 4.0),
            ("hp_cut", 1.5),
            ("hp_peak", 3.0),
            ("lp_cut", 6.2),
            ("lp_peak", 5.0),
            ("lp_eg2", 3.5),
            ("eg2_attack", 0.0),
            ("eg2_decay", 2.4),
            ("eg2_sustain", 0.5),
            ("eg2_release", 2.0),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 0), ("scale1", 3), ("wave2", 2), ("scale2", 2)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            doubled: true,
            spread: 0.9,
            inner: 0.2,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: Some(ArpPreset {
            shape: 7,
            rate: 5,
            steps: 16,
            auto_steps: false,
            octaves: 3,
            gate: 40.0,
            swing: 0.0,
            rests_ties: true,
            hold: false,
            pitch_invert: false,
            pitch_reverse: false,
            vel_invert: false,
            vel_reverse: false,
            pitch_points: &[
                (0.0, 1.0),
                (0.18, 0.0),
                (0.34, 0.7),
                (0.48, 0.0),
                (0.6, 0.45),
                (0.7, 0.0),
                (0.78, 0.25),
                (0.85, 0.0),
                (1.0, 0.1),
            ],
            velocity_points: &[(0.0, 1.0), (0.5, 0.6), (1.0, 0.25)],
            step_states: &[(15, StepKind::Rest)],
        }),
    },
    // ------------------------------------------------------------------------------------ FX
    Preset {
        // VCO 2 RING with VCO 1, FM on, LFO 1 sawtooth sweeping VCO 2's pitch.
        name: "Ring Mod Sci-Fi",
        category: "FX",
        knobs: &[
            ("pw", 5.0),
            ("porta", 2.0),
            ("pitch", 6.7),
            ("tune", 5.0),
            ("lvl1", 3.0),
            ("lvl2", 8.5),
            ("fm_eg1", 3.8),
            ("hp_cut", 2.5),
            ("hp_peak", 5.5),
            ("lp_cut", 7.2),
            ("lp_peak", 6.0),
            ("lp_eg2", 4.5),
            ("eg1_delay", 0.5),
            ("eg1_attack", 3.5),
            ("eg1_release", 4.0),
            ("eg2_attack", 0.2),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 7.0),
            ("eg2_release", 4.2),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 0), ("scale1", 2), ("wave2", 3), ("scale2", 2)],
        switches: &[("sync", false), ("fm", true), ("ftype", false)],
        cables: &[],
        output: OutputPreset {
            voices: 6,
            entropy: 0.08,
            spread: 0.75,
            inner: 0.10,
            drive: 2.0,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[(
            0,
            LfoSettings {
                rate_hz: 0.6,
                wave: LfoWave::Sawtooth,
                ..LFO_BASE
            },
        )],
        lfo_routes: &[(0, LfoModTarget::Pitch, 0.25)],
        arp: None,
    },
    Preset {
        // Pink noise sampled by the MG's square: random pitch steps, the 70s computer.
        name: "S&H Computer",
        category: "FX",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 4.0),
            ("hp_cut", 0.8),
            ("hp_peak", 3.0),
            ("lp_cut", 6.0),
            ("lp_peak", 6.5),
            ("lp_eg2", 2.0),
            ("mg_wave", 5.0),
            ("mg_freq", 7.0),
            ("eg2_attack", 0.0),
            ("eg2_decay", 1.5),
            ("eg2_sustain", 8.0),
            ("eg2_release", 1.0),
            ("volume", 7.0),
        ],
        detents: &[("wave1", 2), ("scale1", 2), ("wave2", 1), ("scale2", 2)],
        switches: NO_SWITCHES,
        cables: &[
            ("pink", "sh_in", 1),
            ("mg_sq", "sh_clock", 2),
            ("sh_out", "freq", 3),
        ],
        output: OutputPreset {
            voices: 6,
            entropy: 0.10,
            placement: 1,
            spread: 0.8,
            inner: 0.2,
            drive: 2.0,
            ..OutputPreset::POLY_DEFAULT
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
    Preset {
        // The Korg35 low-pass at full PEAK, whistling on its own; the MG triangle through
        // LP MG sweeps it like a siren.
        name: "Self-Osc Siren",
        category: "FX",
        knobs: &[
            ("pw", 5.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 2.0),
            ("lvl2", 0.0),
            ("hp_cut", 0.0),
            ("hp_peak", 0.0),
            ("lp_cut", 5.0),
            ("lp_peak", 10.0),
            ("lp_mg", 6.0),
            ("lp_eg2", 0.0),
            ("mg_wave", 5.0),
            ("mg_freq", 3.5),
            ("eg2_attack", 0.5),
            ("eg2_decay", 5.0),
            ("eg2_sustain", 10.0),
            ("eg2_release", 3.0),
            ("volume", 6.5),
        ],
        detents: &[("wave1", 0), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: NO_SWITCHES,
        cables: &[],
        output: OutputPreset {
            poly: false,
            spread: 0.4,
            drive: 1.0,
            ..OutputPreset::MONO_PUNCH
        },
        lfo_slots: &[],
        lfo_routes: &[],
        arp: None,
    },
];

// =============================================================================================
// Sinks
// =============================================================================================

/// Where a preset's automatable parameter values go: the host (via [`SetterSink`]) or a
/// recording ([`RecordingSink`], for tests and previews without a host).
pub trait PresetSink {
    /// A main parameter by its `params.rs` id (dials, detents, switches, output stage),
    /// normalized `0..=1`.
    fn set_normalized(&mut self, params: &Ms20Params, id: &str, norm: f32);
    /// One of the 4 LFO slots' 13 parameters at once.
    fn set_lfo_slot(&mut self, params: &Ms20Params, slot: usize, settings: &LfoSettings);
    /// One of the 14 arpeggiator parameters, plain (as [`Ms20Params::set_arp_plain`]).
    fn set_arp_plain(&mut self, params: &Ms20Params, param: ArpParam, plain: f32);
}

/// Sends every value to the host through a `ParamSetter`, each as its own gesture.
pub struct SetterSink<'a, 'b> {
    pub setter: &'a ParamSetter<'b>,
}

impl<'a, 'b> SetterSink<'a, 'b> {
    pub fn new(setter: &'a ParamSetter<'b>) -> Self {
        Self { setter }
    }
}

impl PresetSink for SetterSink<'_, '_> {
    fn set_normalized(&mut self, params: &Ms20Params, id: &str, norm: f32) {
        params.begin_gesture(self.setter, id);
        params.set_normalized(self.setter, id, norm.clamp(0.0, 1.0));
        params.end_gesture(self.setter, id);
    }

    fn set_lfo_slot(&mut self, params: &Ms20Params, slot: usize, settings: &LfoSettings) {
        params.lfo_slot(slot).apply_settings(self.setter, settings);
    }

    fn set_arp_plain(&mut self, params: &Ms20Params, param: ArpParam, plain: f32) {
        params.begin_arp_gesture(self.setter, param);
        params.set_arp_plain(self.setter, param, plain);
        params.end_arp_gesture(self.setter, param);
    }
}

/// Records what a preset sets instead of setting it (no host needed).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordingSink {
    /// Main parameters by id, normalized `0..=1` (the last value written wins).
    pub normalized: BTreeMap<String, f32>,
    pub lfo_slots: [Option<LfoSettings>; LFOS],
    /// Arpeggiator parameters by [`ArpParam::id`], plain.
    pub arp: BTreeMap<&'static str, f32>,
}

impl PresetSink for RecordingSink {
    fn set_normalized(&mut self, _params: &Ms20Params, id: &str, norm: f32) {
        self.normalized.insert(id.to_string(), norm.clamp(0.0, 1.0));
    }

    fn set_lfo_slot(&mut self, _params: &Ms20Params, slot: usize, settings: &LfoSettings) {
        if let Some(s) = self.lfo_slots.get_mut(slot) {
            *s = Some(*settings);
        }
    }

    fn set_arp_plain(&mut self, _params: &Ms20Params, param: ArpParam, plain: f32) {
        self.arp.insert(param.id(), plain);
    }
}

// =============================================================================================
// Shared apply steps (factory and user presets)
// =============================================================================================

fn b(on: bool) -> f32 {
    if on {
        1.0
    } else {
        0.0
    }
}

/// Front panel: every dial / detent / switch, from `knob` (panel units `0..=10`), `detent`
/// (`0..=3`) and `switch`, or its default where they return `None` (or a non-finite value).
pub(crate) fn write_panel(
    params: &Ms20Params,
    sink: &mut dyn PresetSink,
    knob: impl Fn(&str) -> Option<f32>,
    detent: impl Fn(&str) -> Option<i32>,
    switch: impl Fn(&str) -> Option<bool>,
) {
    for id in DIAL_IDS {
        let norm = match knob(id) {
            Some(v) if v.is_finite() => (v / 10.0).clamp(0.0, 1.0),
            _ => params.default_normalized_by_id(id),
        };
        sink.set_normalized(params, id, norm);
    }
    for id in DETENT_IDS {
        let norm = match detent(id) {
            Some(d) => d.clamp(0, 3) as f32 / 3.0,
            None => params.default_normalized_by_id(id),
        };
        sink.set_normalized(params, id, norm);
    }
    for id in SWITCH_IDS {
        let norm = match switch(id) {
            Some(on) => b(on),
            None => params.default_normalized_by_id(id),
        };
        sink.set_normalized(params, id, norm);
    }
}

/// Output / Voices / Stereo stage (plain values, clamped into each parameter's range).
pub(crate) fn write_output(params: &Ms20Params, sink: &mut dyn PresetSink, o: &OutputPreset) {
    let f = |v: f32, lo: f32, hi: f32, def: f32| {
        if v.is_finite() {
            ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            def
        }
    };
    let d = |id: &str| params.default_normalized_by_id(id);
    sink.set_normalized(params, "poly", b(o.poly));
    sink.set_normalized(params, "unison", b(o.unison));
    sink.set_normalized(params, "voices", (o.voices.clamp(2, 10) - 2) as f32 / 8.0);
    sink.set_normalized(params, "entropy", f(o.entropy, 0.0, 1.0, d("entropy")));
    sink.set_normalized(
        params,
        "note_priority",
        o.note_priority.clamp(0, 2) as f32 / 2.0,
    );
    sink.set_normalized(params, "retrigger", b(o.retrigger));
    sink.set_normalized(params, "doubled", b(o.doubled));
    sink.set_normalized(params, "placement", o.placement.clamp(0, 1) as f32);
    sink.set_normalized(params, "spread", f(o.spread, 0.0, 1.0, d("spread")));
    sink.set_normalized(params, "inner", f(o.inner, 0.0, 1.0, d("inner")));
    sink.set_normalized(params, "double", f(o.double, 0.0, 100.0, d("double")));
    sink.set_normalized(params, "drive", f(o.drive, 0.0, 24.0, d("drive")));
    sink.set_normalized(params, "auto_gain", b(o.auto_gain));
    sink.set_normalized(params, "level", f(o.level, -30.0, 12.0, d("level")));
}

/// Patchbay cables replace the current ones.
pub(crate) fn write_cables(params: &Ms20Params, cables: Vec<SavedCable>) {
    params.cables.set_cables(cables);
}

/// All 4 LFO slots: `slots[k]`, or the default where `None`.
pub(crate) fn write_lfo_slots(
    params: &Ms20Params,
    sink: &mut dyn PresetSink,
    slots: &[Option<LfoSettings>; LFOS],
) {
    let def = LfoSettings::default();
    for (k, s) in slots.iter().enumerate() {
        sink.set_lfo_slot(params, k, s.as_ref().unwrap_or(&def));
    }
}

/// All 14 arpeggiator parameters (plain, passed through as given) and the drawn records.
pub(crate) fn write_arp(
    params: &Ms20Params,
    sink: &mut dyn PresetSink,
    values: &ArpParamsValues,
    records: Records,
) {
    for p in ArpParam::ALL {
        sink.set_arp_plain(params, p, values.get(p));
    }
    params.arp_records.set_records(records);
}

// =============================================================================================
// Factory preset apply
// =============================================================================================

/// The preset's cables as persisted [`SavedCable`]s.
pub fn preset_cables(preset: &Preset) -> Vec<SavedCable> {
    preset
        .cables
        .iter()
        .map(|&(a, b, c)| SavedCable {
            from: a.to_string(),
            to: b.to_string(),
            color_idx: c,
        })
        .collect()
}

/// The preset's 4 LFO slots (overrides on top of the default).
pub fn preset_lfo_slots(preset: &Preset) -> [Option<LfoSettings>; LFOS] {
    let mut slots = [None; LFOS];
    for &(k, s) in preset.lfo_slots {
        if k < LFOS {
            slots[k] = Some(s);
        }
    }
    slots
}

/// Applies a [`Preset`] through any [`PresetSink`] (see the module docs for the hygiene rules).
pub fn apply_preset_with(params: &Ms20Params, sink: &mut dyn PresetSink, preset: &Preset) {
    let find = |id: &str| preset.knobs.iter().find(|(k, _)| *k == id).map(|&(_, v)| v);
    let det = |id: &str| {
        preset
            .detents
            .iter()
            .find(|(k, _)| *k == id)
            .map(|&(_, v)| v)
    };
    let sw = |id: &str| {
        preset
            .switches
            .iter()
            .find(|(k, _)| *k == id)
            .map(|&(_, v)| v)
    };
    write_panel(params, sink, find, det, sw);
    write_output(params, sink, &preset.output);
    write_cables(params, preset_cables(preset));

    // LFO connections and LFO slot parameters belong to the preset (CA-72 workflow):
    // switching presets clears prior user LFO routings and resets LFO generators cleanly.
    write_lfo_slots(params, sink, &preset_lfo_slots(preset));
    let patch = &params.lfo_patch.patch;
    patch.clear_all();
    for &(k, target, depth) in preset.lfo_routes {
        let _ = patch.assign(k, target, depth);
    }

    // The arpeggiator is off unless the preset carries an arpeggio.
    match &preset.arp {
        Some(a) => write_arp(params, sink, &a.values(), a.records()),
        None => write_arp(
            params,
            sink,
            &ArpParamsValues::default(),
            default_arp_records(),
        ),
    }
}

/// Applies a [`Preset`] onto [`Ms20Params`] via a `ParamSetter` (UI / preset loader).
pub fn apply_preset(params: &Ms20Params, setter: &ParamSetter<'_>, preset: &Preset) {
    apply_preset_with(params, &mut SetterSink::new(setter), preset);
}

/// Same as [`apply_preset`] (name kept for callers that spell out the setter).
pub fn apply_preset_with_setter(params: &Ms20Params, setter: &ParamSetter<'_>, preset: &Preset) {
    apply_preset(params, setter, preset);
}

/// Applies the preset's persisted state (cables, LFO routes, arp records) onto `params` and
/// returns the automatable values it would set, without a host.
pub fn apply_preset_direct(params: &Ms20Params, preset: &Preset) -> RecordingSink {
    let mut sink = RecordingSink::default();
    apply_preset_with(params, &mut sink, preset);
    sink
}

/// Index of the factory preset named `name` (case-insensitive).
pub fn find_factory_preset(name: &str) -> Option<usize> {
    FACTORY_PRESETS
        .iter()
        .position(|p| p.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lfo::{fade_to_travel, MAX_ASSIGNS_PER_LFO, RATE_HZ};
    use crate::params::PersistedCables;
    use arp_contour::Scalar;
    use ms20::calibration::Calibration;
    use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
    use ms20::hi::voice::Voice;
    use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};
    use std::collections::HashSet;

    const PLUG_COLORS: usize = 6;

    #[test]
    fn lfo_base_is_the_default() {
        assert_eq!(LFO_BASE, LfoSettings::default());
    }

    #[test]
    fn twenty_four_unique_presets_in_their_categories() {
        assert_eq!(FACTORY_PRESETS.len(), 24);
        let mut names = HashSet::new();
        for p in FACTORY_PRESETS {
            assert!(
                names.insert(p.name.to_ascii_lowercase()),
                "duplicate preset name {:?}",
                p.name
            );
            assert!(!p.name.is_empty() && p.name.len() <= 24, "{:?}", p.name);
        }
        let count = |c: &str| FACTORY_PRESETS.iter().filter(|p| p.category == c).count();
        for (c, n) in [
            ("Init", 2),
            ("Bass", 4),
            ("Lead", 4),
            ("Pad", 4),
            ("Keys", 4),
            ("Arp", 3),
            ("FX", 3),
        ] {
            assert_eq!(count(c), n, "category {c}");
        }
        assert_eq!(FACTORY_PRESETS[0].name, "Init Poly REV1");
        assert_eq!(find_factory_preset("init poly rev2"), Some(1));
        // Arp presets are exactly the Arp category.
        for p in FACTORY_PRESETS {
            assert_eq!(p.arp.is_some(), p.category == "Arp", "{}", p.name);
        }
    }

    #[test]
    fn every_id_and_value_is_valid() {
        for p in FACTORY_PRESETS {
            let n = p.name;
            let mut seen = HashSet::new();
            for &(id, v) in p.knobs {
                assert!(DIAL_IDS.contains(&id), "{n}: unknown knob {id}");
                assert!((0.0..=10.0).contains(&v), "{n}: {id}={v}");
                assert!(seen.insert(id), "{n}: knob {id} twice");
            }
            for &(id, v) in p.detents {
                assert!(DETENT_IDS.contains(&id), "{n}: unknown detent {id}");
                assert!((0..=3).contains(&v), "{n}: {id}={v}");
                assert!(seen.insert(id), "{n}: detent {id} twice");
            }
            assert_eq!(p.detents.len(), 4, "{n}: names every detent");
            for &(id, _) in p.switches {
                assert!(SWITCH_IDS.contains(&id), "{n}: unknown switch {id}");
                assert!(seen.insert(id), "{n}: switch {id} twice");
            }
            assert_eq!(p.switches.len(), 3, "{n}: names every switch");

            let mut ins = HashSet::new();
            let mut outs = HashSet::new();
            for &(a, bb, c) in p.cables {
                assert!(
                    OutJack::from_id(a).is_some(),
                    "{n}: {a} is not an output jack"
                );
                assert!(
                    InJack::from_id(bb).is_some(),
                    "{n}: {bb} is not an input jack"
                );
                assert!(ins.insert(bb), "{n}: two cables into {bb}");
                assert!(outs.insert(a), "{n}: two cables out of {a}");
                assert!(c < PLUG_COLORS, "{n}: colour {c}");
            }

            let o = p.output;
            assert!((2..=10).contains(&o.voices), "{n}: voices");
            assert!((0.0..=1.0).contains(&o.entropy), "{n}: entropy");
            assert!((0..=2).contains(&o.note_priority), "{n}: priority");
            assert!((0..=1).contains(&o.placement), "{n}: placement");
            assert!((0.0..=1.0).contains(&o.spread), "{n}: spread");
            assert!((0.0..=1.0).contains(&o.inner), "{n}: inner");
            assert!((0.0..=100.0).contains(&o.double), "{n}: double");
            assert!((0.0..=24.0).contains(&o.drive), "{n}: drive");
            assert!((-30.0..=12.0).contains(&o.level), "{n}: level");

            let mut slots = HashSet::new();
            for &(k, s) in p.lfo_slots {
                assert!(k < LFOS, "{n}: LFO slot {k}");
                assert!(slots.insert(k), "{n}: LFO slot {k} twice");
                assert!((RATE_HZ.0..=RATE_HZ.1).contains(&s.rate_hz), "{n}: rate");
                assert!((0.0..=360.0).contains(&s.phase_deg), "{n}: phase");
                assert!(s.fade_sec.abs() <= crate::lfo::FADE_MAX_SEC, "{n}: fade");
                assert!((0.0..=1.0).contains(&s.shape_cont), "{n}: shape");
                assert!(
                    (0.0..=1.0).contains(&fade_to_travel(s.fade_sec)),
                    "{n}: fade travel"
                );
                assert_eq!(s.level, 1.0, "{n}: LFO LEVEL is not a parameter");
            }
            let mut routes = HashSet::new();
            for &(k, t, d) in p.lfo_routes {
                assert!(k < LFOS, "{n}: route LFO {k}");
                assert!((-1.0..=1.0).contains(&d) && d != 0.0, "{n}: depth {d}");
                assert!(routes.insert((k, t)), "{n}: route {k}->{t:?} twice");
                assert_eq!(LfoModTarget::from_id(t.id()), Some(t));
            }
            for k in 0..LFOS {
                let c = p.lfo_routes.iter().filter(|r| r.0 == k).count();
                assert!(c <= MAX_ASSIGNS_PER_LFO, "{n}: LFO {k} has {c} routes");
            }

            if let Some(a) = &p.arp {
                assert!(a.shape <= 7 && a.rate <= 8, "{n}: arp shape/rate");
                assert!((1..=32).contains(&a.steps), "{n}: arp steps");
                assert!((1..=4).contains(&a.octaves), "{n}: arp octaves");
                assert!((10.0..=150.0).contains(&a.gate), "{n}: arp gate %");
                assert!((0.0..=60.0).contains(&a.swing), "{n}: arp swing %");
                for (pts, lo) in [(a.pitch_points, 0.0), (a.velocity_points, 0.01)] {
                    if pts.is_empty() {
                        continue;
                    }
                    assert_eq!(pts.first().unwrap().0, 0.0, "{n}: contour starts at x 0");
                    assert_eq!(pts.last().unwrap().0, 1.0, "{n}: contour ends at x 1");
                    for w in pts.windows(2) {
                        assert!(w[0].0 < w[1].0, "{n}: contour x increases");
                    }
                    for &(x, y) in pts {
                        assert!((0.0..=1.0).contains(&x) && (lo..=1.0).contains(&y), "{n}");
                    }
                }
                for &(s, k) in a.step_states {
                    assert!(s < a.steps && k != StepKind::Note, "{n}: step state {s}");
                }
                // The records pass arp-contour's strict validator and survive the bytes form.
                let r = a.records();
                let mut rows: Vec<(String, String, Option<f64>, Option<bool>)> = Vec::new();
                r.write(&mut |k, v| {
                    rows.push((
                        k.to_string(),
                        v.as_str().unwrap_or_default().to_string(),
                        v.as_number(),
                        v.as_bool(),
                    ))
                });
                let pairs: Vec<(&str, Scalar<'_>)> = rows
                    .iter()
                    .map(|(k, s, num, bo)| {
                        let v = match (num, bo) {
                            (Some(x), _) => Scalar::Number(*x),
                            (_, Some(bv)) => Scalar::Bool(*bv),
                            _ => Scalar::Text(s.as_str()),
                        };
                        (k.as_str(), v)
                    })
                    .collect();
                let strict = Records::validate(&pairs).unwrap_or_else(|e| panic!("{n}: {e}"));
                assert_eq!(strict, r, "{n}: records valid as given");
                assert_eq!(Records::from_bytes(&r.to_bytes()).unwrap(), r, "{n}: bytes");
            }
        }
    }

    #[test]
    fn every_preset_writes_every_parameter_in_range() {
        let params = Ms20Params::default();
        for p in FACTORY_PRESETS {
            let rec = apply_preset_direct(&params, p);
            for id in DIAL_IDS.iter().chain(&DETENT_IDS).chain(&SWITCH_IDS) {
                assert!(rec.normalized.contains_key(*id), "{}: {id} unset", p.name);
            }
            for id in [
                "poly",
                "unison",
                "voices",
                "entropy",
                "note_priority",
                "retrigger",
                "doubled",
                "placement",
                "spread",
                "inner",
                "double",
                "drive",
                "auto_gain",
                "level",
            ] {
                assert!(rec.normalized.contains_key(id), "{}: {id} unset", p.name);
            }
            for (id, v) in &rec.normalized {
                assert!((0.0..=1.0).contains(v), "{}: {id}={v}", p.name);
            }
            for &(id, v) in p.knobs {
                let got = rec.normalized[id];
                assert!((got - v / 10.0).abs() < 1e-6, "{}: {id}", p.name);
            }
            for &(id, d) in p.detents {
                let got = rec.normalized[id];
                assert!((got - d as f32 / 3.0).abs() < 1e-6, "{}: {id}", p.name);
            }
            assert!(
                rec.lfo_slots.iter().all(Option::is_some),
                "{}: LFOs",
                p.name
            );
            assert_eq!(rec.arp.len(), ArpParam::ALL.len(), "{}: arp params", p.name);
            assert_eq!(rec.arp["arp_on"], b(p.arp.is_some()), "{}: arp on", p.name);
            assert_eq!(
                params.cables.snapshot(),
                preset_cables(p),
                "{}: cables",
                p.name
            );
            let saved = params.lfo_patch.patch.saved();
            let n_routes: usize = saved.lfos.iter().map(Vec::len).sum();
            assert_eq!(n_routes, p.lfo_routes.len(), "{}: LFO routes", p.name);
            for &(k, t, d) in p.lfo_routes {
                let got = params.lfo_patch.patch.depth(k, t).expect("route");
                assert!((got - d).abs() < 1e-3, "{}: depth {got} vs {d}", p.name);
            }
        }
    }

    #[test]
    fn switching_presets_clears_lfo_and_arp_state() {
        let params = Ms20Params::default();
        let arp_idx = find_factory_preset("Contour Wave Arp").unwrap();
        let rec = apply_preset_direct(&params, &FACTORY_PRESETS[arp_idx]);
        assert_eq!(rec.arp["arp_on"], 1.0);
        assert_eq!(rec.arp["arp_shape"], 7.0);
        assert!(params.lfo_patch.patch.routing().any());
        assert_ne!(params.arp_records.snapshot(), default_arp_records());
        assert!(rec.lfo_slots[0].unwrap().timed);

        let rec = apply_preset_direct(&params, &FACTORY_PRESETS[0]);
        assert_eq!(rec.arp["arp_on"], 0.0);
        assert!(!params.lfo_patch.patch.routing().any(), "routes cleared");
        assert_eq!(params.arp_records.snapshot(), default_arp_records());
        assert!(params.cables.snapshot().is_empty());
        for s in rec.lfo_slots {
            assert_eq!(s, Some(LfoSettings::default()));
        }
        // An unnamed dial returns to its default.
        assert_eq!(
            rec.normalized["esp_level"],
            params.default_normalized_by_id("esp_level")
        );
    }

    #[test]
    fn all_factory_presets_render_finite_audio_with_zero_caps() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let defaults = Ms20Params::default();
        for preset in FACTORY_PRESETS {
            let cables = PersistedCables::default();
            cables.set_cables(preset_cables(preset));
            let mut patch = PatchMatrix::new();
            for sc in cables.snapshot() {
                assert!(patch.connect_ids(&sc.from, &sc.to), "{}", preset.name);
            }

            let mut panel = Panel::default();
            // Unnamed dials take the plug-in's defaults, as `apply_preset` sets them.
            let knob = |name: &str| -> f64 {
                preset
                    .knobs
                    .iter()
                    .find(|&&(k, _)| k == name)
                    .map(|&(_, v)| (f64::from(v) / 10.0).clamp(0.0, 1.0))
                    .unwrap_or_else(|| f64::from(defaults.default_normalized_by_id(name)))
            };
            let det = |name: &str, def: i32| -> i32 {
                preset
                    .detents
                    .iter()
                    .find(|&&(k, _)| k == name)
                    .map(|&(_, v)| v)
                    .unwrap_or(def)
            };
            let sw = |name: &str| -> bool {
                preset
                    .switches
                    .iter()
                    .find(|&&(k, _)| k == name)
                    .is_some_and(|&(_, v)| v)
            };
            panel.waveform_one = match det("wave1", 1) {
                0 => WaveformOne::Triangle,
                1 => WaveformOne::Saw,
                2 => WaveformOne::Pulse,
                _ => WaveformOne::Noise,
            };
            panel.pulse_width = knob("pw");
            panel.range_one = match det("scale1", 2) {
                0 => 8,
                1 => 4,
                2 => 2,
                _ => 1,
            };
            panel.waveform_two = match det("wave2", 0) {
                0 => WaveformTwo::Saw,
                1 => WaveformTwo::Square,
                2 => WaveformTwo::Pulse,
                _ => WaveformTwo::Ring,
            };
            panel.interval = knob("pitch");
            panel.range_two = match det("scale2", 1) {
                0 => 8,
                1 => 4,
                2 => 2,
                _ => 1,
            };
            panel.master_tune = knob("tune");
            panel.portamento = knob("porta");
            panel.mixer_one = knob("lvl1");
            panel.mixer_two = knob("lvl2");
            panel.high_pass = Filter {
                cutoff: knob("hp_cut"),
                peak: knob("hp_peak"),
                modulation_depth: knob("hp_mg"),
                eg_depth: knob("hp_eg2"),
            };
            panel.low_pass = Filter {
                cutoff: knob("lp_cut"),
                peak: knob("lp_peak"),
                modulation_depth: knob("lp_mg"),
                eg_depth: knob("lp_eg2"),
            };
            panel.pitch_mg_depth = knob("fm_mg");
            panel.pitch_eg_depth = knob("fm_eg1");
            panel.mg_shape = knob("mg_wave");
            panel.mg_rate = knob("mg_freq");
            panel.eg1.delay = knob("eg1_delay");
            panel.eg1.attack = knob("eg1_attack");
            panel.eg1.release = knob("eg1_release");
            panel.eg2.hold = knob("eg2_hold");
            panel.eg2.attack = knob("eg2_attack");
            panel.eg2.decay = knob("eg2_decay");
            panel.eg2.sustain = knob("eg2_sustain");
            panel.eg2.release = knob("eg2_release");
            panel.volume = knob("volume");

            let mut v = Voice::new(&panel, &cal, 48_000.0).expect("voice");
            if sw("ftype") {
                v.enable_rev2().expect("enable rev2");
            }
            v.set_switches(sw("sync"), sw("fm"), sw("ftype"));
            v.set_patch(patch);
            v.note_on(60);
            // At least 0.5 s; slow-attack pads get up to 3 s to speak.
            let mut peak = 0.0f64;
            for i in 0..144_000 {
                let y = v.step().expect("step");
                assert!(y.is_finite(), "preset {:?} non-finite sample", preset.name);
                peak = peak.max(y.abs());
                if i >= 24_000 && peak > 0.05 {
                    break;
                }
            }
            assert!(
                peak > 0.02,
                "preset {:?} produced near-silent audio: peak={peak}",
                preset.name
            );
            assert_eq!(
                v.counters().total_caps(),
                0,
                "preset {:?} had solver caps: {:?}",
                preset.name,
                v.counters()
            );
        }
    }

    #[test]
    #[ignore]
    fn export_precomputed_v2_asset() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let bytes = ms20::hi::precomputed::export_for(&cal).expect("export v2");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/ref_2026_11_23.bin");
        std::fs::write(path, &bytes).expect("write asset");
        eprintln!("wrote {} bytes to {path}", bytes.len());
    }
}
