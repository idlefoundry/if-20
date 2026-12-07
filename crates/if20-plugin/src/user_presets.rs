//! IF-20 user presets: one versioned TOML file per preset in a per-user folder, written
//! atomically (a temporary file in the same folder, then `fs::rename`), as CA-72's library does.
//! The factory presets (`sounds/presets.toml`, [`parse_factory`]) are written in the same schema.
//! 0.1.0 wrote JSON files; they are still listed and loaded, and saving one again writes its
//! TOML file in its place.
//!
//! Folder ([`user_presets_dir`]):
//! - macOS: `$HOME/Library/Application Support/Idle Foundry/IF-20/Presets`
//! - Linux: `$XDG_DATA_HOME/idle-foundry/if-20/presets`, else
//!   `$HOME/.local/share/idle-foundry/if-20/presets`
//! - Windows: `%APPDATA%\Idle Foundry\IF-20\Presets`
//! - `IF20_USER_PRESETS_DIR` overrides all of them.
//!
//! The desktop application keeps its session in a `Standalone` folder beside `Presets`
//! ([`standalone_state_dir`]; `standalone` on Linux).
//!
//! The file name is [`sanitize_preset_name`] of the preset's name plus `.toml`; the display name
//! (any text) is kept inside the file.
//!
//! # Units in [`UserPreset`]
//! Every value is the parameter's own *plain* value as `params.rs` registers it, so a file reads
//! like the panel:
//! - `knobs`: the 32 front-panel dials ([`DIAL_IDS`]) in panel units `0..=10`;
//! - `detents`: `wave1`, `scale1`, `wave2`, `scale2` as `0..=3` ([`DETENT_IDS`]);
//! - `switches`: `sync`, `fm`, `ftype` ([`SWITCH_IDS`]);
//! - `output`: the Output / Voices / Stereo stage as [`OutputPreset`] has it (entropy, spread
//!   and inner `0..=1`, detune cents `0..=100`, drive dB `0..=24`, level dB `-30..=12`);
//! - `lfo_slots`: each LFO's settings in Hz, seconds and degrees (as [`LfoSettings`]);
//! - `arp.params`: the 14 arpeggiator values as `ArpParamsValues` has them; `arp.records`: the
//!   drawn contours in arp-contour's keyed form (`pitch_point.<id>.x`, `step_state.<n>`, ...).
//!
//! Missing fields take their defaults and unknown fields are ignored, so files from newer
//! versions load as far as this version understands them.

use crate::arp::{default_arp_records, ArpParamsValues};
use crate::lfo::{LfoDivision, LfoMode, LfoSettings, LfoWave, SavedLfoAssign, SavedLfoPatch, LFOS};
use crate::macros::{SavedMacroPatch, MACROS, MACRO_IDS};
use crate::params::{Ms20Params, SavedCable};
use crate::presets::{
    write_arp, write_cables, write_lfo_slots, write_output, write_panel, OutputPreset, PresetSink,
    RecordingSink, SetterSink, DETENT_IDS, DIAL_IDS, SWITCH_IDS,
};
use arp_contour::{Records, Scalar};
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The schema version [`UserPreset`] files are written with.
pub const USER_PRESET_VERSION: u32 = 1;
/// The extension of a user preset file.
pub const USER_PRESET_EXT: &str = "toml";
/// The extension 0.1.0 wrote user presets with (read, and replaced when saved again).
pub const LEGACY_PRESET_EXT: &str = "json";
/// The category a preset gets when none is given.
pub const DEFAULT_CATEGORY: &str = "User";
/// The name a preset gets when none (or nothing usable) is given.
pub const UNTITLED: &str = "Untitled";
/// The longest file name stem [`sanitize_preset_name`] makes (characters).
pub const MAX_NAME_CHARS: usize = 64;
/// Files larger than this are not read as presets.
pub const MAX_FILE_BYTES: u64 = 1 << 20;

// =============================================================================================
// Schema
// =============================================================================================

/// One LFO slot's 13 parameters (LEVEL is not a parameter and is not stored).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedLfoSlot {
    pub on: bool,
    pub timed: bool,
    pub cont: bool,
    pub mono: bool,
    pub uni: bool,
    pub rev: bool,
    pub wave: LfoWave,
    /// CONTINUOUS position `0..=1`.
    pub shape_cont: f32,
    /// RATE in Hz (`lfo::RATE_HZ`).
    pub rate_hz: f32,
    /// SYNC division.
    pub division: LfoDivision,
    /// PHASE `0..=360` degrees.
    pub phase_deg: f32,
    /// FADE seconds: > 0 in, < 0 out, 0 off.
    pub fade_sec: f32,
    pub mode: LfoMode,
}

impl Default for SavedLfoSlot {
    fn default() -> Self {
        Self::from(LfoSettings::default())
    }
}

impl From<LfoSettings> for SavedLfoSlot {
    fn from(s: LfoSettings) -> Self {
        Self {
            on: s.on,
            timed: s.timed,
            cont: s.cont,
            mono: s.mono,
            uni: s.uni,
            rev: s.rev,
            wave: s.wave,
            shape_cont: s.shape_cont,
            rate_hz: s.rate_hz,
            division: s.division,
            phase_deg: s.phase_deg,
            fade_sec: s.fade_sec,
            mode: s.mode,
        }
    }
}

impl SavedLfoSlot {
    /// The engine's settings, every value brought into range (non-finite ones defaulted).
    pub fn to_settings(&self) -> LfoSettings {
        let def = LfoSettings::default();
        let fin = |v: f32, d: f32| if v.is_finite() { v } else { d };
        LfoSettings {
            on: self.on,
            timed: self.timed,
            cont: self.cont,
            mono: self.mono,
            uni: self.uni,
            rev: self.rev,
            wave: self.wave,
            shape_cont: fin(self.shape_cont, def.shape_cont).clamp(0.0, 1.0),
            rate_hz: fin(self.rate_hz, def.rate_hz)
                .clamp(crate::lfo::RATE_HZ.0, crate::lfo::RATE_HZ.1),
            division: self.division,
            phase_deg: fin(self.phase_deg, def.phase_deg).clamp(0.0, 360.0),
            fade_sec: fin(self.fade_sec, def.fade_sec)
                .clamp(-crate::lfo::FADE_MAX_SEC, crate::lfo::FADE_MAX_SEC),
            mode: self.mode,
            level: 1.0,
        }
    }
}

/// The arpeggiator's 14 parameters, plain (`ArpParamsValues`' units; GATE and SWING percent
/// per [`crate::arp::ArpParam::range`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedArpParams {
    pub on: bool,
    pub shape: usize,
    pub rate: usize,
    pub steps: usize,
    pub auto_steps: bool,
    pub octaves: usize,
    pub gate: f32,
    pub swing: f32,
    pub rests_ties: bool,
    pub hold: bool,
    pub pitch_invert: bool,
    pub pitch_reverse: bool,
    pub vel_invert: bool,
    pub vel_reverse: bool,
}

impl Default for SavedArpParams {
    fn default() -> Self {
        Self::from(ArpParamsValues::default())
    }
}

impl From<ArpParamsValues> for SavedArpParams {
    fn from(v: ArpParamsValues) -> Self {
        Self {
            on: v.on,
            shape: v.shape,
            rate: v.rate,
            steps: v.steps,
            auto_steps: v.auto_steps,
            octaves: v.octaves,
            gate: v.gate,
            swing: v.swing,
            rests_ties: v.rests_ties,
            hold: v.hold,
            pitch_invert: v.pitch_invert,
            pitch_reverse: v.pitch_reverse,
            vel_invert: v.vel_invert,
            vel_reverse: v.vel_reverse,
        }
    }
}

impl SavedArpParams {
    /// The plain values to apply. Choices and counts are clamped to `params.rs`' ranges;
    /// GATE and SWING pass through as captured (non-finite ones defaulted), so a capture
    /// applies back exactly.
    pub fn to_values(&self) -> ArpParamsValues {
        let def = ArpParamsValues::default();
        let fin = |v: f32, d: f32| if v.is_finite() { v } else { d };
        ArpParamsValues {
            on: self.on,
            shape: self.shape.min(7),
            rate: self.rate.min(8),
            steps: self.steps.clamp(1, 32),
            auto_steps: self.auto_steps,
            octaves: self.octaves.clamp(1, 4),
            gate: fin(self.gate, def.gate),
            swing: fin(self.swing, def.swing),
            rests_ties: self.rests_ties,
            hold: self.hold,
            pitch_invert: self.pitch_invert,
            pitch_reverse: self.pitch_reverse,
            vel_invert: self.vel_invert,
            vel_reverse: self.vel_reverse,
        }
    }
}

/// The arpeggiator: its parameters and its drawn records.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedArpState {
    pub params: SavedArpParams,
    /// arp-contour's keyed form (`Records::write`); empty = the default records.
    pub records: BTreeMap<String, Value>,
}

