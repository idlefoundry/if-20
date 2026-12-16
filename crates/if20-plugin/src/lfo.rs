#![allow(clippy::field_reassign_with_default, clippy::too_many_arguments)]
//! IF-20's LFO drawer: four CA-72-style LFOs (CA-72 `crates/ca72-plugin/src/lfo.rs`, its
//! `05-lfo.png` page) in the MS-20 4K Cycles chassis (`vst-pack/lfo-face-3d.png`, built by
//! `ms20-3d-ui/blender/build_lfo_panel.py`).
//!
//! - **Model** ([`LfoWave`], [`LfoMode`], [`LfoDivision`], [`LfoSettings`], [`LfoModTarget`]):
//!   CA-72's six WAVEFORM legends to the sample (the shark tooth up over 14/22 of its cycle,
//!   WIDE 30 %, NARROW 17.9 %, CONTINUOUS morphing on to a 6.4 % floor), its 18 divisions, its
//!   RATE range (0.01..50 Hz, skew 0.2) and its FADE law (10 t^3 s either side of OFF).
//! - **Routing** ([`LfoPatch`]): up to [`MAX_ASSIGNS_PER_LFO`] `(target, depth)` slots per LFO,
//!   each one atomic word, so the audio thread reads without locks; [`SavedLfoPatch`] is the
//!   serde form for presets / DAW sessions.
//! - **Engine** ([`LfoBank`]): 4 shared generators plus one per voice (up to [`MAX_VOICES`]) for
//!   MONO off, ON's 10 ms mute fade, FADE in / out, FREE (host-locked when SYNC), RETRIG and
//!   ENV one-shot. Fixed-size state only: no allocation on the audio thread.
//! - **Scope** ([`LfoScope`]): lock-free `(phase, value, active)` per LFO, published by the
//!   bank about 60 times a second.
//! - **Renderer** ([`LfoPanelAssets`], [`draw_lfo_panel`], [`draw_knob_mod_rings`],
//!   [`draw_lfo_drag_cord`]): everything in 4K panel pixels (3840 wide), like `output_panel.rs`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiny_skia::{
    BlendMode, Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke,
    Transform,
};

use ms20::hi::patchbay::InJack;

use crate::panel::{draw_text_5x7, draw_text_5x7_centered, fill_rrect, slice_atlas};

pub const LFO_MANIFEST_JSON: &str = include_str!("../vst-pack/lfo-manifest.json");
pub const LFO_FACE_PNG: &[u8] = include_bytes!("../vst-pack/lfo-face-3d.png");
pub const ILLUM_BTN_XS_PNG: &[u8] = include_bytes!("../vst-pack/illum-btn-xs-atlas.png");
pub const KNOB_SMALL_PNG: &[u8] = include_bytes!("../vst-pack/knob-small-atlas.png");

// ---------------------------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------------------------

/// The LFOs.
pub const LFOS: usize = 4;
/// The most knobs one LFO modulates (CA-72's `MOST`).
pub const MAX_ASSIGNS_PER_LFO: usize = 8;
/// Voices that may each run their own LFOs (MONO off).
pub const MAX_VOICES: usize = 20;
/// The depth a fresh drag-and-drop assignment starts at (CA-72's `DEFAULT_DEPTH`).
pub const DEFAULT_DEPTH: f32 = 0.25;
/// Default depth when patching an LFO directly into an MS-20 patchbay input jack (+100% = full ±5 V).
pub const JACK_DEFAULT_DEPTH: f32 = 1.0;
/// MS-20 patchbay nominal peak CV swing in volts at 100% depth (±5 V bipolar, 0..+5 V unipolar).
pub const JACK_CV_VOLTS: f64 = 5.0;
/// RATE's range, Hz.
pub const RATE_HZ: (f32, f32) = (0.01, 50.0);
pub const DEFAULT_RATE_HZ: f32 = 2.0;
/// RATE's dial skew (nih-plug `FloatRange::Skewed` factor, as CA-72's `RATE_RANGE`).
pub const RATE_SKEW: f32 = 0.2;
/// FADE's longest either way, s.
pub const FADE_MAX_SEC: f32 = 10.0;
/// ON's mute fade, s: an LFO switched off ramps to nothing (and back) in a straight line.
pub const MUTE_FADE_SEC: f64 = 0.010;
/// The shark tooth's top, a share of its cycle (its legend's 14 of 22 units).
pub const SHARK_PEAK: f64 = 14.0 / 22.0;
/// CONTINUOUS: the rectangle's narrowest width bias (CA-72 `voice::RECT_FLOOR`).
pub const RECT_FLOOR: f64 = -3.45;
pub const RECT_STEPS: f64 = 2.0 + (-RECT_FLOOR - 2.5);
/// CONTINUOUS WAVEFORM's whole travel: TRIANGLE (0) .. NARROW (5) .. floor (5.95).
pub const SHAPE_PLACES: f64 = 3.0 + RECT_STEPS;
/// How often [`LfoBank`] publishes to an [`LfoScope`], Hz.
pub const SCOPE_FPS: f64 = 60.0;
/// ENV's hold point: its cycle's last value, just short of the next cycle's start.
const ENV_END: f64 = 1.0 - 1e-9;

/// Each LFO's CRT phosphor: amber, emerald, electric blue, crimson.
pub const PHOSPHOR: [[u8; 3]; LFOS] = [
    [255, 174, 56],
    [64, 224, 136],
    [88, 178, 255],
    [255, 84, 72],
];

// ---------------------------------------------------------------------------------------------
// Waveforms
// ---------------------------------------------------------------------------------------------

/// WAVEFORM's six legends, in the switch's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LfoWave {
    #[default]
    Triangle,
    Skewed,
    Sawtooth,
    Square,
    WidePulse,
    NarrowPulse,
}

impl LfoWave {
    pub const ALL: [LfoWave; 6] = [
        LfoWave::Triangle,
        LfoWave::Skewed,
        LfoWave::Sawtooth,
        LfoWave::Square,
        LfoWave::WidePulse,
        LfoWave::NarrowPulse,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> LfoWave {
        Self::ALL[i.min(5)]
    }

    /// Its place along CONTINUOUS's travel (0..5).
    pub fn at(self) -> f64 {
        self.index() as f64
    }

    pub fn label(self) -> &'static str {
        ["TRI", "SHARK", "SAW", "SQUARE", "WIDE", "NARROW"][self.index()]
    }

    /// The stepped switch at dial travel `t` (0..1).
    pub fn from_travel(t: f32) -> LfoWave {
        Self::from_index((t.clamp(0.0, 1.0) * 5.0).round() as usize)
    }
}

/// The rectangle's duty at `at` past SQUARE: 0.5 at SQUARE, 0.30 WIDE, 0.179 NARROW, ~0.064 floor.
pub fn duty(at: f64) -> f64 {
    let x = (at - 3.0).clamp(0.0, RECT_STEPS);
    let b = if x <= 1.0 { -1.5 * x } else { -1.5 - (x - 1.0) };
    if b >= -1.5 {
        0.5 + (b / -1.5) * (0.30 - 0.5)
    } else {
        0.30 + (-1.5 - b) * (0.179 - 0.30)
    }
}

/// Legend `k` (0 TRIANGLE, 1 shark tooth, 2 SAWTOOTH, 3 SQUARE) at `p` (0..1), -1..1.
fn place(k: usize, p: f64) -> f64 {
    match k {
        0 => {
            if p < 0.5 {
                -1.0 + 4.0 * p
            } else {
                3.0 - 4.0 * p
            }
        }
        1 => {
            if p < SHARK_PEAK {
                -1.0 + 2.0 * p / SHARK_PEAK
            } else {
                -(p - SHARK_PEAK) / (1.0 - SHARK_PEAK)
            }
        }
        2 => 2.0 * p - 1.0,
        _ => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

fn shape(at: f64, p: f64) -> f64 {
    let at = at.clamp(0.0, SHAPE_PLACES);
    if at >= 3.0 {
        return if p < duty(at) { 1.0 } else { -1.0 };
    }
    let k = at as usize;
    let f = at - k as f64;
    if f == 0.0 {
        place(k, p)
    } else {
        (1.0 - f) * place(k, p) + f * place(k + 1, p)
    }
}

/// The waveform at `at` (0..[`SHAPE_PLACES`]) at `phase` (cycles), -1..1.
pub fn wave_value(at: f64, phase: f64) -> f64 {
    shape(at, phase - phase.floor())
}

/// As [`wave_value`], REV reading the cycle backwards (`1 - p`: a sawtooth falls).
pub fn wave_read(at: f64, phase: f64, reverse: bool) -> f64 {
    let p = phase - phase.floor();
    shape(at, if reverse { 1.0 - p } else { p })
}

// ---------------------------------------------------------------------------------------------
// Mode, divisions, dial laws
// ---------------------------------------------------------------------------------------------

/// MODE.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LfoMode {
    /// Runs on (SYNC: locked to the host's beat position).
    #[default]
    Free,
    /// Restarts at PHASE on every note.
    Retrig,
    /// Restarts at PHASE on a note, runs one cycle and holds.
    Env,
}

impl LfoMode {
    pub const ALL: [LfoMode; 3] = [LfoMode::Free, LfoMode::Retrig, LfoMode::Env];

    pub fn label(self) -> &'static str {
        match self {
            LfoMode::Free => "FREE",
            LfoMode::Retrig => "RETRIG",
            LfoMode::Env => "ENV",
        }
    }
}

/// CA-72's 18 timed divisions, slow to fast (`timed::DIVISIONS`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LfoDivision {
    FourBars,
    TwoBars,
    Bar,
    HalfDotted,
    WholeTriplet,
    Half,
    QuarterDotted,
    HalfTriplet,
    #[default]
    Quarter,
    EighthDotted,
    QuarterTriplet,
    Eighth,
    SixteenthDotted,
    EighthTriplet,
    Sixteenth,
    ThirtySecondDotted,
    SixteenthTriplet,
    ThirtySecond,
}

impl LfoDivision {
    pub const ALL: [LfoDivision; 18] = [
        LfoDivision::FourBars,
        LfoDivision::TwoBars,
        LfoDivision::Bar,
        LfoDivision::HalfDotted,
        LfoDivision::WholeTriplet,
        LfoDivision::Half,
        LfoDivision::QuarterDotted,
        LfoDivision::HalfTriplet,
        LfoDivision::Quarter,
        LfoDivision::EighthDotted,
        LfoDivision::QuarterTriplet,
        LfoDivision::Eighth,
        LfoDivision::SixteenthDotted,
        LfoDivision::EighthTriplet,
        LfoDivision::Sixteenth,
        LfoDivision::ThirtySecondDotted,
        LfoDivision::SixteenthTriplet,
        LfoDivision::ThirtySecond,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> LfoDivision {
        Self::ALL[i.min(17)]
    }

    /// One cycle's length in quarter notes (4/4 bars).
    pub fn beats(self) -> f64 {
        use LfoDivision::*;
        match self {
            FourBars => 16.0,
            TwoBars => 8.0,
            Bar => 4.0,
            HalfDotted => 3.0,
            WholeTriplet => 8.0 / 3.0,
            Half => 2.0,
            QuarterDotted => 1.5,
            HalfTriplet => 4.0 / 3.0,
            Quarter => 1.0,
            EighthDotted => 0.75,
            QuarterTriplet => 2.0 / 3.0,
            Eighth => 0.5,
            SixteenthDotted => 0.375,
            EighthTriplet => 1.0 / 3.0,
            Sixteenth => 0.25,
            ThirtySecondDotted => 0.1875,
            SixteenthTriplet => 1.0 / 6.0,
            ThirtySecond => 0.125,
        }
    }

    /// The scope's / tooltip's legend.
    pub fn label(self) -> &'static str {
        [
            "4/1", "2/1", "1/1", "1/2D", "1/1T", "1/2", "1/4D", "1/2T", "1/4", "1/8D", "1/4T",
            "1/8", "1/16D", "1/8T", "1/16", "1/32D", "1/16T", "1/32",
        ][self.index()]
    }

    /// CA-72's saved id.
    pub fn id(self) -> &'static str {
        [
            "4bars", "2bars", "1bar", "1/2d", "1/1t", "1/2", "1/4d", "1/2t", "1/4", "1/8d", "1/4t",
            "1/8", "1/16d", "1/8t", "1/16", "1/32d", "1/16t", "1/32",
        ][self.index()]
    }

    pub fn from_id(id: &str) -> Option<LfoDivision> {
        Self::ALL.into_iter().find(|d| d.id() == id)
    }

    /// Cycles per second at `bpm`.
    pub fn hz_at(self, bpm: f64) -> f64 {
        bpm / 60.0 / self.beats()
    }

    /// RATE's dial in SYNC: travel 0..1 across the 18 divisions, slow to fast.
    pub fn from_travel(t: f32) -> LfoDivision {
        Self::from_index((t.clamp(0.0, 1.0) * 17.0).round() as usize)
    }

    pub fn travel(self) -> f32 {
        self.index() as f32 / 17.0
    }
}

/// RATE (Hz) at dial travel `t`: CA-72's skewed range, `min + (max-min) t^(1/0.2)`.
pub fn rate_from_travel(t: f32) -> f32 {
    RATE_HZ.0 + (RATE_HZ.1 - RATE_HZ.0) * t.clamp(0.0, 1.0).powf(1.0 / RATE_SKEW)
}

pub fn rate_to_travel(hz: f32) -> f32 {
    ((hz.clamp(RATE_HZ.0, RATE_HZ.1) - RATE_HZ.0) / (RATE_HZ.1 - RATE_HZ.0)).powf(RATE_SKEW)
}

/// FADE (s, signed) at dial travel `t`: OFF at the centre, `10 u^3` s either way.
pub fn fade_from_travel(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) * 2.0 - 1.0;
    FADE_MAX_SEC * u * u * u
}

pub fn fade_to_travel(sec: f32) -> f32 {
    let u = (sec.clamp(-FADE_MAX_SEC, FADE_MAX_SEC) / FADE_MAX_SEC).cbrt();
    0.5 + 0.5 * u
}

// ---------------------------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------------------------

/// The drawer's four knobs, in the panel's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LfoKnobKind {
    Wave,
    Rate,
    Phase,
    Fade,
}

/// The drawer's illuminated buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LfoButtonKind {
    Mode(LfoMode),
    Mono,
    Uni,
    Rev,
    Cont,
    On,
    Sync,
}

/// One LFO, as the engine and the panel take it. Plain `Copy` data: the coordinator fills it
/// from its params each block.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LfoSettings {
    /// ON (off: muted over [`MUTE_FADE_SEC`]).
    pub on: bool,
    /// SYNC: cycle is `division` on the host's clock instead of `rate_hz`.
    pub timed: bool,
    /// CONT: WAVEFORM morphs continuously (`shape_cont`) instead of stepping (`wave`).
    pub cont: bool,
    /// MONO: one LFO shared by all voices (off: one per voice for per-voice targets).
    pub mono: bool,
    /// UNI: output 0..1 instead of -1..1.
    pub uni: bool,
    /// REV: the cycle read backwards.
    pub rev: bool,
    pub wave: LfoWave,
    /// CONTINUOUS position, 0..[`SHAPE_PLACES`].
    pub shape_cont: f32,
    pub rate_hz: f32,
    pub division: LfoDivision,
    /// PHASE, 0..360.
    pub phase_deg: f32,
    /// FADE: > 0 fade in, < 0 fade out, 0 off (s).
    pub fade_sec: f32,
    pub mode: LfoMode,
    /// LEVEL 0..1: scales every assignment of this LFO.
    pub level: f32,
}

