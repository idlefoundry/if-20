#![allow(clippy::field_reassign_with_default, clippy::too_many_arguments)]
//! IF-20's arpeggiator: Ohr's, from the crate Ohr and Olifant both pin (`arp-contour`), so the
//! three play the same notes. Nothing of the pattern is decided here: what each step plays is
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
//! - [`ArpWatch`]: Olifant's seqlock, publishing `arp_contour::Sequence` for a 60 FPS playhead.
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
    edit_points, Arp, Constant, KeyEvent, KeySet, Played, Point, PointEdit, Pool, Records,
    Sequence, Settings, Shape, StepKind, View, MAX_KEYS, MAX_POINTS, MAX_POOL, MAX_STEPS, PARAMS,
    PITCH_MIN_Y, P_AUTO, P_GATE, P_HOLD, P_OCTAVES, P_PITCH_INVERT, P_PITCH_REVERSE, P_RATE,
    P_RESTS, P_SHAPE, P_STEPS, P_SWING, P_VEL_INVERT, P_VEL_REVERSE, RATE_BEATS, VELOCITY_MIN_Y,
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
    /// `BoolParam` each); GATE and SWING are percent (`FloatParam`). The defaults are Ohr's
    /// device with the arpeggiator off.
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

    /// `arp_contour::Settings`, read as Ohr's kernel reads its own (`Settings::from_params`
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
// Watch (Olifant's seqlock)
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

// =========================================================================================
// Audio stage
// =========================================================================================

/// One incoming MIDI event of the block, at its sample offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpInputEvent {
    pub offset: u32,
    pub kind: ArpInputKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArpInputKind {
    /// Velocity 0..1 (0 is a note off).
    NoteOn {
        note: u8,
        velocity: f32,
        channel: u8,
    },
    NoteOff {
        note: u8,
        channel: u8,
    },
    /// CC 64: down (value >= 64) or up.
    Sustain(bool),
    /// CC 123 / a panic: everything ends now, the pedal and Hold's latch included.
    AllNotesOff,
}

/// A note for the voices: `(sample_offset, is_note_on, midi_note, velocity)` and its channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpNoteEvent {
    pub offset: u32,
    pub on: bool,
    pub note: u8,
    /// 0..1: the key's velocity scaled by the velocity contour (0 for an end).
    pub velocity: f32,
    pub channel: u8,
}

/// The host's transport for the block. The kernel runs its own clock from the first key at
/// the tempo (as Ohr and Olifant do), so only `bpm` is read; `playing` and `beat_pos` are
/// carried for hosts that want to gate on them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpTransport {
    pub bpm: Option<f64>,
    pub playing: bool,
    pub beat_pos: Option<f64>,
}

impl Default for ArpTransport {
    fn default() -> Self {
        Self {
            bpm: Some(120.0),
            playing: false,
            beat_pos: None,
        }
    }
}

