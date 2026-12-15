use crate::arp::{ArpParam, ArpParamsValues, PersistedArpRecords, RATE_NAMES, SHAPE_NAMES};
use crate::lfo::{
    fade_from_travel, fade_to_travel, rate_from_travel, rate_to_travel, LfoDivision, LfoMode,
    LfoPatch, LfoSettings, LfoWave, SavedLfoPatch, LFOS,
};
use crate::macros::{PersistedMacroPatch, MACROS};
use crate::midi_learn::PersistedMidiMap;
use ms20::hi::patchbay::PatchMatrix;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Serializable patchbay cable stored in CLAP plugin state by jack manifest IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCable {
    pub from: String,
    pub to: String,
    pub color_idx: usize,
}

/// Persisted cable list with an atomic generation counter so the audio thread and UI
/// detect changes (from either UI clicks or DAW state loads) lock-free.
///
/// The patchbay's routing table ([`PatchMatrix`], a `Copy` value) is built from the list where
/// the list is set, off the audio thread; the audio thread only copies it out with a `try_lock`
/// ([`PersistedCables::try_matrix`]), never cloning the list's strings (Wave 3's real-time
/// audit: the clone allocated and freed on the audio thread whenever a cable moved).
#[derive(Debug)]
pub struct PersistedCables {
    cables: Mutex<Vec<SavedCable>>,
    matrix: Mutex<PatchMatrix>,
    gen: AtomicU64,
}

impl Default for PersistedCables {
    fn default() -> Self {
        let s = Self {
            cables: Mutex::new(Vec::new()),
            matrix: Mutex::new(PatchMatrix::new()),
            gen: AtomicU64::new(1),
        };
        // (On macOS the standard library makes a mutex's lock on its first use: taken once here,
        // off the audio thread.)
        drop(s.matrix.lock());
        s
    }
}

/// The routing table a cable list makes.
pub fn matrix_of(cables: &[SavedCable]) -> PatchMatrix {
    let mut m = PatchMatrix::new();
    for c in cables {
        m.connect_ids(&c.from, &c.to);
    }
    m
}

impl PersistedCables {
    pub fn generation(&self) -> u64 {
        self.gen.load(Ordering::Acquire)
    }

    pub fn set_cables(&self, next: Vec<SavedCable>) {
        if let Ok(mut g) = self.cables.lock() {
            if *g != next {
                let m = matrix_of(&next);
                *g = next;
                if let Ok(mut mm) = self.matrix.lock() {
                    *mm = m;
                }
                self.gen.fetch_add(1, Ordering::Release);
            }
        }
    }

    pub fn snapshot(&self) -> Vec<SavedCable> {
        self.cables.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// The routing table and the generation it is of, for the audio thread: a `try_lock` and a
    /// copy, nothing allocated (`None` while the editor or a state load holds it).
    pub fn try_matrix(&self) -> Option<(PatchMatrix, u64)> {
        let m = self.matrix.try_lock().ok()?;
        Some((*m, self.gen.load(Ordering::Acquire)))
    }
}

impl<'a> PersistentField<'a, Vec<SavedCable>> for PersistedCables {
    fn set(&self, new_value: Vec<SavedCable>) {
        self.set_cables(new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Vec<SavedCable>) -> R,
    {
        let guard = self.cables.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }
}

/// Persisted wrapper around lock-free [`LfoPatch`] so DAW state save/load restores all
/// LFO-to-knob modulation assignments seamlessly.
#[derive(Debug)]
pub struct PersistedLfoPatch {
    pub patch: Arc<LfoPatch>,
}

impl Default for PersistedLfoPatch {
    fn default() -> Self {
        Self {
            patch: Arc::new(LfoPatch::new()),
        }
    }
}

impl<'a> PersistentField<'a, SavedLfoPatch> for PersistedLfoPatch {
    fn set(&self, new_value: SavedLfoPatch) {
        self.patch.load(&new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedLfoPatch) -> R,
    {
        let saved = self.patch.saved();
        f(&saved)
    }
}

/// Runs `$go!` over the ids the editor, the presets and the agents read and write by name: the
/// front panel, the Output / Voices / Stereo stage, QUALITY, ULTRA, the arpeggiator's and the
/// MACROs' parameters (the LFOs', MIDI expression's and the host's BYPASS are reached otherwise).
macro_rules! for_each_id {
    ($go:ident) => {
        $go!(
            wave1,
            pw,
            scale1,
            porta,
            wave2,
            pitch,
            scale2,
            tune,
            lvl1,
            lvl2,
            fm_mg,
            fm_eg1,
            hp_cut,
            hp_peak,
            hp_mg,
            hp_eg2,
            lp_cut,
            lp_peak,
            lp_mg,
            lp_eg2,
            mg_wave,
            mg_freq,
            eg1_delay,
            eg1_attack,
            eg1_release,
            eg2_hold,
            eg2_attack,
            eg2_decay,
            eg2_sustain,
            eg2_release,
            volume,
            esp_level,
            esp_low,
            esp_high,
            esp_cv,
            esp_thr,
            sync,
            fm,
            ftype,
            poly,
            unison,
            voices,
            entropy,
            note_priority,
            retrigger,
            doubled,
            placement,
            spread,
            inner,
            double,
            drive,
            auto_gain,
            level,
            quality_hi,
            arp_on,
            arp_shape,
            arp_rate,
            arp_steps,
            arp_auto_steps,
            arp_octaves,
            arp_gate,
            arp_swing,
            arp_rests_ties,
            arp_hold,
            arp_pitch_invert,
            arp_pitch_reverse,
            arp_vel_invert,
            arp_vel_reverse,
            quality_ultra,
            macro1,
            macro2,
            macro3,
            macro4,
            macro5,
            macro6
        )
    };
}

/// Note priority in MONO and UNISON modes (matches CA-72 / CA-74).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotePriority {
    Low = 0,
    Last = 1,
    High = 2,
}

impl NotePriority {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::Low,
            2 => Self::High,
            _ => Self::Last,
        }
    }
}