/// The Output / Voices / Stereo stage, plain.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedOutputState {
    pub poly: bool,
    pub unison: bool,
    pub voices: i32,
    pub entropy: f32,
    pub note_priority: i32,
    pub retrigger: bool,
    pub doubled: bool,
    pub placement: i32,
    pub spread: f32,
    pub inner: f32,
    pub double: f32,
    pub drive: f32,
    pub auto_gain: bool,
    pub level: f32,
    /// High-quality mode (`quality_hi`: `false` = LO, `true` = HI). Captured from the plug-in;
    /// applied only when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_hi: Option<bool>,
    /// QUALITY: ULTRA (`quality_ultra`). Captured from the plug-in; applied when present. A
    /// preset from before it that names `quality_hi` turns ULTRA off (its LO or HI, as saved).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality_ultra: Option<bool>,
}

impl Default for SavedOutputState {
    fn default() -> Self {
        Self::from(OutputPreset::POLY_DEFAULT)
    }
}

impl From<OutputPreset> for SavedOutputState {
    fn from(o: OutputPreset) -> Self {
        Self {
            poly: o.poly,
            unison: o.unison,
            voices: o.voices,
            entropy: o.entropy,
            note_priority: o.note_priority,
            retrigger: o.retrigger,
            doubled: o.doubled,
            placement: o.placement,
            spread: o.spread,
            inner: o.inner,
            double: o.double,
            drive: o.drive,
            auto_gain: o.auto_gain,
            level: o.level,
            quality_hi: None,
            quality_ultra: None,
        }
    }
}

impl SavedOutputState {
    pub fn to_output_preset(&self) -> OutputPreset {
        OutputPreset {
            poly: self.poly,
            unison: self.unison,
            voices: self.voices,
            entropy: self.entropy,
            note_priority: self.note_priority,
            retrigger: self.retrigger,
            doubled: self.doubled,
            placement: self.placement,
            spread: self.spread,
            inner: self.inner,
            double: self.double,
            drive: self.drive,
            auto_gain: self.auto_gain,
            level: self.level,
        }
    }
}

/// A user preset file (see the module docs for the units).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPreset {
    pub version: u32,
    pub name: String,
    pub category: String,
    /// One line about the sound, shown by the browser.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Free-form tags the browser filters and searches by (`acid`, `rev2`, `patchbay`, ...).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub knobs: BTreeMap<String, f32>,
    pub detents: BTreeMap<String, i32>,
    pub switches: BTreeMap<String, bool>,
    pub cables: Vec<SavedCable>,
    pub lfo_patch: SavedLfoPatch,
    /// The four LFOs; a file may list fewer (the rest at their defaults) or more (the extra
    /// ignored).
    #[serde(deserialize_with = "lenient_lfo_slots")]
    pub lfo_slots: [SavedLfoSlot; LFOS],
    pub arp: SavedArpState,
    pub output: SavedOutputState,
    /// The MACROs (Wave 5): written only when one is away from 0 % or assigned; a file
    /// without them has every macro at 0 % and assigned to nothing.
    #[serde(skip_serializing_if = "SavedMacros::is_rest")]
    pub macros: SavedMacros,
}

/// The six MACROs in a preset: each value in percent (`0..100`), and each assignment's macro
/// (1..6), knob and depth in percent of the knob's travel (`-100..100`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedMacros {
    /// Up to six values, MACRO 1 first (missing ones at 0 %).
    pub values: Vec<f32>,
    pub assign: Vec<SavedMacroAssign>,
}

/// One MACRO assignment in a preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedMacroAssign {
    /// The macro, 1..6.
    #[serde(rename = "macro")]
    pub which: usize,
    /// The knob's id (an LFO target's: `lp_cut`, `drive`, ...).
    pub target: String,
    /// Percent of the knob's travel, -100..100.
    pub depth: f32,
}

impl SavedMacros {
    /// Every macro at 0 % and none assigned: what a file without `[macros]` means.
    pub fn is_rest(&self) -> bool {
        self.values.iter().all(|v| *v == 0.0) && self.assign.is_empty()
    }

    /// The macros as `params` has them now.
    pub fn capture(params: &Ms20Params) -> Self {
        let targets = params.macro_targets();
        // (At rest, nothing: the same as a file without `[macros]`, so it reads back equal.)
        let values = if targets.iter().all(|v| *v == 0.0) {
            Vec::new()
        } else {
            targets.iter().map(|v| v * 100.0).collect()
        };
        let patch = params.macro_patch.patch.saved();
        let assign = patch
            .macros
            .iter()
            .enumerate()
            .flat_map(|(m, list)| {
                list.iter().map(move |a| SavedMacroAssign {
                    which: m + 1,
                    target: a.target.clone(),
                    depth: a.depth * 100.0,
                })
            })
            .collect();
        Self { values, assign }
    }

    /// Each macro's value, `0..1` (missing, non-finite or out of range values held to it).
    pub fn normalized_values(&self) -> [f32; MACROS] {
        std::array::from_fn(|m| {
            self.values
                .get(m)
                .copied()
                .filter(|v| v.is_finite())
                .map_or(0.0, |v| (v / 100.0).clamp(0.0, 1.0))
        })
    }

    /// The assignments as the session keeps them (macros outside 1..6 skipped).
    pub fn patch(&self) -> SavedMacroPatch {
        let mut macros = vec![Vec::new(); MACROS];
        for a in &self.assign {
            if let Some(list) = a.which.checked_sub(1).and_then(|m| macros.get_mut(m)) {
                list.push(SavedLfoAssign {
                    target: a.target.clone(),
                    depth: if a.depth.is_finite() {
                        a.depth / 100.0
                    } else {
                        0.0
                    },
                });
            }
        }
        SavedMacroPatch { macros }
    }
}

fn lenient_lfo_slots<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<[SavedLfoSlot; LFOS], D::Error> {
    let listed: Vec<SavedLfoSlot> = Vec::deserialize(d)?;
    Ok(std::array::from_fn(|k| {
        listed.get(k).copied().unwrap_or_default()
    }))
}

impl Default for UserPreset {
    fn default() -> Self {
        Self {
            version: USER_PRESET_VERSION,
            name: UNTITLED.to_string(),
            category: DEFAULT_CATEGORY.to_string(),
            description: String::new(),
            tags: Vec::new(),
            knobs: BTreeMap::new(),
            detents: BTreeMap::new(),
            switches: BTreeMap::new(),
            cables: Vec::new(),
            lfo_patch: SavedLfoPatch::default(),
            lfo_slots: [SavedLfoSlot::default(); LFOS],
            arp: SavedArpState::default(),
            output: SavedOutputState::default(),
            macros: SavedMacros::default(),
        }
    }
}

impl UserPreset {
    /// The arpeggiator records this preset plays (lenient: what arp-contour's kernel accepts).
    pub fn arp_records(&self) -> Records {
        records_from_map(&self.arp.records)
    }

    /// The file name this preset saves under (`<sanitized name>.toml`).
    pub fn file_name(&self) -> String {
        format!("{}.{USER_PRESET_EXT}", sanitize_preset_name(&self.name))
    }
}

/// A preset found in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserPresetSummary {
    /// The display name inside the file.
    pub name: String,
    pub category: String,
    pub path: PathBuf,
    /// The preset's tags and description, for the menu's search.
    pub tags: Vec<String>,
    pub description: String,
}

// =============================================================================================
// Records <-> JSON
// =============================================================================================

/// Records in arp-contour's keyed form, as JSON scalars.
pub fn records_to_map(r: &Records) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::new();
    r.write(&mut |k, v| {
        let j = match v {
            Scalar::Number(x) => serde_json::Number::from_f64(x).map(Value::Number),
            Scalar::Bool(b) => Some(Value::Bool(b)),
            Scalar::Text(s) => Some(Value::String(s.to_string())),
            Scalar::Other => None,
        };
        if let Some(j) = j {
            m.insert(k.to_string(), j);
        }
    });
    m
}

/// The keyed form as arp-contour's pairs.
fn record_pairs(m: &BTreeMap<String, Value>) -> Vec<(&str, Scalar<'_>)> {
    m.iter()
        .map(|(k, v)| {
            let s = match v {
                Value::Number(n) => n.as_f64().map_or(Scalar::Other, Scalar::Number),
                Value::Bool(b) => Scalar::Bool(*b),
                Value::String(s) => Scalar::Text(s.as_str()),
                _ => Scalar::Other,
            };
            (k.as_str(), s)
        })
        .collect()
}

/// Records from the keyed form, strictly (arp-contour's own check): an unknown key, pitch
/// preset or step state, or a value out of range, is the reason it is refused.
pub fn validate_records_map(m: &BTreeMap<String, Value>) -> Result<Records, String> {
    Records::validate(&record_pairs(m))
}

/// Records from the keyed form (lenient: bad rows skipped, values clamped). Empty = default.
pub fn records_from_map(m: &BTreeMap<String, Value>) -> Records {
    if m.is_empty() {
        return default_arp_records();
    }
    let pairs = record_pairs(m);
    let mut r = Records::parse(&pairs);
    if r.pitch_points.is_empty() {
        let name = r.pitch_preset.clone();
        if r.set_pitch_preset(&name).is_err() {
            r.pitch_points = default_arp_records().pitch_points;
        }
    }
    r
}