impl ArpTransport {
    pub fn tempo(&self) -> f64 {
        self.bpm
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(120.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct PhysKey {
    used: bool,
    note: u8,
    channel: u8,
    velocity: f32,
    down: bool,
    /// Let go with the pedal down: still held for the arpeggiator (and the voices).
    pedalled: bool,
}

const NO_KEY: PhysKey = PhysKey {
    used: false,
    note: 0,
    channel: 0,
    velocity: 0.0,
    down: false,
    pedalled: false,
};

/// Key events that may wait for one stretch of the kernel (it is run early when they fill).
const QUEUE: usize = 256;
/// Room an `out` keeps for note ends: a start is dropped rather than eat into it.
const OFF_RESERVE: usize = 128;
/// Convenience events queued by [`ArpStage::note_on`] and friends for the next block.
const EXTRA: usize = 128;

const NO_EVENT: KeyEvent = KeyEvent {
    frame: 0,
    on: false,
    key: 0,
    velocity: 0.0,
    channel: 0,
    id: 0,
};

fn key_id(note: u8, channel: u8) -> u128 {
    (1u128 << 16) | (u128::from(channel & 15) << 8) | u128::from(note & 127)
}

/// The arpeggiator on the audio thread. All storage is made in [`ArpStage::new`]; nothing it
/// does per block allocates (so long as `out` has room, see [`ArpStage::process_block`]).
pub struct ArpStage {
    kernel: Arp,
    spare: Option<Box<Records>>,
    records_gen: u64,
    queue: [KeyEvent; QUEUE],
    queued: usize,
    extra: [ArpInputEvent; EXTRA],
    extra_len: usize,
    keys: [PhysKey; MAX_KEYS],
    pedal: bool,
    /// Frames processed (the kernel's frame count).
    frame: i64,
    /// Whether the kernel is driving the notes (ON), else a pass-through.
    active: bool,
    sounding: [[u8; 128]; 16],
    sample_rate: f32,
    watch: Arc<ArpWatch>,
    dropped: u64,
}

impl ArpStage {
    /// Allocates: not for the audio thread.
    pub fn new(sample_rate: f32) -> Self {
        let mut kernel = Arp::new(sample_rate);
        drop(kernel.swap_records(preallocated_records()));
        Self {
            kernel,
            spare: Some(preallocated_records()),
            records_gen: 0,
            queue: [NO_EVENT; QUEUE],
            queued: 0,
            extra: [ArpInputEvent {
                offset: 0,
                kind: ArpInputKind::AllNotesOff,
            }; EXTRA],
            extra_len: 0,
            keys: [NO_KEY; MAX_KEYS],
            pedal: false,
            frame: 0,
            active: false,
            sounding: [[0; 128]; 16],
            sample_rate,
            watch: Arc::new(ArpWatch::default()),
            dropped: 0,
        }
    }

    pub fn watch(&self) -> Arc<ArpWatch> {
        Arc::clone(&self.watch)
    }

    /// The records the kernel plays from.
    pub fn records(&self) -> &Records {
        self.kernel.records()
    }

    /// Live held MIDI keys (even while ARP is OFF so the contour display shows your real notes).
    fn held_sequence(&self) -> Sequence {
        let mut keys = KeySet::default();
        let mut down = KeySet::default();
        for k in &self.keys {
            if k.used && (k.down || k.pedalled) {
                let n = usize::from(k.note);
                if n < 64 {
                    keys.0[0] |= 1u64 << n;
                    if k.down {
                        down.0[0] |= 1u64 << n;
                    }
                } else if n < 128 {
                    keys.0[1] |= 1u64 << (n - 64);
                    if k.down {
                        down.0[1] |= 1u64 << (n - 64);
                    }
                }
            }
        }
        Sequence {
            running: false,
            step: None,
            total: 0,
            keys,
            down,
        }
    }

    /// What the sequence is doing as of the last block.
    pub fn sequence(&self) -> Sequence {
        if self.active {
            self.kernel.sequence()
        } else {
            self.held_sequence()
        }
    }

    /// Notes and keys dropped for lack of room (here and in the kernel).
    pub fn dropped(&self) -> u64 {
        self.dropped.saturating_add(self.kernel.rejected())
    }

    /// Whether any note this stage started is still sounding.
    pub fn any_sounding(&self) -> bool {
        self.sounding.iter().any(|c| c.iter().any(|n| *n > 0))
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if sample_rate != self.sample_rate && sample_rate > 0.0 {
            self.sample_rate = sample_rate;
            self.kernel.set_sample_rate(sample_rate);
        }
    }

    /// Picks up edited records when the persisted generation has moved. Lock-free (try_lock)
    /// and allocation-free; true when the kernel now plays from new records.
    pub fn sync_records(&mut self, persisted: &PersistedArpRecords) -> bool {
        let gen = persisted.generation();
        if gen == self.records_gen {
            return false;
        }
        let ok = match self.spare.as_mut() {
            Some(spare) => persisted.try_copy_into(spare),
            None => false,
        };
        if ok {
            self.swap_spare();
            self.records_gen = gen;
        }
        ok
    }

    /// Plays from `records` from the next frame on (copied, without allocating while they
    /// fit). The chord held and the notes sounding stay.
    pub fn set_records(&mut self, records: &Records) -> bool {
        let ok = match self.spare.as_mut() {
            Some(spare) => copy_records(spare, records),
            None => false,
        };
        if ok {
            self.swap_spare();
        }
        ok
    }

    fn swap_spare(&mut self) {
        if let Some(next) = self.spare.take() {
            let old = self.kernel.swap_records(next);
            self.spare = Some(old);
        }
    }

    /// Queues a key going down for the next block (`offset` within it).
    pub fn note_on(&mut self, offset: u32, note: u8, velocity: f32, channel: u8) {
        self.push_extra(
            offset,
            ArpInputKind::NoteOn {
                note,
                velocity,
                channel,
            },
        );
    }

    pub fn note_off(&mut self, offset: u32, note: u8, channel: u8) {
        self.push_extra(offset, ArpInputKind::NoteOff { note, channel });
    }

    /// CC 64.
    pub fn sustain_pedal(&mut self, offset: u32, down: bool) {
        self.push_extra(offset, ArpInputKind::Sustain(down));
    }

    pub fn all_notes_off(&mut self, offset: u32) {
        self.push_extra(offset, ArpInputKind::AllNotesOff);
    }

    fn push_extra(&mut self, offset: u32, kind: ArpInputKind) {
        if self.extra_len < EXTRA {
            self.extra[self.extra_len] = ArpInputEvent { offset, kind };
            self.extra_len += 1;
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    /// Forgets every key and note without ending them (the caller silences the voices),
    /// e.g. on the plug-in's reset. The kernel's clock goes on.
    pub fn reset(&mut self) {
        self.kernel.reset();
        self.queued = 0;
        self.extra_len = 0;
        self.keys = [NO_KEY; MAX_KEYS];
        self.pedal = false;
        self.sounding = [[0; 128]; 16];
        self.watch.publish(&Sequence::default());
    }

    /// One block of `frames` samples. `input` is the block's MIDI in offset order (merged
    /// with anything queued by [`ArpStage::note_on`] and friends); the notes the voices play
    /// are pushed to `out` in offset order: the arpeggiator's while ON, the keys themselves
    /// (with the CC 64 pedal applied) while it is off. Turning ON off ends every note the
    /// arpeggiator was sounding at offset 0 (the keys still held then sound as played), and
    /// turning it on ends the pass-through notes and hands the held keys to the kernel.
    ///
    /// No allocation: give `out` room beforehand (`Vec::with_capacity(1024)`, cleared each
    /// block). Starts are dropped rather than eat the last 128 places, kept for ends.
    pub fn process_block(
        &mut self,
        sample_rate: f32,
        transport: ArpTransport,
        frames: usize,
        params: &ArpParamsValues,
        input: &[ArpInputEvent],
        out: &mut Vec<ArpNoteEvent>,
    ) {
        self.set_sample_rate(sample_rate);
        let settings = params.to_contour_settings();
        let tempo = transport.tempo();
        let frames_u = frames.min(u32::MAX as usize) as u32;

        // ON changes at the block's start.
        if self.active && !params.on {
            self.kernel.reset();
            self.queued = 0;
            self.release_sounding(0, out);
            for k in 0..MAX_KEYS {
                let key = self.keys[k];
                if key.used && (key.down || key.pedalled) {
                    self.emit(out, 0, true, key.note, key.velocity, key.channel);
                }
            }
            self.active = false;
        } else if !self.active && params.on {
            self.release_sounding(0, out);
            self.active = true;
            for k in 0..MAX_KEYS {
                let key = self.keys[k];
                if key.used && (key.down || key.pedalled) {
                    self.queue_key(0, true, key.note, key.velocity, key.channel);
                }
            }
        }

        let mut seg = 0u32;
        let mut last = 0u32;
        let (mut i, mut j) = (0usize, 0usize);
        let extra_len = self.extra_len;
        loop {
            // Merge the queued convenience events (first at a tie) with the block's input.
            let ev = match (self.extra[..extra_len].get(j), input.get(i)) {
                (Some(a), Some(b)) if a.offset <= b.offset => {
                    j += 1;
                    *a
                }
                (Some(a), None) => {
                    j += 1;
                    *a
                }
                (_, Some(b)) => {
                    i += 1;
                    *b
                }
                (None, None) => break,
            };
            let offset = ev.offset.min(frames_u.saturating_sub(1)).max(last);
            last = offset;
            if self.active && self.queued + MAX_KEYS + 2 > QUEUE {
                self.run_kernel(seg, offset, tempo, &settings, out);
                seg = offset;
            }
            if let ArpInputKind::AllNotesOff = ev.kind {
                if self.active {
                    self.run_kernel(seg, offset, tempo, &settings, out);
                    seg = offset;
                    self.kernel.reset();
                    self.queued = 0;
                }
                self.release_sounding(offset, out);
                self.keys = [NO_KEY; MAX_KEYS];
                self.pedal = false;
                continue;
            }
            self.handle(offset, ev.kind, out);
        }
        self.extra_len = 0;
        if self.active {
            self.run_kernel(seg, frames_u, tempo, &settings, out);
            self.watch.publish(&self.kernel.sequence());
        } else {
            self.watch.publish(&self.held_sequence());
        }
        self.frame += i64::from(frames_u);
    }

    fn run_kernel(
        &mut self,
        from: u32,
        to: u32,
        tempo: f64,
        settings: &Settings,
        out: &mut Vec<ArpNoteEvent>,
    ) {
        if to <= from {
            return;
        }
        let Self {
            kernel,
            queue,
            queued,
            sounding,
            frame,
            dropped,
            ..
        } = self;
        let base = *frame;
        kernel.process(
            base + i64::from(from),
            base + i64::from(to),
            &Constant(tempo),
            &queue[..*queued],
            settings,
            &mut |p: Played| {
                emit_note(
                    out,
                    sounding,
                    dropped,
                    (p.frame - base).max(0) as u32,
                    p.on,
                    p.key,
                    p.velocity,
                    p.channel,
                );
            },
        );
        *queued = 0;
    }

    fn emit(
        &mut self,
        out: &mut Vec<ArpNoteEvent>,
        offset: u32,
        on: bool,
        note: u8,
        velocity: f32,
        channel: u8,
    ) {
        emit_note(
            out,
            &mut self.sounding,
            &mut self.dropped,
            offset,
            on,
            note,
            velocity,
            channel,
        );
    }

    /// Ends every note this stage started.
    fn release_sounding(&mut self, offset: u32, out: &mut Vec<ArpNoteEvent>) {
        for ch in 0..16u8 {
            for n in 0..128u8 {
                while self.sounding[usize::from(ch)][usize::from(n)] > 0 {
                    self.emit(out, offset, false, n, 0.0, ch);
                }
            }
        }
    }

    fn queue_key(&mut self, offset: u32, on: bool, note: u8, velocity: f32, channel: u8) {
        if self.queued < QUEUE {
            self.queue[self.queued] = KeyEvent {
                frame: self.frame + i64::from(offset),
                on,
                key: note & 127,
                velocity: velocity.clamp(0.0, 1.0),
                channel: channel & 15,
                id: key_id(note, channel),
            };
            self.queued += 1;
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    fn find_key(&self, note: u8, channel: u8) -> Option<usize> {
        self.keys
            .iter()
            .position(|k| k.used && k.note == note && k.channel == channel)
    }

    fn handle(&mut self, offset: u32, kind: ArpInputKind, out: &mut Vec<ArpNoteEvent>) {
        match kind {
            ArpInputKind::NoteOn {
                note,
                velocity,
                channel,
            } if velocity > 0.0 => {
                let (note, channel) = (note & 127, channel & 15);
                let velocity = velocity.clamp(0.0, 1.0);
                let slot = self
                    .find_key(note, channel)
                    .or_else(|| self.keys.iter().position(|k| !k.used));
                let Some(slot) = slot else {
                    self.dropped = self.dropped.saturating_add(1);
                    return;
                };
                self.keys[slot] = PhysKey {
                    used: true,
                    note,
                    channel,
                    velocity,
                    down: true,
                    pedalled: false,
                };
                if self.active {
                    self.queue_key(offset, true, note, velocity, channel);
                } else {
                    // A key struck again while it sounds (held by the pedal): end it first.
                    while self.sounding[usize::from(channel)][usize::from(note)] > 0 {
                        self.emit(out, offset, false, note, 0.0, channel);
                    }
                    self.emit(out, offset, true, note, velocity, channel);
                }
            }
            ArpInputKind::NoteOn { note, channel, .. }
            | ArpInputKind::NoteOff { note, channel } => {
                let (note, channel) = (note & 127, channel & 15);
                let Some(slot) = self.find_key(note, channel) else {
                    return;
                };
                if self.pedal {
                    self.keys[slot].down = false;
                    self.keys[slot].pedalled = true;
                    return;
                }
                self.keys[slot] = NO_KEY;
                self.key_up(offset, note, channel, out);
            }
            ArpInputKind::Sustain(down) => {
                self.pedal = down;
                if !down {
                    for k in 0..MAX_KEYS {
                        let key = self.keys[k];
                        if key.used && key.pedalled {
                            self.keys[k] = NO_KEY;
                            self.key_up(offset, key.note, key.channel, out);
                        }
                    }
                }
            }
            ArpInputKind::AllNotesOff => {}
        }
    }

    fn key_up(&mut self, offset: u32, note: u8, channel: u8, out: &mut Vec<ArpNoteEvent>) {
        if self.active {
            self.queue_key(offset, false, note, 0.0, channel);
        } else {
            while self.sounding[usize::from(channel)][usize::from(note)] > 0 {
                self.emit(out, offset, false, note, 0.0, channel);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_note(
    out: &mut Vec<ArpNoteEvent>,
    sounding: &mut [[u8; 128]; 16],
    dropped: &mut u64,
    offset: u32,
    on: bool,
    note: u8,
    velocity: f32,
    channel: u8,
) {
    let (ch, n) = (usize::from(channel & 15), usize::from(note & 127));
    if on {
        let room = out.capacity() - out.len();
        if room <= OFF_RESERVE.min(out.capacity() / 2) || sounding[ch][n] == u8::MAX {
            *dropped = dropped.saturating_add(1);
            return;
        }
        sounding[ch][n] += 1;
    } else {
        if sounding[ch][n] == 0 {
            return;
        }
        sounding[ch][n] -= 1;
    }
    out.push(ArpNoteEvent {
        offset,
        on,
        note: note & 127,
        velocity: if on { velocity } else { 0.0 },
        channel: channel & 15,
    });
}

// =========================================================================================
// The pattern as the editor shows it (Olifant's `Show`, on arp_contour::View)
// =========================================================================================

/// What the graph shows and edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpLayer {
    Pitch,
    Velocity,
}

/// A place in the graph: across the loop and up the chord's range, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

/// The chord the display previews with while no key is held: C3 E3 G3 (C4 = 60).
pub const PREVIEW_CHORD: [u8; 3] = [48, 52, 55];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// `C4` = MIDI 60.
pub fn note_name(n: u8) -> String {
    format!(
        "{}{}",
        NOTE_NAMES[usize::from(n % 12)],
        i32::from(n / 12) - 1
    )
}

/// What the editor needs to draw and edit: the parameters, the records and the sequence.
#[derive(Clone, Copy, Debug)]
pub struct ArpModel<'a> {
    pub params: &'a ArpParamsValues,
    pub records: &'a Records,
    pub sequence: Sequence,
}

/// The pattern for the chord held (or the preview chord), as `arp_contour::View` computes it.
pub struct ArpView<'a> {
    pub settings: Settings,
    pub records: &'a Records,
    pub pool: Pool,
    /// No key held: the pool is [`PREVIEW_CHORD`].
    pub preview: bool,
}

impl<'a> ArpView<'a> {
    pub fn new(params: &ArpParamsValues, records: &'a Records, keys: KeySet) -> Self {
        let settings = params.to_contour_settings();
        let mut buf = [0u8; MAX_POOL];
        let mut n = 0;
        for k in keys.iter().take(MAX_KEYS) {
            buf[n] = k;
            n += 1;
        }
        let preview = n == 0;
        if preview {
            buf[..PREVIEW_CHORD.len()].copy_from_slice(&PREVIEW_CHORD);
            n = PREVIEW_CHORD.len();
        }
        let mut pool = Pool::default();
        pool.build(&buf[..n], settings.octaves);
        Self {
            settings,
            records,
            pool,
            preview,
        }
    }

    pub fn of(model: &ArpModel<'a>) -> Self {
        Self::new(model.params, model.records, model.sequence.keys)
    }

    pub fn view(&self) -> View<'_> {
        View::new(&self.settings, self.records, &self.pool)
    }

    pub fn tones(&self) -> usize {
        self.pool.len
    }

    pub fn drawn(&self) -> bool {
        self.settings.shape == Shape::Drawn
    }

    pub fn total(&self) -> usize {
        self.view().total()
    }

    /// Where step `i` starts in the loop, 0 to 1 (swing delays the odd steps).
    pub fn phase(&self, i: usize) -> f64 {
        let total = self.total();
        let swing = if i % total % 2 == 1 {
            self.settings.swing / 100.0
        } else {
            0.0
        };
        (i as f64 + swing) / total as f64
    }

    /// Where step `i`'s cell ends (the next step's start, or the loop's end).
    pub fn cell_end(&self, i: usize) -> f64 {
        if i + 1 < self.total() {
            self.phase(i + 1)
        } else {
            1.0
        }
    }

    /// Where step `i`'s note ends, 0 to 1: a run of ties' end, else its gate.
    pub fn end(&self, i: usize) -> f64 {
        let v = self.view();
        let total = self.total();
        let mut next = i + 1;
        while next - i < total && v.kind(next as i64) == StepKind::Tie {
            next += 1;
        }
        let after = if next < total {
            self.phase(next)
        } else {
            1.0 + (next - total) as f64 / total as f64
        };
        let span = after - self.phase(i);
        let tied = next > i + 1;
        let mut length = if tied {
            span
        } else {
            self.settings.gate / 100.0 / total as f64
        };
        if tied || v.kind(next as i64) == StepKind::Rest {
            length = length.min(span);
        }
        (self.phase(i) + length).min(1.0)
    }

    /// A rank's height: 0 at the chord's lowest tone, 1 at its highest.
    pub fn level(&self, rank: i32) -> f64 {
        if self.pool.len < 2 {
            0.5
        } else {
            f64::from(rank) / (self.pool.len - 1) as f64
        }
    }

    /// The step whose start is nearest `x`.
    pub fn step_at(&self, x: f64) -> usize {
        let total = self.total();
        let centre = ((x * total as f64).round().max(0.0) as usize).min(total - 1);
        let mut best = centre;
        for i in centre.saturating_sub(1)..=(centre + 1).min(total - 1) {
            if (self.phase(i) - x).abs() < (self.phase(best) - x).abs() {
                best = i;
            }
        }
        best
    }

    /// The step whose cell `x` is in.
    pub fn cell_at(&self, x: f64) -> usize {
        let total = self.total();
        (0..total).rev().find(|i| self.phase(*i) <= x).unwrap_or(0)
    }

    /// The MIDI note a step sounds (a tie: the note it holds), if any.
    pub fn sounding(&self, i: usize) -> Option<u8> {
        let rank = self.view().effective_rank(i as i64);
        (rank >= 0).then(|| self.pool.pitch[rank as usize])
    }

    /// A place in the graph as the layer's records keep it (Invert and Reverse are shown,
    /// not stored).
    pub fn source(&self, layer: ArpLayer, at: At) -> At {
        let s = &self.settings;
        match layer {
            ArpLayer::Pitch => At {
                x: if s.pitch_reverse { 1.0 - at.x } else { at.x },
                y: if s.pitch_invert { 1.0 - at.y } else { at.y },
            },
            ArpLayer::Velocity => {
                let y = at.y.clamp(VELOCITY_MIN_Y, 1.0);
                At {
                    x: if s.velocity_reverse { 1.0 - at.x } else { at.x },
                    y: if s.velocity_invert { 1.01 - y } else { y },
                }
            }
        }
    }

    /// A stored point as the graph shows it.
    pub fn shown(&self, layer: ArpLayer, p: &Point) -> At {
        let s = &self.settings;
        match layer {
            ArpLayer::Pitch => At {
                x: if s.pitch_reverse { 1.0 - p.x } else { p.x },
                y: if s.pitch_invert { 1.0 - p.y } else { p.y },
            },
            ArpLayer::Velocity => At {
                x: if s.velocity_reverse { 1.0 - p.x } else { p.x },
                y: if s.velocity_invert { 1.01 - p.y } else { p.y },
            },
        }
    }

    /// The points the pointer edits on a layer (the pitch contour's only when drawn).
    pub fn points(&self, layer: ArpLayer) -> Option<&'a [Point]> {
        match layer {
            ArpLayer::Velocity => Some(&self.records.velocity_points),
            ArpLayer::Pitch if self.drawn() => Some(&self.records.pitch_points),
            ArpLayer::Pitch => None,
        }
    }

    /// The algorithm's line through its steps, corners only: (step, x, level).
    pub fn vertices(&self) -> Vec<(Option<usize>, f64, f64)> {
        let v = self.view();
        let total = self.total();
        let mut all: Vec<(Option<usize>, f64, f64)> = (0..total)
            .map(|i| (Some(i), self.phase(i), self.level(v.rank_for(i as i64))))
            .collect();
        if let Some(last) = all.last().copied() {
            all.push((None, 1.0, last.2));
        }
        let mut out: Vec<(Option<usize>, f64, f64)> = Vec::with_capacity(all.len());
        for vertex in all {
            while out.len() > 1 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                let turn = (b.1 - a.1) * (vertex.2 - b.2) - (b.2 - a.2) * (vertex.1 - b.1);
                if turn.abs() > 1e-10 {
                    break;
                }
                out.pop();
            }
            out.push(vertex);
        }
        out
    }

    /// Steps' total length in beats.
    pub fn loop_beats(&self) -> f64 {
        let (n, d) = RATE_BEATS[self.settings.rate.min(8)];
        self.total() as f64 * f64::from(n) / f64::from(d)
    }
}

// -----------------------------------------------------------------------------------------
// Record edits (off the audio thread; Olifant's gestures on arp_contour's rules)

const CLOSE: f64 = 0.012;
const SKETCH: (f64, f64) = (0.008, 0.04);

fn points_of(records: &mut Records, layer: ArpLayer) -> &mut Vec<Point> {
    match layer {
        ArpLayer::Pitch => &mut records.pitch_points,
        ArpLayer::Velocity => &mut records.velocity_points,
    }
}

fn floor_of(layer: ArpLayer) -> f64 {
    match layer {
        ArpLayer::Pitch => PITCH_MIN_Y,
        ArpLayer::Velocity => VELOCITY_MIN_Y,
    }
}

/// A velocity contour with no points is a flat 100 %: an edit starts from that line's ends.
fn begin(records: &mut Records, layer: ArpLayer) {
    if layer == ArpLayer::Velocity && records.velocity_points.is_empty() {
        for x in [0.0, 1.0] {
            let _ = edit_points(
                &mut records.velocity_points,
                PointEdit::Add { x, y: 1.0 },
                VELOCITY_MIN_Y,
            );
        }
    }
}

/// A press on the graph with the point tool: the point pressed is taken; a press near one
/// in x moves that one; else a new one is added. Returns the point in hand.
pub fn press_point(records: &mut Records, layer: ArpLayer, on: Option<i64>, at: At) -> Option<i64> {
    begin(records, layer);
    let floor = floor_of(layer);
    let points = points_of(records, layer);
    let y = at.y.clamp(floor, 1.0);
    let id = match on {
        Some(id) => Some(id),
        None => match points.iter().find(|q| (q.x - at.x).abs() < CLOSE) {
            Some(q) => {
                let id = q.id;
                let _ = edit_points(
                    points,
                    PointEdit::Move {
                        id,
                        x: None,
                        y: Some(y),
                    },
                    floor,
                );
                Some(id)
            }
            None => edit_points(
                points,
                PointEdit::Add {
                    x: at.x.clamp(0.0, 1.0),
                    y,
                },
                floor,
            )
            .ok()
            .flatten(),
        },
    };
    if layer == ArpLayer::Pitch && on.is_none() {
        records.pitch_edited = true;
    }
    id
}

/// The point in hand dragged (an interior point stays between its neighbours; an end keeps
/// its x).
pub fn drag_point(records: &mut Records, layer: ArpLayer, id: i64, at: At) -> bool {
    let floor = floor_of(layer);
    let moved = edit_points(
        points_of(records, layer),
        PointEdit::Move {
            id,
            x: Some(at.x.clamp(0.0, 1.0)),
            y: Some(at.y.clamp(floor, 1.0)),
        },
        floor,
    )
    .is_ok();
    if moved && layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    moved
}

/// Takes a point away (the ends stay).
pub fn remove_point(records: &mut Records, layer: ArpLayer, id: i64) -> bool {
    let floor = floor_of(layer);
    let gone = edit_points(points_of(records, layer), PointEdit::Remove { id }, floor).is_ok();
    if gone && layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    gone
}

/// Ohr's freehand sketch between two places (source coordinates): the interior points it
/// passes are replaced, the ends stay. False when the pointer has not travelled far enough.
pub fn sketch(records: &mut Records, layer: ArpLayer, from: At, to: At, first: bool) -> bool {
    if !first && (to.x - from.x).abs() < SKETCH.0 && (to.y - from.y).abs() < SKETCH.1 {
        return false;
    }
    begin(records, layer);
    let floor = floor_of(layer);
    let points = points_of(records, layer);
    let (lo, hi) = (from.x.min(to.x), from.x.max(to.x));
    let last = points.len().saturating_sub(1);
    let passed: Vec<i64> = points
        .iter()
        .enumerate()
        .filter(|(i, q)| {
            *i != 0
                && *i != last
                && q.x >= lo - arp_contour::POINT_GAP
                && q.x <= hi + arp_contour::POINT_GAP
        })
        .map(|(_, q)| q.id)
        .collect();
    for id in passed {
        let _ = edit_points(points, PointEdit::Remove { id }, floor);
    }
    for end in [from, to] {
        let y = end.y.clamp(floor, 1.0);
        let x = end.x.clamp(0.0, 1.0);
        match points.iter().find(|q| (q.x - x).abs() < CLOSE) {
            Some(q) => {
                let id = q.id;
                let _ = edit_points(
                    points,
                    PointEdit::Move {
                        id,
                        x: None,
                        y: Some(y),
                    },
                    floor,
                );
            }
            None => {
                if points.len() >= MAX_POINTS && points.len() > 2 {
                    let middle = points[1 + (points.len() - 2) / 2].id;
                    let _ = edit_points(points, PointEdit::Remove { id: middle }, floor);
                }
                let _ = edit_points(points, PointEdit::Add { x, y }, floor);
            }
        }
    }
    if layer == ArpLayer::Pitch {
        records.pitch_edited = true;
    }
    true
}

/// Sets the pitch of a shown step to a height (an algorithmic shape's steps, one by one).
pub fn edit_pitch(view: &ArpView<'_>, records: &mut Records, step: usize, y: f64) -> usize {
    let source = view.view().source_step(step as i64);
    let level = if view.settings.pitch_invert {
        1.0 - y
    } else {
        y
    };
    if source < MAX_STEPS {
        records.pitch_edits[source] = Some(level.clamp(0.0, 1.0));
    }
    source
}

/// DRAW over an algorithmic shape: each step between two places takes the line's height.
pub fn paint(view: &ArpView<'_>, records: &mut Records, from: At, to: At) {
    let (first, last) = (view.step_at(from.x), view.step_at(to.x));
    for i in first.min(last)..=first.max(last) {
        let t = if (to.x - from.x).abs() < 1e-12 {
            1.0
        } else {
            ((view.phase(i) - from.x) / (to.x - from.x)).clamp(0.0, 1.0)
        };
        edit_pitch(view, records, i, from.y + (to.y - from.y) * t);
    }
}

/// A press on a step tile: a note becomes a rest and a rest a note; with `tie` a tie, and a
/// tie a note again.
pub fn press_step(view: &ArpView<'_>, records: &mut Records, step: usize, tie: bool) {
    let v = view.view();
    let source = v.source_step(step as i64);
    let old = v.kind(step as i64);
    records.step_states[source] = match (tie, old) {
        (true, StepKind::Tie) => StepKind::Note,
        (true, _) => StepKind::Tie,
        (false, StepKind::Note) => StepKind::Rest,
        (false, _) => StepKind::Note,
    };
}

/// The next (or previous) drawn preset: its points, its name, no longer edited.
pub fn step_preset(records: &Records, delta: i32) -> Records {
    let presets = arp_contour::PRESETS;
    let n = presets.len() as i32;
    let at = presets
        .iter()
        .position(|(name, _)| *name == records.pitch_preset)
        .map_or(if delta > 0 { -1 } else { 0 }, |i| i as i32);
    let mut r = records.clone();
    let _ = r.set_pitch_preset(presets[(at + delta).rem_euclid(n) as usize].0);
    r
}

// =========================================================================================
// Panel assets
// =========================================================================================

#[derive(Debug, Deserialize)]
pub struct ArpFaceSpec {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Deserialize)]
pub struct ArpButtonSpec {
    pub id: String,
    pub label: String,
    pub pos: [f32; 2],
    pub w: f32,
    pub h: f32,
    pub small: bool,
}

#[derive(Debug, Deserialize)]
pub struct ArpWellSpec {
    pub id: String,
    pub label: String,
    pub rect: [f32; 4],
    /// `select`, `drag` or `readout`.
    pub kind: String,
    #[serde(default)]
    pub unit: String,
}

#[derive(Debug, Deserialize)]
pub struct ArpManifest {
    pub face: ArpFaceSpec,
    pub border: [f32; 4],
    pub buttons: Vec<ArpButtonSpec>,
    pub wells: Vec<ArpWellSpec>,
    /// The CRT contour well.
    pub display: [f32; 4],
    /// The plot inside it (the pitch rail is to its left).
    pub plot: [f32; 4],
    /// The step-tile trough; tiles span the plot's columns.
    pub steps: [f32; 4],
    /// The centre line of the glass strip above the plot that carries the corner legends.
    #[serde(default)]
    pub legend_y: Option<f32>,
    /// How much larger than their atlas cells the backlit buttons are drawn (the buttons'
    /// `w` / `h` above are already at this size). 1.0 when absent.
    #[serde(default)]
    pub button_scale: Option<f32>,
    pub sprites: HashMap<String, SpriteMeta>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpButton {
    On,
    LayerPitch,
    LayerVelocity,
    Draw,
    Invert,
    Reverse,
    Auto,
    Skip,
    Wait,
    Hold,
}

impl ArpButton {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "on" => ArpButton::On,
            "layer_pitch" => ArpButton::LayerPitch,
            "layer_velocity" => ArpButton::LayerVelocity,
            "draw" => ArpButton::Draw,
            "invert" => ArpButton::Invert,
            "reverse" => ArpButton::Reverse,
            "auto" => ArpButton::Auto,
            "skip" => ArpButton::Skip,
            "wait" => ArpButton::Wait,
            "hold" => ArpButton::Hold,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArpWell {
    Shape,
    Octaves,
    Rate,
    Steps,
    Gate,
    Swing,
    Pattern,
    Loop,
}

impl ArpWell {
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "shape" => ArpWell::Shape,
            "octaves" => ArpWell::Octaves,
            "rate" => ArpWell::Rate,
            "steps" => ArpWell::Steps,
            "gate" => ArpWell::Gate,
            "swing" => ArpWell::Swing,
            "pattern" => ArpWell::Pattern,
            "loop" => ArpWell::Loop,
            _ => return None,
        })
    }

    /// The parameter a well sets, if it sets one.
    pub fn param(self) -> Option<ArpParam> {
        match self {
            ArpWell::Shape => Some(ArpParam::Shape),
            ArpWell::Octaves => Some(ArpParam::Octaves),
            ArpWell::Rate => Some(ArpParam::Rate),
            ArpWell::Steps => Some(ArpParam::Steps),
            ArpWell::Gate => Some(ArpParam::Gate),
            ArpWell::Swing => Some(ArpParam::Swing),
            ArpWell::Pattern | ArpWell::Loop => None,
        }
    }
}

/// The arp tab's static plate and sprites. Coordinates are panel-local 4K pixels; the panel
/// is drawn at [`ArpUiState::origin`].
pub struct ArpPanelAssets {
    pub manifest: ArpManifest,
    pub face: Pixmap,
    pub buttons: Vec<(ArpButton, usize)>,
    pub wells: Vec<(ArpWell, usize)>,
    pub illum_btn: Vec<Pixmap>,
    pub illum_btn_sm: Vec<Pixmap>,
    pub btn_anchor: [f32; 2],
    pub btn_sm_anchor: [f32; 2],
}

impl ArpPanelAssets {
    /// Decodes `arp-face-3d.png`, `arp-manifest.json` and the backlit button atlases.
    pub fn load() -> Self {
        let manifest: ArpManifest =
            serde_json::from_str(ARP_MANIFEST_JSON).expect("arp-manifest.json");
        let face = Pixmap::decode_png(ARP_FACE_PNG).expect("arp-face-3d.png");
        let atlas = |sheet: &Pixmap, key: &str| {
            let m = &manifest.sprites[key];
            let frames = slice_atlas(
                sheet,
                m.cell_w.unwrap_or(196),
                m.cell_h.unwrap_or(100),
                m.cols.unwrap_or(2),
                m.frames.unwrap_or(2),
            );
            (frames, m.anchor)
        };
        let (illum_btn, btn_anchor) = atlas(crate::panel::atlas::button(), "illum_btn");
        let (illum_btn_sm, btn_sm_anchor) = atlas(crate::panel::atlas::short(), "illum_btn_sm");
        let buttons = manifest
            .buttons
            .iter()
            .enumerate()
            .filter_map(|(i, b)| ArpButton::from_id(&b.id).map(|k| (k, i)))
            .collect();
        let wells = manifest
            .wells
            .iter()
            .enumerate()
            .filter_map(|(i, w)| ArpWell::from_id(&w.id).map(|k| (k, i)))
            .collect();
        Self {
            manifest,
            face,
            buttons,
            wells,
            illum_btn,
            illum_btn_sm,
            btn_anchor,
            btn_sm_anchor,
        }
    }

    pub fn width(&self) -> u32 {
        self.face.width()
    }

    pub fn height(&self) -> u32 {
        self.face.height()
    }

    /// The scale the button atlases are drawn at (the manifest's `button_scale`, else 1).
    pub fn button_scale(&self) -> f32 {
        self.manifest
            .button_scale
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0)
    }

    pub fn button_spec(&self, b: ArpButton) -> Option<&ArpButtonSpec> {
        self.buttons
            .iter()
            .find(|(k, _)| *k == b)
            .map(|(_, i)| &self.manifest.buttons[*i])
    }

    pub fn well_spec(&self, w: ArpWell) -> Option<&ArpWellSpec> {
        self.wells
            .iter()
            .find(|(k, _)| *k == w)
            .map(|(_, i)| &self.manifest.wells[*i])
    }
}

// =========================================================================================
// Editor state, hits and actions
// =========================================================================================

/// What is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArpHit {
    Button(ArpButton),
    /// A well; `right` is its right half (select wells step up there, down on the left).
    Well {
        well: ArpWell,
        right: bool,
    },
    /// A contour point of the layer showing.
    Point(i64),
    /// The plot, at a place of the graph as shown.
    Plot(At),
    /// A step tile.
    Step(usize),
}

/// Pointer highlights that affect the ARP panel's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArpHover {
    Button(ArpButton),
    Well(ArpWell),
    Point(i64),
}