impl Default for LfoSettings {
    fn default() -> Self {
        LfoSettings {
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
        }
    }
}

impl LfoSettings {
    /// Where the waveform sits along CONTINUOUS's travel.
    pub fn shape_at(&self) -> f64 {
        if self.cont {
            f64::from(self.shape_cont).clamp(0.0, SHAPE_PLACES)
        } else {
            self.wave.at()
        }
    }

    /// PHASE in cycles.
    pub fn phase_cycles(&self) -> f64 {
        (f64::from(self.phase_deg) / 360.0).rem_euclid(1.0)
    }

    /// Cycles per second at `bpm`.
    pub fn hz_at(&self, bpm: f64) -> f64 {
        if self.timed {
            self.division.hz_at(bpm)
        } else {
            f64::from(self.rate_hz.clamp(RATE_HZ.0, RATE_HZ.1))
        }
    }

    /// The waveform at `phase` (cycles, PHASE included) with REV and UNI: -1..1 or 0..1.
    pub fn shaped(&self, phase: f64) -> f64 {
        let x = wave_read(self.shape_at(), phase, self.rev);
        if self.uni {
            0.5 * (x + 1.0)
        } else {
            x
        }
    }

    /// The scope's trace: `x` (0..1) through one cycle from PHASE.
    pub fn cycle_at(&self, x: f64) -> f64 {
        self.shaped(self.phase_cycles() + x.clamp(0.0, 1.0) * ENV_END)
    }

    /// FADE's gain `since` s after the note that started it.
    pub fn fade_gain(&self, since: f64, started: bool) -> f64 {
        let fade = f64::from(self.fade_sec.clamp(-FADE_MAX_SEC, FADE_MAX_SEC));
        if fade > 0.0 {
            if started {
                (since / fade).clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else if fade < 0.0 && started {
            (1.0 + since / fade).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// The dial's travel (0..1) for knob `kind`.
    pub fn knob_travel(&self, kind: LfoKnobKind) -> f32 {
        match kind {
            LfoKnobKind::Wave => {
                if self.cont {
                    (self.shape_cont / 5.0).clamp(0.0, 1.0)
                } else {
                    self.wave.index() as f32 / 5.0
                }
            }
            LfoKnobKind::Rate => {
                if self.timed {
                    self.division.travel()
                } else {
                    rate_to_travel(self.rate_hz)
                }
            }
            LfoKnobKind::Phase => (self.phase_deg / 360.0).clamp(0.0, 1.0),
            LfoKnobKind::Fade => fade_to_travel(self.fade_sec),
        }
    }

    /// Knob `kind` turned to travel `t` (0..1).
    pub fn set_knob(&mut self, kind: LfoKnobKind, t: f32) {
        let t = t.clamp(0.0, 1.0);
        match kind {
            LfoKnobKind::Wave => {
                if self.cont {
                    self.shape_cont = (t * 5.0).min(SHAPE_PLACES as f32);
                } else {
                    self.wave = LfoWave::from_travel(t);
                }
            }
            LfoKnobKind::Rate => {
                if self.timed {
                    self.division = LfoDivision::from_travel(t);
                } else {
                    self.rate_hz = rate_from_travel(t);
                }
            }
            LfoKnobKind::Phase => self.phase_deg = t * 360.0,
            LfoKnobKind::Fade => self.fade_sec = fade_from_travel(t),
        }
    }

    /// Whether button `kind` is lit.
    pub fn button_lit(&self, kind: LfoButtonKind) -> bool {
        match kind {
            LfoButtonKind::Mode(m) => self.mode == m,
            LfoButtonKind::Mono => self.mono,
            LfoButtonKind::Uni => self.uni,
            LfoButtonKind::Rev => self.rev,
            LfoButtonKind::Cont => self.cont,
            LfoButtonKind::On => self.on,
            LfoButtonKind::Sync => self.timed,
        }
    }

    /// Button `kind` pressed (MODE selects; the rest toggle). CONT on keeps the stepped shape.
    pub fn press(&mut self, kind: LfoButtonKind) {
        match kind {
            LfoButtonKind::Mode(m) => self.mode = m,
            LfoButtonKind::Mono => self.mono = !self.mono,
            LfoButtonKind::Uni => self.uni = !self.uni,
            LfoButtonKind::Rev => self.rev = !self.rev,
            LfoButtonKind::Cont => {
                if !self.cont {
                    self.shape_cont = self.wave.at() as f32;
                } else {
                    self.wave = LfoWave::from_index(self.shape_cont.round().max(0.0) as usize);
                }
                self.cont = !self.cont;
            }
            LfoButtonKind::On => self.on = !self.on,
            LfoButtonKind::Sync => self.timed = !self.timed,
        }
    }

    /// The scope's rate legend: `2.00 HZ` or the division.
    pub fn rate_legend(&self) -> RateLegend {
        if self.timed {
            RateLegend::Division(self.division)
        } else {
            RateLegend::Hz(self.rate_hz)
        }
    }
}

/// A rate as the scope prints it (formatting happens without allocating in [`RateLegend::write`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RateLegend {
    Hz(f32),
    Division(LfoDivision),
}

impl RateLegend {
    /// Writes the legend into `buf`, returning the used `&str`.
    pub fn write<'a>(&self, buf: &'a mut [u8; 16]) -> &'a str {
        let mut w = ByteWriter {
            buf: &mut buf[..],
            n: 0,
        };
        match *self {
            RateLegend::Division(d) => w.push_str(d.label()),
            RateLegend::Hz(hz) => {
                if hz < 10.0 {
                    w.push_fixed(hz, 2);
                } else {
                    w.push_fixed(hz, 1);
                }
                w.push_str(" HZ");
            }
        }
        let n = w.n;
        let b: &'a [u8; 16] = buf;
        std::str::from_utf8(&b[..n]).unwrap_or("")
    }
}

struct ByteWriter<'a> {
    buf: &'a mut [u8],
    n: usize,
}

impl ByteWriter<'_> {
    fn push(&mut self, b: u8) {
        if self.n < self.buf.len() {
            self.buf[self.n] = b;
            self.n += 1;
        }
    }

    fn push_str(&mut self, s: &str) {
        for b in s.bytes() {
            self.push(b);
        }
    }

    fn push_uint(&mut self, mut v: u32) {
        let mut tmp = [0u8; 10];
        let mut k = 0;
        loop {
            tmp[k] = b'0' + (v % 10) as u8;
            k += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while k > 0 {
            k -= 1;
            self.push(tmp[k]);
        }
    }

    fn push_fixed(&mut self, v: f32, places: u32) {
        let scale = 10u32.pow(places);
        let total = (v.max(0.0) * scale as f32).round() as u32;
        self.push_uint(total / scale);
        if places > 0 {
            self.push(b'.');
            let frac = total % scale;
            let mut div = scale / 10;
            while div > 0 {
                self.push(b'0' + ((frac / div) % 10) as u8);
                div /= 10;
            }
        }
    }

    fn push_signed_int(&mut self, v: i32) {
        self.push(if v < 0 { b'-' } else { b'+' });
        self.push_uint(v.unsigned_abs());
    }
}

// ---------------------------------------------------------------------------------------------
// Modulation targets
// ---------------------------------------------------------------------------------------------

/// A target an LFO can modulate: the 32 continuous knobs (MS-20 front panel + OUTPUT panel)
/// plus all 17 MS-20 patchbay INPUT terminals (`InJack`). Output jacks are never valid targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LfoModTarget {
    Pw,
    Pitch,
    Tune,
    Lvl1,
    Lvl2,
    FmMg,
    FmEg1,
    HpCut,
    HpPeak,
    HpMg,
    HpEg2,
    LpCut,
    LpPeak,
    LpMg,
    LpEg2,
    MgWave,
    MgFreq,
    Eg1Delay,
    Eg1Attack,
    Eg1Release,
    Eg2Hold,
    Eg2Attack,
    Eg2Decay,
    Eg2Sustain,
    Eg2Release,
    Volume,
    Entropy,
    Spread,
    Inner,
    Double,
    Drive,
    Level,
    // 17 MS-20 patchbay input terminals (same order as ms20::hi::patchbay::InJack)
    JackTotal,
    JackFreq,
    JackExtIn,
    JackHpCv,
    JackLpCv,
    JackInitGain,
    JackPwmIn,
    JackVTrig,
    JackHzvIn,
    JackShClock,
    JackVcaCv,
    JackEg1Trig,
    JackSTrig,
    JackVOctIn,
    JackShIn,
    JackVcaIn,
    JackEspIn,
}

impl LfoModTarget {
    pub const KNOB_COUNT: usize = 32;
    pub const COUNT: usize = 49;

    pub const ALL: [LfoModTarget; Self::COUNT] = {
        use LfoModTarget::*;
        [
            Pw,
            Pitch,
            Tune,
            Lvl1,
            Lvl2,
            FmMg,
            FmEg1,
            HpCut,
            HpPeak,
            HpMg,
            HpEg2,
            LpCut,
            LpPeak,
            LpMg,
            LpEg2,
            MgWave,
            MgFreq,
            Eg1Delay,
            Eg1Attack,
            Eg1Release,
            Eg2Hold,
            Eg2Attack,
            Eg2Decay,
            Eg2Sustain,
            Eg2Release,
            Volume,
            Entropy,
            Spread,
            Inner,
            Double,
            Drive,
            Level,
            JackTotal,
            JackFreq,
            JackExtIn,
            JackHpCv,
            JackLpCv,
            JackInitGain,
            JackPwmIn,
            JackVTrig,
            JackHzvIn,
            JackShClock,
            JackVcaCv,
            JackEg1Trig,
            JackSTrig,
            JackVOctIn,
            JackShIn,
            JackVcaIn,
            JackEspIn,
        ]
    };

    const IDS: [&'static str; Self::COUNT] = [
        "pw",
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
        "entropy",
        "spread",
        "inner",
        "double",
        "drive",
        "level",
        "jack_total",
        "jack_freq",
        "jack_ext_in",
        "jack_hp_cv",
        "jack_lp_cv",
        "jack_init_gain",
        "jack_pwm_in",
        "jack_vtrig",
        "jack_hzv_in",
        "jack_sh_clock",
        "jack_vca_cv",
        "jack_eg1_trig",
        "jack_strig",
        "jack_voct_in",
        "jack_sh_in",
        "jack_vca_in",
        "jack_esp_in",
    ];

    const SHORT: [&'static str; Self::COUNT] = [
        "PW",
        "PITCH",
        "TUNE",
        "VCO1 LVL",
        "VCO2 LVL",
        "FM MG",
        "FM EG1",
        "HP CUT",
        "HP PEAK",
        "HP MG",
        "HP EG2",
        "LP CUT",
        "LP PEAK",
        "LP MG",
        "LP EG2",
        "MG WAVE",
        "MG FREQ",
        "EG1 DELAY",
        "EG1 ATK",
        "EG1 REL",
        "EG2 HOLD",
        "EG2 ATK",
        "EG2 DECAY",
        "EG2 SUS",
        "EG2 REL",
        "VOLUME",
        "ENTROPY",
        "WIDTH",
        "INNER",
        "DETUNE",
        "DRIVE",
        "LEVEL",
        "TOTAL IN",
        "FREQ IN",
        "EXT IN",
        "HP CV IN",
        "LP CV IN",
        "GAIN IN",
        "PWM IN",
        "VTRIG IN",
        "HZ/V IN",
        "SH CLK",
        "VCA CV",
        "EG1 TRG",
        "STRIG IN",
        "V/OCT IN",
        "SH IN",
        "VCA IN",
        "ESP IN",
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Option<LfoModTarget> {
        Self::ALL.get(i).copied()
    }

    /// The knob's parameter id (`params.rs`) or `"jack_<manifest_jack_id>"` for patchbay inputs.
    pub fn id(self) -> &'static str {
        Self::IDS[self.index()]
    }

    pub fn from_id(id: &str) -> Option<LfoModTarget> {
        Self::IDS
            .iter()
            .position(|s| *s == id)
            .map(|i| Self::ALL[i])
    }

    /// Matches a manifest patchbay jack id (`"total"`, `"lp_cv"`, etc.) if and only if it is an INPUT jack.
    pub fn from_patch_jack_id(jack_id: &str) -> Option<LfoModTarget> {
        let j = InJack::from_id(jack_id)?;
        Self::from_index(Self::KNOB_COUNT + j as usize)
    }

    /// Returns the MS-20 `InJack` if this target is a patchbay input terminal.
    pub fn in_jack(self) -> Option<InJack> {
        if !self.is_patch_jack() {
            return None;
        }
        match self {
            Self::JackTotal => Some(InJack::Total),
            Self::JackFreq => Some(InJack::Freq),
            Self::JackExtIn => Some(InJack::ExtIn),
            Self::JackHpCv => Some(InJack::HpCv),
            Self::JackLpCv => Some(InJack::LpCv),
            Self::JackInitGain => Some(InJack::InitGain),
            Self::JackPwmIn => Some(InJack::PwmIn),
            Self::JackVTrig => Some(InJack::VTrig),
            Self::JackHzvIn => Some(InJack::HzvIn),
            Self::JackShClock => Some(InJack::ShClock),
            Self::JackVcaCv => Some(InJack::VcaCv),
            Self::JackEg1Trig => Some(InJack::Eg1Trig),
            Self::JackSTrig => Some(InJack::STrig),
            Self::JackVOctIn => Some(InJack::VOctIn),
            Self::JackShIn => Some(InJack::ShIn),
            Self::JackVcaIn => Some(InJack::VcaIn),
            Self::JackEspIn => Some(InJack::EspIn),
            _ => None,
        }
    }

    #[inline]
    pub fn is_patch_jack(self) -> bool {
        self.index() >= Self::KNOB_COUNT
    }

    /// Default depth when dropping an LFO cord onto this target (+25% for knobs, +100% = ±5V for jacks).
    #[inline]
    pub fn default_depth(self) -> f32 {
        if self.is_patch_jack() {
            JACK_DEFAULT_DEPTH
        } else {
            DEFAULT_DEPTH
        }
    }

    /// The MODULATES readout's name, at most 10 characters.
    pub fn short_name(self) -> &'static str {
        Self::SHORT[self.index()]
    }

    /// Whether each voice has its own copy of this target (MONO off then gives it the voice's LFO);
    /// the output panel's knobs and VOLUME are shared by all voices, while all 17 MS-20 patchbay
    /// input jacks are per-voice.
    pub fn per_voice(self) -> bool {
        self.index() < LfoModTarget::Volume.index() || self.is_patch_jack()
    }

    pub fn is_output_panel(self) -> bool {
        self.index() > LfoModTarget::Volume.index() && self.index() < Self::KNOB_COUNT
    }
}

// ---------------------------------------------------------------------------------------------
// Lock-free patch
// ---------------------------------------------------------------------------------------------

/// One assignment: `target` moved by `depth` (-1..1, a share of its travel; negative inverts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoAssign {
    pub target: LfoModTarget,
    pub depth: f32,
}

/// Why [`LfoPatch::assign`] refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignError {
    /// The LFO already modulates [`MAX_ASSIGNS_PER_LFO`] knobs.
    Full,
    /// No such LFO.
    NoLfo,
}