// =============================================================================================
// Capture & apply
// =============================================================================================

macro_rules! by_id {
    ($params:ident, $id:ident, $get:ident, [$($f:ident),* $(,)?]) => {
        match $id { $(stringify!($f) => Some($params.$f.$get()),)* _ => None }
    };
}

/// A dial's unmodulated plain value (panel units `0..=10`).
fn dial_plain(params: &Ms20Params, id: &str) -> Option<f32> {
    by_id!(
        params,
        id,
        unmodulated_plain_value,
        [
            pw,
            porta,
            pitch,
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
        ]
    )
}

fn detent_plain(params: &Ms20Params, id: &str) -> Option<i32> {
    by_id!(
        params,
        id,
        unmodulated_plain_value,
        [wave1, scale1, wave2, scale2]
    )
}

fn switch_plain(params: &Ms20Params, id: &str) -> Option<bool> {
    by_id!(params, id, unmodulated_plain_value, [sync, fm, ftype])
}

/// The current patch as a user preset named `name` (category [`DEFAULT_CATEGORY`]).
pub fn capture_user_preset(params: &Ms20Params, name: impl Into<String>) -> UserPreset {
    let knobs = DIAL_IDS
        .iter()
        .filter_map(|id| dial_plain(params, id).map(|v| (id.to_string(), v)))
        .collect();
    let detents = DETENT_IDS
        .iter()
        .filter_map(|id| detent_plain(params, id).map(|v| (id.to_string(), v)))
        .collect();
    let switches = SWITCH_IDS
        .iter()
        .filter_map(|id| switch_plain(params, id).map(|v| (id.to_string(), v)))
        .collect();
    let lfo = params.lfo_settings();
    UserPreset {
        version: USER_PRESET_VERSION,
        name: clean_display_name(&name.into()),
        category: DEFAULT_CATEGORY.to_string(),
        description: String::new(),
        tags: Vec::new(),
        knobs,
        detents,
        switches,
        cables: params.cables.snapshot(),
        lfo_patch: params.lfo_patch.patch.saved(),
        lfo_slots: std::array::from_fn(|k| SavedLfoSlot::from(lfo[k])),
        arp: SavedArpState {
            params: SavedArpParams::from(params.arp_values()),
            records: records_to_map(&params.arp_records.snapshot()),
        },
        output: SavedOutputState {
            poly: params.poly.unmodulated_plain_value(),
            unison: params.unison.unmodulated_plain_value(),
            voices: params.voices.unmodulated_plain_value(),
            entropy: params.entropy.unmodulated_plain_value(),
            note_priority: params.note_priority.unmodulated_plain_value(),
            retrigger: params.retrigger.unmodulated_plain_value(),
            doubled: params.doubled.unmodulated_plain_value(),
            placement: params.placement.unmodulated_plain_value(),
            spread: params.spread.unmodulated_plain_value(),
            inner: params.inner.unmodulated_plain_value(),
            double: params.double.unmodulated_plain_value(),
            drive: params.drive.unmodulated_plain_value(),
            auto_gain: params.auto_gain.unmodulated_plain_value(),
            level: params.level.unmodulated_plain_value(),
            quality_hi: Some(params.quality_hi.value()),
            quality_ultra: Some(params.quality_ultra.value()),
        },
        macros: SavedMacros::capture(params),
    }
}

/// Applies a user preset through any [`PresetSink`]. Like a factory preset, everything the file
/// does not name returns to its default; its LFO routes replace the current ones (unknown
/// targets skipped) and its arpeggiator state replaces the current one.
pub fn apply_user_preset_with(preset: &UserPreset, params: &Ms20Params, sink: &mut dyn PresetSink) {
    write_panel(
        params,
        sink,
        |id| preset.knobs.get(id).copied(),
        |id| preset.detents.get(id).copied(),
        |id| preset.switches.get(id).copied(),
    );
    write_output(params, sink, &preset.output.to_output_preset());
    if let Some(q) = preset.output.quality_hi {
        sink.set_normalized(params, "quality_hi", if q { 1.0 } else { 0.0 });
    }
    // ULTRA as saved; a preset that names only LO or HI (from before ULTRA) is not ULTRA.
    let ultra = preset
        .output
        .quality_ultra
        .or(preset.output.quality_hi.map(|_| false));
    if let Some(u) = ultra {
        sink.set_normalized(params, "quality_ultra", if u { 1.0 } else { 0.0 });
    }
    write_cables(params, sanitized_cables(&preset.cables));
    let slots = std::array::from_fn(|k| Some(preset.lfo_slots[k].to_settings()));
    write_lfo_slots(params, sink, &slots);
    params.lfo_patch.patch.load(&preset.lfo_patch);
    write_arp(
        params,
        sink,
        &preset.arp.params.to_values(),
        preset.arp_records(),
    );
    write_macros(params, sink, &preset.macros);
}

/// The MACROs' values (through the sink) and assignments (onto the session): a preset without
/// `[macros]` puts every macro at 0 % and assigns nothing.
pub(crate) fn write_macros(params: &Ms20Params, sink: &mut dyn PresetSink, macros: &SavedMacros) {
    for (id, v) in MACRO_IDS.iter().zip(macros.normalized_values()) {
        sink.set_normalized(params, id, v);
    }
    params.macro_patch.patch.load(&macros.patch());
}

/// Applies a user preset onto the host's parameters (the UI's load).
pub fn apply_user_preset(preset: &UserPreset, params: &Ms20Params, setter: &ParamSetter) {
    apply_user_preset_with(preset, params, &mut SetterSink::new(setter));
}

/// Applies the preset's persisted state (cables, LFO routes, arp records) onto `params` and
/// returns the automatable values it would set, without a host `ParamSetter` (tests).
pub fn apply_user_preset_direct(preset: &UserPreset, params: &Ms20Params) -> RecordingSink {
    let mut sink = RecordingSink::default();
    apply_user_preset_with(preset, params, &mut sink);
    sink
}

/// Cables whose jacks the patchbay knows, one per input jack (the last wins) and one per output
/// jack (the first wins), plug colours wrapped into the 6 the panel has.
fn sanitized_cables(cables: &[SavedCable]) -> Vec<SavedCable> {
    use ms20::hi::patchbay::{InJack, OutJack};
    let mut out: Vec<SavedCable> = Vec::new();
    for c in cables {
        let (from, to) = if OutJack::from_id(&c.from).is_some() && InJack::from_id(&c.to).is_some()
        {
            (c.from.clone(), c.to.clone())
        } else if OutJack::from_id(&c.to).is_some() && InJack::from_id(&c.from).is_some() {
            (c.to.clone(), c.from.clone())
        } else {
            continue;
        };
        out.retain(|o| o.to != to);
        if out.iter().any(|o| o.from == from) {
            continue;
        }
        out.push(SavedCable {
            from,
            to,
            color_idx: c.color_idx % 6,
        });
    }
    out
}

// =============================================================================================
// Names & folders
// =============================================================================================

const WINDOWS_DEVICES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A preset's display name: trimmed, control characters dropped, at most 64 characters,
/// [`UNTITLED`] when nothing is left.
pub fn clean_display_name(raw: &str) -> String {
    let s: String = raw.chars().filter(|c| !c.is_control()).collect();
    let s: String = s.trim().chars().take(MAX_NAME_CHARS).collect();
    let s = s.trim_end().to_string();
    if s.is_empty() {
        UNTITLED.to_string()
    } else {
        s
    }
}

/// A file name stem safe on macOS, Linux and Windows: letters, digits, spaces and `-_()&+,!'`
/// kept; every other character (path separators, dots, `: * ? " < > |`, control characters)
/// becomes `-`; runs of spaces or dashes collapse; leading and trailing spaces, dashes and
/// underscores go; at most 64 characters; a Windows device name (`CON`, `COM1`, ...) gets a
/// trailing `_`. Never contains a path separator or `..`. [`UNTITLED`] when nothing is left.
pub fn sanitize_preset_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        let c = if c.is_alphanumeric() || " -_()&+,!'".contains(c) {
            if c.is_whitespace() {
                ' '
            } else {
                c
            }
        } else if c.is_whitespace() {
            ' '
        } else {
            '-'
        };
        let last = out.chars().last();
        if (c == ' ' || c == '-') && last == Some(c) {
            continue;
        }
        out.push(c);
    }
    let trim = |s: &str| {
        s.trim_matches(|c: char| c == ' ' || c == '-' || c == '_')
            .to_string()
    };
    let mut s: String = trim(&out).chars().take(MAX_NAME_CHARS).collect();
    s = trim(&s);
    if s.is_empty() {
        return UNTITLED.to_string();
    }
    if WINDOWS_DEVICES.iter().any(|d| d.eq_ignore_ascii_case(&s)) {
        s.push('_');
    }
    s
}