/// What the coordinator does after a pointer event.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum ArpAction {
    /// Flip a toggle (send `params.stepped(p, 1)`).
    ToggleParam(ArpParam),
    /// Set a plain value (radio buttons: SKIP / WAIT).
    SetParam {
        param: ArpParam,
        value: f32,
    },
    /// Step a choice or count by clicks (send `params.stepped(param, delta)`).
    StepParam {
        param: ArpParam,
        delta: i32,
    },
    /// A drag's new plain value (GATE / SWING), between `BeginGesture` and `EndGesture`.
    DragParam {
        param: ArpParam,
        value: f32,
    },
    BeginGesture(ArpParam),
    EndGesture(ArpParam),
    /// Store these records (`PersistedArpRecords::set_records`).
    UpdateRecords(Records),
    /// Atomically set a parameter (e.g. switch SHAPE -> DRAWN) and update records in one gesture.
    SetParamAndRecords {
        param: ArpParam,
        value: f32,
        records: Records,
    },
    /// Only the editor's own view changed (layer, DRAW, hover): redraw.
    Ui,
}

/// Modifier keys and buttons with a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArpModifiers {
    /// A step press ties; a well steps by 4 (STEPS) and GATE/SWING drag finely.
    pub shift: bool,
    /// Takes a point away / clears a step's pitch edit.
    pub alt: bool,
    /// The right button: as `alt` on the graph, as `shift` on the steps.
    pub right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Param {
        param: ArpParam,
        start: f32,
        start_y: f32,
    },
    Point(i64),
    Sketch(At),
}

/// The editor's own state of the arp tab.
#[derive(Clone, Debug)]
pub struct ArpUiState {
    /// Where the panel's top-left sits in the editor's 4K frame.
    pub origin: [f32; 2],
    pub layer: ArpLayer,
    pub draw: bool,
    pub hover: Option<ArpHit>,
    /// The step column under the pointer (plot or tiles).
    pub hovered_step: Option<usize>,
    /// The point in hand (or last taken) of the layer showing.
    pub point: Option<i64>,
    /// The source step whose pitch was last set.
    pub step: Option<usize>,
    drag: Option<Drag>,
    last_point_click: Option<(Instant, i64)>,
}

impl Default for ArpUiState {
    fn default() -> Self {
        Self {
            origin: [0.0, 0.0],
            layer: ArpLayer::Pitch,
            draw: false,
            hover: None,
            hovered_step: None,
            point: None,
            step: None,
            drag: None,
            last_point_click: None,
        }
    }
}

impl ArpUiState {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn visual_hover(&self) -> Option<ArpHover> {
        match self.hover {
            Some(ArpHit::Button(button)) if !self.dragging() => Some(ArpHover::Button(button)),
            Some(ArpHit::Well { well, .. }) => Some(ArpHover::Well(well)),
            Some(ArpHit::Point(id)) if self.point != Some(id) => Some(ArpHover::Point(id)),
            _ => None,
        }
    }
}

/// How near (4K px) a press must land to take a contour point.
const REACH: f32 = 22.0;

fn inside(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}

fn plot_at(plot: [f32; 4], x: f32, y: f32) -> At {
    At {
        x: f64::from((x - plot[0]) / (plot[2] - plot[0])).clamp(0.0, 1.0),
        y: f64::from(1.0 - (y - plot[1]) / (plot[3] - plot[1])).clamp(0.0, 1.0),
    }
}

/// What is at editor point `(x, y)` (the editor's 4K frame).
pub fn hit_test_arp(
    ui: &ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
) -> Option<ArpHit> {
    let (lx, ly) = (x - ui.origin[0], y - ui.origin[1]);
    let m = &assets.manifest;
    for (b, i) in &assets.buttons {
        let s = &m.buttons[*i];
        if (lx - s.pos[0]).abs() <= s.w * 0.5 && (ly - s.pos[1]).abs() <= s.h * 0.5 {
            return Some(ArpHit::Button(*b));
        }
    }
    for (w, i) in &assets.wells {
        let s = &m.wells[*i];
        if *w != ArpWell::Loop && inside(s.rect, lx, ly) {
            return Some(ArpHit::Well {
                well: *w,
                right: lx > (s.rect[0] + s.rect[2]) * 0.5,
            });
        }
    }
    let p = m.plot;
    let grab = [p[0] - REACH, p[1] - REACH, p[2] + REACH, p[3] + REACH];
    if inside(grab, lx, ly) && inside(m.display, lx, ly) {
        let view = ArpView::of(model);
        if let Some(points) = view.points(ui.layer) {
            let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
            let near = points
                .iter()
                .map(|q| {
                    let at = view.shown(ui.layer, q);
                    let px = p[0] + at.x as f32 * pw;
                    let py = p[1] + (1.0 - at.y as f32) * ph;
                    (q.id, (px - lx).hypot(py - ly))
                })
                .filter(|(_, d)| *d <= REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, _)) = near {
                return Some(ArpHit::Point(id));
            }
        }
        return Some(ArpHit::Plot(plot_at(p, lx, ly)));
    }
    let s = m.steps;
    if inside(s, lx, ly) && lx >= p[0] && lx <= p[2] {
        let view = ArpView::of(model);
        let at = plot_at(p, lx, ly);
        return Some(ArpHit::Step(view.cell_at(at.x)));
    }
    None
}