/// Automatable parameters for one of the 4 CA-72-style LFOs.
#[derive(Params)]
pub struct LfoSlotParams {
    #[id = "on"]
    pub on: BoolParam,
    #[id = "timed"]
    pub timed: BoolParam,
    #[id = "cont"]
    pub cont: BoolParam,
    #[id = "mono"]
    pub mono: BoolParam,
    #[id = "uni"]
    pub uni: BoolParam,
    #[id = "rev"]
    pub rev: BoolParam,
    #[id = "wave"]
    pub wave: IntParam,
    #[id = "shape_cont"]
    pub shape_cont: FloatParam,
    /// Travel 0..=1 mapped via CA-72 skewed rate law (`rate_from_travel`).
    #[id = "rate"]
    pub rate: FloatParam,
    #[id = "division"]
    pub division: IntParam,
    #[id = "phase"]
    pub phase: FloatParam,
    /// Travel 0..=1 mapped via signed cube-root fade law (`fade_from_travel`).
    #[id = "fade"]
    pub fade: FloatParam,
    #[id = "mode"]
    pub mode: IntParam,
}

impl LfoSlotParams {
    fn new(idx: usize) -> Self {
        let def = LfoSettings::default();
        let p = format!("LFO {}", idx + 1);
        Self {
            on: BoolParam::new(format!("{p} On"), def.on),
            timed: BoolParam::new(format!("{p} Sync"), def.timed),
            cont: BoolParam::new(format!("{p} Continuous"), def.cont),
            mono: BoolParam::new(format!("{p} Mono"), def.mono),
            uni: BoolParam::new(format!("{p} Unipolar"), def.uni),
            rev: BoolParam::new(format!("{p} Reverse"), def.rev),
            wave: labeled_int(
                format!("{p} Waveform"),
                def.wave.index() as i32,
                LfoWave::ALL.map(LfoWave::label),
            ),
            shape_cont: FloatParam::new(
                format!("{p} Shape"),
                def.shape_cont,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            ),
            rate: FloatParam::new(
                format!("{p} Rate"),
                rate_to_travel(def.rate_hz),
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(Arc::new(|t| format!("{:.2} Hz", rate_from_travel(t))))
            .with_string_to_value(Arc::new(|text| {
                number_with_unit(text, "Hz").map(rate_to_travel)
            })),
            division: labeled_int(
                format!("{p} Division"),
                def.division.index() as i32,
                LfoDivision::ALL.map(LfoDivision::label),
            ),
            phase: FloatParam::new(
                format!("{p} Phase"),
                def.phase_deg,
                FloatRange::Linear {
                    min: 0.0,
                    max: 360.0,
                },
            )
            .with_unit(" deg")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            fade: FloatParam::new(
                format!("{p} Fade"),
                fade_to_travel(def.fade_sec),
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_value_to_string(Arc::new(|t| {
                let s = fade_from_travel(t);
                if s.abs() < 0.005 {
                    "Off".to_string()
                } else if s > 0.0 {
                    format!("In {s:.2} s")
                } else {
                    format!("Out {:.2} s", -s)
                }
            }))
            .with_string_to_value(Arc::new(|text| {
                if text.eq_ignore_ascii_case("Off") {
                    return Some(fade_to_travel(0.0));
                }
                let (direction, seconds) = text.split_once(' ')?;
                let sign = if direction.eq_ignore_ascii_case("In") {
                    1.0
                } else if direction.eq_ignore_ascii_case("Out") {
                    -1.0
                } else {
                    return None;
                };
                let seconds = number_with_unit(seconds, "s")?;
                (seconds >= 0.0).then(|| fade_to_travel(sign * seconds))
            })),
            mode: labeled_int(
                format!("{p} Mode"),
                match def.mode {
                    LfoMode::Free => 0,
                    LfoMode::Retrig => 1,
                    LfoMode::Env => 2,
                },
                LfoMode::ALL.map(LfoMode::label),
            ),
        }
    }

    pub fn to_settings(&self) -> LfoSettings {
        LfoSettings {
            on: self.on.value(),
            timed: self.timed.value(),
            cont: self.cont.value(),
            mono: self.mono.value(),
            uni: self.uni.value(),
            rev: self.rev.value(),
            wave: LfoWave::from_index(self.wave.value().max(0) as usize),
            shape_cont: self.shape_cont.value(),
            rate_hz: rate_from_travel(self.rate.value()),
            division: LfoDivision::from_index(self.division.value().max(0) as usize),
            phase_deg: self.phase.value(),
            fade_sec: fade_from_travel(self.fade.value()),
            mode: match self.mode.value() {
                1 => LfoMode::Retrig,
                2 => LfoMode::Env,
                _ => LfoMode::Free,
            },
            level: 1.0,
        }
    }

    pub fn apply_settings(&self, setter: &ParamSetter<'_>, s: &LfoSettings) {
        let set_b = |p: &BoolParam, v: bool| {
            if p.value() != v {
                setter.begin_set_parameter(p);
                setter.set_parameter(p, v);
                setter.end_set_parameter(p);
            }
        };
        let set_i = |p: &IntParam, v: i32| {
            if p.value() != v {
                setter.begin_set_parameter(p);
                setter.set_parameter(p, v);
                setter.end_set_parameter(p);
            }
        };
        let set_f = |p: &FloatParam, v: f32| {
            if (p.value() - v).abs() > 1e-5 {
                setter.begin_set_parameter(p);
                setter.set_parameter(p, v);
                setter.end_set_parameter(p);
            }
        };
        set_b(&self.on, s.on);
        set_b(&self.timed, s.timed);
        set_b(&self.cont, s.cont);
        set_b(&self.mono, s.mono);
        set_b(&self.uni, s.uni);
        set_b(&self.rev, s.rev);
        set_i(&self.wave, s.wave.index() as i32);
        set_f(&self.shape_cont, s.shape_cont.clamp(0.0, 1.0));
        set_f(&self.rate, rate_to_travel(s.rate_hz));
        set_i(&self.division, s.division.index() as i32);
        set_f(&self.phase, s.phase_deg.clamp(0.0, 360.0));
        set_f(&self.fade, fade_to_travel(s.fade_sec));
        let mode_i = match s.mode {
            LfoMode::Free => 0,
            LfoMode::Retrig => 1,
            LfoMode::Env => 2,
        };
        set_i(&self.mode, mode_i);
    }
}

#[derive(Params)]
pub struct Ms20Params {
    // VCO 1 & 2
    #[id = "wave1"]
    pub wave1: IntParam,
    #[id = "pw"]
    pub pw: FloatParam,
    #[id = "scale1"]
    pub scale1: IntParam,
    #[id = "porta"]
    pub porta: FloatParam,
    #[id = "wave2"]
    pub wave2: IntParam,
    #[id = "pitch"]
    pub pitch: FloatParam,
    #[id = "scale2"]
    pub scale2: IntParam,
    #[id = "tune"]
    pub tune: FloatParam,

    // Mixer & Freq Mod
    #[id = "lvl1"]
    pub lvl1: FloatParam,
    #[id = "lvl2"]
    pub lvl2: FloatParam,
    #[id = "fm_mg"]
    pub fm_mg: FloatParam,
    #[id = "fm_eg1"]
    pub fm_eg1: FloatParam,

    // HPF
    #[id = "hp_cut"]
    pub hp_cut: FloatParam,
    #[id = "hp_peak"]
    pub hp_peak: FloatParam,
    #[id = "hp_mg"]
    pub hp_mg: FloatParam,
    #[id = "hp_eg2"]
    pub hp_eg2: FloatParam,

    // LPF
    #[id = "lp_cut"]
    pub lp_cut: FloatParam,
    #[id = "lp_peak"]
    pub lp_peak: FloatParam,
    #[id = "lp_mg"]
    pub lp_mg: FloatParam,
    #[id = "lp_eg2"]
    pub lp_eg2: FloatParam,

    // MG
    #[id = "mg_wave"]
    pub mg_wave: FloatParam,
    #[id = "mg_freq"]
    pub mg_freq: FloatParam,

    // EG 1
    #[id = "eg1_delay"]
    pub eg1_delay: FloatParam,
    #[id = "eg1_attack"]
    pub eg1_attack: FloatParam,
    #[id = "eg1_release"]
    pub eg1_release: FloatParam,

    // EG 2
    #[id = "eg2_hold"]
    pub eg2_hold: FloatParam,
    #[id = "eg2_attack"]
    pub eg2_attack: FloatParam,
    #[id = "eg2_decay"]
    pub eg2_decay: FloatParam,
    #[id = "eg2_sustain"]
    pub eg2_sustain: FloatParam,
    #[id = "eg2_release"]
    pub eg2_release: FloatParam,

    // Master & ESP
    #[id = "volume"]
    pub volume: FloatParam,
    #[id = "esp_level"]
    pub esp_level: FloatParam,
    #[id = "esp_low"]
    pub esp_low: FloatParam,
    #[id = "esp_high"]
    pub esp_high: FloatParam,
    #[id = "esp_cv"]
    pub esp_cv: FloatParam,
    #[id = "esp_thr"]
    pub esp_thr: FloatParam,

    // Slide switches (Main MS-20 panel)
    #[id = "sync"]
    pub sync: BoolParam,
    #[id = "fm"]
    pub fm: BoolParam,
    #[id = "ftype"]
    pub ftype: BoolParam,

    // Output / Voices / Stereo Panel (CA-72 parity)
    #[id = "poly"]
    pub poly: BoolParam,
    #[id = "unison"]
    pub unison: BoolParam,
    #[id = "voices"]
    pub voices: IntParam,
    #[id = "entropy"]
    pub entropy: FloatParam,
    #[id = "note_priority"]
    pub note_priority: IntParam,
    #[id = "retrigger"]
    pub retrigger: BoolParam,
    #[id = "doubled"]
    pub doubled: BoolParam,
    #[id = "placement"]
    pub placement: IntParam,
    #[id = "spread"]
    pub spread: FloatParam,
    #[id = "inner"]
    pub inner: FloatParam,
    #[id = "double"]
    pub double: FloatParam,
    #[id = "drive"]
    pub drive: FloatParam,
    #[id = "auto_gain"]
    pub auto_gain: BoolParam,
    #[id = "level"]
    pub level: FloatParam,
    /// DSP Quality mode: `false` = `LO` (6–7x faster poly-optimized MS-20), `true` = `HI` (exact circuit solver).
    #[id = "quality_hi"]
    pub quality_hi: BoolParam,

    // Arpeggiator Panel (Ohr / Olifant arp-contour parity, 14 params)
    #[id = "arp_on"]
    pub arp_on: BoolParam,
    #[id = "arp_shape"]
    pub arp_shape: IntParam,
    #[id = "arp_rate"]
    pub arp_rate: IntParam,
    #[id = "arp_steps"]
    pub arp_steps: IntParam,
    #[id = "arp_auto_steps"]
    pub arp_auto_steps: BoolParam,
    #[id = "arp_octaves"]
    pub arp_octaves: IntParam,
    #[id = "arp_gate"]
    pub arp_gate: FloatParam,
    #[id = "arp_swing"]
    pub arp_swing: FloatParam,
    #[id = "arp_rests_ties"]
    pub arp_rests_ties: BoolParam,
    #[id = "arp_hold"]
    pub arp_hold: BoolParam,
    #[id = "arp_pitch_invert"]
    pub arp_pitch_invert: BoolParam,
    #[id = "arp_pitch_reverse"]
    pub arp_pitch_reverse: BoolParam,
    #[id = "arp_vel_invert"]
    pub arp_vel_invert: BoolParam,
    #[id = "arp_vel_reverse"]
    pub arp_vel_reverse: BoolParam,

    // 4 CA-72-style LFOs (nested automatable params)
    #[nested(id_prefix = "lfo1_", group = "LFO 1")]
    pub lfo1: LfoSlotParams,
    #[nested(id_prefix = "lfo2_", group = "LFO 2")]
    pub lfo2: LfoSlotParams,
    #[nested(id_prefix = "lfo3_", group = "LFO 3")]
    pub lfo3: LfoSlotParams,
    #[nested(id_prefix = "lfo4_", group = "LFO 4")]
    pub lfo4: LfoSlotParams,

    // MIDI expression (Wave 3, the CA-72's conventions: decisions.md R-MPE, R-VELOCITY), after
    // everything so that no parameter before them moves. Each default plays as 0.1.0 did, and a
    // state saved before them reads its default (`If20::filter_state`).
    /// How far a full MIDI pitch bend moves the pitch, semitones (0.1.0: 2).
    #[id = "midi_bend_range"]
    pub midi_bend_range: FloatParam,
    /// The velocity's CURVE: -100 % (SOFT) to 100 % (HARD), 0 a straight line.
    #[id = "velocity_curve"]
    pub velocity_curve: FloatParam,
    /// The velocity's FLOOR: the least the softest note gives, 0 to 100 %.
    #[id = "velocity_floor"]
    pub velocity_floor: FloatParam,
    /// Velocity on the voice's level, 0 to 100 % (0.1.0: 0, velocity ignored).
    #[id = "velocity_level"]
    pub velocity_level: FloatParam,
    /// Velocity on the low-pass cutoff, divisions of the dial either way from the middle
    /// velocity (0.1.0: 0).
    #[id = "velocity_filter"]
    pub velocity_filter: FloatParam,
    /// The mod wheel (CC 1) on the MS-20's MODULATION wheel, -100 to 100 % (0.1.0: 100 %).
    #[id = "wheel_mod"]
    pub wheel_mod: FloatParam,
    /// The mod wheel on the low-pass cutoff, divisions at full wheel (0.1.0: 0).
    #[id = "wheel_filter"]
    pub wheel_filter: FloatParam,
    /// PRESSURE (channel, polyphonic or MPE) on the MODULATION wheel (0.1.0: 0).
    #[id = "pressure_mod"]
    pub pressure_mod: FloatParam,
    /// PRESSURE on the low-pass cutoff, divisions at full pressure (0.1.0: 1.5).
    #[id = "pressure_filter"]
    pub pressure_filter: FloatParam,
    /// TIMBRE (CC 74, MPE's slide) on the MODULATION wheel (0.1.0: 0).
    #[id = "timbre_mod"]
    pub timbre_mod: FloatParam,
    /// TIMBRE on the low-pass cutoff, divisions at its top (0.1.0: 0).
    #[id = "timbre_filter"]
    pub timbre_filter: FloatParam,

    // Wave 5 (the CA-72's P2 parity), after everything so that no parameter before them moves.
    // A state saved before them reads each one's default (`If20::filter_state`): ULTRA off, every
    // MACRO at 0 % and BYPASS off, which play as before.
    /// ULTRA: HI with its REV 1 filter path held at four times the host's rate (the CA-72's
    /// QUALITY ULTRA, `ms20::Voice::set_ultra`). On, it plays HI whatever QUALITY says; an offline
    /// render (a bounce) always plays ULTRA.
    #[id = "quality_ultra"]
    pub quality_ultra: BoolParam,
    /// The six MACROs, `0..100 %` ([`crate::macros`]).
    #[id = "macro1"]
    pub macro1: FloatParam,
    #[id = "macro2"]
    pub macro2: FloatParam,
    #[id = "macro3"]
    pub macro3: FloatParam,
    #[id = "macro4"]
    pub macro4: FloatParam,
    #[id = "macro5"]
    pub macro5: FloatParam,
    #[id = "macro6"]
    pub macro6: FloatParam,
    /// The host's bypass (nih-plug's `make_bypass`: CLAP's and VST3's bypass switch). The
    /// output fades out over 10 ms and back in, never stepping.
    #[id = "bypass"]
    pub bypass: BoolParam,

    // Persisted non-automatable UI, patchbay, LFO routing & arp contour state
    #[persist = "cables"]
    pub cables: PersistedCables,
    #[persist = "editor_width"]
    pub editor_width: Arc<AtomicU32>,
    #[persist = "output_panel_open"]
    pub output_panel_open: Arc<AtomicBool>,
    #[persist = "active_drawer"]
    pub active_drawer: Arc<AtomicU32>,
    #[persist = "preset_idx"]
    pub preset_idx: Arc<AtomicU32>,
    #[persist = "lfo_patch"]
    pub lfo_patch: PersistedLfoPatch,
    #[persist = "arp_records"]
    pub arp_records: PersistedArpRecords,
    #[persist = "midi_map"]
    pub midi_map: PersistedMidiMap,
    /// Where MPE's zones come from ([`crate::expression::Mode`]'s code; a state saved before it
    /// reads `Auto`, the MPE Configuration Message).
    #[persist = "mpe_mode"]
    pub mpe_mode: Arc<AtomicU32>,
    /// The state's layout ([`STATE_VERSION`]); a state saved before it, 0.1.0's, reads none.
    #[persist = "state_version"]
    pub state_version: Arc<AtomicU32>,
    /// The MACROs' assignments ([`crate::macros::MacroPatch`]; a state saved before them reads
    /// none).
    #[persist = "macro_patch"]
    pub macro_patch: PersistedMacroPatch,
}

/// The state layout this build writes: 1 was 0.1.0's (no `state_version` field), 2 adds the
/// MIDI expression parameters, `mpe_mode` and the kit's MIDI map, 3 (Wave 5) ULTRA, the MACROs
/// and their `macro_patch`, and the host's BYPASS.
pub const STATE_VERSION: u32 = 3;

/// The Wave 3 parameters' ids: what [`EXPRESSION_DEFAULTS`] lists.
pub const WAVE3_IDS: [&str; 11] = [
    "midi_bend_range",
    "velocity_curve",
    "velocity_floor",
    "velocity_level",
    "velocity_filter",
    "wheel_mod",
    "wheel_filter",
    "pressure_mod",
    "pressure_filter",
    "timbre_mod",
    "timbre_filter",
];

/// The Wave 5 parameters 0.1.0 and Wave 3 did not have, in order, with the value of each that
/// plays as they did: what a state saved before them reads (`If20::filter_state`).
pub const WAVE5_DEFAULTS: [(&str, ParamDefault); 8] = [
    ("quality_ultra", ParamDefault::Bool(false)),
    ("macro1", ParamDefault::F32(0.0)),
    ("macro2", ParamDefault::F32(0.0)),
    ("macro3", ParamDefault::F32(0.0)),
    ("macro4", ParamDefault::F32(0.0)),
    ("macro5", ParamDefault::F32(0.0)),
    ("macro6", ParamDefault::F32(0.0)),
    ("bypass", ParamDefault::Bool(false)),
];

/// A parameter's value as a saved state holds it ([`WAVE5_DEFAULTS`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamDefault {
    Bool(bool),
    F32(f32),
}

/// The parameters 0.1.0 did not have, with the value of each that plays as 0.1.0 did: what a
/// state saved before them reads (`If20::filter_state`).
pub const EXPRESSION_DEFAULTS: [(&str, f32); 11] = [
    ("midi_bend_range", 2.0),
    ("velocity_curve", 0.0),
    ("velocity_floor", 0.0),
    ("velocity_level", 0.0),
    ("velocity_filter", 0.0),
    ("wheel_mod", 100.0),
    ("wheel_filter", 0.0),
    ("pressure_mod", 0.0),
    ("pressure_filter", 1.5),
    ("timbre_mod", 0.0),
    ("timbre_filter", 0.0),
];

fn expression_default(id: &str) -> f32 {
    EXPRESSION_DEFAULTS
        .iter()
        .find(|(i, _)| *i == id)
        .map_or(0.0, |&(_, v)| v)
}

/// A reach in percent, -100 to 100 % (or 0 to 100 % when `bipolar` is false).
fn reach_percent(name: &str, id: &str, bipolar: bool) -> FloatParam {
    FloatParam::new(
        name,
        expression_default(id),
        FloatRange::Linear {
            min: if bipolar { -100.0 } else { 0.0 },
            max: 100.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit(" %")
    .with_value_to_string(formatters::v2s_f32_rounded(0))
}

/// A reach on the low-pass cutoff, divisions of its dial either way.
fn reach_divisions(name: &str, id: &str) -> FloatParam {
    FloatParam::new(
        name,
        expression_default(id),
        FloatRange::Linear {
            min: -10.0,
            max: 10.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit(" div")
    .with_value_to_string(formatters::v2s_f32_rounded(2))
}

fn number_with_unit(text: &str, unit: &str) -> Option<f32> {
    let text = text.trim();
    let value: f32 = text
        .strip_suffix(unit)
        .unwrap_or(text)
        .trim_end()
        .parse()
        .ok()?;
    value.is_finite().then_some(value)
}

/// MACRO `n` (1..6): `0..100 %`, gliding as the knobs do (the CA-72's `lfo::macro_param`).
fn macro_param(n: usize) -> FloatParam {
    FloatParam::new(
        format!("Macro {n}"),
        0.0,
        FloatRange::Linear {
            min: 0.0,
            max: 100.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(10.0))
    .with_unit(" %")
    .with_value_to_string(formatters::v2s_f32_rounded(0))
}

fn dial(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.0,
            max: 10.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(8.0))
}

fn labeled_int<const N: usize>(
    name: impl Into<String>,
    default: i32,
    labels: [&'static str; N],
) -> IntParam {
    let max = N as i32 - 1;
    IntParam::new(name, default, IntRange::Linear { min: 0, max })
        .with_value_to_string(Arc::new(move |value| {
            labels[value.clamp(0, max) as usize].to_string()
        }))
        .with_string_to_value(Arc::new(move |text| {
            labels
                .iter()
                .position(|label| label.eq_ignore_ascii_case(text))
                .map(|index| index as i32)
                .or_else(|| text.parse().ok())
        }))
}

fn labeled_bool(
    name: &str,
    default: bool,
    labels: [&'static str; 2],
    on_alias: Option<&'static str>,
) -> BoolParam {
    BoolParam::new(name, default)
        .with_value_to_string(Arc::new(move |value| {
            labels[usize::from(value)].to_string()
        }))
        .with_string_to_value(Arc::new(move |text| {
            // The default NIH-plug parser also treats "on" and "true" as true
            // and falls back to false for any other input.
            Some(
                [labels[1], "on", "true"]
                    .into_iter()
                    .chain(on_alias)
                    .any(|label| label.eq_ignore_ascii_case(text)),
            )
        }))
}

impl Default for Ms20Params {
    fn default() -> Self {
        let arp_def = ArpParamsValues::default();
        Self {
            wave1: labeled_int("VCO1 Waveform", 1, ["Triangle", "Saw", "Pulse", "Noise"]),
            pw: dial("VCO1 PW", 5.0),
            scale1: labeled_int("VCO1 Scale", 2, ["32'", "16'", "8'", "4'"]),
            porta: dial("Portamento", 0.0),
            wave2: labeled_int("VCO2 Waveform", 0, ["Saw", "Square", "Pulse", "Ring"]),
            pitch: dial("VCO2 Pitch", 5.0),
            scale2: labeled_int("VCO2 Scale", 1, ["16'", "8'", "4'", "2'"]),
            tune: dial("Master Tune", 5.0),

            lvl1: dial("VCO1 Level", 7.0),
            lvl2: dial("VCO2 Level", 3.0),
            fm_mg: dial("Freq Mod MG", 0.0),
            fm_eg1: dial("Freq Mod EG1", 0.0),

            hp_cut: dial("HPF Cutoff", 0.0),
            hp_peak: dial("HPF Peak", 2.0),
            hp_mg: dial("HPF MG Mod", 0.0),
            hp_eg2: dial("HPF EG2 Mod", 0.0),

            lp_cut: dial("LPF Cutoff", 6.8),
            lp_peak: dial("LPF Peak", 4.5),
            lp_mg: dial("LPF MG Mod", 0.0),
            lp_eg2: dial("LPF EG2 Mod", 4.0),

            mg_wave: dial("MG Waveform", 5.0),
            mg_freq: dial("MG Frequency", 4.5),

            eg1_delay: dial("EG1 Delay", 0.0),
            eg1_attack: dial("EG1 Attack", 0.0),
            eg1_release: dial("EG1 Release", 2.0),

            eg2_hold: dial("EG2 Hold", 0.0),
            eg2_attack: dial("EG2 Attack", 0.2),
            eg2_decay: dial("EG2 Decay", 3.5),
            eg2_sustain: dial("EG2 Sustain", 6.5),
            eg2_release: dial("EG2 Release", 2.5),

            volume: dial("Volume", 7.0),
            esp_level: dial("ESP Signal Level", 5.0),
            esp_low: dial("ESP Low Cut", 1.0),
            esp_high: dial("ESP High Cut", 9.0),
            esp_cv: dial("ESP CV Adjust", 5.0),
            esp_thr: dial("ESP Threshold", 5.0),

            sync: BoolParam::new("VCO Sync", false),
            fm: BoolParam::new("VCO FM", false),
            ftype: labeled_bool(
                "Filter Type",
                false,
                ["REV 1 (Korg35)", "REV 2 (LM13600)"],
                Some("REV 2"),
            ),

            // Output / Voices / Stereo Panel
            poly: BoolParam::new("Poly", true),
            unison: BoolParam::new("Unison", false),
            voices: IntParam::new("Voices", 8, IntRange::Linear { min: 2, max: 10 }),
            entropy: FloatParam::new("Entropy", 0.05, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            note_priority: labeled_int("Priority", 1, ["Low", "Last", "High"]),
            retrigger: BoolParam::new("Retrigger", true),
            doubled: labeled_bool("Stereo Mode", false, ["Scatter", "Double"], None),
            placement: labeled_int("Placement", 0, ["Even", "Center"]),
            spread: FloatParam::new("Width", 0.60, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(10.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            inner: FloatParam::new("Inner", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(10.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            double: FloatParam::new(
                "Detune",
                15.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(8.0))
            .with_unit(" ct")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            drive: FloatParam::new(
                "Drive",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 24.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(8.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            auto_gain: BoolParam::new("Auto Gain", true),
            level: FloatParam::new(
                "Level",
                0.0,
                FloatRange::Linear {
                    min: -30.0,
                    max: 12.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(8.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            quality_hi: labeled_bool("Quality", false, ["LO", "HI"], None),

            // Arpeggiator (arp-contour)
            arp_on: BoolParam::new("Arp On", arp_def.on),
            arp_shape: labeled_int("Arp Shape", arp_def.shape as i32, SHAPE_NAMES),
            arp_rate: labeled_int("Arp Rate", arp_def.rate as i32, RATE_NAMES),
            arp_steps: IntParam::new(
                "Arp Steps",
                arp_def.steps as i32,
                IntRange::Linear { min: 1, max: 32 },
            ),
            arp_auto_steps: BoolParam::new("Arp Auto Steps", arp_def.auto_steps),
            arp_octaves: IntParam::new(
                "Arp Octaves",
                arp_def.octaves as i32,
                IntRange::Linear { min: 1, max: 4 },
            ),
            arp_gate: FloatParam::new(
                "Arp Gate",
                arp_def.gate,
                FloatRange::Linear {
                    min: 10.0,
                    max: 150.0,
                },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            arp_swing: FloatParam::new(
                "Arp Swing",
                arp_def.swing,
                FloatRange::Linear {
                    min: 0.0,
                    max: 60.0,
                },
            )
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            arp_rests_ties: labeled_bool(
                "Arp Rests & Ties",
                arp_def.rests_ties,
                ["Skip", "Wait"],
                None,
            ),
            arp_hold: BoolParam::new("Arp Hold", arp_def.hold),
            arp_pitch_invert: BoolParam::new("Arp Pitch Invert", arp_def.pitch_invert),
            arp_pitch_reverse: BoolParam::new("Arp Pitch Reverse", arp_def.pitch_reverse),
            arp_vel_invert: BoolParam::new("Arp Velocity Invert", arp_def.vel_invert),
            arp_vel_reverse: BoolParam::new("Arp Velocity Reverse", arp_def.vel_reverse),

            lfo1: LfoSlotParams::new(0),
            lfo2: LfoSlotParams::new(1),
            lfo3: LfoSlotParams::new(2),
            lfo4: LfoSlotParams::new(3),

            midi_bend_range: FloatParam::new(
                "MIDI Bend Range",
                expression_default("midi_bend_range"),
                FloatRange::Linear {
                    min: 0.0,
                    max: 24.0,
                },
            )
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            velocity_curve: reach_percent("Velocity Curve", "velocity_curve", true),
            velocity_floor: reach_percent("Velocity Floor", "velocity_floor", false),
            velocity_level: reach_percent("Velocity to Level", "velocity_level", false),
            velocity_filter: reach_divisions("Velocity to Filter", "velocity_filter"),
            wheel_mod: reach_percent("Wheel to Modulation", "wheel_mod", true),
            wheel_filter: reach_divisions("Wheel to Filter", "wheel_filter"),
            pressure_mod: reach_percent("Pressure to Modulation", "pressure_mod", true),
            pressure_filter: reach_divisions("Pressure to Filter", "pressure_filter"),
            timbre_mod: reach_percent("Timbre to Modulation", "timbre_mod", true),
            timbre_filter: reach_divisions("Timbre to Filter", "timbre_filter"),

            quality_ultra: labeled_bool("Ultra", false, ["OFF", "ULTRA"], None),
            macro1: macro_param(1),
            macro2: macro_param(2),
            macro3: macro_param(3),
            macro4: macro_param(4),
            macro5: macro_param(5),
            macro6: macro_param(6),
            bypass: BoolParam::new("Bypass", false).make_bypass(),

            cables: PersistedCables::default(),
            editor_width: Arc::new(AtomicU32::new(crate::editor::DEFAULT_LOGICAL_W)),
            output_panel_open: Arc::new(AtomicBool::new(true)),
            active_drawer: Arc::new(AtomicU32::new(1)),
            preset_idx: Arc::new(AtomicU32::new(0)),
            lfo_patch: PersistedLfoPatch::default(),
            arp_records: PersistedArpRecords::default(),
            midi_map: PersistedMidiMap::default(),
            mpe_mode: Arc::new(AtomicU32::new(u32::from(
                crate::expression::Mode::Auto.code(),
            ))),
            state_version: Arc::new(AtomicU32::new(STATE_VERSION)),
            macro_patch: PersistedMacroPatch::default(),
        }
    }
}

impl Ms20Params {
    /// MACRO `m` (0-based)'s parameter.
    pub fn macro_param(&self, m: usize) -> Option<&FloatParam> {
        Some(match m {
            0 => &self.macro1,
            1 => &self.macro2,
            2 => &self.macro3,
            3 => &self.macro4,
            4 => &self.macro5,
            5 => &self.macro6,
            _ => return None,
        })
    }

    /// The MACROs' values, `0..1`, each smoothed `step` samples on (the audio thread, once a
    /// control chunk).
    pub fn macro_values(&self, step: u32) -> [f32; MACROS] {
        std::array::from_fn(|m| {
            self.macro_param(m).map_or(0.0, |p| {
                (p.smoothed.next_step(step) / 100.0).clamp(0.0, 1.0)
            })
        })
    }

    /// The MACROs' values as set, `0..1` (no smoothing).
    pub fn macro_targets(&self) -> [f32; MACROS] {
        std::array::from_fn(|m| {
            self.macro_param(m)
                .map_or(0.0, |p| (p.value() / 100.0).clamp(0.0, 1.0))
        })
    }

    pub fn lfo_slot(&self, idx: usize) -> &LfoSlotParams {
        match idx {
            0 => &self.lfo1,
            1 => &self.lfo2,
            2 => &self.lfo3,
            _ => &self.lfo4,
        }
    }

    /// The MIDI expression routing at this sample (each reach's smoother stepped `step` samples;
    /// 1 for a control chunk's first sample).
    pub fn routing(&self, step: u32) -> crate::expression::Routing {
        self.routing_with(|p| p.smoothed.next_step(step))
    }

    /// The routing the parameters are set to (their smoothers' targets).
    pub fn routing_target(&self) -> crate::expression::Routing {
        self.routing_with(FloatParam::value)
    }

    fn routing_with(&self, at: impl Fn(&FloatParam) -> f32) -> crate::expression::Routing {
        let pct = |p: &FloatParam| at(p) / 100.0;
        let div = |p: &FloatParam| at(p) / 10.0;
        crate::expression::Routing {
            bend_range: self.midi_bend_range.value().clamp(0.0, 24.0),
            wheel_mod: pct(&self.wheel_mod),
            wheel_filter: div(&self.wheel_filter),
            pressure_mod: pct(&self.pressure_mod),
            pressure_filter: div(&self.pressure_filter),
            timbre_mod: pct(&self.timbre_mod),
            timbre_filter: div(&self.timbre_filter),
            velocity_level: pct(&self.velocity_level),
            velocity_filter: div(&self.velocity_filter),
            velocity: crate::expression::Velocity {
                curve: self.velocity_curve.value() / 100.0,
                floor: self.velocity_floor.value() / 100.0,
            },
        }
    }

    /// Where MPE's zones come from.
    pub fn mpe_mode(&self) -> crate::expression::Mode {
        crate::expression::Mode::of_code(self.mpe_mode.load(Ordering::Relaxed).min(255) as u8)
    }

    pub fn lfo_settings(&self) -> [LfoSettings; LFOS] {
        [
            self.lfo1.to_settings(),
            self.lfo2.to_settings(),
            self.lfo3.to_settings(),
            self.lfo4.to_settings(),
        ]
    }

    pub fn arp_values(&self) -> ArpParamsValues {
        ArpParamsValues {
            on: self.arp_on.value(),
            shape: self.arp_shape.value().clamp(0, 7) as usize,
            rate: self.arp_rate.value().clamp(0, 8) as usize,
            steps: self.arp_steps.value().clamp(1, 32) as usize,
            auto_steps: self.arp_auto_steps.value(),
            octaves: self.arp_octaves.value().clamp(1, 4) as usize,
            gate: self.arp_gate.value(),
            swing: self.arp_swing.value(),
            rests_ties: self.arp_rests_ties.value(),
            hold: self.arp_hold.value(),
            pitch_invert: self.arp_pitch_invert.value(),
            pitch_reverse: self.arp_pitch_reverse.value(),
            vel_invert: self.arp_vel_invert.value(),
            vel_reverse: self.arp_vel_reverse.value(),
        }
    }

    pub fn begin_arp_gesture(&self, setter: &ParamSetter<'_>, p: ArpParam) {
        match p {
            ArpParam::On => setter.begin_set_parameter(&self.arp_on),
            ArpParam::Shape => setter.begin_set_parameter(&self.arp_shape),
            ArpParam::Rate => setter.begin_set_parameter(&self.arp_rate),
            ArpParam::Steps => setter.begin_set_parameter(&self.arp_steps),
            ArpParam::AutoSteps => setter.begin_set_parameter(&self.arp_auto_steps),
            ArpParam::Octaves => setter.begin_set_parameter(&self.arp_octaves),
            ArpParam::Gate => setter.begin_set_parameter(&self.arp_gate),
            ArpParam::Swing => setter.begin_set_parameter(&self.arp_swing),
            ArpParam::RestsTies => setter.begin_set_parameter(&self.arp_rests_ties),
            ArpParam::Hold => setter.begin_set_parameter(&self.arp_hold),
            ArpParam::PitchInvert => setter.begin_set_parameter(&self.arp_pitch_invert),
            ArpParam::PitchReverse => setter.begin_set_parameter(&self.arp_pitch_reverse),
            ArpParam::VelInvert => setter.begin_set_parameter(&self.arp_vel_invert),
            ArpParam::VelReverse => setter.begin_set_parameter(&self.arp_vel_reverse),
        }
    }

    pub fn set_arp_plain(&self, setter: &ParamSetter<'_>, p: ArpParam, plain: f32) {
        match p {
            ArpParam::On => setter.set_parameter(&self.arp_on, plain >= 0.5),
            ArpParam::Shape => setter.set_parameter(&self.arp_shape, plain.round() as i32),
            ArpParam::Rate => setter.set_parameter(&self.arp_rate, plain.round() as i32),
            ArpParam::Steps => setter.set_parameter(&self.arp_steps, plain.round() as i32),
            ArpParam::AutoSteps => setter.set_parameter(&self.arp_auto_steps, plain >= 0.5),
            ArpParam::Octaves => setter.set_parameter(&self.arp_octaves, plain.round() as i32),
            ArpParam::Gate => setter.set_parameter(&self.arp_gate, plain),
            ArpParam::Swing => setter.set_parameter(&self.arp_swing, plain),
            ArpParam::RestsTies => setter.set_parameter(&self.arp_rests_ties, plain >= 0.5),
            ArpParam::Hold => setter.set_parameter(&self.arp_hold, plain >= 0.5),
            ArpParam::PitchInvert => setter.set_parameter(&self.arp_pitch_invert, plain >= 0.5),
            ArpParam::PitchReverse => setter.set_parameter(&self.arp_pitch_reverse, plain >= 0.5),
            ArpParam::VelInvert => setter.set_parameter(&self.arp_vel_invert, plain >= 0.5),
            ArpParam::VelReverse => setter.set_parameter(&self.arp_vel_reverse, plain >= 0.5),
        }
    }

    pub fn end_arp_gesture(&self, setter: &ParamSetter<'_>, p: ArpParam) {
        match p {
            ArpParam::On => setter.end_set_parameter(&self.arp_on),
            ArpParam::Shape => setter.end_set_parameter(&self.arp_shape),
            ArpParam::Rate => setter.end_set_parameter(&self.arp_rate),
            ArpParam::Steps => setter.end_set_parameter(&self.arp_steps),
            ArpParam::AutoSteps => setter.end_set_parameter(&self.arp_auto_steps),
            ArpParam::Octaves => setter.end_set_parameter(&self.arp_octaves),
            ArpParam::Gate => setter.end_set_parameter(&self.arp_gate),
            ArpParam::Swing => setter.end_set_parameter(&self.arp_swing),
            ArpParam::RestsTies => setter.end_set_parameter(&self.arp_rests_ties),
            ArpParam::Hold => setter.end_set_parameter(&self.arp_hold),
            ArpParam::PitchInvert => setter.end_set_parameter(&self.arp_pitch_invert),
            ArpParam::PitchReverse => setter.end_set_parameter(&self.arp_pitch_reverse),
            ArpParam::VelInvert => setter.end_set_parameter(&self.arp_vel_invert),
            ArpParam::VelReverse => setter.end_set_parameter(&self.arp_vel_reverse),
        }
    }

    /// Expression rows use whole semitones and percentages or tenths of a dial division.
    pub(crate) fn expression_controls(&self) -> [(&FloatParam, f32); WAVE3_IDS.len()] {
        WAVE3_IDS.map(|id| match id {
            "midi_bend_range" => (&self.midi_bend_range, 1.0),
            "velocity_curve" => (&self.velocity_curve, 1.0),
            "velocity_floor" => (&self.velocity_floor, 1.0),
            "velocity_level" => (&self.velocity_level, 1.0),
            "velocity_filter" => (&self.velocity_filter, 0.1),
            "wheel_mod" => (&self.wheel_mod, 1.0),
            "wheel_filter" => (&self.wheel_filter, 0.1),
            "pressure_mod" => (&self.pressure_mod, 1.0),
            "pressure_filter" => (&self.pressure_filter, 0.1),
            "timbre_mod" => (&self.timbre_mod, 1.0),
            "timbre_filter" => (&self.timbre_filter, 0.1),
            _ => unreachable!("unknown expression parameter {id}"),
        })
    }

    pub fn normalized_by_id(&self, id: &str) -> f32 {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => self.$f.modulated_normalized_value(),)* _ => 0.0 } } }
        for_each_id!(go)
    }

    pub fn default_normalized_by_id(&self, id: &str) -> f32 {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => self.$f.default_normalized_value(),)* _ => 0.0 } } }
        for_each_id!(go)
    }

    pub fn begin_gesture(&self, setter: &ParamSetter<'_>, id: &str) {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.begin_set_parameter(&self.$f),)* _ => {} } } }
        for_each_id!(go)
    }

    pub fn set_normalized(&self, setter: &ParamSetter<'_>, id: &str, v: f32) {
        let v = v.clamp(0.0, 1.0);
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.set_parameter_normalized(&self.$f, v),)* _ => {} } } }
        for_each_id!(go)
    }

    pub fn end_gesture(&self, setter: &ParamSetter<'_>, id: &str) {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.end_set_parameter(&self.$f),)* _ => {} } } }
        for_each_id!(go)
    }

    /// Whether `id` is one of the parameters reached by name ([`for_each_id`]).
    pub fn has_id(&self, id: &str) -> bool {
        macro_rules! go { ($($f:ident),* $(,)?) => { matches!(id, $(stringify!($f))|*) } }
        for_each_id!(go)
    }

    /// `id`'s value at `normalized` as the host shows it, with its unit (`None`: no such id).
    pub fn text_by_id(&self, id: &str, normalized: f32) -> Option<String> {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => Some(self.$f.normalized_value_to_string(normalized, true)),)* _ => None } } }
        for_each_id!(go)
    }

    /// The normalized value typed `text` names for `id` (the parameter's own reading, then a
    /// plain number in its units), held within the parameter's range; `None` when the text is
    /// not a value of it or the id is unknown.
    pub fn normalized_from_text(&self, id: &str, text: &str) -> Option<f32> {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => typed(&self.$f, text),)* _ => None } } }
        for_each_id!(go)
    }
}