pub(crate) fn nonempty_env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The IF-20's folder `name` in the user's application data, by each system's convention (see
/// the module docs): `<data>/Idle Foundry/IF-20/<name>` on macOS and Windows,
/// `<data>/idle-foundry/if-20/<name in lower case>` on Linux. `None` when the environment names
/// no home folder.
pub(crate) fn user_data_dir(name: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        nonempty_env("APPDATA").map(|a| a.join("Idle Foundry").join("IF-20").join(name))
    } else if cfg!(target_os = "macos") {
        nonempty_env("HOME").map(|h| {
            h.join("Library")
                .join("Application Support")
                .join("Idle Foundry")
                .join("IF-20")
                .join(name)
        })
    } else {
        // XDG: a relative XDG_DATA_HOME is invalid and ignored.
        nonempty_env("XDG_DATA_HOME")
            .filter(|x| x.is_absolute())
            .or_else(|| nonempty_env("HOME").map(|h| h.join(".local").join("share")))
            .map(|d| {
                d.join("idle-foundry")
                    .join("if-20")
                    .join(name.to_ascii_lowercase())
            })
    }
}

/// The per-user preset folder (see the module docs), or `None` when the environment names no
/// home folder.
pub fn user_presets_dir() -> Option<PathBuf> {
    nonempty_env("IF20_USER_PRESETS_DIR").or_else(|| user_data_dir("Presets"))
}

/// The desktop application's session folder (its audio and MIDI settings and the instrument's
/// state when it last closed), beside the presets: `.../Idle Foundry/IF-20/Standalone` on macOS
/// and Windows, `.../idle-foundry/if-20/standalone` on Linux. `IF20_STANDALONE_STATE_DIR`
/// overrides it. `None` when the environment names no home folder.
pub fn standalone_state_dir() -> Option<PathBuf> {
    nonempty_env("IF20_STANDALONE_STATE_DIR").or_else(|| user_data_dir("Standalone"))
}

fn is_preset_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    !name.starts_with('.')
        && path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            e.eq_ignore_ascii_case(USER_PRESET_EXT) || e.eq_ignore_ascii_case(LEGACY_PRESET_EXT)
        })
}

/// Every readable preset file in `dir`, sorted by name (ignoring case). Files that are not
/// presets (other extensions, temporaries, hidden files, unreadable or corrupt files) are
/// skipped. A missing folder lists nothing.
pub fn list_in_dir(dir: &Path) -> Vec<UserPresetSummary> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<UserPresetSummary> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| is_preset_file(p) && p.is_file())
        .filter_map(|p| {
            let preset = load_from_path(&p).ok()?;
            Some(UserPresetSummary {
                name: preset.name,
                category: preset.category,
                path: p,
                tags: preset.tags,
                description: preset.description,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

/// [`list_in_dir`] of [`user_presets_dir`].
pub fn list_user_presets() -> Vec<UserPresetSummary> {
    user_presets_dir()
        .map(|d| list_in_dir(&d))
        .unwrap_or_default()
}

/// The hidden file whose lock serialises saves into a preset folder across processes (never
/// listed: it starts with a dot and is not a preset file).
const SAVE_LOCK_FILE: &str = ".if20-presets.lock";

/// Whether two display names are the same preset's (ignoring case, as the menu sorts them and as
/// macOS's and Windows's file names compare).
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Whether the preset file at `path` is missing or holds the preset named `name`. A file that
/// cannot be read belongs to no one and is never replaced.
fn free_or_named(path: &Path, name: &str) -> bool {
    match fs::symlink_metadata(path) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(_) => load_from_path(path).is_ok_and(|p| same_name(&p.name, name)),
    }
}

/// The stem of the file in `dir` that already holds the preset `name`, if any: a `.toml` file
/// before a 0.1.0 `.json` one, then the shortest stem (the plain sanitized name before
/// `<stem>-<n>`).
fn owner_stem(dir: &Path, name: &str) -> Option<String> {
    let mut owners: Vec<(bool, String)> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|path| is_preset_file(path) && path.is_file())
        .filter(|path| load_from_path(path).is_ok_and(|p| same_name(&p.name, name)))
        .filter_map(|path| {
            let legacy = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(LEGACY_PRESET_EXT));
            Some((legacy, path.file_stem()?.to_str()?.to_string()))
        })
        .collect();
    owners.sort_by(|a, b| (a.0, a.1.len(), &a.1).cmp(&(b.0, b.1.len(), &b.1)));
    owners.into_iter().map(|(_, stem)| stem).next()
}

/// The `.toml` file `name` saves to in `dir`, and whether this call created it (empty) to claim
/// it. The file that already holds this preset (see [`owner_stem`]) is reused. Otherwise the
/// first of `<sanitized name>`, `<sanitized name>-2`, ... with no file of either extension is
/// claimed with `create_new`, so a save in another thread or process that chose the same stem
/// at the same moment takes the next one: two names can sanitize alike (`Distinct:Name` and
/// `Distinct/Name`), and neither ever replaces the other's file.
fn target_for(dir: &Path, name: &str) -> Result<(PathBuf, bool), String> {
    let toml_of = |stem: &str| dir.join(format!("{stem}.{USER_PRESET_EXT}"));
    if let Some(stem) = owner_stem(dir, name) {
        let file = toml_of(&stem);
        // A legacy owner's `.toml` stem may hold another preset: then a new stem is claimed.
        if free_or_named(&file, name) {
            return Ok((file, false));
        }
    }
    let base = sanitize_preset_name(name);
    for n in 1..=999 {
        let stem = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let file = toml_of(&stem);
        if fs::symlink_metadata(file.with_extension(LEGACY_PRESET_EXT)).is_ok() {
            continue;
        }
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
        {
            Ok(_) => return Ok((file, true)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", file.display())),
        }
    }
    Err(format!("{}: no free file name for {name}", dir.display()))
}

/// Writes `preset` to its file in `dir` (see [`target_for`]: the file already holding this
/// preset name, else a newly claimed `<sanitized name>[-<n>].toml`), atomically: a temporary
/// file of this process's own in `dir`, then a rename. 0.1.0's `.json` file of the same stem is
/// removed once the new one is in place, only when it holds this same preset name. Saves are
/// serialised: in one process by a mutex, and across processes (two hosts, or a host and the
/// desktop application) by an exclusive lock on `dir/.if20-presets.lock`, which the system
/// releases when its holder ends, even by a crash. Where the folder's file system cannot lock,
/// the save goes ahead without it (still never replacing another preset's file, as
/// [`target_for`] claims new names atomically). The written preset carries [`USER_PRESET_VERSION`] and a cleaned
/// display name. Returns the file's path.
pub fn save_in_dir(dir: &Path, preset: &UserPreset) -> Result<PathBuf, String> {
    static SAVES: Mutex<()> = Mutex::new(());
    let _one_at_a_time = SAVES.lock().unwrap_or_else(|e| e.into_inner());
    let mut p = preset.clone();
    p.version = USER_PRESET_VERSION;
    p.name = clean_display_name(&p.name);
    if p.category.trim().is_empty() {
        p.category = DEFAULT_CATEGORY.to_string();
    }
    let text = toml::to_string_pretty(&p).map_err(|e| format!("preset {}: {e}", p.name))?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(SAVE_LOCK_FILE))
        .ok();
    let _other_processes = lock.as_ref().filter(|f| f.lock().is_ok());
    let (file, claimed) = target_for(dir, &p.name)?;
    let unclaim = || {
        if claimed {
            let _ = fs::remove_file(&file);
        }
    };
    // One temporary name per write (process id and a counter), so two hosts or two plug-in
    // instances never rename each other's half-written file into place.
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(
        ".{}.{}-{n}.tmp",
        sanitize_preset_name(&p.name),
        std::process::id()
    ));
    fs::write(&tmp, text.as_bytes()).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        unclaim();
        format!("{}: {e}", tmp.display())
    })?;
    fs::rename(&tmp, &file).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        unclaim();
        format!("{}: {e}", file.display())
    })?;
    // 0.1.0's file of this same preset, now replaced.
    let legacy = file.with_extension(LEGACY_PRESET_EXT);
    if fs::symlink_metadata(&legacy).is_ok_and(|m| m.file_type().is_file())
        && free_or_named(&legacy, &p.name)
    {
        let _ = fs::remove_file(&legacy);
    }
    Ok(file)
}

/// [`save_in_dir`] into [`user_presets_dir`].
pub fn save_user_preset(preset: &UserPreset) -> Result<PathBuf, String> {
    let dir = user_presets_dir().ok_or("no user preset folder (HOME / APPDATA unset)")?;
    save_in_dir(&dir, preset)
}

/// Reads a preset file. Errors name the file and say what is wrong (not found, too large,
/// not TOML (or, for 0.1.0's `.json` files, not JSON), not a preset).
pub fn load_from_path(path: &Path) -> Result<UserPreset, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{}: not a file", path.display()));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{}: {} bytes is too large for a preset",
            path.display(),
            meta.len()
        ));
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let legacy = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(LEGACY_PRESET_EXT));
    let mut p: UserPreset = if legacy {
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?
    };
    p.name = clean_display_name(&p.name);
    if p.category.trim().is_empty() {
        p.category = DEFAULT_CATEGORY.to_string();
    }
    Ok(p)
}

/// The factory file's form: `format` and its `[[preset]]` entries, each a [`UserPreset`].
#[derive(Debug, Deserialize)]
struct FactoryFile {
    format: u32,
    #[serde(default)]
    preset: Vec<UserPreset>,
}