/// Seeds `r.pitch_points` from the currently visible algorithmic curve when promoting to `Drawn`,
/// guaranteeing endpoints at `x = 0.0` and `x = 1.0` so points move completely freely afterwards.
fn promote_pitch_to_drawn(view: &ArpView<'_>, r: &mut Records) {
    let mut pts: Vec<Point> = Vec::new();
    let corners = view.vertices();
    let mut next_id = 1i64;
    for &(_, x, y) in &corners {
        let src = view.source(ArpLayer::Pitch, At { x, y });
        let sx = src.x.clamp(0.0, 1.0);
        let sy = src.y.clamp(PITCH_MIN_Y, 1.0);
        if pts.iter().all(|q| (q.x - sx).abs() > 1e-4) && pts.len() < MAX_POINTS {
            pts.push(Point {
                id: next_id,
                x: sx,
                y: sy,
            });
            next_id += 1;
        }
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.id.cmp(&b.id)));
    if pts.is_empty() {
        pts = arp_contour::preset_points("rise").unwrap_or_default();
    } else {
        if pts.first().is_some_and(|p| p.x > 1e-4) {
            let y0 = pts[0].y;
            pts.insert(
                0,
                Point {
                    id: next_id,
                    x: 0.0,
                    y: y0,
                },
            );
            next_id += 1;
        }
        if pts.last().is_some_and(|p| p.x < 1.0 - 1e-4) {
            let y1 = pts[pts.len() - 1].y;
            pts.push(Point {
                id: next_id,
                x: 1.0,
                y: y1,
            });
        }
        if let Some(f) = pts.first_mut() {
            f.x = 0.0;
        }
        if let Some(l) = pts.last_mut() {
            l.x = 1.0;
        }
    }
    r.pitch_points = pts;
    r.pitch_edited = true;
}

/// A press. Returns what to do; `ArpAction::Ui` when only the view changed.
pub fn on_arp_pointer_down(
    ui: &mut ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    mods: ArpModifiers,
) -> Option<ArpAction> {
    let hit = hit_test_arp(ui, assets, model, x, y)?;
    ui.hover = Some(hit);
    let params = model.params;
    let layer_param = |pitch: ArpParam, velocity: ArpParam| match ui.layer {
        ArpLayer::Pitch => pitch,
        ArpLayer::Velocity => velocity,
    };
    match hit {
        ArpHit::Button(b) => Some(match b {
            ArpButton::On => ArpAction::ToggleParam(ArpParam::On),
            ArpButton::LayerPitch => {
                ui.layer = ArpLayer::Pitch;
                ui.point = None;
                ArpAction::Ui
            }
            ArpButton::LayerVelocity => {
                ui.layer = ArpLayer::Velocity;
                ui.point = None;
                ArpAction::Ui
            }
            ArpButton::Draw => {
                ui.draw = !ui.draw;
                if ui.draw && ui.layer == ArpLayer::Pitch && params.shape != Shape::Drawn as usize {
                    ArpAction::SetParam {
                        param: ArpParam::Shape,
                        value: Shape::Drawn as usize as f32,
                    }
                } else {
                    ArpAction::Ui
                }
            }
            ArpButton::Invert => {
                ArpAction::ToggleParam(layer_param(ArpParam::PitchInvert, ArpParam::VelInvert))
            }
            ArpButton::Reverse => {
                ArpAction::ToggleParam(layer_param(ArpParam::PitchReverse, ArpParam::VelReverse))
            }
            ArpButton::Auto => ArpAction::ToggleParam(ArpParam::AutoSteps),
            ArpButton::Skip => ArpAction::SetParam {
                param: ArpParam::RestsTies,
                value: 0.0,
            },
            ArpButton::Wait => ArpAction::SetParam {
                param: ArpParam::RestsTies,
                value: 1.0,
            },
            ArpButton::Hold => ArpAction::ToggleParam(ArpParam::Hold),
        }),
        ArpHit::Well { well, right } => {
            let sign = if right { 1 } else { -1 };
            match well {
                ArpWell::Gate | ArpWell::Swing => {
                    let param = well.param()?;
                    ui.drag = Some(Drag::Param {
                        param,
                        start: params.get(param),
                        start_y: y,
                    });
                    Some(ArpAction::BeginGesture(param))
                }
                ArpWell::Pattern => {
                    let next = step_preset(model.records, sign);
                    if params.shape != Shape::Drawn as usize {
                        Some(ArpAction::SetParamAndRecords {
                            param: ArpParam::Shape,
                            value: Shape::Drawn as usize as f32,
                            records: next,
                        })
                    } else {
                        Some(ArpAction::UpdateRecords(next))
                    }
                }
                ArpWell::Loop => None,
                _ => {
                    let param = well.param()?;
                    let delta = if well == ArpWell::Steps && mods.shift {
                        4 * sign
                    } else {
                        sign
                    };
                    Some(ArpAction::StepParam { param, delta })
                }
            }
        }
        ArpHit::Point(id) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            if mods.alt || mods.right {
                ui.point = None;
                ui.last_point_click = None;
                return remove_point(&mut r, ui.layer, id).then_some(ArpAction::UpdateRecords(r));
            }
            let now = Instant::now();
            if !ui.draw
                && ui.last_point_click.is_some_and(|(t, prev)| {
                    prev == id && now.duration_since(t) < Duration::from_millis(380)
                })
            {
                ui.point = None;
                ui.last_point_click = None;
                return remove_point(&mut r, ui.layer, id).then_some(ArpAction::UpdateRecords(r));
            }
            ui.last_point_click = Some((now, id));
            if ui.draw {
                let p = assets.manifest.plot;
                let at = view.source(ui.layer, plot_at(p, x - ui.origin[0], y - ui.origin[1]));
                sketch(&mut r, ui.layer, at, at, true);
                ui.drag = Some(Drag::Sketch(at));
                return Some(ArpAction::UpdateRecords(r));
            }
            ui.point = Some(id);
            ui.drag = Some(Drag::Point(id));
            Some(ArpAction::Ui)
        }
        ArpHit::Plot(shown) => {
            // Freeform continuous contour editing on the graph (zero grid or pitch snapping).
            // If currently on an algorithmic shape, promote seamlessly to Shape::Drawn so points
            // can always be placed and moved freely anywhere in (x, y).
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let promoted = ui.layer == ArpLayer::Pitch && !view.drawn();
            if promoted {
                promote_pitch_to_drawn(&view, &mut r);
            }
            let at = view.source(ui.layer, shown);
            if ui.draw {
                sketch(&mut r, ui.layer, at, at, true);
                ui.drag = Some(Drag::Sketch(at));
            } else {
                let id = press_point(&mut r, ui.layer, None, at)?;
                ui.point = Some(id);
                ui.drag = Some(Drag::Point(id));
                ui.last_point_click = Some((Instant::now(), id));
            }
            if promoted {
                Some(ArpAction::SetParamAndRecords {
                    param: ArpParam::Shape,
                    value: Shape::Drawn as usize as f32,
                    records: r,
                })
            } else {
                Some(ArpAction::UpdateRecords(r))
            }
        }
        ArpHit::Step(i) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            press_step(&view, &mut r, i, mods.shift || mods.right);
            Some(ArpAction::UpdateRecords(r))
        }
    }
}

/// A move (dragging or hovering).
pub fn on_arp_pointer_move(
    ui: &mut ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    mods: ArpModifiers,
) -> Option<ArpAction> {
    let p = assets.manifest.plot;
    let (lx, ly) = (x - ui.origin[0], y - ui.origin[1]);
    match ui.drag {
        Some(Drag::Param {
            param,
            start,
            start_y,
        }) => {
            let (lo, hi, _) = param.range();
            let travel = if mods.shift { 1600.0 } else { 320.0 };
            let value = (start + (start_y - y) * (hi - lo) / travel).clamp(lo, hi);
            let value = (value * 2.0).round() / 2.0;
            if (value - model.params.get(param)).abs() < 1e-6 {
                return None;
            }
            Some(ArpAction::DragParam { param, value })
        }
        Some(Drag::Point(id)) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let at = view.source(ui.layer, plot_at(p, lx, ly));
            (drag_point(&mut r, ui.layer, id, at) && r != *model.records)
                .then_some(ArpAction::UpdateRecords(r))
        }
        Some(Drag::Sketch(last)) => {
            let view = ArpView::of(model);
            let mut r = model.records.clone();
            let at = view.source(ui.layer, plot_at(p, lx, ly));
            if sketch(&mut r, ui.layer, last, at, false) {
                ui.drag = Some(Drag::Sketch(at));
                return Some(ArpAction::UpdateRecords(r));
            }
            None
        }

        None => {
            let hit = hit_test_arp(ui, assets, model, x, y);
            let step = match hit {
                Some(ArpHit::Step(i)) => Some(i),
                Some(ArpHit::Plot(at)) => Some(ArpView::of(model).cell_at(at.x)),
                _ => None,
            };
            if hit != ui.hover || step != ui.hovered_step {
                ui.hover = hit;
                ui.hovered_step = step;
                return Some(ArpAction::Ui);
            }
            None
        }
    }
}

/// A release.
pub fn on_arp_pointer_up(ui: &mut ArpUiState) -> Option<ArpAction> {
    match ui.drag.take() {
        Some(Drag::Param { param, .. }) => Some(ArpAction::EndGesture(param)),
        Some(_) => Some(ArpAction::Ui),
        None => None,
    }
}

/// The wheel over a well: select wells step, GATE / SWING move by 1 % a notch.
pub fn on_arp_scroll(
    ui: &ArpUiState,
    assets: &ArpPanelAssets,
    model: &ArpModel<'_>,
    x: f32,
    y: f32,
    notches: f32,
) -> Option<ArpAction> {
    let Some(ArpHit::Well { well, .. }) = hit_test_arp(ui, assets, model, x, y) else {
        return None;
    };
    let delta = if notches > 0.0 {
        1
    } else if notches < 0.0 {
        -1
    } else {
        return None;
    };
    match well {
        ArpWell::Pattern => Some(ArpAction::UpdateRecords(step_preset(model.records, delta))),
        ArpWell::Gate | ArpWell::Swing => {
            let param = well.param()?;
            Some(ArpAction::DragParam {
                param,
                value: model.params.stepped(param, delta),
            })
        }
        ArpWell::Loop => None,
        _ => Some(ArpAction::StepParam {
            param: well.param()?,
            delta,
        }),
    }
}

// =========================================================================================
// Drawing
// =========================================================================================

const SHARP: [u8; 7] = [
    0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000,
];

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn text_w(text: &str, cell: f32) -> f32 {
    let n = text.chars().count();
    if n == 0 {
        0.0
    } else {
        (n as f32 - 1.0) * 6.2 * cell + 5.0 * cell
    }
}

/// The panel's 5x7 face with a `#` of its own.
fn text_at(pix: &mut Pixmap, text: &str, x0: f32, y0: f32, cell: f32, col: Color) {
    let mut x = x0;
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        if ch == '#' {
            let mut paint = Paint::default();
            paint.set_color(col);
            for (ry, bits) in SHARP.iter().enumerate() {
                for rx in 0..5 {
                    if (bits >> (4 - rx)) & 1 != 0 {
                        if let Some(r) = tiny_skia::Rect::from_xywh(
                            x + rx as f32 * cell,
                            y0 + ry as f32 * cell,
                            cell * 0.94,
                            cell * 0.94,
                        ) {
                            pix.fill_rect(r, &paint, Transform::identity(), None);
                        }
                    }
                }
            }
        } else if ch != ' ' {
            draw_text_5x7(pix, ch.encode_utf8(&mut buf), x, y0, cell, 6.0 * cell, col);
        }
        x += 6.2 * cell;
    }
}

fn text_centered(pix: &mut Pixmap, text: &str, cx: f32, cy: f32, cell: f32, col: Color) {
    text_at(
        pix,
        text,
        cx - text_w(text, cell) * 0.5,
        cy - 3.5 * cell,
        cell,
        col,
    );
}

fn text_right(pix: &mut Pixmap, text: &str, right: f32, cy: f32, cell: f32, col: Color) {
    text_at(
        pix,
        text,
        right - text_w(text, cell),
        cy - 3.5 * cell,
        cell,
        col,
    );
}

/// The largest cell up to `max` that fits `text` in `width`.
fn fit_cell(text: &str, width: f32, max: f32) -> f32 {
    let n = text.chars().count().max(1) as f32;
    max.min(width / ((n - 1.0) * 6.2 + 5.0))
}

fn fill_rect(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, col: Color) {
    if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w.max(0.5), h.max(0.5)) {
        let mut paint = Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;
        pix.fill_rect(r, &paint, Transform::identity(), None);
    }
}