/// A snapshot of every assignment, read once per block on the audio thread (plain `Copy`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModRouting<const N: usize> {
    pub to: [[Option<LfoAssign>; MAX_ASSIGNS_PER_LFO]; N],
}

/// The LFOs' assignments ([`ModRouting`] of the four LFOs).
pub type LfoRouting = ModRouting<LFOS>;

impl<const N: usize> Default for ModRouting<N> {
    fn default() -> Self {
        Self {
            to: [[None; MAX_ASSIGNS_PER_LFO]; N],
        }
    }
}

impl<const N: usize> ModRouting<N> {
    pub fn any(&self) -> bool {
        self.to.iter().any(|l| l.iter().any(Option::is_some))
    }

    pub fn depth(&self, lfo: usize, target: LfoModTarget) -> Option<f32> {
        self.to
            .get(lfo)?
            .iter()
            .flatten()
            .find(|a| a.target == target)
            .map(|a| a.depth)
    }

    /// Collects all `(lfo_idx, depth)` entries modulating `target` in LFO order.
    pub fn sources_on(&self, target: LfoModTarget) -> Vec<(usize, f32)> {
        let mut out = Vec::new();
        for k in 0..N {
            if let Some(d) = self.depth(k, target) {
                out.push((k, d));
            }
        }
        out
    }

    pub fn has_patch_jacks(&self) -> bool {
        self.to
            .iter()
            .any(|slots| slots.iter().flatten().any(|a| a.target.is_patch_jack()))
    }
}

/// The modulation matrix. Each slot is one `AtomicU64` (`(target + 1) << 32 | depth bits`), so the
/// audio thread never sees a torn assignment. Edits come from one thread at a time (the editor /
/// state loading); [`LfoPatch::generation`] counts every change so the UI can redraw rings.
#[derive(Debug)]
pub struct ModPatch<const N: usize> {
    slots: [[AtomicU64; MAX_ASSIGNS_PER_LFO]; N],
    generation: AtomicU64,
}

/// The LFOs' modulation matrix ([`ModPatch`] of the four LFOs).
pub type LfoPatch = ModPatch<LFOS>;

impl<const N: usize> Default for ModPatch<N> {
    fn default() -> Self {
        ModPatch {
            slots: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
            generation: AtomicU64::new(0),
        }
    }
}

pub(crate) fn word(a: Option<LfoAssign>) -> u64 {
    match a {
        None => 0,
        Some(a) => ((a.target.index() as u64 + 1) << 32) | u64::from(a.depth.to_bits()),
    }
}

pub(crate) fn of_word(w: u64) -> Option<LfoAssign> {
    let k = ((w >> 32) as usize).checked_sub(1)?;
    Some(LfoAssign {
        target: LfoModTarget::from_index(k)?,
        depth: f32::from_bits(w as u32),
    })
}