#[cfg(test)]
mod host_text_tests {
    use super::*;

    #[test]
    fn lfo_host_text_uses_hertz_and_signed_seconds() {
        let lfo = LfoSlotParams::new(0);
        for (text, seconds) in [("Out 10.00 s", -10.0), ("Off", 0.0), ("In 10.00 s", 10.0)] {
            assert_eq!(
                lfo.fade.string_to_normalized_value(text),
                Some(fade_to_travel(seconds))
            );
        }
        for rate in [0.01, 2.0, 50.0] {
            assert_eq!(
                lfo.rate
                    .string_to_normalized_value(&format!("{rate:.2} Hz")),
                Some(rate_to_travel(rate))
            );
        }
        assert_eq!(lfo.fade.string_to_normalized_value("In NaN s"), None);
        assert_eq!(lfo.rate.string_to_normalized_value("inf Hz"), None);
    }

    #[test]
    fn host_parameter_text_round_trips() {
        let params = Ms20Params::default();
        let map = params.param_map();
        let samples = 4000_usize.div_ceil(map.len()).clamp(5, 100);
        let mut failures = Vec::new();
        for (id, param, _) in map {
            // SAFETY: every pointer comes from params, which outlives this loop.
            unsafe {
                let steps = param.step_count();
                // Sample exactly as clap-validator does, with a denser sweep for
                // continuous values and every legal position of a stepped parameter.
                let values = (0..samples).map(|i| i as f32 / (samples - 1) as f32);
                let intervals = steps.unwrap_or(1024);
                for value in values.chain((0..=intervals).map(|i| i as f32 / intervals as f32)) {
                    let text = param.normalized_value_to_string(value, true);
                    let Some(parsed) = param.string_to_normalized_value(&text) else {
                        failures.push(format!("{id} ({value}): could not parse {text:?}"));
                        continue;
                    };
                    let output = param.normalized_value_to_string(parsed, true);
                    if output != text || param.string_to_normalized_value(&output) != Some(parsed) {
                        failures.push(format!(
                            "{id} ({value}): {text:?} -> {parsed} -> {output:?}"
                        ));
                    }
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{} conversion failures. First failures: {:?}",
            failures.len(),
            &failures[..failures.len().min(10)]
        );
    }
}

#[cfg(test)]
mod tests;

/// [`Ms20Params::normalized_from_text`] for one parameter: its own reading of the text (units
/// and labels as it shows them), else the whole text as a bare number (a `%` after it allowed),
/// held within the parameter's range. A typographic minus (U+2212) reads as `-`; text naming a
/// number that is not finite ("inf", "NaN", "1e999") and a number with anything after it
/// ("5 junk") are refused, never held at an end of the range.
fn typed<P: Param>(param: &P, text: &str) -> Option<f32> {
    let text = text.trim().replace('\u{2212}', "-");
    let text = text.as_str();
    if text.is_empty() || text.len() > 32 || !text.is_ascii() || names_non_finite(text) {
        return None;
    }
    let parsed = param.string_to_normalized_value(text).or_else(|| {
        let bare = text.strip_suffix('%').unwrap_or(text).trim_end();
        bare.parse::<f64>().ok().filter(|v| v.is_finite())?;
        param.string_to_normalized_value(bare)
    })?;
    parsed.is_finite().then(|| parsed.clamp(0.0, 1.0))
}

/// Whether any word of `text` is a number that is not finite: infinity or NaN by name, or one
/// too large for an `f64` ("1e999").
fn names_non_finite(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-')))
        .filter(|w| !w.is_empty())
        .any(|w| {
            let bare = w.trim_start_matches(['+', '-']).to_ascii_lowercase();
            matches!(bare.as_str(), "inf" | "infinity" | "nan")
                || w.parse::<f64>().is_ok_and(|v| !v.is_finite())
        })
}