fn stroke_line(pix: &mut Pixmap, pts: &[(f32, f32)], width: f32, col: Color) {
    if pts.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn fill_poly(pix: &mut Pixmap, pts: &[(f32, f32)], col: Color) {
    if pts.len() < 3 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn circle(
    pix: &mut Pixmap,
    cx: f32,
    cy: f32,
    r: f32,
    fill: Option<Color>,
    stroke: Option<(Color, f32)>,
) {
    let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    if let Some(c) = fill {
        paint.set_color(c);
        pix.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some((c, w)) = stroke {
        paint.set_color(c);
        let s = Stroke {
            width: w,
            ..Stroke::default()
        };
        pix.stroke_path(&path, &paint, &s, Transform::identity(), None);
    }
}

// The CRT's palette: amber phosphor on smoked glass; ivory for velocity.
const AMBER: (u8, u8, u8) = (255, 168, 58);
const HOT: (u8, u8, u8) = (255, 220, 150);
const GRID: (u8, u8, u8) = (168, 112, 52);
const IVORY: (u8, u8, u8) = (238, 228, 206);
const DIM: (u8, u8, u8) = (196, 150, 92);

fn c3(c: (u8, u8, u8), a: f32) -> Color {
    rgba(c.0, c.1, c.2, a)
}

/// Whether each button's lamp is lit.
pub fn eval_arp_button(b: ArpButton, ui: &ArpUiState, params: &ArpParamsValues) -> bool {
    let pitch = ui.layer == ArpLayer::Pitch;
    match b {
        ArpButton::On => params.on,
        ArpButton::LayerPitch => pitch,
        ArpButton::LayerVelocity => !pitch,
        ArpButton::Draw => ui.draw,
        ArpButton::Invert => {
            if pitch {
                params.pitch_invert
            } else {
                params.vel_invert
            }
        }
        ArpButton::Reverse => {
            if pitch {
                params.pitch_reverse
            } else {
                params.vel_reverse
            }
        }
        ArpButton::Auto => params.auto_steps,
        ArpButton::Skip => !params.rests_ties,
        ArpButton::Wait => params.rests_ties,
        ArpButton::Hold => params.hold,
    }
}

/// The LED text of each well: `(text, lit)`.
pub fn eval_arp_well(w: ArpWell, view: &ArpView<'_>, model: &ArpModel<'_>) -> (String, bool) {
    let p = model.params;
    let r = model.records;
    match w {
        ArpWell::Shape => {
            let edited = if view.drawn() {
                r.pitch_edited
            } else {
                r.pitch_edits.iter().any(Option::is_some)
            };
            let name = SHAPE_NAMES[p.shape.min(7)];
            (
                if edited {
                    format!("{name}*")
                } else {
                    name.to_owned()
                },
                true,
            )
        }
        ArpWell::Octaves => (format!("{}", p.octaves.clamp(1, 4)), true),
        ArpWell::Rate => (RATE_NAMES[p.rate.min(8)].to_owned(), true),
        ArpWell::Steps => {
            let auto = !view.drawn() && p.auto_steps;
            (format!("{}", view.total()), !auto)
        }
        ArpWell::Gate => (format!("{:.0}%", p.gate), true),
        ArpWell::Swing => (format!("{:.0}%", p.swing), true),
        ArpWell::Pattern => {
            let name = r.pitch_preset.to_ascii_uppercase();
            let name = if name.is_empty() {
                "DRAWN".to_owned()
            } else {
                name
            };
            (
                if r.pitch_edited {
                    format!("{name}*")
                } else {
                    name
                },
                view.drawn(),
            )
        }
        ArpWell::Loop => {
            let beats = view.loop_beats();
            let b = format!("{beats:.2}");
            let b = b.trim_end_matches('0').trim_end_matches('.');
            let unit = if (beats - 1.0).abs() < 1e-9 {
                "BEAT"
            } else {
                "BEATS"
            };
            let seq = model.sequence;
            match seq.step.filter(|_| seq.running && p.on) {
                Some(s) => (format!("STEP {}/{}  {b} {unit}", s + 1, view.total()), true),
                None => (format!("{} STEPS  {b} {unit}", view.total()), p.on),
            }
        }
    }
}

/// Draws the whole arp tab at `ui.origin`: the Cycles plate, the lamps, the LED wells, the
/// contour display and the step tiles. `sk` is the panel's scale (`face.w / 2400`, 1.6 at 4K).
pub fn draw_arp_panel(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
) {
    draw_drawer(None, pixmap, assets, ui, model, sk, None)
}

/// The selector artwork is independent of the moving trace and step lamps.
#[derive(PartialEq)]
struct Selectors {
    lights: u16,
    drawn: bool,
    hover: Option<ArpButton>,
}

pub(crate) struct StockPlate {
    selectors: Selectors,
    image: Pixmap,
}

pub(crate) fn draw_drawer(
    stock: Option<&mut Option<StockPlate>>,
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    sk: f32,
    cabinet: Option<&crate::panel::wave4::Pack>,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let over = PixmapPaint::default();
    let finish = cabinet.map(|p| p.finish);
    let view = ArpView::of(model);
    let standalone = stock.is_none() && finish.is_none();
    if let Some(pack) = cabinet {
        crate::panel::wave4::Pack::restore_drawer(pixmap, pack.arp_plate(assets), oy);
    } else if let Some(cache) = stock {
        // Render once at the editor's actual origin. Fractional scan
        // lines would round differently if translated after rasterizing.
        let selectors = Selectors {
            lights: assets
                .buttons
                .iter()
                .enumerate()
                .fold(0, |mask, (i, (button, _))| {
                    mask | (u16::from(eval_arp_button(*button, ui, model.params)) << i)
                }),
            drawn: view.drawn(),
            hover: match ui.visual_hover() {
                Some(ArpHover::Button(b)) => Some(b),
                _ => None,
            },
        };
        if let Some(plate) = cache.as_ref().filter(|p| p.selectors == selectors) {
            crate::panel::wave4::Pack::restore_drawer(pixmap, &plate.image, oy);
        } else {
            crate::panel::wave4::Pack::restore_drawer(pixmap, &assets.face, oy);
            let [l, t, r, b] = assets.manifest.plot;
            draw_glass(
                pixmap,
                [l, t + oy, r, b + oy],
                sk,
                rgba(255, 140, 40, 0.025),
            );
            draw_arp_buttons(pixmap, assets, ui, model, &view, sk, finish);
            let image = pixmap
                .clone_rect(
                    tiny_skia::IntRect::from_xywh(
                        0,
                        oy as i32,
                        assets.face.width(),
                        assets.face.height(),
                    )
                    .expect("plate"),
                )
                .expect("drawer");
            *cache = Some(StockPlate { selectors, image });
        }
    } else {
        pixmap.draw_pixmap(
            ox.round() as i32,
            oy.round() as i32,
            assets.face.as_ref(),
            &over,
            Transform::identity(),
            None,
        );
    }
    if standalone || finish.is_some() {
        draw_arp_buttons(pixmap, assets, ui, model, &view, sk, finish);
    }
    draw_arp_wells(pixmap, assets, ui, model, &view, sk, finish);
    draw_arp_display(pixmap, assets, ui, model, &view, sk, finish, standalone);
    draw_arp_steps(pixmap, assets, ui, model, &view, sk, finish);
}

fn draw_arp_buttons(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let over = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        ..PixmapPaint::default()
    };
    let drawn = view.drawn();
    let hover = ui.visual_hover();
    let bs = assets.button_scale();
    let scaled = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        quality: tiny_skia::FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    for (b, i) in &assets.buttons {
        let s = &assets.manifest.buttons[*i];
        let lit = eval_arp_button(*b, ui, model.params);
        if let Some(f) = finish {
            let (x, y, w, h) = (s.pos[0] + ox, s.pos[1] + oy, s.w * 0.5, s.h * 0.5);
            let idle = drawn && matches!(b, ArpButton::Auto | ArpButton::Skip | ArpButton::Wait);
            let mut cap = f;
            if idle {
                cap.text = f.muted();
                cap.lamp = f.muted();
            }
            cap.button(
                pixmap,
                [x - w, y - h, x + w, y + h],
                &s.label,
                lit,
                hover == Some(ArpHover::Button(*b)),
                if s.small { 3. } else { 3.55 },
            );
            continue;
        }
        let (frames, anc) = if s.small {
            (&assets.illum_btn_sm, assets.btn_sm_anchor)
        } else {
            (&assets.illum_btn, assets.btn_anchor)
        };
        let (cx, cy) = (ox + s.pos[0], oy + s.pos[1]);
        if let Some(frame) = frames.get(usize::from(lit)) {
            if (bs - 1.0).abs() < 1e-3 {
                pixmap.draw_pixmap(
                    (cx - anc[0]).round() as i32,
                    (cy - anc[1]).round() as i32,
                    frame.as_ref(),
                    &over,
                    Transform::identity(),
                    None,
                );
            } else {
                // Larger than the atlas cell: scaled about the anchor, filtered.
                let t = Transform::from_row(
                    bs,
                    0.0,
                    0.0,
                    bs,
                    (cx - anc[0] * bs).round(),
                    (cy - anc[1] * bs).round(),
                );
                pixmap.draw_pixmap(0, 0, frame.as_ref(), &scaled, t, None);
            }
        }
        // AUTO and RESTS & TIES do nothing to a drawn shape (Olifant dims them, Ohr hides them).
        let idle = drawn && matches!(b, ArpButton::Auto | ArpButton::Skip | ArpButton::Wait);
        // The atlases' caps are 80 and 148 px wide: the legend keeps clear of their edges.
        let cap = if s.small { 80.0 } else { 148.0 } * bs;
        let cell = fit_cell(
            &s.label,
            cap - 22.0 * bs,
            if s.small { 1.78 } else { 2.02 } * sk * bs,
        );
        let col = match (lit, idle) {
            (true, false) => rgba(24, 11, 4, 0.95),
            (true, true) => rgba(60, 30, 12, 0.75),
            (false, false) => rgba(216, 178, 138, 0.85),
            (false, true) => rgba(130, 100, 76, 0.55),
        };
        text_centered(pixmap, &s.label, cx, cy, cell, col);
        if hover == Some(ArpHover::Button(*b)) {
            stroke_rrect(
                pixmap,
                cx - s.w * 0.5 - 1.0,
                cy - s.h * 0.5 + 1.0,
                s.w + 2.0,
                s.h - 2.0,
                4.0 * sk,
                1.2 * sk,
                rgba(255, 214, 150, 0.45),
            );
        }
    }
}

fn draw_arp_wells(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
) {
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let hover = ui.visual_hover();
    for (w, i) in &assets.wells {
        let s = &assets.manifest.wells[*i];
        let r = [
            s.rect[0] + ox,
            s.rect[1] + oy,
            s.rect[2] + ox,
            s.rect[3] + oy,
        ];
        let (cx, cy) = ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
        let width = r[2] - r[0];
        let hovered = hover == Some(ArpHover::Well(*w));
        if hovered {
            fill_rrect(
                pixmap,
                r[0] + 2.0,
                r[1] + 2.0,
                width - 4.0,
                r[3] - r[1] - 4.0,
                3.0 * sk,
                rgba(48, 40, 30, 0.5),
            );
            stroke_rrect(
                pixmap,
                r[0] + 2.0,
                r[1] + 2.0,
                width - 4.0,
                r[3] - r[1] - 4.0,
                3.0 * sk,
                1.2 * sk,
                finish.map_or(rgba(242, 174, 72, 0.6), |f| {
                    crate::panel::wave4::paint(f.trim)
                }),
            );
        }
        let (text, lit) = eval_arp_well(*w, view, model);
        let select = s.kind == "select";
        let room = match s.kind.as_str() {
            // Clear of the chevrons (their inner tips sit ~18 sk in from each edge).
            "select" => width - 2.0 * 24.0 * sk,
            "readout" => width - 36.0 * sk,
            _ => width - 16.0 * sk,
        };
        // As tall as the 72 px wells allow (7 rows of 3.1 sk cells, ~35 px).
        let cell = fit_cell(&text, room, 3.1 * sk);
        let col = if lit {
            finish.map_or(rgba(255, 182, 72, 1.0), |f| {
                crate::panel::wave4::paint(f.lamp)
            })
        } else {
            finish.map_or(rgba(122, 82, 48, 0.7), |f| {
                crate::panel::wave4::paint(f.muted())
            })
        };
        if lit && finish.is_none() {
            text_centered(pixmap, &text, cx, cy, cell, rgba(255, 140, 32, 0.3));
        }
        text_centered(pixmap, &text, cx, cy, cell, col);
        if select {
            let chev = if hovered {
                finish.map_or(rgba(255, 198, 96, 1.0), |f| {
                    crate::panel::wave4::paint(f.text)
                })
            } else {
                finish.map_or(rgba(190, 140, 80, 0.75), |f| {
                    crate::panel::wave4::paint(f.muted())
                })
            };
            draw_chevron(pixmap, r[0] + 14.0 * sk, cy, 8.5 * sk, -1, chev, 2.1 * sk);
            draw_chevron(pixmap, r[2] - 14.0 * sk, cy, 8.5 * sk, 1, chev, 2.1 * sk);
        }
        if s.kind == "drag" {
            // A thin LED bar along the well's floor: where the value sits in its range.
            if let Some(param) = w.param() {
                let (lo, hi, _) = param.range();
                let f = ((model.params.get(param) - lo) / (hi - lo)).clamp(0.0, 1.0);
                let (bx, by, bw) = (r[0] + 6.0 * sk, r[3] - 5.0 * sk, width - 12.0 * sk);
                fill_rect(pixmap, bx, by, bw, 1.5 * sk, rgba(90, 60, 30, 0.45));
                // Nothing at 0 %; at least 2 px otherwise (a sub-pixel AA rect straddling a
                // pixel edge trips tiny-skia's hairline debug assertion).
                if f > 0.0 {
                    fill_rect(
                        pixmap,
                        bx,
                        by,
                        (bw * f).max(2.0),
                        1.5 * sk,
                        finish.map_or(rgba(255, 170, 60, 0.85), |f| {
                            crate::panel::wave4::paint(f.lamp)
                        }),
                    );
                }
            }
        }
    }
}

pub(crate) fn draw_glass(pixmap: &mut Pixmap, p: [f32; 4], sk: f32, wash: Color) {
    let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
    // Faint phosphor wash and scanlines on the glass.
    fill_rect(pixmap, p[0], p[1], pw, ph, wash);
    let mut yy = p[1];
    while yy < p[3] {
        fill_rect(pixmap, p[0], yy, pw, 1.0, rgba(0, 0, 0, 0.18));
        yy += 4.0 * sk * 0.75;
    }
}
fn draw_arp_display(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
    needs_glass: bool,
) {
    let amber_ink = finish.map_or(AMBER, |f| f.lamp.into());
    let dim_ink = finish.map_or(DIM, |f| f.muted().into());
    let ivory_ink = finish.map_or(IVORY, |f| f.text.into());
    let hot_ink = finish.map_or(HOT, |f| {
        crate::panel::wave4::blend(f.lamp, [255; 3], 0.6).into()
    });
    let grid_ink = finish.map_or(GRID, |f| {
        crate::panel::wave4::blend(f.glass, f.lamp, 0.65).into()
    });
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let m = &assets.manifest;
    let p = [
        m.plot[0] + ox,
        m.plot[1] + oy,
        m.plot[2] + ox,
        m.plot[3] + oy,
    ];
    let (pw, ph) = (p[2] - p[0], p[3] - p[1]);
    let px = |x: f64| p[0] + x as f32 * pw;
    let py = |y: f64| p[1] + (1.0 - y as f32) * ph;
    let v = view.view();
    let (n, total) = (view.tones(), view.total());
    let velocity = ui.layer == ArpLayer::Velocity;
    let hover = ui.visual_hover();
    // Off, or previewing without a chord: the trace is dimmer.
    let live = if model.params.on && !view.preview {
        1.0
    } else {
        0.62
    };
    let rail_cell = 2.0 * sk;
    // The rail between the glass's edge and the plot: labels shrink to fit it.
    let rail_right = p[0] - 14.0 * sk;
    let rail_room = rail_right - (m.display[0] + ox + 6.0 * sk);

    if needs_glass {
        draw_glass(pixmap, p, sk, rgba(255, 140, 40, 0.025));
    }

    // Horizontal pitch guide lines:
    // - When real keys are held, show the exact held pitch collection (sorted bottom-to-top).
    // - When no keys are held, show clean relative contour range (LOW / MID / HIGH) — never fake fixed pitches.
    if view.preview && !velocity {
        for (frac, lbl) in [
            (1.0f64, Some("HIGH")),
            (0.75, None),
            (0.50, Some("MID")),
            (0.25, None),
            (0.0, Some("LOW")),
        ] {
            let y = py(frac);
            let major = lbl.is_some();
            stroke_line(
                pixmap,
                &[(p[0], y), (p[2], y)],
                if major { 1.5 * sk } else { 1.0 * sk },
                c3(grid_ink, if major { 0.36 } else { 0.18 }),
            );
            if let Some(name) = lbl {
                let cell = fit_cell(name, rail_room, rail_cell * 0.9);
                text_right(pixmap, name, rail_right, y, cell, c3(dim_ink, 0.78));
            }
        }
    } else if !velocity {
        let low = view.pool.pitch[0];
        let room = if n > 1 { ph / (n - 1) as f32 } else { ph };
        for i in 0..n {
            let y = py(view.level(i as i32));
            let pitch = view.pool.pitch[i];
            let octave = i > 0 && (pitch - low).is_multiple_of(12);
            stroke_line(
                pixmap,
                &[(p[0], y), (p[2], y)],
                if octave { 1.8 * sk } else { 1.2 * sk },
                c3(grid_ink, if octave { 0.55 } else { 0.28 } * live),
            );
            if octave || i == 0 || i == n - 1 || room >= 8.5 * rail_cell {
                let name = note_name(pitch);
                let cell = fit_cell(&name, rail_room, rail_cell);
                text_right(pixmap, &name, rail_right, y, cell, c3(dim_ink, 0.92));
            }
        }
    }
    if velocity {
        for pct in [100.0f64, 50.0, 0.0] {
            let y = py(pct / 100.0);
            stroke_line(
                pixmap,
                &[(p[0], y), (p[2], y)],
                1.2 * sk,
                c3(ivory_ink, 0.16),
            );
            let t = format!("{pct:.0}%");
            text_right(
                pixmap,
                &t,
                rail_right,
                y,
                fit_cell(&t, rail_room, rail_cell),
                c3(ivory_ink, 0.8),
            );
        }
    }

    // Where each step starts; the beats stronger.
    let (num, den) = RATE_BEATS[view.settings.rate.min(8)];
    let beats = f64::from(num) / f64::from(den);
    for i in 0..total {
        let x = px(view.phase(i));
        let b = i as f64 * beats;
        let beat = (b - b.round()).abs() < 1e-6;
        stroke_line(
            pixmap,
            &[(x, p[1]), (x, p[3])],
            if beat { 1.5 * sk } else { 1.0 * sk },
            c3(grid_ink, if beat { 0.42 } else { 0.18 } * live),
        );
    }

    // The playhead: the column of the step sounding.
    let seq = model.sequence;
    let playing = seq
        .step
        .filter(|_| seq.running && model.params.on)
        .map(|s| s as usize)
        .filter(|s| *s < total);
    if let Some(s) = playing {
        let (x0, x1) = (px(view.phase(s)), px(view.cell_end(s)));
        fill_rect(
            pixmap,
            x0,
            p[1],
            x1 - x0,
            ph,
            finish.map_or(rgba(255, 150, 40, 0.10), |f| f.glow(26)),
        );
        stroke_line(
            pixmap,
            &[(x0, p[1]), (x0, p[3])],
            6.0 * sk,
            finish.map_or(rgba(255, 150, 40, 0.22), |f| f.glow(56)),
        );
        stroke_line(
            pixmap,
            &[(x0, p[1]), (x0, p[3])],
            2.0 * sk,
            c3(hot_ink, 0.95),
        );
    }
    if let Some(h) = ui.hovered_step.filter(|h| *h < total) {
        let (x0, x1) = (px(view.phase(h)), px(view.cell_end(h)));
        fill_rect(
            pixmap,
            x0,
            p[1],
            x1 - x0,
            ph,
            finish.map_or(rgba(255, 230, 190, 0.04), |f| c3(f.text.into(), 0.04)),
        );
    }

    // The contour: the drawn points, or the algorithm's corners.
    let corners = view.vertices();
    let contour: Vec<(f64, f64)> = if view.drawn() {
        let mut shown: Vec<At> = model
            .records
            .pitch_points
            .iter()
            .map(|q| view.shown(ArpLayer::Pitch, q))
            .collect();
        shown.sort_by(|a, b| a.x.total_cmp(&b.x));
        shown.iter().map(|a| (a.x, a.y)).collect()
    } else {
        corners.iter().map(|c| (c.1, c.2)).collect()
    };
    let quiet = if velocity { 0.45 } else { 1.0 } * live;
    if !contour.is_empty() {
        let pts: Vec<(f32, f32)> = contour.iter().map(|(x, y)| (px(*x), py(*y))).collect();
        let mut area = pts.clone();
        area.push((p[2], p[3]));
        area.push((p[0], p[3]));
        if let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied()) {
            // Hold the ends flat to the plot's edges.
            area.insert(0, (p[0], first.1));
            area.insert(area.len() - 2, (p[2], last.1));
        }
        fill_poly(pixmap, &area, c3(amber_ink, 0.07 * quiet));
        stroke_line(pixmap, &pts, 11.0 * sk, c3(amber_ink, 0.12 * quiet));
        stroke_line(pixmap, &pts, 5.5 * sk, c3(amber_ink, 0.22 * quiet));
        stroke_line(pixmap, &pts, 2.2 * sk, c3(amber_ink, 0.95 * quiet));
    }

    // What plays: when keys are held, glowing quantized bars on the live pitch collection;
    // when no keys are held, subtle sampling ticks along the continuous curve.
    if view.preview {
        if !velocity {
            for i in 0..total {
                if v.kind(i as i64) != StepKind::Note {
                    continue;
                }
                let x_phase = view.phase(i);
                let y_val = if view.drawn() {
                    let gx = i as f64 / total as f64;
                    let sx = if view.settings.pitch_reverse {
                        1.0 - gx
                    } else {
                        gx
                    };
                    let mut raw = 0.5;
                    let pts = &model.records.pitch_points;
                    if let Some(last) = pts.last() {
                        raw = last.y;
                        for w in pts.windows(2) {
                            if sx <= w[1].x {
                                let dx = w[1].x - w[0].x;
                                raw = if dx.abs() < 1e-12 {
                                    w[1].y
                                } else {
                                    w[0].y + (w[1].y - w[0].y) * (sx - w[0].x) / dx
                                };
                                break;
                            }
                        }
                    }
                    if view.settings.pitch_invert {
                        1.0 - raw
                    } else {
                        raw
                    }
                } else {
                    view.level(v.rank_for(i as i64).max(0))
                };
                circle(
                    pixmap,
                    px(x_phase),
                    py(y_val.clamp(0.0, 1.0)),
                    3.2 * sk,
                    Some(c3(amber_ink, 0.55)),
                    None,
                );
            }
        }
    } else {
        for i in 0..total {
            if v.kind(i as i64) != StepKind::Note {
                continue;
            }
            let rank = v.rank_for(i as i64);
            if rank < 0 {
                continue;
            }
            let (start, end) = (view.phase(i), view.end(i));
            let (x0, x1) = (px(start), px(end).max(px(start) + 3.0 * sk));
            let y = py(view.level(rank));
            let hot = playing == Some(i);
            let hovered = ui.hovered_step == Some(i);
            let strength = (0.35 + 0.65 * v.velocity_at(i as i64) as f32 / 100.0) * quiet;
            let core = if hot || hovered { hot_ink } else { amber_ink };
            fill_rrect(
                pixmap,
                x0 - 2.0 * sk,
                y - 7.0 * sk,
                x1 - x0 + 4.0 * sk,
                14.0 * sk,
                6.0 * sk,
                c3(amber_ink, if hot { 0.35 } else { 0.14 } * strength),
            );
            fill_rrect(
                pixmap,
                x0,
                y - 3.5 * sk,
                x1 - x0,
                7.0 * sk,
                3.0 * sk,
                c3(core, if hot { 1.0 } else { strength }),
            );
        }
    }

    let handle = |pix: &mut Pixmap, at: At, on: bool, filled: bool, ink: (u8, u8, u8)| {
        let r = if on { 8.5 } else { 6.5 } * sk;
        let (x, y) = (px(at.x), py(at.y));
        circle(
            pix,
            x,
            y,
            r + 5.0 * sk,
            Some(c3(ink, if on { 0.25 } else { 0.10 })),
            None,
        );
        circle(
            pix,
            x,
            y,
            r,
            Some(if filled {
                c3(ink, 1.0)
            } else {
                rgba(10, 9, 8, 1.0)
            }),
            Some((c3(ink, 1.0), 2.4 * sk)),
        );
    };
    if velocity {
        // Each step's velocity, the contour that gives them, and its points.
        for i in 0..total {
            let rest = v.kind(i as i64) != StepKind::Note;
            circle(
                pixmap,
                px(view.phase(i)),
                py(f64::from(v.velocity_at(i as i64)) / 100.0),
                if rest { 3.0 } else { 4.6 } * sk,
                Some(c3(ivory_ink, if rest { 0.4 } else { 1.0 })),
                None,
            );
        }
        let mut shown: Vec<(i64, At)> = model
            .records
            .velocity_points
            .iter()
            .map(|q| (q.id, view.shown(ArpLayer::Velocity, q)))
            .collect();
        shown.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let flat = if view.settings.velocity_invert {
            0.01
        } else {
            1.0
        };
        let curve: Vec<(f32, f32)> = if shown.is_empty() {
            vec![(px(0.0), py(flat)), (px(1.0), py(flat))]
        } else {
            shown.iter().map(|(_, a)| (px(a.x), py(a.y))).collect()
        };
        stroke_line(pixmap, &curve, 7.0 * sk, c3(ivory_ink, 0.12));
        stroke_line(pixmap, &curve, 2.4 * sk, c3(ivory_ink, 0.95));
        for (id, at) in shown {
            let on = ui.point == Some(id) || hover == Some(ArpHover::Point(id));
            handle(pixmap, at, on, on, ivory_ink);
        }
    } else if view.drawn() {
        for q in &model.records.pitch_points {
            let at = view.shown(ArpLayer::Pitch, q);
            let on = ui.point == Some(q.id) || hover == Some(ArpHover::Point(q.id));
            handle(pixmap, at, on, on, amber_ink);
        }
    } else {
        // The algorithm's corners; a step whose pitch was set by hand is filled.
        for (step, x, level) in &corners {
            let Some(i) = *step else { continue };
            let source = v.source_step(i as i64);
            let edited = model.records.pitch_edits[source].is_some();
            handle(
                pixmap,
                At { x: *x, y: *level },
                ui.step == Some(source),
                edited,
                amber_ink,
            );
        }
        for i in 0..total {
            let source = v.source_step(i as i64);
            let rank = v.rank_for(i as i64);
            let corner = corners.iter().any(|c| c.0 == Some(i));
            if model.records.pitch_edits[source].is_some() && !corner && rank >= 0 {
                handle(
                    pixmap,
                    At {
                        x: view.phase(i),
                        y: view.level(rank),
                    },
                    ui.step == Some(source),
                    true,
                    amber_ink,
                );
            }
        }
    }

    // Corner legends, on the glass strip above the plot.
    let legend = 1.55 * sk;
    let ly = m.legend_y.map_or(p[1] - 12.0 * sk, |y| y + oy);
    let mode = match (ui.layer, ui.draw) {
        (ArpLayer::Pitch, false) => "PITCH",
        (ArpLayer::Pitch, true) => "PITCH  DRAW",
        (ArpLayer::Velocity, false) => "VELOCITY",
        (ArpLayer::Velocity, true) => "VELOCITY  DRAW",
    };
    text_at(
        pixmap,
        mode,
        p[0] + 16.0 * sk,
        ly - 3.5 * legend,
        legend,
        c3(dim_ink, 0.7),
    );
    if view.preview {
        let t = if ui.draw {
            "HOLD KEYS TO PLAY - FREEHAND CONTOUR"
        } else {
            "HOLD KEYS TO PLAY - FREE CONTOUR"
        };
        text_right(pixmap, t, p[2] - 16.0 * sk, ly, legend, c3(dim_ink, 0.78));
    } else if !model.params.on {
        text_right(
            pixmap,
            "ARP OFF (HOLDING LIVE KEYS)",
            p[2] - 16.0 * sk,
            ly,
            legend,
            c3(dim_ink, 0.78),
        );
    }
}

fn draw_arp_steps(
    pixmap: &mut Pixmap,
    assets: &ArpPanelAssets,
    ui: &ArpUiState,
    model: &ArpModel<'_>,
    view: &ArpView<'_>,
    sk: f32,
    finish: Option<crate::panel::wave4::Finish>,
) {
    let amber_ink = finish.map_or(AMBER, |f| f.lamp.into());
    let dim_ink = finish.map_or(DIM, |f| f.muted().into());
    let hot_ink = finish.map_or(HOT, |f| {
        crate::panel::wave4::blend(f.lamp, [255; 3], 0.6).into()
    });
    let (ox, oy) = (ui.origin[0], ui.origin[1]);
    let m = &assets.manifest;
    let p = [m.plot[0] + ox, m.plot[2] + ox];
    let s = [m.steps[1] + oy, m.steps[3] + oy];
    let pw = p[1] - p[0];
    let v = view.view();
    let total = view.total();
    let seq = model.sequence;
    let playing = seq
        .step
        .filter(|_| seq.running && model.params.on)
        .map(|s| s as usize);
    let gap = if total > 32 { 1.5 } else { 3.0 } * sk;
    let (y, h) = (s[0] + 6.0 * sk, s[1] - s[0] - 12.0 * sk);
    for i in 0..total {
        let x0 = p[0] + view.phase(i) as f32 * pw;
        let x1 = p[0] + view.cell_end(i) as f32 * pw;
        let (x, w) = (x0 + gap, (x1 - x0 - 2.0 * gap).max(2.0));
        let hot = playing == Some(i);
        let hovered = ui.hovered_step == Some(i);
        let kind = v.kind(i as i64);
        fill_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            3.0 * sk,
            if hot {
                finish.map_or(rgba(84, 52, 18, 0.95), |f| f.row(true))
            } else {
                finish.map_or(rgba(20, 19, 18, 0.92), |f| {
                    crate::panel::wave4::paint(f.glass)
                })
            },
        );
        stroke_rrect(
            pixmap,
            x,
            y,
            w,
            h,
            3.0 * sk,
            if hot { 2.0 } else { 1.3 } * sk,
            if hot {
                c3(hot_ink, 1.0)
            } else if hovered {
                c3(dim_ink, 0.8)
            } else {
                finish.map_or(rgba(84, 72, 58, 0.75), |f| c3(f.trim.into(), 0.75))
            },
        );
        if hot {
            fill_rrect(
                pixmap,
                x + 3.0 * sk,
                y + h - 4.5 * sk,
                w - 6.0 * sk,
                2.5 * sk,
                1.2 * sk,
                c3(amber_ink, 1.0),
            );
        }
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        let ink = if hot {
            c3(hot_ink, 1.0)
        } else {
            c3(dim_ink, 0.85)
        };
        match kind {
            StepKind::Note => {
                if view.preview {
                    let lbl = format!("{}", i + 1);
                    let cell = fit_cell(&lbl, w - 6.0 * sk, 2.2 * sk);
                    if cell >= 0.9 * sk {
                        text_centered(pixmap, &lbl, cx, cy, cell, c3(dim_ink, 0.65));
                    }
                } else if let Some(note) = view.sounding(i) {
                    let name = note_name(note);
                    // 7 rows of 2.6 sk cells: ~29 px names in the 63 px tiles.
                    let cell = fit_cell(&name, w - 6.0 * sk, 2.6 * sk);
                    if cell >= 0.9 * sk {
                        let col = if hot {
                            c3(hot_ink, 1.0)
                        } else {
                            rgba(236, 196, 140, 0.92)
                        };
                        text_centered(pixmap, &name, cx, cy, cell, col);
                    }
                }
            }
            StepKind::Rest => {
                let d = (w * 0.18).min(9.0 * sk);
                stroke_line(pixmap, &[(cx - d, cy - d), (cx + d, cy + d)], 2.2 * sk, ink);
                stroke_line(pixmap, &[(cx - d, cy + d), (cx + d, cy - d)], 2.2 * sk, ink);
            }
            StepKind::Tie => {
                let half = (w * 0.5 - 4.0 * sk).min(20.0 * sk).max(2.0);
                let mut pb = PathBuilder::new();
                pb.move_to(cx - half, cy + 4.5 * sk);
                pb.quad_to(cx, cy - 10.0 * sk, cx + half, cy + 4.5 * sk);
                if let Some(path) = pb.finish() {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.set_color(ink);
                    let st = Stroke {
                        width: 2.2 * sk,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    };
                    pixmap.stroke_path(&path, &paint, &st, Transform::identity(), None);
                }
            }
        }
    }
}