pub(crate) fn depth_within(d: f32) -> f32 {
    if d.is_finite() {
        d.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

impl<const N: usize> ModPatch<N> {
    pub fn new() -> Self {
        Self::default()
    }

    /// `lfo`'s assignments in the order they were made (lock-free).
    pub fn assignments(&self, lfo: usize) -> [Option<LfoAssign>; MAX_ASSIGNS_PER_LFO] {
        let mut out = [None; MAX_ASSIGNS_PER_LFO];
        if let Some(slots) = self.slots.get(lfo) {
            let mut n = 0;
            for s in slots {
                if let Some(a) = of_word(s.load(Ordering::Acquire)) {
                    out[n] = Some(a);
                    n += 1;
                }
            }
        }
        out
    }

    pub fn count(&self, lfo: usize) -> usize {
        self.assignments(lfo).iter().flatten().count()
    }

    pub fn depth(&self, lfo: usize, target: LfoModTarget) -> Option<f32> {
        self.assignments(lfo)
            .into_iter()
            .flatten()
            .find(|a| a.target == target)
            .map(|a| a.depth)
    }

    /// Every LFO's depth on `target` (the knob's rings).
    pub fn modulators_for_target(&self, target: LfoModTarget) -> [Option<f32>; N] {
        std::array::from_fn(|k| self.depth(k, target))
    }

    /// `lfo` modulates `target` by `depth`: changed in place if already assigned, else appended.
    pub fn assign(&self, lfo: usize, target: LfoModTarget, depth: f32) -> Result<(), AssignError> {
        let slots = self.slots.get(lfo).ok_or(AssignError::NoLfo)?;
        let new = word(Some(LfoAssign {
            target,
            depth: depth_within(depth),
        }));
        let same = slots
            .iter()
            .find(|s| of_word(s.load(Ordering::Acquire)).is_some_and(|a| a.target == target));
        let slot = same
            .or_else(|| slots.iter().find(|s| s.load(Ordering::Acquire) == 0))
            .ok_or(AssignError::Full)?;
        slot.store(new, Ordering::Release);
        self.bump();
        Ok(())
    }

    /// Changes an existing assignment's depth (false if `lfo` does not modulate `target`).
    pub fn set_depth(&self, lfo: usize, target: LfoModTarget, depth: f32) -> bool {
        let Some(slots) = self.slots.get(lfo) else {
            return false;
        };
        for s in slots {
            let w = s.load(Ordering::Acquire);
            if of_word(w).is_some_and(|a| a.target == target) {
                s.store(
                    word(Some(LfoAssign {
                        target,
                        depth: depth_within(depth),
                    })),
                    Ordering::Release,
                );
                self.bump();
                return true;
            }
        }
        false
    }

    /// Removes `lfo`'s assignment to `target`, keeping the others' order (false if none).
    pub fn remove(&self, lfo: usize, target: LfoModTarget) -> bool {
        let Some(slots) = self.slots.get(lfo) else {
            return false;
        };
        let mut kept = [None; MAX_ASSIGNS_PER_LFO];
        let mut n = 0;
        let mut gone = false;
        for a in self.assignments(lfo).into_iter().flatten() {
            if a.target == target {
                gone = true;
            } else {
                kept[n] = Some(a);
                n += 1;
            }
        }
        if gone {
            // Clear the removed slot first so the audio thread never sees it twice.
            for s in slots {
                if of_word(s.load(Ordering::Acquire)).is_some_and(|a| a.target == target) {
                    s.store(0, Ordering::Release);
                }
            }
            for (s, a) in slots.iter().zip(kept) {
                s.store(word(a), Ordering::Release);
            }
            self.bump();
        }
        gone
    }

    pub fn clear_lfo(&self, lfo: usize) {
        if let Some(slots) = self.slots.get(lfo) {
            for s in slots {
                s.store(0, Ordering::Release);
            }
            self.bump();
        }
    }

    pub fn clear_all(&self) {
        for k in 0..N {
            for s in &self.slots[k] {
                s.store(0, Ordering::Release);
            }
        }
        self.bump();
    }

    /// Removes every LFO assignment pointing at an MS-20 patchbay input jack (keeps knob routes).
    pub fn clear_patch_jacks(&self) {
        for k in 0..N {
            for a in self.assignments(k).into_iter().flatten() {
                if a.target.is_patch_jack() {
                    self.remove(k, a.target);
                }
            }
        }
    }

    /// Increments on every change.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    fn bump(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Every assignment at once (audio thread, once per block).
    pub fn routing(&self) -> ModRouting<N> {
        ModRouting {
            to: std::array::from_fn(|k| self.assignments(k)),
        }
    }

    /// The serde form (presets, DAW sessions).
    pub fn saved(&self) -> SavedLfoPatch {
        SavedLfoPatch {
            lfos: (0..N)
                .map(|k| {
                    self.assignments(k)
                        .into_iter()
                        .flatten()
                        .map(|a| SavedLfoAssign {
                            target: a.target.id().to_string(),
                            depth: a.depth,
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// Replaces every assignment with `saved`'s (unknown targets and sources past `N` skipped).
    pub fn load(&self, saved: &SavedLfoPatch) {
        for k in 0..N {
            let mut words = [0u64; MAX_ASSIGNS_PER_LFO];
            let mut n = 0;
            if let Some(list) = saved.lfos.get(k) {
                for a in list {
                    if n == MAX_ASSIGNS_PER_LFO {
                        break;
                    }
                    if let Some(t) = LfoModTarget::from_id(&a.target) {
                        if words[..n]
                            .iter()
                            .any(|w| of_word(*w).is_some_and(|x| x.target == t))
                        {
                            continue;
                        }
                        words[n] = word(Some(LfoAssign {
                            target: t,
                            depth: depth_within(a.depth),
                        }));
                        n += 1;
                    }
                }
            }
            for (s, w) in self.slots[k].iter().zip(words) {
                s.store(w, Ordering::Release);
            }
        }
        self.bump();
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedLfoAssign {
    pub target: String,
    pub depth: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedLfoPatch {
    /// Up to 4 lists, one per LFO.
    #[serde(default)]
    pub lfos: Vec<Vec<SavedLfoAssign>>,
}

// ---------------------------------------------------------------------------------------------
// Scope
// ---------------------------------------------------------------------------------------------

/// One LFO as the audio thread last had it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LfoReading {
    /// Where it is in its cycle, 0..1 (PHASE included).
    pub phase: f32,
    /// Its output after FADE, LEVEL and ON's mute (-1..1, or 0..1 UNI).
    pub value: f32,
    /// Running and audible (not an ENV whose cycle is over, not muted).
    pub active: bool,
    /// FADE's gain now (0..1).
    pub fade: f32,
}

/// Lock-free audio-to-UI telemetry for the four LFOs.
#[derive(Debug, Default)]
pub struct LfoScope {
    phase: [AtomicU32; LFOS],
    value: [AtomicU32; LFOS],
    fade: [AtomicU32; LFOS],
    active: [AtomicBool; LFOS],
    frames: AtomicU64,
}

impl LfoScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&self, lfo: usize) -> LfoReading {
        let k = lfo.min(LFOS - 1);
        LfoReading {
            phase: f32::from_bits(self.phase[k].load(Ordering::Relaxed)),
            value: f32::from_bits(self.value[k].load(Ordering::Relaxed)),
            fade: f32::from_bits(self.fade[k].load(Ordering::Relaxed)),
            active: self.active[k].load(Ordering::Relaxed),
        }
    }

    pub fn read_all(&self) -> [LfoReading; LFOS] {
        std::array::from_fn(|k| self.read(k))
    }

    pub fn publish(&self, r: &[LfoReading; LFOS]) {
        for (k, r) in r.iter().enumerate() {
            self.phase[k].store(r.phase.to_bits(), Ordering::Relaxed);
            self.value[k].store(r.value.to_bits(), Ordering::Relaxed);
            self.fade[k].store(r.fade.to_bits(), Ordering::Relaxed);
            self.active[k].store(r.active, Ordering::Relaxed);
        }
        self.frames.fetch_add(1, Ordering::Release);
    }

    /// Publications so far (the editor redraws the scopes when it moves).
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Acquire)
    }
}

// ---------------------------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------------------------

/// One generator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Gen {
    cycles: f64,
    since: f64,
    started: bool,
    at: f64,
    muted: f64,
    out: f64,
}

impl Gen {
    fn start(&mut self, s: &LfoSettings) {
        if s.mode != LfoMode::Free {
            self.cycles = 0.0;
        }
        self.since = 0.0;
        self.started = true;
    }

    fn value(&mut self, s: &LfoSettings, clock: Option<f64>, dt: f64) -> f64 {
        let c = match (s.mode, clock) {
            (LfoMode::Free, Some(c)) => c,
            (LfoMode::Env, _) if !self.started => ENV_END,
            (LfoMode::Env, _) => self.cycles.min(ENV_END),
            _ => self.cycles,
        };
        self.at = (s.phase_cycles() + c).rem_euclid(1.0);
        let x = s.shaped(self.at)
            * s.fade_gain(self.since, self.started)
            * f64::from(s.level.clamp(0.0, 1.0));
        let step = dt / MUTE_FADE_SEC;
        self.muted = if s.on {
            (self.muted - step).max(0.0)
        } else {
            (self.muted + step).min(1.0)
        };
        self.out = if self.muted == 0.0 {
            x
        } else {
            x * (1.0 - self.muted)
        };
        self.out
    }

    /// Moved on by `n` samples of `per` cycles each; `block_dt` is those samples' duration (s).
    fn advance(&mut self, s: &LfoSettings, per: f64, n: usize, block_dt: f64) {
        let c = self.cycles + per * n as f64;
        self.cycles = if s.mode == LfoMode::Env {
            c.min(1.0)
        } else {
            c - c.floor()
        };
        self.since += block_dt;
    }

    fn moving(&self, s: &LfoSettings) -> bool {
        (s.on || self.muted < 1.0)
            && (s.mode != LfoMode::Env || (self.started && self.cycles < 1.0))
    }

    fn reading(&self, s: &LfoSettings) -> LfoReading {
        LfoReading {
            phase: self.at as f32,
            value: self.out as f32,
            active: self.moving(s),
            fade: s.fade_gain(self.since, self.started) as f32,
        }
    }
}

/// The host's clock for SYNC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoTransport {
    pub bpm: f64,
    /// Host position in quarter notes, when the host reports one.
    pub beat_pos: Option<f64>,
    pub playing: bool,
}

impl Default for LfoTransport {
    fn default() -> Self {
        LfoTransport {
            bpm: 120.0,
            beat_pos: None,
            playing: false,
        }
    }
}

/// The four LFOs' real-time engine: shared generators plus per-voice ones. No allocation after
/// construction; call [`LfoBank::process`] once per control block (e.g. every 32-64 samples).
#[derive(Clone, Debug)]
pub struct LfoBank {
    sample_rate: f64,
    shared: [Gen; LFOS],
    voices: [[Gen; LFOS]; MAX_VOICES],
    shared_out: [f32; LFOS],
    voice_out: [[f32; LFOS]; MAX_VOICES],
    last_voice: Option<usize>,
    scope_interval: f64,
    scope_due: f64,
}

impl LfoBank {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        LfoBank {
            sample_rate: sr,
            shared: [Gen::default(); LFOS],
            voices: [[Gen::default(); LFOS]; MAX_VOICES],
            shared_out: [0.0; LFOS],
            voice_out: [[0.0; LFOS]; MAX_VOICES],
            last_voice: None,
            scope_interval: sr / SCOPE_FPS,
            scope_due: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate.max(1.0);
        self.scope_interval = self.sample_rate / SCOPE_FPS;
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// Back to power-on (all generators at rest, nothing started).
    pub fn reset(&mut self) {
        let sr = self.sample_rate;
        *self = Self::new(sr);
    }

    /// A note starts on `voice` (if any). Per-voice generators always restart (RETRIG / ENV from
    /// PHASE, FADE from its start). Shared ones restart in RETRIG on every note, and in FREE / ENV
    /// only when `restart_shared` (the caller passes: from silence, or the panel's RETRIGGER on).
    pub fn note_on(
        &mut self,
        voice: Option<usize>,
        settings: &[LfoSettings; LFOS],
        restart_shared: bool,
    ) {
        for (k, s) in settings.iter().enumerate() {
            if s.mode == LfoMode::Retrig || restart_shared {
                self.shared[k].start(s);
            }
            if let Some(v) = voice.filter(|v| *v < MAX_VOICES) {
                self.voices[v][k].start(s);
            }
        }
        if let Some(v) = voice.filter(|v| *v < MAX_VOICES) {
            self.last_voice = Some(v);
        }
    }

    /// Runs every generator over `n` samples: values are taken at the block's start, then advanced.
    /// Publishes to `scope` about [`SCOPE_FPS`] times a second.
    pub fn process(
        &mut self,
        settings: &[LfoSettings; LFOS],
        transport: LfoTransport,
        n: usize,
        scope: Option<&LfoScope>,
    ) {
        // The block's duration: ON's mute step and FADE's clock.
        let dt = n as f64 / self.sample_rate;
        let bpm = if transport.bpm.is_finite() && transport.bpm > 0.0 {
            transport.bpm
        } else {
            120.0
        };
        for (k, s) in settings.iter().enumerate() {
            let per = s.hz_at(bpm) / self.sample_rate;
            let clock = match (s.timed, transport.playing, transport.beat_pos) {
                (true, true, Some(pos)) => Some(pos / s.division.beats()),
                _ => None,
            };
            self.shared_out[k] = self.shared[k].value(s, clock, dt) as f32;
            self.shared[k].advance(s, per, n, dt);
            if !s.mono {
                for v in 0..MAX_VOICES {
                    self.voice_out[v][k] = self.voices[v][k].value(s, clock, dt) as f32;
                    self.voices[v][k].advance(s, per, n, dt);
                }
            }
        }
        if let Some(scope) = scope {
            self.scope_due -= n as f64;
            if self.scope_due <= 0.0 {
                self.scope_due += self.scope_interval;
                if self.scope_due <= 0.0 {
                    self.scope_due = self.scope_interval;
                }
                scope.publish(&self.readings(settings));
            }
        }
    }

    /// What the scope shows: the shared generator, or with MONO off the latest note's voice.
    pub fn readings(&self, settings: &[LfoSettings; LFOS]) -> [LfoReading; LFOS] {
        std::array::from_fn(|k| {
            let s = &settings[k];
            match (s.mono, self.last_voice) {
                (false, Some(v)) => self.voices[v][k].reading(s),
                _ => self.shared[k].reading(s),
            }
        })
    }

    /// LFO `lfo`'s shared output.
    pub fn shared_value(&self, lfo: usize) -> f32 {
        self.shared_out.get(lfo).copied().unwrap_or(0.0)
    }

    /// LFO `lfo`'s output on `voice` (MONO off), else 0.
    pub fn voice_value(&self, voice: usize, lfo: usize) -> f32 {
        self.voice_out
            .get(voice)
            .and_then(|v| v.get(lfo))
            .copied()
            .unwrap_or(0.0)
    }

    /// LFO `lfo`'s output for `target` on `voice`: the voice's own where MONO is off and the target
    /// is per-voice, else the shared one.
    pub fn value_for(
        &self,
        settings: &[LfoSettings; LFOS],
        lfo: usize,
        target: LfoModTarget,
        voice: Option<usize>,
    ) -> f32 {
        match voice {
            Some(v) if !settings[lfo].mono && target.per_voice() && v < MAX_VOICES => {
                self.voice_out[v][lfo]
            }
            _ => self.shared_value(lfo),
        }
    }

    /// Sums every assignment into `out` (travel offsets, indexed by [`LfoModTarget::index`]).
    /// Add each to the knob's 0..1 travel and clamp ([`apply_offset`]).
    pub fn target_offsets(
        &self,
        routing: &LfoRouting,
        settings: &[LfoSettings; LFOS],
        voice: Option<usize>,
        out: &mut [f32; LfoModTarget::COUNT],
    ) {
        *out = [0.0; LfoModTarget::COUNT];
        self.add_target_offsets(routing, settings, voice, out);
    }

    /// [`target_offsets`](Self::target_offsets) added to what `out` already holds (the macros'
    /// offsets, which the LFOs move on top of). Allocates nothing.
    pub fn add_target_offsets(
        &self,
        routing: &LfoRouting,
        settings: &[LfoSettings; LFOS],
        voice: Option<usize>,
        out: &mut [f32; LfoModTarget::COUNT],
    ) {
        for (k, slots) in routing.to.iter().enumerate() {
            for a in slots.iter().flatten() {
                out[a.target.index()] += a.depth * self.value_for(settings, k, a.target, voice);
            }
        }
    }

    /// Computes `(mask, volts)` for all 17 MS-20 patchbay input jacks driven by LFOs on `voice`.
    /// Each assigned LFO contributes `depth * value * JACK_CV_VOLTS` (±5 V at 100% depth), summed
    /// cleanly per jack and clamped to `±15 V` supply rails. Zero allocations.
    pub fn external_jack_inputs(
        &self,
        routing: &LfoRouting,
        settings: &[LfoSettings; LFOS],
        voice: Option<usize>,
    ) -> (u32, [f64; InJack::COUNT]) {
        let mut mask = 0u32;
        let mut volts = [0.0f64; InJack::COUNT];
        for (k, slots) in routing.to.iter().enumerate() {
            for a in slots.iter().flatten() {
                if let Some(j) = a.target.in_jack() {
                    let v = f64::from(a.depth)
                        * f64::from(self.value_for(settings, k, a.target, voice))
                        * JACK_CV_VOLTS;
                    mask |= 1u32 << (j as u8);
                    volts[j as usize] = (volts[j as usize] + v).clamp(-15.0, 15.0);
                }
            }
        }
        (mask, volts)
    }
}

/// A knob's travel moved by an LFO offset, kept within its travel.
pub fn apply_offset(travel: f32, offset: f32) -> f32 {
    (travel + offset).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------
// Manifest & assets
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
pub struct LfoFaceSpec {
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoKnobSpec {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
}

impl LfoKnobSpec {
    pub fn knob_kind(&self) -> LfoKnobKind {
        match self.kind.as_str() {
            "wave" => LfoKnobKind::Wave,
            "rate" => LfoKnobKind::Rate,
            "phase" => LfoKnobKind::Phase,
            _ => LfoKnobKind::Fade,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoButtonSpec {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub pos: [f32; 2],
    pub w: f32,
    pub h: f32,
}

impl LfoButtonSpec {
    pub fn button_kind(&self) -> LfoButtonKind {
        match (self.kind.as_str(), self.label.as_str()) {
            ("mode", "FREE") => LfoButtonKind::Mode(LfoMode::Free),
            ("mode", "RETRIG") => LfoButtonKind::Mode(LfoMode::Retrig),
            ("mode", _) => LfoButtonKind::Mode(LfoMode::Env),
            ("mono", _) => LfoButtonKind::Mono,
            ("uni", _) => LfoButtonKind::Uni,
            ("rev", _) => LfoButtonKind::Rev,
            ("cont", _) => LfoButtonKind::Cont,
            ("sync", _) => LfoButtonKind::Sync,
            _ => LfoButtonKind::On,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoJackSpec {
    pub id: String,
    pub pos: [f32; 2],
    pub hit_r: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoBaySpec {
    pub index: usize,
    pub bay: [f32; 4],
    pub title: String,
    pub screen: [f32; 4],
    pub knobs: Vec<LfoKnobSpec>,
    pub buttons: Vec<LfoButtonSpec>,
    pub jack: LfoJackSpec,
    pub modulates: [f32; 4],
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoSpriteSpec {
    pub file: String,
    pub cell_w: u32,
    pub cell_h: u32,
    pub anchor: [f32; 2],
    pub cols: u32,
    pub frames: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LfoManifest {
    pub face: LfoFaceSpec,
    pub lfos: Vec<LfoBaySpec>,
    pub sprites: HashMap<String, LfoSpriteSpec>,
}

impl LfoManifest {
    pub fn parse() -> LfoManifest {
        serde_json::from_str(LFO_MANIFEST_JSON).expect("lfo-manifest.json")
    }

    /// Every coordinate moved down by `dy` (stacking under the other panels).
    pub fn offset_y(&mut self, dy: f32) {
        for b in &mut self.lfos {
            b.bay[1] += dy;
            b.bay[3] += dy;
            b.screen[1] += dy;
            b.screen[3] += dy;
            b.modulates[1] += dy;
            b.modulates[3] += dy;
            b.jack.pos[1] += dy;
            for k in &mut b.knobs {
                k.pos[1] += dy;
            }
            for k in &mut b.buttons {
                k.pos[1] += dy;
            }
        }
    }
}

/// What a click on the LFO panel hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LfoHit {
    Knob {
        lfo: usize,
        kind: LfoKnobKind,
    },
    Button {
        lfo: usize,
        kind: LfoButtonKind,
    },
    /// The OUT jack: start a modulation drag.
    Jack(usize),
    Screen(usize),
    Modulates(usize),
}

/// The LFO drawer's decoded art.
pub struct LfoPanelAssets {
    pub manifest: LfoManifest,
    pub face: Pixmap,
    pub y_offset: f32,
    pub btn: Vec<Pixmap>,
    pub btn_anchor: [f32; 2],
    pub knob_frames: Vec<Pixmap>,
    pub knob_anchor: [f32; 2],
}

impl LfoPanelAssets {
    /// Decodes the drawer, placed with its top at `y_offset` in the editor's 4K canvas.
    pub fn new(y_offset: f32) -> Self {
        let mut manifest = LfoManifest::parse();
        manifest.offset_y(y_offset);
        let face = Pixmap::decode_png(LFO_FACE_PNG).expect("lfo-face-3d.png");
        let b = manifest.sprites["illum_btn_xs"].clone();
        let btn = slice_atlas(
            crate::panel::atlas::mini(),
            b.cell_w,
            b.cell_h,
            b.cols,
            b.frames,
        );
        let k = manifest.sprites["knob_small"].clone();
        let knob_frames = slice_atlas(
            crate::panel::atlas::small(),
            k.cell_w,
            k.cell_h,
            k.cols,
            k.frames,
        );
        LfoPanelAssets {
            manifest,
            face,
            y_offset,
            btn,
            btn_anchor: b.anchor,
            knob_frames,
            knob_anchor: k.anchor,
        }
    }

    pub fn height(&self) -> u32 {
        self.face.height()
    }

    /// The OUT jack's centre of `lfo` (drag cord origin).
    pub fn jack_pos(&self, lfo: usize) -> [f32; 2] {
        self.manifest.lfos[lfo.min(LFOS - 1)].jack.pos
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<LfoHit> {
        let inside = |r: &[f32; 4]| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3];
        for bay in &self.manifest.lfos {
            if !inside(&bay.bay) {
                continue;
            }
            let lfo = bay.index;
            let j = &bay.jack;
            if (x - j.pos[0]).hypot(y - j.pos[1]) <= j.hit_r {
                return Some(LfoHit::Jack(lfo));
            }
            for k in &bay.knobs {
                if (x - k.pos[0]).hypot(y - k.pos[1]) <= k.hit_r {
                    return Some(LfoHit::Knob {
                        lfo,
                        kind: k.knob_kind(),
                    });
                }
            }
            for b in &bay.buttons {
                if (x - b.pos[0]).abs() <= b.w * 0.5 + 3.0
                    && (y - b.pos[1]).abs() <= b.h * 0.5 + 3.0
                {
                    return Some(LfoHit::Button {
                        lfo,
                        kind: b.button_kind(),
                    });
                }
            }
            if inside(&bay.screen) {
                return Some(LfoHit::Screen(lfo));
            }
            if inside(&bay.modulates) {
                return Some(LfoHit::Modulates(lfo));
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------------------------

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn stroke_path(p: &mut Pixmap, path: &tiny_skia::Path, col: Color, width: f32) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(col);
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    p.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

fn fill_circle(p: &mut Pixmap, cx: f32, cy: f32, r: f32, col: Color) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(col);
        p.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

/// A point on a 300° MS-20 dial at travel `t` (0 = 7 o'clock, 1 = 5 o'clock).
fn dial_point(cx: f32, cy: f32, r: f32, t: f32) -> (f32, f32) {
    let a = (-150.0 + 300.0 * t).to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

fn dial_arc(p: &mut Pixmap, cx: f32, cy: f32, r: f32, t0: f32, t1: f32, width: f32, col: Color) {
    let (a, b) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
    let steps = (((b - a) * 300.0 / 4.0).ceil() as usize).max(2);
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let (x, y) = dial_point(cx, cy, r, a + (b - a) * i as f32 / steps as f32);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        stroke_path(p, &path, col, width);
    }
}

/// Everything the panel shows that changes.
#[derive(Clone, Copy, Debug)]
pub struct LfoPanelView<'a> {
    pub settings: &'a [LfoSettings; LFOS],
    pub readings: &'a [LfoReading; LFOS],
    pub routing: &'a LfoRouting,
    /// The LFO whose OUT jack is being dragged (lit ring), if any.
    pub dragging: Option<usize>,
}

/// Draws the whole LFO drawer: the Cycles face, the four CRT scopes (grid, glowing trace,
/// playhead), knobs, illuminated buttons, MODE, the MODULATES readouts and the OUT jacks' glow.
pub fn draw_lfo_panel(pixmap: &mut Pixmap, assets: &LfoPanelAssets, view: &LfoPanelView) {
    paint_controls(pixmap, assets, view, None);
    paint_lights(pixmap, assets, view);
}

// The face, traces and controls stop changing once their settings and
// routes settle. Only the playheads and the jack lamps run at meter rate.
pub(crate) struct Backing {
    settings: [LfoSettings; LFOS],
    routing: LfoRouting,
    image: Pixmap,
}
pub(crate) fn draw_drawer(
    cache: &mut Option<Backing>,
    pixmap: &mut Pixmap,
    assets: &LfoPanelAssets,
    view: &LfoPanelView,
    cabinet: Option<&crate::panel::wave4::Pack>,
) {
    if let Some(bg) = cache
        .as_ref()
        .filter(|b| b.settings == *view.settings && b.routing == *view.routing)
    {
        crate::panel::wave4::Pack::restore_drawer(pixmap, &bg.image, assets.y_offset);
    } else {
        paint_controls(pixmap, assets, view, cabinet);
        let bounds = tiny_skia::IntRect::from_xywh(
            0,
            assets.y_offset as i32,
            assets.face.width(),
            assets.face.height(),
        )
        .expect("bounds");
        *cache = Some(Backing {
            settings: *view.settings,
            routing: *view.routing,
            image: pixmap.clone_rect(bounds).expect("LFO drawer"),
        });
    }
    paint_lights(pixmap, assets, view);
}
fn paint_controls(
    pixmap: &mut Pixmap,
    assets: &LfoPanelAssets,
    view: &LfoPanelView,
    cabinet: Option<&crate::panel::wave4::Pack>,
) {
    let over = PixmapPaint {
        blend_mode: BlendMode::SourceOver,
        ..PixmapPaint::default()
    };
    if let Some(pack) = cabinet {
        crate::panel::wave4::Pack::restore_drawer(pixmap, pack.lfo_plate(assets), assets.y_offset);
    } else {
        pixmap.draw_pixmap(
            0,
            assets.y_offset.round() as i32,
            assets.face.as_ref(),
            &PixmapPaint {
                blend_mode: BlendMode::Source,
                ..PixmapPaint::default()
            },
            Transform::identity(),
            None,
        );
    }

    for bay in &assets.manifest.lfos {
        let k = bay.index.min(LFOS - 1);
        let s = &view.settings[k];
        let col = PHOSPHOR[k];

        draw_crt(pixmap, bay.screen, s, col);

        // Knobs: nearest of the atlas' 49 Cycles frames (frame 24 = 12 o'clock).
        let nf = assets.knob_frames.len().max(1);
        for kn in &bay.knobs {
            let t = s.knob_travel(kn.knob_kind());
            if let Some(p) = cabinet {
                p.lfo_knob(pixmap, kn.pos, t);
                continue;
            }
            let fi = ((t * (nf - 1) as f32).round() as usize).min(nf - 1);
            if let Some(frame) = assets.knob_frames.get(fi) {
                let dx = (kn.pos[0] - assets.knob_anchor[0]).round() as i32;
                let dy = (kn.pos[1] - assets.knob_anchor[1]).round() as i32;
                pixmap.draw_pixmap(dx, dy, frame.as_ref(), &over, Transform::identity(), None);
            }
        }

        // Buttons
        for b in &bay.buttons {
            let lit = s.button_lit(b.button_kind());
            if let Some(p) = cabinet {
                let [x, y] = b.pos;
                let (w, h) = (b.w * 0.5, b.h * 0.5);
                p.finish.button(
                    pixmap,
                    [x - w, y - h, x + w, y + h],
                    &b.label,
                    lit,
                    false,
                    2.2,
                );
                continue;
            }
            if let Some(frame) = assets.btn.get(usize::from(lit)) {
                let dx = (b.pos[0] - assets.btn_anchor[0]).round() as i32;
                let dy = (b.pos[1] - assets.btn_anchor[1]).round() as i32;
                pixmap.draw_pixmap(dx, dy, frame.as_ref(), &over, Transform::identity(), None);
            }
            let ink = if lit {
                Color::from_rgba8(24, 11, 4, 242)
            } else {
                Color::from_rgba8(216, 178, 138, 215)
            };
            // Legend size follows the cap's height (1.5 on the 38 px cap, 1.7 on the 44 px one).
            let cell = (b.h / 26.0).clamp(1.5, 2.0);
            draw_text_5x7_centered(pixmap, &b.label, b.pos[0], b.pos[1], cell, ink);
        }

        // MODULATES readout
        draw_modulates(
            pixmap,
            bay.modulates,
            &view.routing.to[k],
            col,
            cabinet.map(|p| p.finish),
        );
    }
}

fn paint_lights(pixmap: &mut Pixmap, assets: &LfoPanelAssets, view: &LfoPanelView) {
    for bay in &assets.manifest.lfos {
        let k = bay.index.min(LFOS - 1);
        let col = PHOSPHOR[k];
        draw_playhead(
            pixmap,
            bay.screen,
            &view.settings[k],
            &view.readings[k],
            col,
        );
        // OUT jack: phosphor halo while it modulates something or is being dragged
        let assigned = view.routing.to[k].iter().any(Option::is_some);
        let [jx, jy] = bay.jack.pos;
        if view.dragging == Some(k) {
            for (r, a) in [(44.0, 0.10), (38.0, 0.18)] {
                fill_circle(pixmap, jx, jy, r, rgba(col, a));
            }
        }
        if assigned || view.dragging == Some(k) {
            let live = if view.readings[k].active {
                0.55 + 0.35 * view.readings[k].value.abs()
            } else {
                0.4
            };
            if let Some(ring) = PathBuilder::from_circle(jx, jy, 33.0) {
                stroke_path(pixmap, &ring, rgba(col, live * 0.35), 7.0);
                stroke_path(pixmap, &ring, rgba(col, live), 2.0);
            }
        }
    }
}

fn draw_crt(p: &mut Pixmap, r: [f32; 4], s: &LfoSettings, col: [u8; 3]) {
    let [x0, y0, x1, y1] = r;
    // Everything scales with the tube: `k` = 1 on the old 136 px tube, about 1.6 on the 215 px one;
    // strokes and dots grow by its square root so the trace stays crisp rather than fat.
    let k = ((y1 - y0) / 136.0).max(1.0);
    let kw = k.sqrt();
    let pad = 10.0 * kw;
    let (gx0, gy0, gx1, gy1) = (x0 + pad, y0 + pad, x1 - pad, y1 - pad);
    let dim = if s.on { 1.0 } else { 0.35 };

    // Phosphor-tinted tube face, a faint curved-glass sheen along its top, and the graticule
    fill_rrect(
        p,
        x0 + 2.0,
        y0 + 2.0,
        x1 - x0 - 4.0,
        y1 - y0 - 4.0,
        6.0 * k,
        rgba(col, 0.035),
    );
    fill_rrect(
        p,
        x0 + 6.0,
        y0 + 4.0,
        x1 - x0 - 12.0,
        (y1 - y0) * 0.22,
        5.0 * k,
        Color::from_rgba8(255, 255, 255, 5),
    );
    // Divisions: 10 across, and 4 down on the short tube or 6 once it is tall enough
    let rows = if y1 - y0 >= 180.0 { 6 } else { 4 };
    let mut grid = PathBuilder::new();
    let mut axis = PathBuilder::new();
    for i in 0..=10 {
        let gx = gx0 + (gx1 - gx0) * i as f32 / 10.0;
        let pb = if i == 5 { &mut axis } else { &mut grid };
        pb.move_to(gx, gy0);
        pb.line_to(gx, gy1);
    }
    for i in 0..=rows {
        let gy = gy0 + (gy1 - gy0) * i as f32 / rows as f32;
        let pb = if i == rows / 2 { &mut axis } else { &mut grid };
        pb.move_to(gx0, gy);
        pb.line_to(gx1, gy);
    }
    // Minor ticks along the centre axes (five per division), as on a scope's graticule
    let (acx, acy) = ((gx0 + gx1) * 0.5, (gy0 + gy1) * 0.5);
    let tick = 3.0 * kw;
    for i in 0..=50 {
        let gx = gx0 + (gx1 - gx0) * i as f32 / 50.0;
        axis.move_to(gx, acy - tick);
        axis.line_to(gx, acy + tick);
    }
    for i in 0..=(rows * 5) {
        let gy = gy0 + (gy1 - gy0) * i as f32 / (rows * 5) as f32;
        axis.move_to(acx - tick, gy);
        axis.line_to(acx + tick, gy);
    }
    if let Some(g) = grid.finish() {
        stroke_path(p, &g, rgba(col, 0.10 * dim), 1.0);
    }
    if let Some(a) = axis.finish() {
        stroke_path(p, &a, rgba(col, 0.20 * dim), 1.0);
    }

    // Legend strip: MODE on the left, rate / division on the right
    let legend_h = 20.0 * k;
    let lc = 1.6 * k;
    let inset = 4.0 * k;
    draw_text_5x7(
        p,
        s.mode.label(),
        gx0 + inset,
        gy0 + inset,
        lc,
        200.0 * k,
        rgba(col, 0.62 * dim),
    );
    let mut buf = [0u8; 16];
    let txt = s.rate_legend().write(&mut buf);
    let n = txt.chars().count() as f32;
    let tw = (n - 1.0).max(0.0) * 6.2 * lc + 5.0 * lc;
    draw_text_5x7(
        p,
        txt,
        gx1 - inset - tw,
        gy0 + inset,
        lc,
        tw + 4.0,
        rgba(col, 0.62 * dim),
    );

    // Trace: one cycle from PHASE across the glass
    let amp = (gy1 - gy0 - legend_h) * 0.5 - 7.0 * k;
    let mid = (gy0 + legend_h + gy1) * 0.5;
    let (tx0, tx1) = (gx0 + 6.0 * k, gx1 - 6.0 * k);
    const K: usize = 192;
    let mut slow = PathBuilder::new();
    let mut fast = PathBuilder::new();
    let mut open = false;
    let mut prev = (0.0f32, 0.0f32);
    for i in 0..K {
        let f = i as f32 / (K - 1) as f32;
        let v = s.cycle_at(f64::from(f)) as f32;
        let pt = (tx0 + (tx1 - tx0) * f, mid - amp * v.clamp(-1.0, 1.0));
        if i > 0 {
            if (pt.1 - prev.1).abs() > 6.0 * (pt.0 - prev.0).abs().max(0.01) {
                fast.move_to(prev.0, prev.1);
                fast.line_to(prev.0, pt.1);
                open = false;
                prev = (prev.0, pt.1);
            }
            if !open {
                slow.move_to(prev.0, prev.1);
                open = true;
            }
            slow.line_to(pt.0, pt.1);
        }
        prev = pt;
    }
    if let Some(path) = slow.finish() {
        for (w, a) in [(18.0, 0.05), (11.0, 0.08), (6.0, 0.22), (3.4, 0.45)] {
            stroke_path(p, &path, rgba(col, a * dim), w * kw);
        }
        stroke_path(p, &path, rgba(col, dim), 2.0 * kw);
        stroke_path(
            p,
            &path,
            Color::from_rgba8(255, 250, 236, (120.0 * dim) as u8),
            0.9 * kw,
        );
    }
    if let Some(path) = fast.finish() {
        stroke_path(p, &path, rgba(col, 0.18 * dim), 3.4 * kw);
        stroke_path(p, &path, rgba(col, 0.40 * dim), 1.1 * kw);
    }
}
fn draw_playhead(p: &mut Pixmap, r: [f32; 4], s: &LfoSettings, reading: &LfoReading, col: [u8; 3]) {
    let [x0, y0, x1, y1] = r;
    let k = ((y1 - y0) / 136.).max(1.);
    let kw = k.sqrt();
    let pad = 10. * kw;
    let (gx0, gy0, gx1, gy1) = (x0 + pad, y0 + pad, x1 - pad, y1 - pad);
    let dim = if s.on { 1. } else { 0.35 };
    let legend_h = 20. * k;
    let amp = (gy1 - gy0 - legend_h) * 0.5 - 7. * k;
    let mid = (gy0 + legend_h + gy1) * 0.5;
    let (tx0, tx1) = (gx0 + 6. * k, gx1 - 6. * k);
    // Playhead orb where the generator is now
    let f = (f64::from(reading.phase) - s.phase_cycles()).rem_euclid(1.0) as f32;
    let f = if s.mode == LfoMode::Env && !reading.active {
        1.0
    } else {
        f
    };
    let v = s.cycle_at(f64::from(f)) as f32;
    let (ox, oy) = (tx0 + (tx1 - tx0) * f, mid - amp * v.clamp(-1.0, 1.0));
    let glow = if reading.active { 1.0 } else { 0.45 } * dim;
    fill_circle(p, ox, oy, 13.0 * kw, rgba(col, 0.16 * glow));
    fill_circle(p, ox, oy, 8.0 * kw, rgba(col, 0.45 * glow));
    fill_circle(
        p,
        ox,
        oy,
        4.5 * kw,
        Color::from_rgba8(255, 248, 230, (255.0 * glow) as u8),
    );
}

fn draw_modulates(
    p: &mut Pixmap,
    r: [f32; 4],
    slots: &[Option<LfoAssign>; MAX_ASSIGNS_PER_LFO],
    col: [u8; 3],
    finish: Option<crate::panel::wave4::Finish>,
) {
    let cx = (r[0] + r[2]) * 0.5;
    let cy = (r[1] + r[3]) * 0.5;
    // Dot-matrix size follows the window: 2.2 in the 52 px well, about 3.4 in the 74 px one.
    let cell = ((r[3] - r[1]) / 22.0).clamp(2.2, 3.6);
    let mut it = slots.iter().flatten();
    let Some(first) = it.next() else {
        draw_text_5x7_centered(
            p,
            "NOT IN USE",
            cx,
            cy,
            cell,
            finish.map_or(Color::from_rgba8(122, 82, 48, 175), |f| {
                crate::panel::wave4::paint(f.muted())
            }),
        );
        return;
    };
    let more = it.count();
    let mut buf = [0u8; 32];
    let mut w = ByteWriter {
        buf: &mut buf[..],
        n: 0,
    };
    w.push_str(first.target.short_name());
    w.push(b' ');
    w.push_signed_int((first.depth * 100.0).round() as i32);
    if more > 0 {
        w.push_str(" +");
        w.push_uint(more as u32);
    }
    let n = w.n;
    let txt = std::str::from_utf8(&buf[..n]).unwrap_or("");
    draw_text_5x7_centered(p, txt, cx, cy, cell, rgba(col, 0.30));
    draw_text_5x7_centered(p, txt, cx + 0.4, cy, cell, rgba(col, 1.0));
}

/// A modulatable knob's place in the editor's canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnobAnchor {
    pub target: LfoModTarget,
    pub cx: f32,
    pub cy: f32,
    /// The knob's hit radius; rings start just outside it.
    pub r: f32,
    /// The knob's travel now (0..1), before modulation.
    pub travel: f32,
}

#[derive(Deserialize)]
struct AnchorKnob {
    id: String,
    pos: [f32; 2],
    hit_r: f32,
}

#[derive(Deserialize)]
struct AnchorJack {
    id: String,
    pos: [f32; 2],
}

#[derive(Deserialize)]
struct AnchorManifest {
    knobs: Vec<AnchorKnob>,
    #[serde(default)]
    jacks: Vec<AnchorJack>,
}

/// Anchors for every modulatable target: continuous knobs from `manifest.json` &
/// `output-manifest.json`, PLUS all 17 MS-20 patchbay INPUT jacks from `manifest.json`.
pub fn knob_anchors_from_manifests(
    main_json: &str,
    output_json: &str,
    output_y: f32,
) -> Vec<KnobAnchor> {
    let mut out = Vec::new();
    for (json, dy) in [(main_json, 0.0f32), (output_json, output_y)] {
        if let Ok(m) = serde_json::from_str::<AnchorManifest>(json) {
            for k in m.knobs {
                if let Some(target) = LfoModTarget::from_id(&k.id) {
                    out.push(KnobAnchor {
                        target,
                        cx: k.pos[0],
                        cy: k.pos[1] + dy,
                        r: k.hit_r,
                        travel: 0.0,
                    });
                }
            }
            for j in m.jacks {
                if let Some(target) = LfoModTarget::from_patch_jack_id(&j.id) {
                    out.push(KnobAnchor {
                        target,
                        cx: j.pos[0],
                        cy: j.pos[1] + dy,
                        r: 28.0,
                        travel: 0.5,
                    });
                }
            }
        }
    }
    out
}

/// CA-72's coloured modulation rings around every modulated knob: per LFO (inner to outer, in
/// LFO order) a faint track, the depth's arc from the knob's travel, and a bright dot where the
/// LFO has the knob now.
pub fn draw_knob_mod_rings(
    pixmap: &mut Pixmap,
    routing: &LfoRouting,
    readings: &[LfoReading; LFOS],
    anchors: &[KnobAnchor],
) {
    for a in anchors {
        let mut ring = 0;
        for k in 0..LFOS {
            let Some(depth) = routing.depth(k, a.target) else {
                continue;
            };
            let col = PHOSPHOR[k];
            let r = a.r + 7.0 + 7.0 * ring as f32;
            ring += 1;
            dial_arc(
                pixmap,
                a.cx,
                a.cy,
                r,
                0.0,
                1.0,
                3.0,
                Color::from_rgba8(8, 8, 10, 150),
            );
            let end = (a.travel + depth).clamp(0.0, 1.0);
            dial_arc(pixmap, a.cx, a.cy, r, a.travel, end, 6.0, rgba(col, 0.22));
            dial_arc(pixmap, a.cx, a.cy, r, a.travel, end, 3.0, rgba(col, 0.92));
            let live = (a.travel + depth * readings[k].value).clamp(0.0, 1.0);
            let (dx, dy) = dial_point(a.cx, a.cy, r, live);
            let glow = if readings[k].active { 1.0 } else { 0.5 };
            fill_circle(pixmap, dx, dy, 6.5, rgba(col, 0.35 * glow));
            fill_circle(
                pixmap,
                dx,
                dy,
                3.2,
                Color::from_rgba8(255, 248, 232, (255.0 * glow) as u8),
            );
        }
    }
}

/// The patch cord while dragging from LFO `lfo`'s OUT jack (`from`) to the pointer (`to`): a
/// sagging cubic Bézier with a soft shadow, a phosphor-tinted sleeve and a 3.5 mm plug tip.
/// `over_knob` brightens it when it would drop onto a modulatable knob.
pub fn draw_lfo_drag_cord(
    pixmap: &mut Pixmap,
    lfo: usize,
    from: (f32, f32),
    to: (f32, f32),
    over_knob: bool,
) {
    let col = PHOSPHOR[lfo.min(LFOS - 1)];
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dist = (x1 - x0).hypot(y1 - y0);
    // Gravity: the cord hangs below the straight line between its ends, more the longer it is.
    let sag = (dist * 0.16).clamp(18.0, 150.0);
    let c0 = (x0 + (x1 - x0) / 3.0, y0 + (y1 - y0) / 3.0 + sag);
    let c1 = (x0 + (x1 - x0) * 2.0 / 3.0, y0 + (y1 - y0) * 2.0 / 3.0 + sag);
    let build = |dx: f32, dy: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(x0 + dx, y0 + dy);
        pb.cubic_to(c0.0 + dx, c0.1 + dy, c1.0 + dx, c1.1 + dy, x1 + dx, y1 + dy);
        pb.finish()
    };
    if let Some(shadow) = build(6.0, 10.0) {
        stroke_path(pixmap, &shadow, Color::from_rgba8(0, 0, 0, 70), 16.0);
        stroke_path(pixmap, &shadow, Color::from_rgba8(0, 0, 0, 60), 10.0);
    }
    if let Some(cord) = build(0.0, 0.0) {
        let glow = if over_knob { 0.40 } else { 0.18 };
        stroke_path(pixmap, &cord, rgba(col, glow), 20.0);
        stroke_path(pixmap, &cord, Color::from_rgba8(18, 18, 20, 255), 10.0);
        stroke_path(pixmap, &cord, rgba(col, 0.95), 7.0);
        stroke_path(pixmap, &cord, Color::from_rgba8(255, 255, 255, 70), 2.0);
    }
    // Plug at the jack and at the pointer
    for (x, y, r) in [(x0, y0, 15.0), (x1, y1, 17.0)] {
        fill_circle(
            pixmap,
            x + 3.0,
            y + 5.0,
            r + 2.0,
            Color::from_rgba8(0, 0, 0, 80),
        );
        fill_circle(pixmap, x, y, r, Color::from_rgba8(30, 30, 33, 255));
        fill_circle(pixmap, x, y, r - 3.0, rgba(col, 0.95));
        fill_circle(
            pixmap,
            x - r * 0.3,
            y - r * 0.3,
            r * 0.28,
            Color::from_rgba8(255, 255, 255, 110),
        );
    }
    if over_knob {
        if let Some(ring) = PathBuilder::from_circle(x1, y1, 28.0) {
            stroke_path(pixmap, &ring, rgba(col, 0.85), 2.5);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Drag target rings, LFO-to-patchbay cords, and CA-72 hover pop-up depth dial card
// ---------------------------------------------------------------------------------------------

/// Highlights every valid modulatable knob and MS-20 patchbay INPUT jack while dragging from an
/// LFO OUT jack (CA-72 workflow: "While you drag, every knob/jack that can take it is ringed").
pub fn draw_lfo_target_highlights(
    pixmap: &mut Pixmap,
    lfo: usize,
    anchors: &[KnobAnchor],
    hovered: Option<LfoModTarget>,
) {
    let col = PHOSPHOR[lfo.min(LFOS - 1)];
    for a in anchors {
        let is_hot = hovered == Some(a.target);
        let r = a.r + if a.target.is_patch_jack() { 9.0 } else { 8.0 };
        if let Some(c) = PathBuilder::from_circle(a.cx, a.cy, r) {
            if is_hot {
                stroke_path(pixmap, &c, rgba(col, 0.35), 9.0);
                stroke_path(pixmap, &c, rgba(col, 0.98), 3.2);
            } else {
                stroke_path(pixmap, &c, rgba(col, 0.38), 2.0);
            }
        }
    }
}

/// Renders LFOs patched directly into MS-20 patchbay INPUT jacks:
/// - When the LFO drawer is open (`show_full_cords`), draws a glowing glossy colored patch cord
///   from the LFO OUT jack up to the MS-20 input jack.
/// - On all tabs, draws a seated colored plug cap + live LED halo on the MS-20 input jack so
///   the connection stays clearly visible even when switching to PANEL / OUTPUT / ARP.
pub fn draw_lfo_jack_cables(
    pixmap: &mut Pixmap,
    assets: &LfoPanelAssets,
    routing: &LfoRouting,
    readings: &[LfoReading; LFOS],
    anchors: &[KnobAnchor],
    show_full_cords: bool,
) {
    for (lfo_idx, slots) in routing.to.iter().enumerate() {
        let col = PHOSPHOR[lfo_idx];
        let from = assets.jack_pos(lfo_idx);
        let live_val = readings[lfo_idx].value;
        for a in slots.iter().flatten() {
            if !a.target.is_patch_jack() {
                continue;
            }
            let Some(anc) = anchors.iter().find(|x| x.target == a.target) else {
                continue;
            };
            let (x0, y0) = (from[0], from[1]);
            let (x1, y1) = (anc.cx, anc.cy);

            if show_full_cords {
                let dist = (x1 - x0).hypot(y1 - y0);
                let sag = (dist * 0.14).clamp(24.0, 160.0);
                let c0 = (x0 + (x1 - x0) / 3.0, y0 + (y1 - y0) / 3.0 + sag);
                let c1 = (x0 + (x1 - x0) * 2.0 / 3.0, y0 + (y1 - y0) * 2.0 / 3.0 + sag);
                let build = |dx: f32, dy: f32| {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x0 + dx, y0 + dy);
                    pb.cubic_to(c0.0 + dx, c0.1 + dy, c1.0 + dx, c1.1 + dy, x1 + dx, y1 + dy);
                    pb.finish()
                };
                if let Some(shadow) = build(6.0, 10.0) {
                    stroke_path(pixmap, &shadow, Color::from_rgba8(0, 0, 0, 58), 14.0);
                }
                if let Some(cord) = build(0.0, 0.0) {
                    let pulse = 0.14 + 0.18 * (live_val * a.depth).abs().clamp(0.0, 1.0);
                    stroke_path(pixmap, &cord, rgba(col, pulse), 18.0);
                    stroke_path(pixmap, &cord, Color::from_rgba8(18, 18, 20, 235), 9.0);
                    stroke_path(pixmap, &cord, rgba(col, 0.90), 6.0);
                    stroke_path(pixmap, &cord, Color::from_rgba8(255, 255, 255, 65), 1.8);
                }
                // Plug collar on LFO OUT jack
                fill_circle(pixmap, x0, y0, 14.0, Color::from_rgba8(24, 24, 28, 255));
                fill_circle(pixmap, x0, y0, 10.5, rgba(col, 0.92));
            }

            // Seated colored plug cap on the MS-20 patchbay INPUT jack (visible on every tab)
            fill_circle(
                pixmap,
                x1 + 2.5,
                y1 + 4.0,
                19.0,
                Color::from_rgba8(0, 0, 0, 95),
            );
            fill_circle(pixmap, x1, y1, 17.5, Color::from_rgba8(26, 26, 30, 255));
            fill_circle(pixmap, x1, y1, 14.0, rgba(col, 0.92));
            fill_circle(
                pixmap,
                x1 - 4.5,
                y1 - 4.5,
                4.2,
                Color::from_rgba8(255, 255, 255, 115),
            );
            let tag = ["L1", "L2", "L3", "L4"][lfo_idx];
            draw_text_5x7_centered(
                pixmap,
                tag,
                x1,
                y1 + 0.5,
                1.7,
                Color::from_rgba8(14, 14, 16, 245),
            );
        }
    }
}

/// Hit region inside a CA-72 modulation depth pop-up card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupHit {
    /// Mini-dial for `lfo` (drag vertically for depth, double-click or right-click to remove).
    Dial(usize),
    /// The `×` remove badge on `lfo`'s cell.
    Remove(usize),
    /// Inside the pop-up card background (absorbs clicks so controls behind aren't triggered).
    Background,
}

const POPUP_CELL_W: f32 = 148.0;
const POPUP_CARD_H: f32 = 178.0;
const POPUP_PAD_X: f32 = 12.0;
const POPUP_GAP_Y: f32 = 18.0;
const POPUP_DIAL_R: f32 = 40.0;

/// Face-space `[x0, y0, x1, y1]` of the CA-72 depth pop-up card for `anchor` with `n_dials` LFOs.
/// Prefers placing the card directly below the control; flips above if near the bottom edge.
pub fn popup_bounds(anchor: KnobAnchor, n_dials: usize, canvas_w: f32, canvas_h: f32) -> [f32; 4] {
    let n = n_dials.clamp(1, LFOS) as f32;
    let w = POPUP_PAD_X * 2.0 + n * POPUP_CELL_W;
    let h = POPUP_CARD_H;
    let x0 = (anchor.cx - w * 0.5).clamp(16.0, (canvas_w - w - 16.0).max(16.0));
    let below_y = anchor.cy + anchor.r + POPUP_GAP_Y;
    let y0 = if below_y + h + 12.0 <= canvas_h {
        below_y
    } else {
        (anchor.cy - anchor.r - POPUP_GAP_Y - h).max(16.0)
    };
    [x0, y0, x0 + w, y0 + h]
}

fn popup_cell_center(bounds: [f32; 4], cell_idx: usize) -> (f32, f32) {
    let cx = bounds[0] + POPUP_PAD_X + (cell_idx as f32 + 0.5) * POPUP_CELL_W;
    let cy = bounds[1] + 88.0;
    (cx, cy)
}

fn popup_remove_center(bounds: [f32; 4], cell_idx: usize) -> (f32, f32) {
    let x1 = bounds[0] + POPUP_PAD_X + (cell_idx as f32 + 1.0) * POPUP_CELL_W;
    (x1 - 16.0, bounds[1] + 20.0)
}

/// Hit-tests `(fx, fy)` against the CA-72 modulation depth pop-up card.
pub fn hit_popup(
    anchor: KnobAnchor,
    sources: &[(usize, f32)],
    canvas_w: f32,
    canvas_h: f32,
    fx: f32,
    fy: f32,
) -> Option<PopupHit> {
    if sources.is_empty() {
        return None;
    }
    let b = popup_bounds(anchor, sources.len(), canvas_w, canvas_h);
    if fx < b[0] || fx > b[2] || fy < b[1] || fy > b[3] {
        return None;
    }
    for (idx, &(lfo, _)) in sources.iter().enumerate() {
        let (rx, ry) = popup_remove_center(b, idx);
        if (fx - rx).hypot(fy - ry) <= 15.0 {
            return Some(PopupHit::Remove(lfo));
        }
        let (cx, cy) = popup_cell_center(b, idx);
        if (fx - cx).hypot(fy - cy) <= POPUP_DIAL_R + 14.0 {
            return Some(PopupHit::Dial(lfo));
        }
        // Clicking anywhere in the cell column (label/readout too) grabs that dial cleanly
        let col_x0 = b[0] + POPUP_PAD_X + idx as f32 * POPUP_CELL_W;
        if fx >= col_x0 && fx <= col_x0 + POPUP_CELL_W {
            return Some(PopupHit::Dial(lfo));
        }
    }
    Some(PopupHit::Background)
}

/// Returns true while the cursor is over the target knob/jack, the pop-up card, OR the bridge
/// corridor connecting them so moving from the knob to the depth dial never drops hover.
pub fn popup_hover_zone_contains(
    anchor: KnobAnchor,
    n_dials: usize,
    canvas_w: f32,
    canvas_h: f32,
    fx: f32,
    fy: f32,
) -> bool {
    if (fx - anchor.cx).hypot(fy - anchor.cy) <= anchor.r + 20.0 {
        return true;
    }
    let b = popup_bounds(anchor, n_dials, canvas_w, canvas_h);
    let pad = 10.0;
    if fx >= b[0] - pad && fx <= b[2] + pad && fy >= b[1] - pad && fy <= b[3] + pad {
        return true;
    }
    // Vertical corridor between anchor and popup card
    let bx0 = (anchor.cx - anchor.r - 12.0).min(b[0]);
    let bx1 = (anchor.cx + anchor.r + 12.0).max(b[2]);
    let by0 = anchor.cy.min(b[1]);
    let by1 = anchor.cy.max(b[3]);
    fx >= bx0 && fx <= bx1 && fy >= by0 && fy <= by1
}

/// Draws the CA-72-style floating dark pop-up card with one interactive bipolar depth dial per
/// LFO modulating `anchor` (matching `ca72-mc79cmp/docs/images/quick-start/05-lfo.png`).
pub fn draw_lfo_depth_popup(
    pixmap: &mut Pixmap,
    anchor: KnobAnchor,
    sources: &[(usize, f32)],
    readings: &[LfoReading; LFOS],
    hover: Option<PopupHit>,
    active_drag_lfo: Option<usize>,
    canvas_w: f32,
    canvas_h: f32,
) {
    draw_depth_card(
        pixmap,
        anchor,
        sources,
        readings,
        hover,
        active_drag_lfo,
        canvas_w,
        canvas_h,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_depth_card(
    pixmap: &mut Pixmap,
    anchor: KnobAnchor,
    sources: &[(usize, f32)],
    readings: &[LfoReading; LFOS],
    hover: Option<PopupHit>,
    active_drag_lfo: Option<usize>,
    canvas_w: f32,
    canvas_h: f32,
    finish: Option<crate::panel::wave4::Finish>,
) {
    use crate::panel::wave4::paint;
    if sources.is_empty() {
        return;
    }
    let b = popup_bounds(anchor, sources.len(), canvas_w, canvas_h);
    let (x0, y0, x1, y1) = (b[0], b[1], b[2], b[3]);
    let w = x1 - x0;
    let h = y1 - y0;

    // Soft cast shadow behind card
    fill_rrect(
        pixmap,
        x0 + 6.0,
        y0 + 10.0,
        w,
        h,
        14.0,
        Color::from_rgba8(0, 0, 0, 125),
    );
    fill_rrect(
        pixmap,
        x0 + 2.0,
        y0 + 4.0,
        w,
        h,
        14.0,
        Color::from_rgba8(0, 0, 0, 90),
    );

    // Card body (sleek dark slate matching CA-72)
    fill_rrect(
        pixmap,
        x0,
        y0,
        w,
        h,
        13.0,
        finish.map_or(Color::from_rgba8(24, 26, 31, 244), |f| paint(f.glass)),
    );
    // Crisp metallic bevel border
    let mut border = PathBuilder::new();
    let r = 13.0;
    border.move_to(x0 + r, y0);
    border.line_to(x1 - r, y0);
    border.quad_to(x1, y0, x1, y0 + r);
    border.line_to(x1, y1 - r);
    border.quad_to(x1, y1, x1 - r, y1);
    border.line_to(x0 + r, y1);
    border.quad_to(x0, y1, x0, y1 - r);
    border.line_to(x0, y0 + r);
    border.quad_to(x0, y0, x0 + r, y0);
    border.close();
    if let Some(path) = border.finish() {
        stroke_path(
            pixmap,
            &path,
            finish.map_or(Color::from_rgba8(96, 102, 114, 215), |f| paint(f.trim)),
            2.0,
        );
    }

    for (idx, &(lfo, depth)) in sources.iter().enumerate() {
        let col = PHOSPHOR[lfo.min(LFOS - 1)];
        let (cx, cy) = popup_cell_center(b, idx);
        let is_hot = hover == Some(PopupHit::Dial(lfo)) || active_drag_lfo == Some(lfo);

        // Subtle divider between cells
        if idx > 0 {
            let dx = b[0] + POPUP_PAD_X + idx as f32 * POPUP_CELL_W;
            let mut pb = PathBuilder::new();
            pb.move_to(dx, y0 + 14.0);
            pb.line_to(dx, y1 - 14.0);
            if let Some(p) = pb.finish() {
                stroke_path(
                    pixmap,
                    &p,
                    finish.map_or(Color::from_rgba8(64, 68, 78, 160), |f| paint(f.key)),
                    1.5,
                );
            }
        }

        // Top label: LFO 1..4 in phosphor color
        let label = ["LFO 1", "LFO 2", "LFO 3", "LFO 4"][lfo.min(3)];
        draw_text_5x7_centered(pixmap, label, cx, y0 + 22.0, 2.3, rgba(col, 0.96));

        // Top-right × remove badge
        let (rx, ry) = popup_remove_center(b, idx);
        let rm_hot = hover == Some(PopupHit::Remove(lfo));
        if rm_hot {
            fill_circle(pixmap, rx, ry, 12.0, Color::from_rgba8(210, 62, 54, 220));
        }
        let x_col = if rm_hot {
            Color::from_rgba8(255, 248, 244, 255)
        } else {
            finish.map_or(Color::from_rgba8(130, 136, 148, 200), |f| paint(f.text))
        };
        let mut xpb = PathBuilder::new();
        xpb.move_to(rx - 5.0, ry - 5.0);
        xpb.line_to(rx + 5.0, ry + 5.0);
        xpb.move_to(rx + 5.0, ry - 5.0);
        xpb.line_to(rx - 5.0, ry + 5.0);
        if let Some(xp) = xpb.finish() {
            stroke_path(pixmap, &xp, x_col, 2.2);
        }

        // Recessed dark circular dial well (matches CA-72 05-lfo.png)
        fill_circle(
            pixmap,
            cx,
            cy,
            POPUP_DIAL_R + 3.0,
            finish.map_or(Color::from_rgba8(10, 11, 14, 255), |f| paint(f.trim)),
        );
        fill_circle(
            pixmap,
            cx,
            cy,
            POPUP_DIAL_R,
            if is_hot {
                finish.map_or(Color::from_rgba8(20, 22, 27, 255), |f| paint(f.key))
            } else {
                finish.map_or(Color::from_rgba8(15, 16, 20, 255), |f| paint(f.glass))
            },
        );
        if let Some(rim) = PathBuilder::from_circle(cx, cy, POPUP_DIAL_R) {
            stroke_path(
                pixmap,
                &rim,
                if is_hot {
                    rgba(col, 0.55)
                } else {
                    finish.map_or(Color::from_rgba8(62, 66, 76, 190), |f| paint(f.trim))
                },
                1.6,
            );
        }

        // Dial track arc (0..1 = -135° .. +135°, 0.5 = 12 o'clock = 0% depth)
        let arc_r = POPUP_DIAL_R - 7.0;
        dial_arc(
            pixmap,
            cx,
            cy,
            arc_r,
            0.0,
            1.0,
            4.0,
            finish.map_or(Color::from_rgba8(38, 41, 48, 220), |f| paint(f.key)),
        );

        // Glowing colored depth arc from 12 o'clock (0.5) to depth position
        let t_depth = (0.5 + depth * 0.5).clamp(0.0, 1.0);
        if (t_depth - 0.5).abs() > 0.004 {
            dial_arc(pixmap, cx, cy, arc_r, 0.5, t_depth, 8.0, rgba(col, 0.25));
            dial_arc(pixmap, cx, cy, arc_r, 0.5, t_depth, 4.5, rgba(col, 0.96));
        } else {
            // Subtle center tick when at 0%
            let (tx, ty) = dial_point(cx, cy, arc_r, 0.5);
            fill_circle(pixmap, tx, ty, 3.0, rgba(col, 0.75));
        }

        // Live modulation swing dot on the outer edge
        let live_t = (0.5 + depth * readings[lfo.min(3)].value * 0.5).clamp(0.0, 1.0);
        let (lx, ly) = dial_point(cx, cy, arc_r, live_t);
        fill_circle(pixmap, lx, ly, 3.4, Color::from_rgba8(255, 248, 232, 230));

        // Crisp white pointer needle from center toward depth angle (just like CA-72)
        let (nx, ny) = dial_point(cx, cy, POPUP_DIAL_R - 11.0, t_depth);
        let mut npb = PathBuilder::new();
        npb.move_to(cx, cy);
        npb.line_to(nx, ny);
        if let Some(np) = npb.finish() {
            stroke_path(
                pixmap,
                &np,
                finish.map_or(Color::from_rgba8(244, 245, 248, 250), |f| paint(f.text)),
                3.0,
            );
        }
        fill_circle(
            pixmap,
            cx,
            cy,
            4.2,
            finish.map_or(Color::from_rgba8(210, 214, 222, 255), |f| paint(f.lamp)),
        );

        // Bottom percentage readout: "+25 %", "-40 %", "0 %"
        let pct = (depth * 100.0).round() as i32;
        let mut buf = [0u8; 16];
        let mut bw = ByteWriter {
            buf: &mut buf[..],
            n: 0,
        };
        if pct == 0 {
            bw.push_str("0 %");
        } else {
            bw.push_signed_int(pct);
            bw.push_str(" %");
        }
        let n = bw.n;
        let txt = std::str::from_utf8(&buf[..n]).unwrap_or("");
        draw_text_5x7_centered(
            pixmap,
            txt,
            cx,
            y1 - 24.0,
            2.4,
            if is_hot {
                Color::from_rgba8(255, 250, 240, 255)
            } else {
                finish.map_or(Color::from_rgba8(216, 220, 228, 235), |f| paint(f.text))
            },
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    fn settings1(s: LfoSettings) -> [LfoSettings; LFOS] {
        [
            s,
            LfoSettings::default(),
            LfoSettings::default(),
            LfoSettings::default(),
        ]
    }

    fn run(bank: &mut LfoBank, s: &[LfoSettings; LFOS], t: LfoTransport, secs: f64, block: usize) {
        let blocks = (secs * SR / block as f64).round() as usize;
        for _ in 0..blocks {
            bank.process(s, t, block, None);
        }
    }

    #[test]
    fn waveform_shapes_match_ca72_legends() {
        // Triangle
        assert!(close(wave_value(0.0, 0.0), -1.0, 1e-12));
        assert!(close(wave_value(0.0, 0.25), 0.0, 1e-12));
        assert!(close(wave_value(0.0, 0.5), 1.0, 1e-12));
        assert!(close(wave_value(0.0, 0.75), 0.0, 1e-12));
        // Shark tooth: up over 14/22, drop to 0, down to -1
        assert!(close(wave_value(1.0, SHARK_PEAK - 1e-9), 1.0, 1e-6));
        assert!(close(wave_value(1.0, SHARK_PEAK), 0.0, 1e-12));
        assert!(close(wave_value(1.0, 0.999_999), -1.0, 1e-4));
        assert!(close(wave_value(1.0, 7.0 / 22.0), 0.0, 1e-12));
        // Saw
        assert!(close(wave_value(2.0, 0.25), -0.5, 1e-12));
        // Square, wide 30 %, narrow 17.9 %
        assert_eq!(wave_value(3.0, 0.49), 1.0);
        assert_eq!(wave_value(3.0, 0.51), -1.0);
        assert_eq!(wave_value(4.0, 0.29), 1.0);
        assert_eq!(wave_value(4.0, 0.31), -1.0);
        assert!(close(duty(4.0), 0.30, 1e-12));
        assert!(close(duty(5.0), 0.179, 1e-12));
        assert_eq!(wave_value(5.0, 0.17), 1.0);
        assert_eq!(wave_value(5.0, 0.19), -1.0);
        // Continuous morph halfway TRI -> SHARK at p = 0.5
        let shark_half = -1.0 + 2.0 * 0.5 / SHARK_PEAK;
        assert!(close(
            wave_value(0.5, 0.5),
            0.5 * 1.0 + 0.5 * shark_half,
            1e-12
        ));
        // ... and past NARROW to the 6.4 % floor
        assert!(close(duty(SHAPE_PLACES), 0.0640, 1e-3));
        // REV reads backwards: a falling saw
        assert!(close(wave_read(2.0, 0.25, true), 0.5, 1e-12));
        // UNI
        let s = LfoSettings {
            uni: true,
            wave: LfoWave::Sawtooth,
            ..LfoSettings::default()
        };
        assert!(close(s.shaped(0.0), 0.0, 1e-12) && close(s.shaped(0.5), 0.5, 1e-12));
    }

    #[test]
    fn timed_divisions() {
        assert_eq!(LfoDivision::ALL.len(), 18);
        for w in LfoDivision::ALL.windows(2) {
            assert!(w[0].beats() > w[1].beats(), "{:?} !> {:?}", w[0], w[1]);
        }
        assert_eq!(LfoDivision::FourBars.beats(), 16.0);
        assert_eq!(LfoDivision::Quarter.beats(), 1.0);
        assert!(close(LfoDivision::EighthTriplet.beats(), 1.0 / 3.0, 1e-12));
        assert!(close(LfoDivision::Quarter.hz_at(120.0), 2.0, 1e-12));
        assert_eq!(LfoDivision::FourBars.label(), "4/1");
        assert_eq!(LfoDivision::ThirtySecond.label(), "1/32");
        for d in LfoDivision::ALL {
            assert_eq!(LfoDivision::from_id(d.id()), Some(d));
            assert_eq!(LfoDivision::from_travel(d.travel()), d);
        }
        // FREE + SYNC follows the host's beat position: 1/4 at beat 0.25 is a quarter cycle in.
        let s = settings1(LfoSettings {
            timed: true,
            wave: LfoWave::Sawtooth,
            ..LfoSettings::default()
        });
        let scope = LfoScope::new();
        let mut bank = LfoBank::new(SR);
        let t = LfoTransport {
            bpm: 120.0,
            beat_pos: Some(8.25),
            playing: true,
        };
        bank.process(&s, t, 64, Some(&scope));
        assert!(close(f64::from(scope.read(0).phase), 0.25, 1e-6));
        assert!(close(f64::from(bank.shared_value(0)), -0.5, 1e-6));
        // Not playing: runs on its own at the division's rate (120 BPM 1/4 = 2 Hz).
        let mut bank = LfoBank::new(SR);
        let stopped = LfoTransport {
            bpm: 120.0,
            beat_pos: None,
            playing: false,
        };
        run(&mut bank, &s, stopped, 0.125, 50);
        bank.process(&s, stopped, 1, Some(&scope));
        assert!(close(f64::from(scope.read(0).phase), 0.25, 1e-3));
    }

    #[test]
    fn dial_laws_round_trip() {
        for hz in [0.01f32, 0.1, 1.0, 2.0, 10.0, 50.0] {
            assert!((rate_from_travel(rate_to_travel(hz)) - hz).abs() < hz * 1e-3 + 1e-5);
        }
        assert_eq!(fade_from_travel(0.5), 0.0);
        assert!((fade_from_travel(1.0) - 10.0).abs() < 1e-5);
        assert!((fade_from_travel(0.0) + 10.0).abs() < 1e-5);
        for s in [-10.0f32, -1.0, -0.2, 0.0, 0.3, 1.0, 10.0] {
            assert!((fade_from_travel(fade_to_travel(s)) - s).abs() < 1e-3);
        }
    }

    #[test]
    fn fade_in_and_out() {
        // Square held high (PHASE 0, slow) so the output is just FADE's gain.
        let base = LfoSettings {
            wave: LfoWave::Square,
            rate_hz: 0.01,
            mode: LfoMode::Retrig,
            ..LfoSettings::default()
        };
        let t = LfoTransport::default();
        let s = settings1(LfoSettings {
            fade_sec: 1.0,
            ..base
        });
        let mut bank = LfoBank::new(SR);
        bank.process(&s, t, 64, None);
        assert_eq!(
            bank.shared_value(0),
            0.0,
            "fade-in before any note is silent"
        );
        bank.note_on(Some(0), &s, true);
        run(&mut bank, &s, t, 0.5, 48);
        bank.process(&s, t, 1, None);
        assert!(
            (bank.shared_value(0) - 0.5).abs() < 0.01,
            "{}",
            bank.shared_value(0)
        );
        run(&mut bank, &s, t, 0.6, 48);
        bank.process(&s, t, 1, None);
        assert!((bank.shared_value(0) - 1.0).abs() < 1e-6);

        let s = settings1(LfoSettings {
            fade_sec: -1.0,
            ..base
        });
        let mut bank = LfoBank::new(SR);
        bank.process(&s, t, 64, None);
        assert_eq!(
            bank.shared_value(0),
            1.0,
            "fade-out before a note is at full"
        );
        bank.note_on(Some(0), &s, true);
        run(&mut bank, &s, t, 0.25, 48);
        bank.process(&s, t, 1, None);
        assert!((bank.shared_value(0) - 0.75).abs() < 0.01);
        run(&mut bank, &s, t, 1.0, 48);
        bank.process(&s, t, 1, None);
        assert_eq!(bank.shared_value(0), 0.0);
    }

    #[test]
    fn env_is_one_shot_and_holds() {
        let s = settings1(LfoSettings {
            mode: LfoMode::Env,
            wave: LfoWave::Sawtooth,
            rate_hz: 10.0,
            ..LfoSettings::default()
        });
        let t = LfoTransport::default();
        let scope = LfoScope::new();
        let mut bank = LfoBank::new(SR);
        bank.process(&s, t, 32, Some(&scope));
        assert!(
            !scope.read(0).active,
            "ENV before its first note does not move"
        );
        bank.note_on(Some(0), &s, true);
        bank.process(&s, t, 32, Some(&scope));
        let first = bank.shared_value(0);
        assert!(first < -0.95, "starts at PHASE: {first}");
        run(&mut bank, &s, t, 0.05, 32);
        let mid = bank.shared_value(0);
        assert!(mid.abs() < 0.1, "half way through its cycle: {mid}");
        run(&mut bank, &s, t, 0.3, 32);
        bank.process(&s, t, 32, Some(&scope));
        let held = bank.shared_value(0);
        assert!(held > 0.999, "holds its last value: {held}");
        run(&mut bank, &s, t, 0.5, 32);
        assert_eq!(bank.shared_value(0), held);
        assert!(!bank.readings(&s)[0].active);
    }

    #[test]
    fn on_mutes_over_ten_ms_and_retrig_restarts() {
        let mut one = LfoSettings {
            wave: LfoWave::Square,
            rate_hz: 0.01,
            ..LfoSettings::default()
        };
        let t = LfoTransport::default();
        let mut bank = LfoBank::new(SR);
        bank.process(&settings1(one), t, 48, None);
        assert_eq!(bank.shared_value(0), 1.0);
        one.on = false;
        let s = settings1(one);
        bank.process(&s, t, 240, None); // 5 ms
        assert!((bank.shared_value(0) - 0.5).abs() < 1e-6);
        bank.process(&s, t, 240, None);
        bank.process(&s, t, 48, None);
        assert_eq!(bank.shared_value(0), 0.0);

        let s = settings1(LfoSettings {
            mode: LfoMode::Retrig,
            wave: LfoWave::Sawtooth,
            phase_deg: 90.0,
            ..LfoSettings::default()
        });
        let mut bank = LfoBank::new(SR);
        run(&mut bank, &s, t, 0.3, 64);
        bank.note_on(None, &s, false); // RETRIG restarts the shared LFO even without restart_shared
        bank.process(&s, t, 1, None);
        assert!(
            (bank.shared_value(0) + 0.5).abs() < 1e-6,
            "restarted at PHASE 90: {}",
            bank.shared_value(0)
        );
    }

    #[test]
    fn per_voice_lfos_when_mono_off() {
        let s = settings1(LfoSettings {
            mono: false,
            mode: LfoMode::Retrig,
            wave: LfoWave::Sawtooth,
            rate_hz: 1.0,
            ..LfoSettings::default()
        });
        let t = LfoTransport::default();
        let mut bank = LfoBank::new(SR);
        bank.note_on(Some(0), &s, true);
        run(&mut bank, &s, t, 0.25, 48);
        bank.note_on(Some(19), &s, false);
        bank.process(&s, t, 1, None);
        assert!((bank.voice_value(0, 0) - (-0.5)).abs() < 1e-3);
        assert!((bank.voice_value(19, 0) - (-1.0)).abs() < 1e-3);
        // Shared targets take the shared LFO; per-voice targets the voice's.
        let patch = LfoPatch::new();
        patch.assign(0, LfoModTarget::LpCut, 0.5).unwrap();
        patch.assign(0, LfoModTarget::Volume, 1.0).unwrap();
        let mut out = [0.0; LfoModTarget::COUNT];
        bank.target_offsets(&patch.routing(), &s, Some(19), &mut out);
        assert!((out[LfoModTarget::LpCut.index()] - 0.5 * bank.voice_value(19, 0)).abs() < 1e-6);
        assert!((out[LfoModTarget::Volume.index()] - bank.shared_value(0)).abs() < 1e-6);
        assert_eq!(apply_offset(0.9, 0.5), 1.0);
    }

    #[test]
    fn lfo_offsets_add_to_what_the_macros_put_there() {
        let s = settings1(LfoSettings {
            wave: LfoWave::Sawtooth,
            rate_hz: 1.0,
            ..LfoSettings::default()
        });
        let mut bank = LfoBank::new(SR);
        bank.note_on(None, &s, true);
        run(&mut bank, &s, LfoTransport::default(), 0.25, 48);
        let lfo = bank.shared_value(0);
        assert!(lfo.abs() > 0.1, "the LFO is moving: {lfo}");
        let patch = LfoPatch::new();
        patch.assign(0, LfoModTarget::Pw, 0.5).unwrap();
        patch.assign(0, LfoModTarget::LpCut, 0.25).unwrap();
        // The macros' offsets already there: one on the LFO's target, one elsewhere.
        let mut out = [0.0; LfoModTarget::COUNT];
        out[LfoModTarget::LpCut.index()] = -0.75;
        out[LfoModTarget::HpCut.index()] = 0.4;
        bank.add_target_offsets(&patch.routing(), &s, None, &mut out);
        assert_eq!(
            out[LfoModTarget::HpCut.index()],
            0.4,
            "an unrelated macro target kept"
        );
        assert!((out[LfoModTarget::LpCut.index()] - (-0.75 + 0.25 * lfo)).abs() < 1e-6);
        assert!((out[LfoModTarget::Pw.index()] - 0.5 * lfo).abs() < 1e-6);
        // `target_offsets` still starts from nothing.
        bank.target_offsets(&patch.routing(), &s, None, &mut out);
        assert_eq!(out[LfoModTarget::HpCut.index()], 0.0);
        assert!((out[LfoModTarget::LpCut.index()] - 0.25 * lfo).abs() < 1e-6);
    }

    #[test]
    fn scope_publishes_at_sixty_fps() {
        let s = [LfoSettings::default(); LFOS];
        let scope = LfoScope::new();
        let mut bank = LfoBank::new(SR);
        for _ in 0..(48_000 / 64) {
            bank.process(&s, LfoTransport::default(), 64, Some(&scope));
        }
        let f = scope.frames();
        assert!((59..=61).contains(&f), "{f} frames in one second");
        assert!(scope.read(0).active);
    }

    #[test]
    fn patch_assign_remove_and_persist() {
        let p = LfoPatch::new();
        let g0 = p.generation();
        for (i, t) in LfoModTarget::ALL
            .iter()
            .take(MAX_ASSIGNS_PER_LFO)
            .enumerate()
        {
            p.assign(1, *t, i as f32 * 0.1).unwrap();
        }
        assert_eq!(
            p.assign(1, LfoModTarget::Level, 0.5),
            Err(AssignError::Full)
        );
        assert_eq!(
            p.assign(7, LfoModTarget::Level, 0.5),
            Err(AssignError::NoLfo)
        );
        assert!(p.set_depth(1, LfoModTarget::Tune, -2.0));
        assert_eq!(p.depth(1, LfoModTarget::Tune), Some(-1.0));
        assert!(!p.set_depth(1, LfoModTarget::Level, 0.1));
        assert!(p.remove(1, LfoModTarget::Pitch));
        assert!(!p.remove(1, LfoModTarget::Pitch));
        let order: Vec<_> = p
            .assignments(1)
            .into_iter()
            .flatten()
            .map(|a| a.target)
            .collect();
        assert_eq!(
            order[..3],
            [LfoModTarget::Pw, LfoModTarget::Tune, LfoModTarget::Lvl1]
        );
        assert_eq!(order.len(), 7);
        p.assign(3, LfoModTarget::Tune, 0.4).unwrap();
        assert_eq!(
            p.modulators_for_target(LfoModTarget::Tune),
            [None, Some(-1.0), None, Some(0.4)]
        );
        assert!(p.generation() > g0);

        let json = serde_json::to_string(&p.saved()).unwrap();
        let q = LfoPatch::new();
        q.load(&serde_json::from_str(&json).unwrap());
        assert_eq!(q.routing(), p.routing());
        q.clear_lfo(1);
        assert_eq!(q.count(1), 0);
        q.clear_all();
        assert!(!q.routing().any());
        for t in LfoModTarget::ALL {
            assert_eq!(LfoModTarget::from_id(t.id()), Some(t));
            assert!(t.short_name().len() <= 10);
        }
    }

    #[test]
    fn patch_reads_are_lock_free_and_never_torn() {
        use std::sync::Arc;
        let p = Arc::new(LfoPatch::new());
        let w = Arc::clone(&p);
        let writer = std::thread::spawn(move || {
            for i in 0..20_000 {
                let t = LfoModTarget::ALL[i % LfoModTarget::COUNT];
                let d = ((i % 200) as f32 / 100.0) - 1.0;
                if w.assign(i % LFOS, t, d).is_err() {
                    w.clear_lfo(i % LFOS);
                }
                if i % 3 == 0 {
                    w.remove(i % LFOS, t);
                }
            }
        });
        let mut reads = 0u64;
        while !writer.is_finished() {
            let r = p.routing();
            for a in r.to.iter().flatten().flatten() {
                assert!((-1.0..=1.0).contains(&a.depth));
                assert!(LfoModTarget::from_index(a.target.index()).is_some());
            }
            reads += 1;
        }
        writer.join().unwrap();
        assert!(reads > 0);
    }

    #[test]
    fn rate_legend_formats_without_allocating() {
        let mut b = [0u8; 16];
        assert_eq!(RateLegend::Hz(2.0).write(&mut b), "2.00 HZ");
        assert_eq!(RateLegend::Hz(12.345).write(&mut b), "12.3 HZ");
        assert_eq!(
            RateLegend::Division(LfoDivision::EighthTriplet).write(&mut b),
            "1/8T"
        );
    }

    #[test]
    fn draws_the_4k_panel() {
        let assets = LfoPanelAssets::new(0.0);
        // The drawer is as tall as the OUTPUT / ARP drawers, and the manifest agrees with the art.
        assert_eq!((assets.face.width(), assets.face.height()), (3840, 900));
        assert_eq!(
            (assets.manifest.face.w, assets.manifest.face.h),
            (3840, 900)
        );
        let (fw, fh) = (assets.face.width(), assets.face.height());
        assert_eq!(assets.manifest.lfos.len(), LFOS);
        assert_eq!(assets.knob_frames.len(), 49);
        assert_eq!(assets.btn.len(), 2);

        let mut settings = [LfoSettings::default(); LFOS];
        settings[1].wave = LfoWave::Skewed;
        settings[2].mode = LfoMode::Env;
        settings[3].wave = LfoWave::WidePulse;
        let patch = LfoPatch::new();
        patch.assign(0, LfoModTarget::LpCut, 0.4).unwrap();
        patch.assign(3, LfoModTarget::Volume, -0.12).unwrap();
        let routing = patch.routing();
        let readings = [LfoReading {
            phase: 0.3,
            value: 0.5,
            active: true,
            fade: 1.0,
        }; LFOS];

        let mut pm = Pixmap::new(fw, fh).unwrap();
        draw_lfo_panel(
            &mut pm,
            &assets,
            &LfoPanelView {
                settings: &settings,
                readings: &readings,
                routing: &routing,
                dragging: Some(0),
            },
        );
        let face = assets.face.data();
        let px = pm.data();
        // Not empty, and every CRT carries its own phosphor
        assert!(px.chunks(4).any(|c| c[0] > 0 || c[1] > 0 || c[2] > 0));
        for bay in &assets.manifest.lfos {
            let [x0, y0, x1, y1] = bay.screen.map(|v| v as usize);
            let col = PHOSPHOR[bay.index];
            let mut hits = 0;
            let mut changed = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * fw as usize + x) * 4;
                    if px[i..i + 3] != face[i..i + 3] {
                        changed += 1;
                    }
                    // The added light points along the LFO's phosphor (cosine > 0.97), not white or grey.
                    let d: [f32; 3] =
                        std::array::from_fn(|c| px[i + c] as f32 - face[i + c] as f32);
                    let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let cl = ((col[0] as f32).powi(2)
                        + (col[1] as f32).powi(2)
                        + (col[2] as f32).powi(2))
                    .sqrt();
                    let cos = (d[0] * col[0] as f32 + d[1] * col[1] as f32 + d[2] * col[2] as f32)
                        / (dl * cl).max(1e-6);
                    if dl > 40.0 && cos > 0.97 {
                        hits += 1;
                    }
                }
            }
            assert!(
                changed > 5_000,
                "LFO {} screen barely drawn ({changed})",
                bay.index + 1
            );
            assert!(
                hits > 200,
                "LFO {} trace not in its phosphor ({hits})",
                bay.index + 1
            );
        }

        // Hit testing
        let k = &assets.manifest.lfos[2].knobs[1];
        assert_eq!(
            assets.hit_test(k.pos[0], k.pos[1]),
            Some(LfoHit::Knob {
                lfo: 2,
                kind: LfoKnobKind::Rate
            })
        );
        let j = assets.jack_pos(3);
        assert_eq!(assets.hit_test(j[0], j[1]), Some(LfoHit::Jack(3)));

        // Rings and the cord draw on an editor-sized canvas
        let anchors = vec![KnobAnchor {
            target: LfoModTarget::LpCut,
            cx: 300.0,
            cy: 300.0,
            r: 86.0,
            travel: 0.3,
        }];
        let mut ed = Pixmap::new(1000, 600).unwrap();
        draw_knob_mod_rings(&mut ed, &routing, &readings, &anchors);
        draw_lfo_drag_cord(&mut ed, 0, (100.0, 500.0), (800.0, 120.0), true);
        assert!(ed.data().chunks(4).filter(|c| c[3] > 0).count() > 5_000);
    }

    #[test]
    fn patchbay_input_jacks_supported_and_outputs_excluded() {
        // Every MS-20 input jack is a valid LFO target with +100% (±5 V) default depth
        for jid in [
            "total",
            "freq",
            "ext_in",
            "hp_cv",
            "lp_cv",
            "init_gain",
            "pwm_in",
            "sh_clock",
            "vca_cv",
            "eg1_trig",
            "esp_in",
        ] {
            let t = LfoModTarget::from_patch_jack_id(jid).expect(jid);
            assert!(t.is_patch_jack());
            assert!(t.in_jack().is_some());
            assert_eq!(t.default_depth(), 1.0);
            assert_eq!(LfoModTarget::from_id(t.id()), Some(t));
        }
        // Output jacks must never be valid LFO targets
        for oid in [
            "sig_out", "phones", "mg_tri", "eg1_out", "eg2_out", "pink", "white", "esp_env",
        ] {
            assert!(
                LfoModTarget::from_patch_jack_id(oid).is_none(),
                "output jack {oid} should be rejected"
            );
        }

        // External CV computation produces ±5 V at 100% depth and scales with depth
        let patch = LfoPatch::new();
        patch.assign(0, LfoModTarget::JackLpCv, 0.5).unwrap();
        patch.assign(0, LfoModTarget::LpCut, 0.25).unwrap();
        let routing = patch.routing();
        let s = settings1(LfoSettings {
            wave: LfoWave::Square,
            rate_hz: 0.01,
            ..LfoSettings::default()
        });
        let mut bank = LfoBank::new(SR);
        bank.process(&s, LfoTransport::default(), 64, None);
        let (mask, volts) = bank.external_jack_inputs(&routing, &s, Some(0));
        assert_ne!(mask & (1u32 << (InJack::LpCv as u8)), 0);
        assert!(
            (volts[InJack::LpCv as usize] - 2.5).abs() < 1e-4,
            "volts={}",
            volts[InJack::LpCv as usize]
        );

        // clear_patch_jacks removes only jack routes, keeping knob routes intact
        patch.clear_patch_jacks();
        assert!(patch.depth(0, LfoModTarget::JackLpCv).is_none());
        assert_eq!(patch.depth(0, LfoModTarget::LpCut), Some(0.25));

        // Popup layout & hit-testing round-trip
        let anc = KnobAnchor {
            target: LfoModTarget::LpCut,
            cx: 800.0,
            cy: 400.0,
            r: 50.0,
            travel: 0.5,
        };
        let sources = vec![(0usize, 0.25f32)];
        let b = popup_bounds(anc, 1, 3840.0, 2261.0);
        let (cx, cy) = popup_cell_center(b, 0);
        assert_eq!(
            hit_popup(anc, &sources, 3840.0, 2261.0, cx, cy),
            Some(PopupHit::Dial(0))
        );
        let (rx, ry) = popup_remove_center(b, 0);
        assert_eq!(
            hit_popup(anc, &sources, 3840.0, 2261.0, rx, ry),
            Some(PopupHit::Remove(0))
        );
        assert!(popup_hover_zone_contains(
            anc,
            1,
            3840.0,
            2261.0,
            anc.cx,
            anc.cy + anc.r + 8.0
        ));
    }
}
