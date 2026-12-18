#![allow(clippy::field_reassign_with_default, clippy::too_many_arguments)]
//! IF-20's arpeggiator, on the shared `arp-contour` crate, so every product that pins the same
//! revision plays the same notes. Nothing of the pattern is decided here: what each step plays is
//! `arp_contour::View`'s, the points' rules are `arp_contour::edit_points`, and the kernel is
//! `arp_contour::Arp`. This module is IF-20's stage around that crate:
//!
//! - [`ArpParamsValues`] / [`ArpParam`]: the 14 automatable parameters, plain, and their
//!   `arp_contour::Settings`.
//! - [`PersistedArpRecords`]: the drawn contours, per-step pitch edits, rests and ties, kept in
//!   the plug-in state as `Records::to_bytes` (a `Vec<u8>` persistent field), with a generation
//!   counter the audio thread polls lock-free.
//! - [`ArpStage`]: the audio thread's side. MIDI keys and the CC 64 pedal in, the notes to play
//!   out (a pass-through while the arpeggiator is off), no allocation per block.
//! - [`ArpWatch`]: a seqlock publishing `arp_contour::Sequence` for a 60 FPS playhead.
//! - [`ArpPanelAssets`], [`ArpUiState`], [`draw_arp_panel`], [`hit_test_arp`] and the pointer
//!   handlers: the 4K Cycles panel (`arp-face-3d.png` + `arp-manifest.json`) with the live
//!   contour display and the step tiles.
//!
//! Integration (coordinator): `arp-contour` (a git dependency in
//! Cargo.toml), `pub mod arp;` in lib.rs, the 14 parameters (ids in [`ArpParam::id`], ranges in
//! [`ArpParam::range`]), `#[persist = "arp_records"] arp_records: Arc<PersistedArpRecords>`, an
//! [`ArpStage`] in the processor, and the panel drawn at the arp tab's origin.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::{Duration, Instant};

use arp_contour::{
    apply_repeats, edit_points, Arp, Constant, KeyEvent, KeySet, Played, Point, PointEdit, Pool,
    Records, Repeats, Sequence, Settings, Shape, StepKind, View, MAX_KEYS, MAX_POINTS, MAX_POOL,
    MAX_STEPS, PARAMS, PITCH_MIN_Y, P_AUTO, P_GATE, P_HOLD, P_OCTAVES, P_PITCH_INVERT,
    P_PITCH_REVERSE, P_RATE, P_RESTS, P_SHAPE, P_STEPS, P_SWING, P_VEL_INVERT, P_VEL_REVERSE,
    RATE_BEATS, VELOCITY_MIN_Y,
};
use nih_plug::params::persist::PersistentField;
use serde::Deserialize;
use tiny_skia::{
    BlendMode, Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

use crate::panel::{
    draw_chevron, draw_text_5x7, fill_rrect, slice_atlas, stroke_rrect, SpriteMeta,
};

pub const ARP_FACE_PNG: &[u8] = include_bytes!("../vst-pack/arp-face-3d.png");
pub const ARP_MANIFEST_JSON: &str = include_str!("../vst-pack/arp-manifest.json");
/// The animated cabinets' layout of the same drawer: rotary knobs with seven-segment
/// readouts, a two-lane contour glass and the one-shot step actions.
pub const ARP_CABINET_JSON: &str = include_str!("../vst-pack/arp-cabinet.json");

// =========================================================================================
// Parameters
// =========================================================================================

/// The arpeggiator's 14 automatable parameters, in `arp_contour`'s order with ON first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpParam {
    On,
    Shape,
    Rate,
    Steps,
    AutoSteps,
    Octaves,
    Gate,
    Swing,
    RestsTies,
    Hold,
    PitchInvert,
    PitchReverse,
    VelInvert,
    VelReverse,
}

/// The shapes' names as the SHAPE well shows them (`arp_contour::SHAPES` order).
pub const SHAPE_NAMES: [&str; 8] = [
    "UP", "DOWN", "UP/DOWN", "CONVERGE", "DIVERGE", "LOW+UP", "RANDOM", "DRAWN",
];
/// The rates' names (`arp_contour::RATES` order).
pub const RATE_NAMES: [&str; 9] = [
    "1/4", "1/8.", "1/8", "1/8T", "1/16.", "1/16", "1/16T", "1/32", "1/32T",
];