/// The factory presets' file format this version reads.
pub const FACTORY_FORMAT: u32 = 1;

/// Parses a factory preset file (`sounds/presets.toml`): each entry a preset in the user files'
/// schema, its name cleaned, its category defaulted. An unknown `format` or a malformed entry is
/// an error naming it.
pub fn parse_factory(text: &str) -> Result<Vec<UserPreset>, String> {
    let file: FactoryFile = toml::from_str(text).map_err(|e| format!("factory presets: {e}"))?;
    if file.format != FACTORY_FORMAT {
        return Err(format!(
            "factory presets: format {} (this version reads {FACTORY_FORMAT})",
            file.format
        ));
    }
    Ok(file
        .preset
        .into_iter()
        .map(|mut p| {
            p.version = USER_PRESET_VERSION;
            p.name = clean_display_name(&p.name);
            if p.category.trim().is_empty() {
                p.category = DEFAULT_CATEGORY.to_string();
            }
            p
        })
        .collect())
}

/// Deletes a preset file. Only a regular `.toml` or `.json` file (not a folder, not a symbolic link) is
/// removed.
pub fn delete_preset(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.file_type().is_file() || !is_preset_file(path) {
        return Err(format!("{}: not a preset file", path.display()));
    }
    fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arp::ArpParam;
    use crate::lfo::LfoModTarget;
    use crate::presets::{apply_preset_direct, FACTORY_PRESETS};

    /// A fresh, empty folder under the system temp folder (removed on drop).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let d = std::env::temp_dir().join(format!(
                "if20-user-presets-{tag}-{}-{}-{nanos}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&d).unwrap();
            Self(d)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A user preset rebuilt from what an apply wrote (the inverse of the apply's mapping).
    fn preset_from_recording(
        rec: &RecordingSink,
        params: &Ms20Params,
        base: &UserPreset,
    ) -> UserPreset {
        let n = |id: &str| rec.normalized[id];
        let arp = |p: ArpParam| rec.arp[p.id()];
        let flag = |v: f32| v >= 0.5;
        UserPreset {
            knobs: DIAL_IDS
                .iter()
                .map(|id| (id.to_string(), n(id) * 10.0))
                .collect(),
            detents: DETENT_IDS
                .iter()
                .map(|id| (id.to_string(), (n(id) * 3.0).round() as i32))
                .collect(),
            switches: SWITCH_IDS
                .iter()
                .map(|id| (id.to_string(), flag(n(id))))
                .collect(),
            cables: params.cables.snapshot(),
            lfo_patch: params.lfo_patch.patch.saved(),
            lfo_slots: std::array::from_fn(|k| SavedLfoSlot::from(rec.lfo_slots[k].unwrap())),
            arp: SavedArpState {
                params: SavedArpParams {
                    on: flag(arp(ArpParam::On)),
                    shape: arp(ArpParam::Shape) as usize,
                    rate: arp(ArpParam::Rate) as usize,
                    steps: arp(ArpParam::Steps) as usize,
                    auto_steps: flag(arp(ArpParam::AutoSteps)),
                    octaves: arp(ArpParam::Octaves) as usize,
                    gate: arp(ArpParam::Gate),
                    swing: arp(ArpParam::Swing),
                    rests_ties: flag(arp(ArpParam::RestsTies)),
                    hold: flag(arp(ArpParam::Hold)),
                    pitch_invert: flag(arp(ArpParam::PitchInvert)),
                    pitch_reverse: flag(arp(ArpParam::PitchReverse)),
                    vel_invert: flag(arp(ArpParam::VelInvert)),
                    vel_reverse: flag(arp(ArpParam::VelReverse)),
                },
                records: records_to_map(&params.arp_records.snapshot()),
            },
            output: SavedOutputState {
                poly: flag(n("poly")),
                unison: flag(n("unison")),
                voices: (n("voices") * 8.0).round() as i32 + 2,
                entropy: n("entropy"),
                note_priority: (n("note_priority") * 2.0).round() as i32,
                retrigger: flag(n("retrigger")),
                doubled: flag(n("doubled")),
                placement: n("placement").round() as i32,
                spread: n("spread"),
                inner: n("inner"),
                double: n("double") * 100.0,
                drive: n("drive") * 24.0,
                auto_gain: flag(n("auto_gain")),
                level: n("level") * 42.0 - 30.0,
                quality_hi: rec.normalized.get("quality_hi").map(|&v| flag(v)),
                quality_ultra: rec.normalized.get("quality_ultra").map(|&v| flag(v)),
            },
            ..base.clone()
        }
    }

    fn assert_close(a: &UserPreset, b: &UserPreset) {
        let close = |x: f32, y: f32| (x - y).abs() < 1e-4;
        assert_eq!(a.knobs.len(), b.knobs.len());
        for (k, v) in &a.knobs {
            assert!(close(*v, b.knobs[k]), "knob {k}: {v} vs {}", b.knobs[k]);
        }
        assert_eq!(a.detents, b.detents);
        assert_eq!(a.switches, b.switches);
        assert_eq!(a.cables, b.cables);
        assert_eq!(a.lfo_patch, b.lfo_patch);
        assert_eq!(a.lfo_slots, b.lfo_slots);
        assert_eq!(a.arp, b.arp);
        let (o, p) = (a.output, b.output);
        assert_eq!(
            (
                o.poly,
                o.unison,
                o.voices,
                o.note_priority,
                o.retrigger,
                o.doubled,
                o.placement,
                o.auto_gain
            ),
            (
                p.poly,
                p.unison,
                p.voices,
                p.note_priority,
                p.retrigger,
                p.doubled,
                p.placement,
                p.auto_gain
            )
        );
        for (x, y) in [
            (o.entropy, p.entropy),
            (o.spread, p.spread),
            (o.inner, p.inner),
            (o.double, p.double),
            (o.drive, p.drive),
            (o.level, p.level),
        ] {
            assert!(close(x, y), "output {x} vs {y}");
        }
    }

    #[test]
    fn capture_reads_every_parameter() {
        let params = Ms20Params::default();
        let p = capture_user_preset(&params, "  My  Patch \n");
        assert_eq!(p.version, USER_PRESET_VERSION);
        assert_eq!(p.name, "My  Patch");
        assert_eq!(p.category, "User");
        assert_eq!(p.knobs.len(), DIAL_IDS.len());
        assert_eq!(p.detents.len(), DETENT_IDS.len());
        assert_eq!(p.switches.len(), SWITCH_IDS.len());
        // Plain units: the dials are panel 0..10, the detents 0..3.
        assert_eq!(p.knobs["lp_cut"], 6.8);
        assert_eq!(p.knobs["volume"], 7.0);
        assert_eq!(p.detents["scale1"], 2);
        assert_eq!(p.output.voices, 8);
        assert_eq!(p.arp.records, records_to_map(&default_arp_records()));
        // The dial units match params.rs: every dial's default normalized is plain / 10.
        for id in DIAL_IDS {
            let norm = params.default_normalized_by_id(id);
            assert!((p.knobs[id] / 10.0 - norm).abs() < 1e-6, "{id}");
        }
    }

    #[test]
    fn capture_save_list_load_apply_delete_round_trip() {
        let tmp = TempDir::new("round-trip");
        let params = Ms20Params::default();
        // Persisted (non-automatable) state set directly.
        params.cables.set_cables(vec![SavedCable {
            from: "mg_tri".into(),
            to: "pwm_in".into(),
            color_idx: 2,
        }]);
        params
            .lfo_patch
            .patch
            .assign(1, LfoModTarget::LpCut, -0.3)
            .unwrap();
        params
            .lfo_patch
            .patch
            .assign(3, LfoModTarget::JackFreq, 0.5)
            .unwrap();
        let mut recs = default_arp_records();
        recs.set_pitch_preset("arch").unwrap();
        recs.step_states[3] = arp_contour::StepKind::Rest;
        params.arp_records.set_records(recs.clone());

        let mut preset = capture_user_preset(&params, "Acid / Test: 1");
        // Automatable values a user would have turned (the default params cannot be moved
        // without a host, so the capture is edited).
        preset.category = "Bass".into();
        preset.knobs.insert("lp_cut".into(), 3.3);
        preset.knobs.insert("lp_peak".into(), 8.1);
        preset.detents.insert("wave1".into(), 2);
        preset.switches.insert("ftype".into(), true);
        preset.output.poly = false;
        preset.output.voices = 4;
        preset.output.drive = 6.0;
        preset.output.level = -3.0;
        preset.output.quality_hi = Some(true);
        preset.lfo_slots[1].rate_hz = 0.5;
        preset.lfo_slots[1].wave = LfoWave::Square;
        preset.lfo_slots[1].mode = LfoMode::Retrig;
        preset.lfo_slots[2].timed = true;
        preset.lfo_slots[2].division = LfoDivision::EighthDotted;
        preset.arp.params.on = true;
        preset.arp.params.shape = 7;
        preset.arp.params.steps = 12;
        preset.arp.params.gate = 80.0;

        // Save, list, load.
        let path = save_in_dir(&tmp.0, &preset).unwrap();
        assert_eq!(path, tmp.0.join("Acid - Test- 1.toml"));
        assert_eq!(path.parent(), Some(tmp.0.as_path()));
        let listed = list_in_dir(&tmp.0);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Acid / Test: 1");
        assert_eq!(listed[0].category, "Bass");
        assert_eq!(listed[0].path, path);
        let loaded = load_from_path(&path).unwrap();
        assert_eq!(loaded, preset);
        // No temporaries left behind (the folder's save lock stays, hidden and never listed).
        let mut files: Vec<_> = fs::read_dir(&tmp.0)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        assert_eq!(files, vec![tmp.0.join(SAVE_LOCK_FILE), path.clone()]);

        // Apply onto a fresh patch; the apply's values read back as the same preset.
        let target = Ms20Params::default();
        let rec = apply_user_preset_direct(&loaded, &target);
        assert!((rec.normalized["lp_cut"] - 0.33).abs() < 1e-6);
        assert_eq!(rec.normalized["ftype"], 1.0);
        assert_eq!(rec.normalized["poly"], 0.0);
        assert_eq!(rec.arp["arp_on"], 1.0);
        assert_eq!(rec.arp["arp_gate"], 80.0);
        assert_eq!(target.cables.snapshot(), params.cables.snapshot());
        assert_eq!(
            target.lfo_patch.patch.saved(),
            params.lfo_patch.patch.saved()
        );
        assert_eq!(target.arp_records.snapshot(), recs);
        let back = preset_from_recording(&rec, &target, &loaded);
        assert_close(&back, &loaded);

        // Delete.
        delete_preset(&path).unwrap();
        assert!(list_in_dir(&tmp.0).is_empty());
        assert!(delete_preset(&path).is_err());
    }

    #[test]
    fn every_factory_preset_survives_capture_and_apply() {
        // Factory preset -> what it set -> a user preset -> saved -> loaded -> applied: the
        // same values and persisted state.
        let tmp = TempDir::new("factory");
        for f in FACTORY_PRESETS.iter() {
            let src = Ms20Params::default();
            let rec = apply_preset_direct(&src, f);
            let mut base = capture_user_preset(&src, &f.name);
            base.category = f.category.clone();
            let user = preset_from_recording(&rec, &src, &base);
            let path = save_in_dir(&tmp.0, &user).unwrap();
            let loaded = load_from_path(&path).unwrap();
            assert_close(&loaded, &user);

            let dst = Ms20Params::default();
            let rec2 = apply_user_preset_direct(&loaded, &dst);
            for (id, v) in &rec.normalized {
                assert!((rec2.normalized[id] - v).abs() < 1e-5, "{}: {id}", f.name);
            }
            assert_eq!(rec2.lfo_slots.len(), rec.lfo_slots.len());
            for (a, b) in rec.lfo_slots.iter().zip(&rec2.lfo_slots) {
                assert_eq!(
                    SavedLfoSlot::from(a.unwrap()),
                    SavedLfoSlot::from(b.unwrap())
                );
            }
            assert_eq!(rec2.arp, rec.arp, "{}", f.name);
            assert_eq!(dst.cables.snapshot(), src.cables.snapshot(), "{}", f.name);
            assert_eq!(
                dst.lfo_patch.patch.saved(),
                src.lfo_patch.patch.saved(),
                "{}",
                f.name
            );
            assert_eq!(
                dst.arp_records.snapshot(),
                src.arp_records.snapshot(),
                "{}",
                f.name
            );
        }
        assert_eq!(list_in_dir(&tmp.0).len(), FACTORY_PRESETS.len());
    }

    #[test]
    fn names_are_safe_file_names() {
        assert_eq!(sanitize_preset_name("Korg35 Acid"), "Korg35 Acid");
        assert_eq!(sanitize_preset_name("  lead   #1  "), "lead -1");
        assert_eq!(sanitize_preset_name("S&H Computer"), "S&H Computer");
        assert_eq!(sanitize_preset_name("Bass (dark), v2!"), "Bass (dark), v2!");
        assert_eq!(
            sanitize_preset_name("a/b\\c:d*e?f\"g<h>i|j"),
            "a-b-c-d-e-f-g-h-i-j"
        );
        assert_eq!(sanitize_preset_name(""), "Untitled");
        assert_eq!(sanitize_preset_name("   "), "Untitled");
        assert_eq!(sanitize_preset_name("..."), "Untitled");
        assert_eq!(sanitize_preset_name("\u{0}\u{7}"), "Untitled");
        assert_eq!(sanitize_preset_name("con"), "con_");
        assert_eq!(sanitize_preset_name("COM1"), "COM1_");
        assert_eq!(sanitize_preset_name("Console"), "Console");
        assert_eq!(sanitize_preset_name("Tab\there"), "Tab here");
        assert_eq!(sanitize_preset_name("Ünïcødé Pad"), "Ünïcødé Pad");
        let long = "x".repeat(200);
        assert_eq!(sanitize_preset_name(&long).chars().count(), MAX_NAME_CHARS);
        assert_eq!(clean_display_name(" \t "), "Untitled");
        assert_eq!(clean_display_name("Lead\u{7}  "), "Lead");
    }

    #[test]
    fn path_traversal_is_refused() {
        for evil in [
            "../../etc/passwd",
            "..\\..\\Windows\\System32\\x",
            "/abs/path",
            "C:\\Users\\x",
            "..",
            "a/../../b",
            ".hidden",
            "name.json",
        ] {
            let s = sanitize_preset_name(evil);
            assert!(
                !s.contains('/') && !s.contains('\\') && !s.contains(':'),
                "{evil} -> {s}"
            );
            assert!(!s.contains(".."), "{evil} -> {s}");
            assert!(!s.starts_with('.'), "{evil} -> {s}");
            let p = Path::new("/presets").join(format!("{s}.json"));
            assert_eq!(p.parent(), Some(Path::new("/presets")), "{evil}");
            assert_eq!(p.components().count(), 3, "{evil} -> {}", p.display());
        }
        // Saving with a traversal name lands inside the folder.
        let tmp = TempDir::new("traversal");
        let preset = UserPreset {
            name: "../../escape".into(),
            ..UserPreset::default()
        };
        let path = save_in_dir(&tmp.0, &preset).unwrap();
        assert_eq!(path, tmp.0.join("escape.toml"));
        assert_eq!(load_from_path(&path).unwrap().name, "../../escape");
        // Deleting refuses folders and other files.
        assert!(delete_preset(&tmp.0).is_err());
        let other = tmp.0.join("notes.txt");
        fs::write(&other, "x").unwrap();
        assert!(delete_preset(&other).is_err());
        assert!(other.exists());
    }

    #[test]
    fn corrupt_and_partial_files() {
        let tmp = TempDir::new("corrupt");
        let bad = tmp.0.join("bad.json");
        fs::write(&bad, "{ not json").unwrap();
        let e = load_from_path(&bad).unwrap_err();
        assert!(e.contains("bad.json"), "{e}");
        let wrong = tmp.0.join("wrong.json");
        fs::write(&wrong, "[1, 2, 3]").unwrap();
        assert!(load_from_path(&wrong).is_err());
        let bad_type = tmp.0.join("type.json");
        fs::write(&bad_type, r#"{"knobs": {"lp_cut": "high"}}"#).unwrap();
        assert!(load_from_path(&bad_type).is_err());
        assert!(load_from_path(&tmp.0.join("missing.json")).is_err());
        let huge = tmp.0.join("huge.json");
        fs::write(&huge, vec![b' '; (MAX_FILE_BYTES + 1) as usize]).unwrap();
        assert!(load_from_path(&huge).unwrap_err().contains("too large"));

        // A minimal file: everything else defaults, unknown fields are ignored.
        let min = tmp.0.join("min.json");
        fs::write(
            &min,
            r#"{"name": "Tiny", "knobs": {"lp_cut": 2.5, "bogus": 3.0}, "future_field": {"x": 1},
                "output": {"drive": 9.0, "quality_hi": true}}"#,
        )
        .unwrap();
        let p = load_from_path(&min).unwrap();
        assert_eq!(p.version, USER_PRESET_VERSION);
        assert_eq!(p.name, "Tiny");
        assert_eq!(p.category, "User");
        assert_eq!(p.output.drive, 9.0);
        assert_eq!(p.output.quality_hi, Some(true));
        assert_eq!(p.output.voices, 8);
        assert_eq!(p.lfo_slots, [SavedLfoSlot::default(); LFOS]);
        let params = Ms20Params::default();
        let rec = apply_user_preset_direct(&p, &params);
        assert_eq!(rec.normalized["lp_cut"], 0.25);
        assert_eq!(
            rec.normalized["quality_hi"], 1.0,
            "a named quality is applied"
        );
        assert!(!rec.normalized.contains_key("bogus"));
        assert_eq!(
            rec.normalized["volume"],
            params.default_normalized_by_id("volume")
        );
        assert_eq!(rec.arp["arp_on"], 0.0);
        assert_eq!(params.arp_records.snapshot(), default_arp_records());

        let mut legacy = p;
        legacy.output.quality_hi = None;
        let rec = apply_user_preset_direct(&legacy, &params);
        assert!(!rec.normalized.contains_key("quality_hi"));
        legacy.output.quality_hi = Some(false);
        let rec = apply_user_preset_direct(&legacy, &params);
        assert_eq!(rec.normalized["quality_hi"], 0.0);

        // Listing skips what is not a readable preset.
        fs::write(tmp.0.join("notes.txt"), "x").unwrap();
        fs::write(tmp.0.join(".hidden.json"), "{}").unwrap();
        fs::write(tmp.0.join(".x.123-0.tmp"), "{}").unwrap();
        let names: Vec<String> = list_in_dir(&tmp.0).into_iter().map(|s| s.name).collect();
        assert_eq!(names, vec!["Tiny".to_string()]);
        assert!(list_in_dir(&tmp.0.join("nope")).is_empty());
    }

    #[test]
    fn out_of_range_values_are_brought_into_range() {
        let mut p = UserPreset::default();
        p.knobs.insert("lp_cut".into(), 42.0);
        p.knobs.insert("hp_cut".into(), -1.0);
        p.detents.insert("wave2".into(), 9);
        p.output.voices = 99;
        p.output.level = 100.0;
        p.lfo_slots[0].rate_hz = 1e6;
        p.lfo_slots[0].phase_deg = -5.0;
        p.arp.params.steps = 500;
        p.arp.params.shape = 99;
        p.cables = vec![
            SavedCable {
                from: "pwm_in".into(),
                to: "mg_tri".into(),
                color_idx: 13,
            },
            SavedCable {
                from: "nowhere".into(),
                to: "lp_cv".into(),
                color_idx: 0,
            },
            SavedCable {
                from: "pink".into(),
                to: "lp_cv".into(),
                color_idx: 1,
            },
            SavedCable {
                from: "white".into(),
                to: "lp_cv".into(),
                color_idx: 2,
            },
        ];
        p.arp
            .records
            .insert("pitch_point.1.x".into(), Value::from(0.0));
        p.arp
            .records
            .insert("pitch_point.1.y".into(), Value::from(7.0));
        p.arp
            .records
            .insert("pitch_point.2.x".into(), Value::from(1.0));
        p.arp
            .records
            .insert("pitch_point.2.y".into(), Value::from(0.5));
        p.arp
            .records
            .insert("pitch_preset".into(), Value::from("rise"));
        p.arp.records.insert("junk".into(), Value::from(vec![1, 2]));
        let params = Ms20Params::default();
        let rec = apply_user_preset_direct(&p, &params);
        assert_eq!(rec.normalized["lp_cut"], 1.0);
        assert_eq!(rec.normalized["hp_cut"], 0.0);
        assert_eq!(rec.normalized["wave2"], 1.0);
        assert_eq!(rec.normalized["voices"], 1.0);
        assert_eq!(rec.normalized["level"], 1.0);
        let s = rec.lfo_slots[0].unwrap();
        assert_eq!(s.rate_hz, crate::lfo::RATE_HZ.1);
        assert_eq!(s.phase_deg, 0.0);
        assert_eq!(rec.arp["arp_steps"], 32.0);
        assert_eq!(rec.arp["arp_shape"], 7.0);
        assert_eq!(
            params.cables.snapshot(),
            vec![
                SavedCable {
                    from: "mg_tri".into(),
                    to: "pwm_in".into(),
                    color_idx: 1
                },
                SavedCable {
                    from: "white".into(),
                    to: "lp_cv".into(),
                    color_idx: 2
                },
            ]
        );
        let r = params.arp_records.snapshot();
        assert_eq!(r.pitch_points.len(), 2);
        assert_eq!(r.pitch_points[0].y, 1.0);
    }

    #[test]
    fn folder_follows_the_platform_convention() {
        // Only checks the shape (the environment is the test runner's own).
        if std::env::var_os("IF20_USER_PRESETS_DIR").is_some() {
            return;
        }
        if let Some(d) = user_presets_dir() {
            let s = d.to_string_lossy().replace('\\', "/");
            if cfg!(windows) {
                assert!(s.ends_with("Idle Foundry/IF-20/Presets"), "{s}");
            } else if cfg!(target_os = "macos") {
                assert!(
                    s.ends_with("Library/Application Support/Idle Foundry/IF-20/Presets"),
                    "{s}"
                );
            } else {
                assert!(s.ends_with("idle-foundry/if-20/presets"), "{s}");
            }
        }
    }

    #[test]
    fn toml_is_versioned_and_readable() {
        let params = Ms20Params::default();
        let mut p = capture_user_preset(&params, "Readable");
        p.tags = vec!["warm".into(), "rev1".into()];
        p.description = "A test sound.".into();
        let text = toml::to_string_pretty(&p).unwrap();
        let v: toml::Value = toml::from_str(&text).unwrap();
        assert_eq!(v["version"].as_integer(), Some(1));
        assert_eq!(v["category"].as_str(), Some("User"));
        assert_eq!(v["knobs"]["lp_cut"].as_float().unwrap() as f32, 6.8);
        assert_eq!(v["lfo_slots"].as_array().unwrap().len(), LFOS);
        assert_eq!(v["lfo_slots"][0]["wave"].as_str(), Some("Triangle"));
        assert_eq!(v["output"]["quality_hi"].as_bool(), Some(false));
        assert_eq!(v["arp"]["records"]["pitch_preset"].as_str(), Some("rise"));
        assert_eq!(v["tags"][1].as_str(), Some("rev1"));
        let back: UserPreset = toml::from_str(&text).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn a_legacy_json_preset_loads_and_is_replaced_when_saved() {
        let tmp = TempDir::new("legacy");
        let params = Ms20Params::default();
        let p = capture_user_preset(&params, "Old One");
        let old = tmp.0.join("Old One.json");
        fs::write(&old, serde_json::to_string_pretty(&p).unwrap()).unwrap();
        let listed = list_in_dir(&tmp.0);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, old);
        let loaded = load_from_path(&old).unwrap();
        assert_eq!(loaded, p);
        let new = save_in_dir(&tmp.0, &loaded).unwrap();
        assert_eq!(new, tmp.0.join("Old One.toml"));
        assert!(!old.exists(), "the JSON file is replaced");
        assert_eq!(list_in_dir(&tmp.0).len(), 1);
        assert_eq!(load_from_path(&new).unwrap(), p);
        // A corrupt TOML file is reported, not listed.
        fs::write(tmp.0.join("broken.toml"), "name = [").unwrap();
        assert!(load_from_path(&tmp.0.join("broken.toml")).is_err());
        assert_eq!(list_in_dir(&tmp.0).len(), 1);
    }

    #[test]
    fn names_that_sanitize_alike_never_replace_or_delete_each_other() {
        let tmp = TempDir::new("alike");
        let params = Ms20Params::default();
        let mut legacy = capture_user_preset(&params, "Distinct:Name");
        legacy.knobs.insert("lp_cut".into(), 1.0);
        assert_eq!(sanitize_preset_name("Distinct:Name"), "Distinct-Name");
        assert_eq!(sanitize_preset_name("Distinct/Name"), "Distinct-Name");
        let old = tmp.0.join("Distinct-Name.json");
        fs::write(&old, serde_json::to_string_pretty(&legacy).unwrap()).unwrap();

        let mut other = capture_user_preset(&params, "Distinct/Name");
        other.knobs.insert("lp_cut".into(), 9.0);
        let new = save_in_dir(&tmp.0, &other).unwrap();
        assert!(old.exists(), "another preset's JSON file was deleted");
        assert_eq!(new, tmp.0.join("Distinct-Name-2.toml"));
        let cut = |path: &Path| load_from_path(path).unwrap().knobs["lp_cut"];
        assert_eq!(cut(&old), 1.0);
        assert_eq!(cut(&new), 9.0);
        let listed = list_in_dir(&tmp.0);
        let names: Vec<&str> = listed.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Distinct/Name", "Distinct:Name"]);

        // Saving each again overwrites its own file only.
        other.knobs.insert("lp_cut".into(), 8.0);
        assert_eq!(save_in_dir(&tmp.0, &other).unwrap(), new);
        assert_eq!(cut(&new), 8.0);
        let migrated = save_in_dir(&tmp.0, &load_from_path(&old).unwrap()).unwrap();
        assert_eq!(migrated, tmp.0.join("Distinct-Name.toml"));
        assert!(!old.exists(), "its own JSON file is replaced");
        assert_eq!(cut(&migrated), 1.0);
        assert_eq!(cut(&new), 8.0);
        assert_eq!(list_in_dir(&tmp.0).len(), 2);

        // A file that cannot be read is never replaced: the save takes the next free name.
        fs::write(tmp.0.join("Broken.toml"), "name = [").unwrap();
        let b = save_in_dir(&tmp.0, &capture_user_preset(&params, "Broken")).unwrap();
        assert_eq!(b, tmp.0.join("Broken-2.toml"));
        assert_eq!(
            fs::read_to_string(tmp.0.join("Broken.toml")).unwrap(),
            "name = ["
        );
    }

    #[test]
    fn a_resave_finds_its_own_file_after_an_earlier_one_is_freed() {
        let tmp = TempDir::new("freed");
        let params = Ms20Params::default();
        let mut colon = capture_user_preset(&params, "Distinct:Name");
        colon.knobs.insert("lp_cut".into(), 1.0);
        let mut slash = capture_user_preset(&params, "Distinct/Name");
        slash.knobs.insert("lp_cut".into(), 9.0);
        let first = save_in_dir(&tmp.0, &colon).unwrap();
        let second = save_in_dir(&tmp.0, &slash).unwrap();
        assert_eq!(first, tmp.0.join("Distinct-Name.toml"));
        assert_eq!(second, tmp.0.join("Distinct-Name-2.toml"));
        delete_preset(&first).unwrap();

        slash.knobs.insert("lp_cut".into(), 7.0);
        assert_eq!(save_in_dir(&tmp.0, &slash).unwrap(), second);
        let listed = list_in_dir(&tmp.0);
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0].name, "Distinct/Name");
        assert_eq!(
            load_from_path(&listed[0].path).unwrap().knobs["lp_cut"],
            7.0
        );
    }

    #[test]
    fn colliding_saves_at_the_same_moment_keep_both_presets() {
        let params = Ms20Params::default();
        let mut colon = capture_user_preset(&params, "Distinct:Name");
        colon.knobs.insert("lp_cut".into(), 1.0);
        let mut slash = capture_user_preset(&params, "Distinct/Name");
        slash.knobs.insert("lp_cut".into(), 9.0);
        for trial in 0..20 {
            let tmp = TempDir::new(&format!("race-{trial}"));
            let barrier = std::sync::Barrier::new(2);
            let (a, b) = std::thread::scope(|s| {
                let a = s.spawn(|| {
                    barrier.wait();
                    save_in_dir(&tmp.0, &colon).unwrap()
                });
                let b = s.spawn(|| {
                    barrier.wait();
                    save_in_dir(&tmp.0, &slash).unwrap()
                });
                (a.join().unwrap(), b.join().unwrap())
            });
            assert_ne!(a, b, "trial {trial}");
            assert_eq!(
                load_from_path(&a).unwrap().knobs["lp_cut"],
                1.0,
                "trial {trial}"
            );
            assert_eq!(
                load_from_path(&b).unwrap().knobs["lp_cut"],
                9.0,
                "trial {trial}"
            );
            assert_eq!(list_in_dir(&tmp.0).len(), 2, "trial {trial}");
        }
    }

    /// The child half of `the_same_name_saved_by_two_processes_at_once_is_one_file`: saves one
    /// preset into `IF20_SAVE_CHILD_DIR` when that is set (and does nothing in a normal run).
    #[test]
    fn save_child_process() {
        let Some(dir) = std::env::var_os("IF20_SAVE_CHILD_DIR") else {
            return;
        };
        let start = std::env::var("IF20_SAVE_CHILD_AT")
            .ok()
            .and_then(|v| v.parse::<u128>().ok())
            .unwrap_or(0);
        // Both children wait for the same moment, so their saves overlap.
        while std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(u128::MAX)
            < start
        {
            std::hint::spin_loop();
        }
        let mut p = capture_user_preset(&Ms20Params::default(), "Distinct:Name");
        p.knobs.insert("lp_cut".into(), 5.0);
        save_in_dir(Path::new(&dir), &p).unwrap();
    }

    #[test]
    fn the_same_name_saved_by_two_processes_at_once_is_one_file() {
        let exe = std::env::current_exe().unwrap();
        for trial in 0..24 {
            let tmp = TempDir::new(&format!("procs-{trial}"));
            let at = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
                + 400;
            let children: Vec<_> = (0..2)
                .map(|_| {
                    std::process::Command::new(&exe)
                        .args([
                            "--exact",
                            "user_presets::tests::save_child_process",
                            "--test-threads=1",
                        ])
                        .env("IF20_SAVE_CHILD_DIR", &tmp.0)
                        .env("IF20_SAVE_CHILD_AT", at.to_string())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .unwrap()
                })
                .collect();
            for mut c in children {
                assert!(c.wait().unwrap().success(), "trial {trial}");
            }
            let listed = list_in_dir(&tmp.0);
            assert_eq!(listed.len(), 1, "trial {trial}: {listed:?}");
            assert_eq!(listed[0].path, tmp.0.join("Distinct-Name.toml"));
            let files: Vec<_> = fs::read_dir(&tmp.0)
                .unwrap()
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.starts_with('.'))
                .collect();
            assert_eq!(
                files,
                vec!["Distinct-Name.toml".to_string()],
                "trial {trial}"
            );
        }
    }

    #[test]
    fn a_stem_claimed_by_another_process_is_skipped() {
        // Another process's claim: an empty file of the plain stem, made before this save.
        let tmp = TempDir::new("claimed");
        fs::write(tmp.0.join("Taken.toml"), "").unwrap();
        let params = Ms20Params::default();
        let path = save_in_dir(&tmp.0, &capture_user_preset(&params, "Taken")).unwrap();
        assert_eq!(path, tmp.0.join("Taken-2.toml"));
        assert_eq!(fs::read_to_string(tmp.0.join("Taken.toml")).unwrap(), "");
    }

    #[test]
    fn standalone_folder_sits_beside_the_presets() {
        // Only checks the shape (the environment is the test runner's own).
        if std::env::var_os("IF20_STANDALONE_STATE_DIR").is_some()
            || std::env::var_os("IF20_USER_PRESETS_DIR").is_some()
        {
            return;
        }
        if let (Some(state), Some(presets)) = (standalone_state_dir(), user_presets_dir()) {
            assert_eq!(state.parent(), presets.parent());
            let name = state.file_name().map(|n| n.to_string_lossy().into_owned());
            if cfg!(any(windows, target_os = "macos")) {
                assert_eq!(name.as_deref(), Some("Standalone"));
            } else {
                assert_eq!(name.as_deref(), Some("standalone"));
            }
        }
    }

    #[test]
    fn json_is_versioned_and_readable() {
        let params = Ms20Params::default();
        let p = capture_user_preset(&params, "Readable");
        let text = serde_json::to_string_pretty(&p).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["version"], 1);
        assert_eq!(v["category"], "User");
        assert_eq!(v["knobs"]["lp_cut"].as_f64().unwrap() as f32, 6.8);
        assert_eq!(v["lfo_slots"].as_array().unwrap().len(), LFOS);
        assert_eq!(v["lfo_slots"][0]["wave"], "Triangle");
        assert_eq!(
            v["output"]["quality_hi"], false,
            "the captured quality (LO by default) is written"
        );
        assert_eq!(v["arp"]["records"]["pitch_preset"], "rise");
        let back: UserPreset = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p);
    }
}