// =========================================================================================
// Tests
// =========================================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;
    /// A sixteenth at 120 BPM, in frames.
    const STEP: usize = 6000;

    fn on_params() -> ArpParamsValues {
        ArpParamsValues {
            on: true,
            shape: Shape::Up as usize,
            auto_steps: true,
            octaves: 1,
            gate: 50.0,
            ..ArpParamsValues::default()
        }
    }

    fn key_on(offset: u32, note: u8) -> ArpInputEvent {
        ArpInputEvent {
            offset,
            kind: ArpInputKind::NoteOn {
                note,
                velocity: 0.8,
                channel: 0,
            },
        }
    }

    fn key_off(offset: u32, note: u8) -> ArpInputEvent {
        ArpInputEvent {
            offset,
            kind: ArpInputKind::NoteOff { note, channel: 0 },
        }
    }

    fn pedal(offset: u32, down: bool) -> ArpInputEvent {
        ArpInputEvent {
            offset,
            kind: ArpInputKind::Sustain(down),
        }
    }

    /// Runs `frames` frames in blocks of 512, giving `input` (absolute frames) to the blocks
    /// they fall in; returns every note with its absolute frame.
    fn run(
        stage: &mut ArpStage,
        params: &ArpParamsValues,
        start: usize,
        frames: usize,
        input: &[(usize, ArpInputKind)],
    ) -> Vec<(usize, ArpNoteEvent)> {
        let mut all = Vec::new();
        let mut out = Vec::with_capacity(1024);
        let mut at = start;
        while at < start + frames {
            let n = 512.min(start + frames - at);
            let block: Vec<ArpInputEvent> = input
                .iter()
                .filter(|(f, _)| *f >= at && *f < at + n)
                .map(|(f, k)| ArpInputEvent {
                    offset: (f - at) as u32,
                    kind: *k,
                })
                .collect();
            out.clear();
            stage.process_block(SR, ArpTransport::default(), n, params, &block, &mut out);
            all.extend(out.iter().map(|e| (at + e.offset as usize, *e)));
            at += n;
        }
        all
    }

    fn ons(events: &[(usize, ArpNoteEvent)]) -> Vec<u8> {
        events
            .iter()
            .filter(|(_, e)| e.on)
            .map(|(_, e)| e.note)
            .collect()
    }

    fn balanced(events: &[(usize, ArpNoteEvent)]) -> bool {
        let mut count = [0i32; 128];
        for (_, e) in events {
            count[usize::from(e.note)] += if e.on { 1 } else { -1 };
            if count[usize::from(e.note)] < 0 {
                return false;
            }
        }
        count.iter().all(|c| *c == 0)
    }

    fn chord(at: usize) -> Vec<(usize, ArpInputKind)> {
        [48u8, 52, 55]
            .iter()
            .map(|n| (at, key_on(0, *n).kind))
            .collect()
    }

    #[test]
    fn up_down_and_up_down_shapes_play_the_chord_in_order() {
        for (shape, want) in [
            (0usize, vec![48u8, 52, 55, 48, 52, 55]),
            (1, vec![55, 52, 48, 55, 52, 48]),
            (2, vec![48, 52, 55, 52, 48, 52]),
        ] {
            let mut stage = ArpStage::new(SR);
            let params = ArpParamsValues {
                shape,
                ..on_params()
            };
            let ev = run(&mut stage, &params, 0, 6 * STEP - 100, &chord(0));
            assert_eq!(ons(&ev), want, "shape {}", SHAPE_NAMES[shape]);
            // Step 1 sounds at the first key's frame; the rest a sixteenth apart.
            let frames: Vec<usize> = ev.iter().filter(|(_, e)| e.on).map(|(f, _)| *f).collect();
            assert_eq!(frames[..3], [0, STEP, 2 * STEP]);
            // Each note ends at its gate (50 % of a step).
            let first_off = ev.iter().find(|(_, e)| !e.on).expect("an end").0;
            assert_eq!(first_off, STEP / 2);
        }
    }

    #[test]
    fn a_chord_across_two_octaves_climbs_both() {
        let mut stage = ArpStage::new(SR);
        let params = ArpParamsValues {
            octaves: 2,
            ..on_params()
        };
        let ev = run(&mut stage, &params, 0, 6 * STEP - 100, &chord(0));
        assert_eq!(ons(&ev), [48, 52, 55, 60, 64, 67]);
        let seq = stage.watch().read();
        assert!(seq.running);
        assert_eq!(seq.total, 6);
        assert_eq!(seq.step, Some(5));
        assert!(seq.keys.contains(48) && seq.keys.contains(55) && !seq.keys.contains(60));
    }

    #[test]
    fn hold_latches_the_chord_until_a_new_one() {
        let mut stage = ArpStage::new(SR);
        let params = ArpParamsValues {
            hold: true,
            ..on_params()
        };
        let mut input = chord(0);
        for n in [48u8, 52, 55] {
            input.push((STEP / 3, key_off(0, n).kind));
        }
        // A new key after all were let go replaces the latched chord.
        input.push((6 * STEP + 10, key_on(0, 60).kind));
        let ev = run(&mut stage, &params, 0, 8 * STEP, &input);
        let before: Vec<u8> = ev
            .iter()
            .filter(|(f, e)| e.on && *f < 6 * STEP)
            .map(|(_, e)| e.note)
            .collect();
        assert_eq!(before, [48, 52, 55, 48, 52, 55], "latched after release");
        let after: Vec<u8> = ev
            .iter()
            .filter(|(f, e)| e.on && *f > 6 * STEP)
            .map(|(_, e)| e.note)
            .collect();
        assert_eq!(after, [60, 60], "the new key alone");
        // Without HOLD the same release stops it.
        let mut stage = ArpStage::new(SR);
        let ev = run(&mut stage, &on_params(), 0, 6 * STEP, &input[..6]);
        assert_eq!(ons(&ev), [48]);
        assert!(balanced(&ev));
    }

    #[test]
    fn the_sustain_pedal_holds_released_keys_until_it_lifts() {
        let mut stage = ArpStage::new(SR);
        let mut input = vec![(0, pedal(0, true).kind)];
        input.extend(chord(0));
        for n in [48u8, 52, 55] {
            input.push((STEP / 3, key_off(0, n).kind));
        }
        input.push((4 * STEP + 100, pedal(0, false).kind));
        let ev = run(&mut stage, &on_params(), 0, 7 * STEP, &input);
        assert_eq!(
            ons(&ev),
            [48, 52, 55, 48, 52],
            "held by the pedal, then stopped"
        );
        assert!(balanced(&ev));
        assert!(!stage.watch().read().running);
        assert!(!stage.any_sounding());
    }

    #[test]
    fn turning_the_arpeggiator_off_ends_every_note_it_was_sounding() {
        let mut stage = ArpStage::new(SR);
        // Gate 150 %: a note always sounds (overlapping the next).
        let params = ArpParamsValues {
            gate: 150.0,
            ..on_params()
        };
        let mut ev = run(&mut stage, &params, 0, 2 * STEP + 3000, &chord(0));
        assert!(stage.any_sounding());
        let off = ArpParamsValues {
            on: false,
            ..params
        };
        let mut out = Vec::with_capacity(1024);
        stage.process_block(SR, ArpTransport::default(), 512, &off, &[], &mut out);
        // The ends come first, at offset 0; then the keys still held sound as played.
        let ends: Vec<&ArpNoteEvent> = out.iter().filter(|e| !e.on).collect();
        assert!(!ends.is_empty() && ends.iter().all(|e| e.offset == 0));
        let first_on = out.iter().position(|e| e.on).expect("the held keys");
        assert!(out[..first_on].iter().all(|e| !e.on));
        assert_eq!(
            out[first_on..].iter().map(|e| e.note).collect::<Vec<_>>(),
            [48, 52, 55]
        );
        let base = 2 * STEP + 3000;
        ev.extend(out.iter().map(|e| (base, *e)));
        // Let go of the keys: the pass-through ends them too; nothing is left sounding.
        let release: Vec<(usize, ArpInputKind)> = [48u8, 52, 55]
            .iter()
            .map(|n| (base + 600, key_off(0, *n).kind))
            .collect();
        ev.extend(run(&mut stage, &off, base + 512, 2000, &release));
        assert!(balanced(&ev), "no stuck note");
        assert!(!stage.any_sounding());
        assert!(!stage.watch().read().running);
    }

    #[test]
    fn turning_it_on_hands_the_held_keys_to_the_kernel() {
        let mut stage = ArpStage::new(SR);
        let off = ArpParamsValues {
            on: false,
            ..on_params()
        };
        let mut ev = run(&mut stage, &off, 0, 1024, &chord(0));
        assert_eq!(ons(&ev), [48, 52, 55], "a pass-through while off");
        ev.extend(run(&mut stage, &on_params(), 1024, 2 * STEP, &[]));
        let arp: Vec<u8> = ev[6..]
            .iter()
            .filter(|(_, e)| e.on)
            .map(|(_, e)| e.note)
            .collect();
        assert_eq!(arp, [48, 52]);
        // The pass-through notes ended at the switch.
        assert_eq!(ev[3..6].iter().filter(|(_, e)| !e.on).count(), 3);
    }

    #[test]
    fn all_notes_off_ends_everything_mid_block_and_clears_the_latch() {
        let mut stage = ArpStage::new(SR);
        let params = ArpParamsValues {
            hold: true,
            gate: 150.0,
            ..on_params()
        };
        let mut input = chord(0);
        input.push((STEP + 777, ArpInputKind::AllNotesOff));
        let ev = run(&mut stage, &params, 0, 4 * STEP, &input);
        assert_eq!(ons(&ev), [48, 52]);
        assert!(balanced(&ev));
        let last = ev
            .iter()
            .filter(|(_, e)| !e.on)
            .map(|(f, _)| *f)
            .max()
            .unwrap_or(0);
        assert_eq!(last, STEP + 777);
        assert!(!stage.watch().read().running);
    }

    #[test]
    fn the_convenience_calls_queue_for_the_next_block() {
        let mut stage = ArpStage::new(SR);
        stage.note_on(10, 60, 1.0, 0);
        stage.note_on(10, 64, 1.0, 0);
        let mut out = Vec::with_capacity(256);
        stage.process_block(
            SR,
            ArpTransport::default(),
            512,
            &on_params(),
            &[key_on(20, 67)],
            &mut out,
        );
        assert_eq!(
            out.iter()
                .filter(|e| e.on)
                .map(|e| (e.offset, e.note))
                .collect::<Vec<_>>(),
            [(10, 60)]
        );
        stage.all_notes_off(0);
        out.clear();
        stage.process_block(
            SR,
            ArpTransport::default(),
            512,
            &on_params(),
            &[],
            &mut out,
        );
        assert!(out.iter().all(|e| !e.on && e.offset == 0));
        assert!(!stage.any_sounding());
    }

    #[test]
    fn persisted_records_round_trip_and_reach_the_audio_thread() {
        let persisted = PersistedArpRecords::default();
        let g0 = persisted.generation();
        let mut drawn = default_arp_records();
        drawn.set_pitch_preset("zigzag").expect("a preset");
        drawn.step_states[3] = StepKind::Rest;
        drawn.step_states[5] = StepKind::Tie;
        drawn.pitch_edits[2] = Some(0.75);
        let _ = edit_points(
            &mut drawn.velocity_points,
            PointEdit::Add { x: 0.5, y: 0.3 },
            VELOCITY_MIN_Y,
        );
        persisted.set_records(drawn.clone());
        assert!(persisted.generation() > g0);
        let g1 = persisted.generation();
        persisted.set_records(drawn.clone());
        assert_eq!(persisted.generation(), g1, "no change, no new generation");

        // CLAP state: the persistent field's value is the bytes, through serde.
        let bytes = PersistentField::map(&persisted, |b: &Vec<u8>| b.clone());
        assert_eq!(Records::from_bytes(&bytes).expect("bytes"), drawn);
        let json = serde_json::to_string(&bytes).expect("json");
        let back: Vec<u8> = serde_json::from_str(&json).expect("json back");
        let restored = PersistedArpRecords::default();
        PersistentField::set(&restored, back);
        assert_eq!(restored.snapshot(), drawn);
        // Bytes that are not records restore the defaults.
        PersistentField::set(&restored, vec![1, 2, 3]);
        assert_eq!(restored.snapshot(), default_arp_records());
        assert!(persisted.load_bytes(&[9, 9]).is_err());
        assert_eq!(persisted.snapshot(), drawn, "an error changes nothing");

        let mut stage = ArpStage::new(SR);
        assert!(stage.sync_records(&persisted));
        assert_eq!(*stage.records(), drawn);
        assert!(!stage.sync_records(&persisted), "nothing new");
        {
            let _held = persisted.records.lock().expect("lock");
            persisted.gen.fetch_add(1, Ordering::Release);
            assert!(
                !stage.sync_records(&persisted),
                "the editor holds it: try again later"
            );
        }
        assert!(stage.sync_records(&persisted));
    }

    #[test]
    fn records_shape_what_the_stage_plays() {
        let mut stage = ArpStage::new(SR);
        let mut r = Records::default();
        r.step_states[1] = StepKind::Rest;
        assert!(stage.set_records(&r));
        let params = ArpParamsValues {
            auto_steps: false,
            steps: 4,
            ..on_params()
        };
        let ev = run(&mut stage, &params, 0, 8 * STEP - 100, &chord(0));
        // Up over C E G with step 2 a rest (SKIP): C - G C | C - G C.
        assert_eq!(ons(&ev), [48, 55, 48, 48, 55, 48]);
    }

    #[test]
    fn the_watch_reads_back_what_was_published() {
        let watch = ArpWatch::default();
        assert_eq!(watch.read(), Sequence::default());
        let s = Sequence {
            keys: KeySet([1 << 60 | 1 << 3, 1 << 63]),
            down: KeySet([1 << 60, 0]),
            running: true,
            step: Some(63),
            total: 64,
        };
        watch.publish(&s);
        assert_eq!(watch.read(), s);
    }

    #[test]
    fn params_map_to_ohrs_settings() {
        let def = ArpParamsValues::default().to_contour_settings();
        assert_eq!((def.shape, def.octaves, def.steps), (Shape::Drawn, 1, 8));
        let mut p = ArpParamsValues::default();
        p.set(ArpParam::Shape, 7.0);
        p.set(ArpParam::Gate, 400.0);
        p.set(ArpParam::RestsTies, 1.0);
        let s = p.to_contour_settings();
        assert_eq!((s.shape, s.gate, s.wait), (Shape::Drawn, 150.0, true));
        assert_eq!(p.stepped(ArpParam::Shape, 1), 0.0, "wraps");
        assert_eq!(p.stepped(ArpParam::Octaves, -5), 1.0, "stops");
        assert!(p.apply(&ArpAction::ToggleParam(ArpParam::On)));
        assert!(p.on);
        let ids: std::collections::HashSet<&str> = ArpParam::ALL.iter().map(|p| p.id()).collect();
        assert_eq!(ids.len(), 14);
        for q in ArpParam::ALL {
            let (lo, hi, d) = q.range();
            assert!(lo <= d && d <= hi);
            assert_eq!(q.from_normalized(q.normalize(d)), d);
            let from = ArpParamsValues::from_plain(|x| x.range().2);
            assert_eq!(from.get(q), d);
        }
    }

    fn running_model(records: &Records, params: &ArpParamsValues) -> Sequence {
        let mut stage = ArpStage::new(SR);
        stage.set_records(records);
        let _ = run(&mut stage, params, 0, 2 * STEP + 100, &chord(0));
        stage.watch().read()
    }

    #[test]
    fn the_panel_draws_the_live_contour_and_the_step_tiles() {
        let assets = ArpPanelAssets::load();
        assert_eq!((assets.width(), assets.height()), (3840, 900));
        assert!((assets.button_scale() - 1.15).abs() < 1e-6);
        assert_eq!(assets.buttons.len(), 10);
        assert_eq!(assets.wells.len(), 8);
        let mut r = Records::default();
        r.step_states[3] = StepKind::Rest;
        r.step_states[5] = StepKind::Tie;
        let params = ArpParamsValues {
            octaves: 2,
            ..on_params()
        };
        let seq = running_model(&r, &params);
        assert_eq!(seq.step, Some(2));
        let model = ArpModel {
            params: &params,
            records: &r,
            sequence: seq,
        };
        let ui = ArpUiState::default();
        let sk = 3840.0 / 2400.0;
        let mut pix = Pixmap::new(3840, 900).expect("pixmap");
        draw_arp_panel(&mut pix, &assets, &ui, &model, sk);

        let m = &assets.manifest;
        let amber = |pix: &Pixmap, r: [f32; 4]| {
            let mut n = 0usize;
            for y in r[1] as u32..r[3] as u32 {
                for x in r[0] as u32..r[2] as u32 {
                    let c = pix.pixel(x, y).expect("pixel").demultiply();
                    if c.red() > 180 && c.green() > 90 && c.blue() < 140 && c.red() > c.blue() + 80
                    {
                        n += 1;
                    }
                }
            }
            n
        };
        let plot = amber(&pix, m.plot);
        let tiles = amber(&pix, m.steps);
        assert!(
            amber(&assets.face, m.plot) < 50,
            "the plate's glass is dark"
        );
        assert!(plot > 20_000, "contour, bars and playhead: {plot} amber px");
        assert!(tiles > 1_000, "step tiles: {tiles} amber px");
        // The playing step's tile is lit, and step 4 (a rest) shows no note name.
        let view = ArpView::of(&model);
        assert_eq!(view.sounding(3), None);
        assert_eq!(view.sounding(5), view.sounding(4));
        assert_eq!(view.sounding(2), Some(55));
        if let Ok(path) = std::env::var("ARP_PNG_OUT") {
            pix.save_png(&path).expect("png");
            // And the velocity layer in DRAW, with no keys (the preview chord), off.
            let mut r2 = r.clone();
            let _ = press_point(&mut r2, ArpLayer::Velocity, None, At { x: 0.5, y: 0.35 });
            let p2 = ArpParamsValues {
                on: false,
                shape: 7,
                ..params
            };
            let m2 = ArpModel {
                params: &p2,
                records: &r2,
                sequence: Sequence::default(),
            };
            let ui2 = ArpUiState {
                layer: ArpLayer::Velocity,
                draw: true,
                ..ArpUiState::default()
            };
            let mut pix2 = Pixmap::new(3840, 900).expect("pixmap");
            draw_arp_panel(&mut pix2, &assets, &ui2, &m2, sk);
            pix2.save_png(path.replace(".png", "-velocity.png"))
                .expect("png");
            let ui3 = ArpUiState::default();
            let mut pix3 = Pixmap::new(3840, 900).expect("pixmap");
            draw_arp_panel(&mut pix3, &assets, &ui3, &m2, sk);
            pix3.save_png(path.replace(".png", "-drawn.png"))
                .expect("png");
        }
    }

    #[test]
    fn pointer_gestures_become_actions() {
        let assets = ArpPanelAssets::load();
        let m = &assets.manifest;
        let params = on_params();
        let records = Records::default();
        let model = ArpModel {
            params: &params,
            records: &records,
            sequence: Sequence::default(),
        };
        let mut ui = ArpUiState {
            origin: [0.0, 1361.0],
            ..ArpUiState::default()
        };
        let oy = ui.origin[1];
        let none = ArpModifiers::default();
        let btn = |id: &str| m.buttons.iter().find(|b| b.id == id).expect("button").pos;
        let well = |id: &str| m.wells.iter().find(|w| w.id == id).expect("well").rect;

        let on = btn("on");
        assert_eq!(
            on_arp_pointer_down(&mut ui, &assets, &model, on[0], on[1] + oy, none),
            Some(ArpAction::ToggleParam(ArpParam::On))
        );
        let vel = btn("layer_velocity");
        assert_eq!(
            on_arp_pointer_down(&mut ui, &assets, &model, vel[0], vel[1] + oy, none),
            Some(ArpAction::Ui)
        );
        assert_eq!(ui.layer, ArpLayer::Velocity);
        let inv = btn("invert");
        assert_eq!(
            on_arp_pointer_down(&mut ui, &assets, &model, inv[0], inv[1] + oy, none),
            Some(ArpAction::ToggleParam(ArpParam::VelInvert))
        );
        let wait = btn("wait");
        assert_eq!(
            on_arp_pointer_down(&mut ui, &assets, &model, wait[0], wait[1] + oy, none),
            Some(ArpAction::SetParam {
                param: ArpParam::RestsTies,
                value: 1.0
            })
        );
        let shape = well("shape");
        assert_eq!(
            on_arp_pointer_down(
                &mut ui,
                &assets,
                &model,
                shape[2] - 10.0,
                shape[1] + oy + 20.0,
                none
            ),
            Some(ArpAction::StepParam {
                param: ArpParam::Shape,
                delta: 1
            })
        );
        assert_eq!(
            on_arp_pointer_down(
                &mut ui,
                &assets,
                &model,
                shape[0] + 10.0,
                shape[1] + oy + 20.0,
                none
            ),
            Some(ArpAction::StepParam {
                param: ArpParam::Shape,
                delta: -1
            })
        );
        // GATE: a vertical drag, between gestures.
        let gate = well("gate");
        let (gx, gy) = ((gate[0] + gate[2]) * 0.5, (gate[1] + gate[3]) * 0.5 + oy);
        assert_eq!(
            on_arp_pointer_down(&mut ui, &assets, &model, gx, gy, none),
            Some(ArpAction::BeginGesture(ArpParam::Gate))
        );
        match on_arp_pointer_move(&mut ui, &assets, &model, gx, gy - 80.0, none) {
            Some(ArpAction::DragParam {
                param: ArpParam::Gate,
                value,
            }) => {
                assert!(
                    (value - (50.0 + 80.0 * 140.0 / 320.0)).abs() < 0.6,
                    "{value}"
                )
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            on_arp_pointer_up(&mut ui),
            Some(ArpAction::EndGesture(ArpParam::Gate))
        );
        // PATTERN steps the drawn preset and switches SHAPE -> DRAWN when on an algorithmic shape.
        let pat = well("pattern");
        match on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            pat[2] - 10.0,
            pat[1] + oy + 20.0,
            none,
        ) {
            Some(ArpAction::SetParamAndRecords {
                param: ArpParam::Shape,
                value,
                records: r,
            }) => {
                assert_eq!(value as usize, Shape::Drawn as usize);
                assert_eq!(r.pitch_preset, "rise");
            }
            other => panic!("{other:?}"),
        }
        // A step tile: a rest; with shift, a tie. (No keys: the preview chord, C3 E3 G3 over
        // one octave, three steps.)
        let s = m.steps;
        let p = m.plot;
        assert_eq!(ArpView::of(&model).total(), 3);
        let tile_x = p[0] + (p[2] - p[0]) * (1.5 / 3.0);
        match on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            tile_x,
            (s[1] + s[3]) * 0.5 + oy,
            none,
        ) {
            Some(ArpAction::UpdateRecords(r)) => assert_eq!(r.step_states[1], StepKind::Rest),
            other => panic!("{other:?}"),
        }
        let shift = ArpModifiers {
            shift: true,
            ..none
        };
        match on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            tile_x,
            (s[1] + s[3]) * 0.5 + oy,
            shift,
        ) {
            Some(ArpAction::UpdateRecords(r)) => assert_eq!(r.step_states[1], StepKind::Tie),
            other => panic!("{other:?}"),
        }
        // The velocity layer: a press on the plot adds a point (from a flat 100 % line), a
        // drag moves it.
        let (vx, vy) = (p[0] + (p[2] - p[0]) * 0.5, p[1] + (p[3] - p[1]) * 0.7 + oy);
        let r1 = match on_arp_pointer_down(&mut ui, &assets, &model, vx, vy, none) {
            Some(ArpAction::UpdateRecords(r)) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(r1.velocity_points.len(), 3);
        let model1 = ArpModel {
            records: &r1,
            ..model
        };
        match on_arp_pointer_move(&mut ui, &assets, &model1, vx + 40.0, vy - 60.0, none) {
            Some(ArpAction::UpdateRecords(r)) => {
                let q = r.velocity_points[1];
                assert!(q.y > r1.velocity_points[1].y && q.x > 0.5);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(on_arp_pointer_up(&mut ui), Some(ArpAction::Ui));
        // Pitch plot click from an algorithmic shape promotes seamlessly to Shape::Drawn and adds a freeform point.
        ui.layer = ArpLayer::Pitch;
        let (ax, ay) = (p[0] + (p[2] - p[0]) * 0.613, p[1] + oy + 20.0);
        let r2 = match on_arp_pointer_down(&mut ui, &assets, &model, ax, ay, none) {
            Some(ArpAction::SetParamAndRecords {
                param: ArpParam::Shape,
                value,
                records,
            }) => {
                assert_eq!(value as usize, Shape::Drawn as usize);
                records
            }
            other => panic!("{other:?}"),
        };
        assert!(r2.pitch_points.iter().any(|pt| (pt.x - 0.613).abs() < 0.01));
        on_arp_pointer_up(&mut ui);
        let alt = ArpModifiers { alt: true, ..none };
        // Drawn: a press near a point takes it; alt takes it away.
        let drawn = ArpParamsValues { shape: 7, ..params };
        let model3 = ArpModel {
            params: &drawn,
            ..model
        };
        let q = records.pitch_points[3];
        let (qx, qy) = (
            p[0] + q.x as f32 * (p[2] - p[0]),
            p[1] + (1.0 - q.y as f32) * (p[3] - p[1]) + oy,
        );
        assert_eq!(
            hit_test_arp(&ui, &assets, &model3, qx + 3.0, qy - 3.0),
            Some(ArpHit::Point(q.id))
        );
        match on_arp_pointer_down(&mut ui, &assets, &model3, qx, qy, alt) {
            Some(ArpAction::UpdateRecords(r)) => {
                assert_eq!(r.pitch_points.len(), records.pitch_points.len() - 1);
                assert!(r.pitch_edited);
            }
            other => panic!("{other:?}"),
        }
        // The wheel over RATE steps it.
        let rate = well("rate");
        assert_eq!(
            on_arp_scroll(
                &ui,
                &assets,
                &model,
                rate[0] + 30.0,
                rate[1] + oy + 20.0,
                -1.0
            ),
            Some(ArpAction::StepParam {
                param: ArpParam::Rate,
                delta: -1
            })
        );
        assert_eq!(hit_test_arp(&ui, &assets, &model, 5.0, 5.0 + oy), None);
    }

    #[test]
    fn freeform_contour_places_unsnapped_points_and_realizes_over_any_held_chord() {
        let assets = ArpPanelAssets::load();
        let m = &assets.manifest;
        let params = ArpParamsValues {
            on: true,
            ..ArpParamsValues::default()
        };
        assert_eq!(params.shape, Shape::Drawn as usize);
        let records = default_arp_records();
        assert_eq!(records.pitch_preset, "rise");

        // 1. Default straight diagonal (0,0)->(1,1) realized over C-D-E-F-G ascends across all 5 notes
        let mut stage = ArpStage::new(SR);
        stage.set_records(&records);
        let cdefg = [60u8, 62, 64, 65, 67];
        let input: Vec<(usize, ArpInputKind)> = cdefg
            .iter()
            .map(|&n| {
                (
                    0usize,
                    ArpInputKind::NoteOn {
                        note: n,
                        velocity: 0.8,
                        channel: 0,
                    },
                )
            })
            .collect();
        let ev = run(&mut stage, &params, 0, 8 * STEP, &input);
        let notes = ons(&ev);
        assert_eq!(notes.len(), 8);
        assert_eq!(notes[0], 60, "starts on lowest held note C4");
        assert_eq!(*notes.last().unwrap(), 67, "reaches highest held note G4");
        assert!(
            notes.windows(2).all(|w| w[0] <= w[1]),
            "monotonically ascending: {notes:?}"
        );
        for n in cdefg {
            assert!(notes.contains(&n), "must realize {n} in {notes:?}");
        }

        // 2. Clicking anywhere on the graph places a free, UNSNAPPED (x, y) point (not grid-snapped!)
        let model = ArpModel {
            params: &params,
            records: &records,
            sequence: stage.sequence(),
        };
        let mut ui = ArpUiState::default();
        let plot = m.plot;
        let click_x = plot[0] + (plot[2] - plot[0]) * 0.317;
        let click_y = plot[1] + (plot[3] - plot[1]) * (1.0 - 0.631);
        let act = on_arp_pointer_down(
            &mut ui,
            &assets,
            &model,
            click_x,
            click_y,
            ArpModifiers::default(),
        );
        let Some(ArpAction::UpdateRecords(next_r)) = act else {
            panic!("expected UpdateRecords on freeform point add, got {act:?}");
        };
        let added = next_r
            .pitch_points
            .iter()
            .find(|pt| (pt.x - 0.317).abs() < 0.005)
            .expect("point placed at exact unsnapped x");
        assert!(
            (added.y - 0.631).abs() < 0.005,
            "point placed at exact unsnapped y: {:?}",
            added
        );

        // 3. Even when ARP is OFF, held MIDI keys are published live to ArpWatch
        let mut off_stage = ArpStage::new(SR);
        let off_params = ArpParamsValues::default();
        let mut out = Vec::with_capacity(64);
        off_stage.process_block(
            SR,
            ArpTransport::default(),
            512,
            &off_params,
            &[key_on(0, 62), key_on(0, 69)],
            &mut out,
        );
        let seq = off_stage.sequence();
        assert!(!seq.running);
        assert!(seq.keys.contains(62) && seq.keys.contains(69));
    }
}