impl ArpParam {
    pub const ALL: [ArpParam; 14] = [
        ArpParam::On,
        ArpParam::Shape,
        ArpParam::Rate,
        ArpParam::Steps,
        ArpParam::AutoSteps,
        ArpParam::Octaves,
        ArpParam::Gate,
        ArpParam::Swing,
        ArpParam::RestsTies,
        ArpParam::Hold,
        ArpParam::PitchInvert,
        ArpParam::PitchReverse,
        ArpParam::VelInvert,
        ArpParam::VelReverse,
    ];

    /// The parameter id to register (`#[id = "..."]`).
    pub fn id(self) -> &'static str {
        match self {
            ArpParam::On => "arp_on",
            ArpParam::Shape => "arp_shape",
            ArpParam::Rate => "arp_rate",
            ArpParam::Steps => "arp_steps",
            ArpParam::AutoSteps => "arp_auto_steps",
            ArpParam::Octaves => "arp_octaves",
            ArpParam::Gate => "arp_gate",
            ArpParam::Swing => "arp_swing",
            ArpParam::RestsTies => "arp_rests_ties",
            ArpParam::Hold => "arp_hold",
            ArpParam::PitchInvert => "arp_pitch_invert",
            ArpParam::PitchReverse => "arp_pitch_reverse",
            ArpParam::VelInvert => "arp_vel_invert",
            ArpParam::VelReverse => "arp_vel_reverse",
        }
    }

    /// The host-facing name.
    pub fn name(self) -> &'static str {
        match self {
            ArpParam::On => "Arp On",
            ArpParam::Shape => "Arp Shape",
            ArpParam::Rate => "Arp Rate",
            ArpParam::Steps => "Arp Steps",
            ArpParam::AutoSteps => "Arp Auto Steps",
            ArpParam::Octaves => "Arp Octaves",
            ArpParam::Gate => "Arp Gate",
            ArpParam::Swing => "Arp Swing",
            ArpParam::RestsTies => "Arp Rests & Ties Wait",
            ArpParam::Hold => "Arp Hold",
            ArpParam::PitchInvert => "Arp Pitch Invert",
            ArpParam::PitchReverse => "Arp Pitch Reverse",
            ArpParam::VelInvert => "Arp Velocity Invert",
            ArpParam::VelReverse => "Arp Velocity Reverse",
        }
    }

    /// Plain `(min, max, default)`. Choices and counts are whole numbers (an `IntParam` or a
    /// `BoolParam` each); GATE and SWING are percent (`FloatParam`). The defaults are the
    /// contour kernel's own, with the arpeggiator off.
    pub fn range(self) -> (f32, f32, f32) {
        match self {
            ArpParam::Shape => (0.0, 7.0, 0.0),
            ArpParam::Rate => (0.0, 8.0, 5.0),
            ArpParam::Steps => (1.0, MAX_STEPS as f32, 8.0),
            ArpParam::AutoSteps => (0.0, 1.0, 1.0),
            ArpParam::Octaves => (1.0, 4.0, 2.0),
            ArpParam::Gate => (10.0, 150.0, 65.0),
            ArpParam::Swing => (0.0, 60.0, 0.0),
            _ => (0.0, 1.0, 0.0),
        }
    }

    pub fn is_toggle(self) -> bool {
        !matches!(
            self,
            ArpParam::Shape
                | ArpParam::Rate
                | ArpParam::Steps
                | ArpParam::Octaves
                | ArpParam::Gate
                | ArpParam::Swing
        )
    }

    /// Plain value to the host's normalised 0..1 (linear over [`ArpParam::range`]).
    pub fn normalize(self, plain: f32) -> f32 {
        let (lo, hi, _) = self.range();
        ((plain - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    pub fn from_normalized(self, norm: f32) -> f32 {
        let (lo, hi, _) = self.range();
        let v = lo + norm.clamp(0.0, 1.0) * (hi - lo);
        if matches!(self, ArpParam::Gate | ArpParam::Swing) {
            v
        } else {
            v.round()
        }
    }
}

/// The 14 parameters' plain values, copied out of the host's parameters once per block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpParamsValues {
    pub on: bool,
    /// `arp_contour::SHAPES` index, 0..=7 (7 = drawn).
    pub shape: usize,
    /// `arp_contour::RATES` index, 0..=8 (5 = 1/16).
    pub rate: usize,
    /// 1..=64 (the loop's length while AUTO is off or the shape is drawn).
    pub steps: usize,
    pub auto_steps: bool,
    /// 1..=4.
    pub octaves: usize,
    /// Percent of a step, 10..=150.
    pub gate: f32,
    /// Percent of a step the odd steps are late, 0..=60.
    pub swing: f32,
    /// Rests and ties WAIT (true) or SKIP (false).
    pub rests_ties: bool,
    pub hold: bool,
    pub pitch_invert: bool,
    pub pitch_reverse: bool,
    pub vel_invert: bool,
    pub vel_reverse: bool,
}

/// Default records for IF-20: clean straight bottom-left to top-right diagonal (`rise`),
/// so holding any chord (e.g. C-D-E-F-G) immediately ascends through those exact notes.
pub fn default_arp_records() -> Records {
    Records {
        pitch_preset: "rise".into(),
        pitch_edited: false,
        pitch_points: arp_contour::preset_points("rise").unwrap_or_default(),
        velocity_points: Vec::new(),
        pitch_edits: [None; MAX_STEPS],
        step_states: [StepKind::Note; MAX_STEPS],
    }
}

impl Default for ArpParamsValues {
    fn default() -> Self {
        let s = Settings::default();
        Self {
            on: false,
            shape: Shape::Drawn as usize,
            rate: s.rate,
            steps: s.steps,
            auto_steps: false,
            octaves: 1,
            gate: s.gate as f32,
            swing: s.swing as f32,
            rests_ties: s.wait,
            hold: s.hold,
            pitch_invert: s.pitch_invert,
            pitch_reverse: s.pitch_reverse,
            vel_invert: s.velocity_invert,
            vel_reverse: s.velocity_reverse,
        }
    }
}

impl ArpParamsValues {
    /// Reads every value through `get` (plain values, as [`ArpParamsValues::get`] has them).
    pub fn from_plain(get: impl Fn(ArpParam) -> f32) -> Self {
        let mut v = Self::default();
        for p in ArpParam::ALL {
            v.set(p, get(p));
        }
        v
    }

    /// `arp_contour::Settings`, read as the contour kernel reads its own (`Settings::from_params`
    /// brings every value into range).
    pub fn to_contour_settings(&self) -> Settings {
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let mut p = [0.0f32; PARAMS];
        p[P_SHAPE] = self.shape as f32;
        p[P_RATE] = self.rate as f32;
        p[P_STEPS] = self.steps as f32;
        p[P_AUTO] = flag(self.auto_steps);
        p[P_OCTAVES] = self.octaves as f32;
        p[P_GATE] = self.gate;
        p[P_SWING] = self.swing;
        p[P_RESTS] = flag(self.rests_ties);
        p[P_HOLD] = flag(self.hold);
        p[P_PITCH_INVERT] = flag(self.pitch_invert);
        p[P_PITCH_REVERSE] = flag(self.pitch_reverse);
        p[P_VEL_INVERT] = flag(self.vel_invert);
        p[P_VEL_REVERSE] = flag(self.vel_reverse);
        Settings::from_params(&p)
    }

    pub fn get(&self, p: ArpParam) -> f32 {
        let f = |b: bool| if b { 1.0 } else { 0.0 };
        match p {
            ArpParam::On => f(self.on),
            ArpParam::Shape => self.shape as f32,
            ArpParam::Rate => self.rate as f32,
            ArpParam::Steps => self.steps as f32,
            ArpParam::AutoSteps => f(self.auto_steps),
            ArpParam::Octaves => self.octaves as f32,
            ArpParam::Gate => self.gate,
            ArpParam::Swing => self.swing,
            ArpParam::RestsTies => f(self.rests_ties),
            ArpParam::Hold => f(self.hold),
            ArpParam::PitchInvert => f(self.pitch_invert),
            ArpParam::PitchReverse => f(self.pitch_reverse),
            ArpParam::VelInvert => f(self.vel_invert),
            ArpParam::VelReverse => f(self.vel_reverse),
        }
    }

    /// Sets a plain value, brought into range (whole numbers rounded, toggles at 0.5).
    pub fn set(&mut self, p: ArpParam, value: f32) {
        let (lo, hi, def) = p.range();
        let v = if value.is_finite() {
            value.clamp(lo, hi)
        } else {
            def
        };
        let n = v.round() as usize;
        let b = v >= 0.5;
        match p {
            ArpParam::On => self.on = b,
            ArpParam::Shape => self.shape = n,
            ArpParam::Rate => self.rate = n,
            ArpParam::Steps => self.steps = n,
            ArpParam::AutoSteps => self.auto_steps = b,
            ArpParam::Octaves => self.octaves = n,
            ArpParam::Gate => self.gate = v,
            ArpParam::Swing => self.swing = v,
            ArpParam::RestsTies => self.rests_ties = b,
            ArpParam::Hold => self.hold = b,
            ArpParam::PitchInvert => self.pitch_invert = b,
            ArpParam::PitchReverse => self.pitch_reverse = b,
            ArpParam::VelInvert => self.vel_invert = b,
            ArpParam::VelReverse => self.vel_reverse = b,
        }
    }

    /// The plain value one click (`delta` clicks) away: SHAPE and RATE wrap, STEPS and
    /// OCTAVES stop at their ends, GATE and SWING move by 1 %, a toggle flips.
    pub fn stepped(&self, p: ArpParam, delta: i32) -> f32 {
        let (lo, hi, _) = p.range();
        let v = self.get(p);
        match p {
            ArpParam::Shape | ArpParam::Rate => {
                let n = (hi - lo) as i32 + 1;
                (v as i32 - lo as i32 + delta).rem_euclid(n) as f32 + lo
            }
            ArpParam::Steps | ArpParam::Octaves | ArpParam::Gate | ArpParam::Swing => {
                (v + delta as f32).clamp(lo, hi)
            }
            _ => {
                if v >= 0.5 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }

    /// Applies a parameter action locally (an editor's optimistic copy, a test). Returns
    /// whether a value changed; record and view actions change nothing here.
    pub fn apply(&mut self, action: &ArpAction) -> bool {
        let before = *self;
        match action {
            ArpAction::ToggleParam(p) => {
                let v = self.stepped(*p, 1);
                self.set(*p, v)
            }
            ArpAction::SetParam { param, value }
            | ArpAction::DragParam { param, value }
            | ArpAction::SetParamAndRecords { param, value, .. } => self.set(*param, *value),
            ArpAction::StepParam { param, delta } => {
                let v = self.stepped(*param, *delta);
                self.set(*param, v)
            }
            _ => {}
        }
        *self != before
    }
}

// =========================================================================================
// Records, persisted
// =========================================================================================

/// The arpeggiator's records in the plug-in state (`#[persist = "arp_records"]`), stored as
/// `Records::to_bytes`. The editor sets them; the audio thread sees the generation move and
/// copies them out with `try_lock` into storage made beforehand ([`ArpStage::sync_records`]).
#[derive(Debug)]
pub struct PersistedArpRecords {
    records: Mutex<Records>,
    gen: AtomicU64,
}

impl Default for PersistedArpRecords {
    fn default() -> Self {
        Self {
            records: Mutex::new(default_arp_records()),
            gen: AtomicU64::new(1),
        }
    }
}

impl PersistedArpRecords {
    pub fn generation(&self) -> u64 {
        self.gen.load(Ordering::Acquire)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Records> {
        self.records.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Replaces the records (off the audio thread); the generation moves if they changed.
    pub fn set_records(&self, next: Records) {
        let mut g = self.lock();
        if *g != next {
            *g = next;
            self.gen.fetch_add(1, Ordering::Release);
        }
    }

    pub fn snapshot(&self) -> Records {
        self.lock().clone()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.lock().to_bytes()
    }

    /// Reads `Records::to_bytes`; empty bytes are the default records. On an error nothing
    /// changes.
    pub fn load_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let r = if bytes.is_empty() {
            default_arp_records()
        } else {
            Records::from_bytes(bytes)?
        };
        self.set_records(r);
        Ok(())
    }

    /// The audio thread's read: never waits, never allocates. False when the editor holds
    /// the lock or `dst` lacks the room (then try again next block).
    pub fn try_copy_into(&self, dst: &mut Records) -> bool {
        match self.records.try_lock() {
            Ok(g) => copy_records(dst, &g),
            Err(TryLockError::Poisoned(p)) => copy_records(dst, &p.into_inner()),
            Err(TryLockError::WouldBlock) => false,
        }
    }
}

impl<'a> PersistentField<'a, Vec<u8>> for PersistedArpRecords {
    fn set(&self, new_value: Vec<u8>) {
        if self.load_bytes(&new_value).is_err() {
            self.set_records(default_arp_records());
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Vec<u8>) -> R,
    {
        f(&self.to_bytes())
    }
}

/// Records with room for the most points either layer can have, so copying into them never
/// allocates. Allocates: not for the audio thread.
pub fn preallocated_records() -> Box<Records> {
    let mut r = Box::new(Records {
        pitch_preset: String::with_capacity(64),
        pitch_edited: false,
        pitch_points: Vec::with_capacity(MAX_POINTS),
        velocity_points: Vec::with_capacity(MAX_POINTS),
        pitch_edits: [None; MAX_STEPS],
        step_states: [StepKind::Note; MAX_STEPS],
    });
    copy_records(&mut r, &default_arp_records());
    r
}

/// Copies `src` into `dst` without allocating. False (and `dst` unchanged) when a layer has
/// more points than `dst` has room for. A preset name too long for `dst` is left empty: the
/// kernel plays from the points, never the name.
pub fn copy_records(dst: &mut Records, src: &Records) -> bool {
    if src.pitch_points.len() > dst.pitch_points.capacity()
        || src.velocity_points.len() > dst.velocity_points.capacity()
    {
        return false;
    }
    dst.pitch_preset.clear();
    if src.pitch_preset.len() <= dst.pitch_preset.capacity() {
        dst.pitch_preset.push_str(&src.pitch_preset);
    }
    dst.pitch_edited = src.pitch_edited;
    dst.pitch_points.clear();
    dst.pitch_points.extend_from_slice(&src.pitch_points);
    dst.velocity_points.clear();
    dst.velocity_points.extend_from_slice(&src.velocity_points);
    dst.pitch_edits = src.pitch_edits;
    dst.step_states = src.step_states;
    true
}

// =========================================================================================
// Watch (a seqlock for the editor's playhead)
// =========================================================================================

/// What the arpeggiator is doing, readable from the editor without waiting: the audio thread
/// writes it after every block; the editor reads it when it draws.
#[derive(Debug, Default)]
pub struct ArpWatch {
    /// Odd while it is being written.
    version: AtomicU64,
    keys: [AtomicU64; 2],
    down: [AtomicU64; 2],
    /// Running (bit 63), on a step (bit 62), the step (the 30 bits below) and the loop's
    /// length (the low 32).
    state: AtomicU64,
}

const RUNNING: u64 = 1 << 63;
const ON_A_STEP: u64 = 1 << 62;

impl ArpWatch {
    /// The audio thread's: it never waits.
    pub fn publish(&self, s: &Sequence) {
        let state = u64::from(s.total)
            | s.step
                .map_or(0, |step| ON_A_STEP | (u64::from(step) & 0x3fff_ffff) << 32)
            | if s.running { RUNNING } else { 0 };
        self.version.fetch_add(1, Ordering::SeqCst);
        for i in 0..2 {
            self.keys[i].store(s.keys.0[i], Ordering::SeqCst);
            self.down[i].store(s.down.0[i], Ordering::SeqCst);
        }
        self.state.store(state, Ordering::SeqCst);
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    /// The sequence as of the end of the last block, read whole.
    pub fn read(&self) -> Sequence {
        loop {
            let before = self.version.load(Ordering::SeqCst);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            let keys = [0, 1].map(|i| self.keys[i].load(Ordering::SeqCst));
            let down = [0, 1].map(|i| self.down[i].load(Ordering::SeqCst));
            let state = self.state.load(Ordering::SeqCst);
            if self.version.load(Ordering::SeqCst) == before {
                return Sequence {
                    keys: KeySet(keys),
                    down: KeySet(down),
                    running: state & RUNNING != 0,
                    step: (state & ON_A_STEP != 0).then_some((state >> 32) as u32 & 0x3fff_ffff),
                    total: state as u32,
                };
            }
        }
    }
}

mod assets;
mod cabinet;
mod paint;
mod pointer;
mod stage;
#[cfg(test)]
mod tests;
mod view;

pub use assets::*;
pub use paint::*;
pub use pointer::*;
pub use stage::*;
pub use view::*;