#[cfg(test)]
mod macro_tests {
    use super::*;
    use crate::lfo::LfoModTarget;

    #[test]
    fn a_preset_keeps_its_macros_and_one_without_them_puts_them_at_rest() {
        let p = Ms20Params::default();
        p.macro_patch
            .patch
            .assign(0, LfoModTarget::LpCut, 0.5)
            .unwrap();
        p.macro_patch
            .patch
            .assign(5, LfoModTarget::Drive, -0.25)
            .unwrap();
        let mut preset = capture_user_preset(&p, "Macros");
        preset.macros.values = vec![40.0, 0.0, 0.0, 0.0, 0.0, 100.0];
        let text = toml::to_string_pretty(&preset).unwrap();
        assert!(text.contains("[macros]"), "{text}");
        assert!(text.contains("[[macros.assign]]"), "{text}");
        assert!(text.contains("macro = 6"), "{text}");
        let back: UserPreset = toml::from_str(&text).unwrap();
        assert_eq!(back, preset);

        // Applied: the values through the sink, the assignments onto the session.
        let q = Ms20Params::default();
        let sink = apply_user_preset_direct(&back, &q);
        assert!((sink.normalized["macro1"] - 0.4).abs() < 1e-6);
        assert_eq!(sink.normalized["macro6"], 1.0);
        assert_eq!(sink.normalized["macro2"], 0.0);
        assert_eq!(q.macro_patch.patch.depth(0, LfoModTarget::LpCut), Some(0.5));
        assert_eq!(
            q.macro_patch.patch.depth(5, LfoModTarget::Drive),
            Some(-0.25)
        );

        // A Wave 4 preset (no `[macros]`) leaves nothing assigned and every macro at 0 %.
        let wave4 = "version = 1\nname = \"Old\"\n[knobs]\nlp_cut = 4.0\n";
        let old: UserPreset = toml::from_str(wave4).unwrap();
        assert!(old.macros.is_rest());
        let sink = apply_user_preset_direct(&old, &q);
        for id in MACRO_IDS {
            assert_eq!(sink.normalized[id], 0.0, "{id}");
        }
        assert!(q.macro_patch.patch.saved().is_empty());
        // And it is written without `[macros]`.
        let again = toml::to_string_pretty(&old).unwrap();
        assert!(!again.contains("macros"), "{again}");
    }
}
