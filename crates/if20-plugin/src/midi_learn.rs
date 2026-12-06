//! MIDI Learn and musical expression for IF-20 (modelled on CA-72's `learn.rs`).
//!
//! - **What may be learned** ([`LEARNABLE`]): the MS-20 panel's 27 knobs and 5 ESP knobs, the
//!   four waveform / scale detents, the SYNC, FM and filter-type switches, and the Output /
//!   Voices / Stereo strip (POLY, UNISON, VOICES, ENTROPY, PRIORITY, RETRIGGER, STEREO MODE,
//!   PLACEMENT, SPREAD, INNER, DOUBLE, DRIVE, AUTO GAIN, LEVEL).
//! - **What is never learned** ([`is_reserved_cc`]): bank select (CC 0, 32), the modulation
//!   wheel (CC 1), data entry and RPN/NRPN (CC 6, 38, 96–101), sustain (CC 64) and the channel
//!   mode messages (CC 120–127). The ones the plug-in follows keep doing what they did.
//! - **One controller per parameter, one parameter per controller**: assigning a parameter
//!   replaces its controller; assigning a controller another parameter had moves it
//!   ([`MidiLearnMap::assign`] returns the parameter that lost it).
//! - **Learning**: the editor arms a parameter ([`MidiLearnMap::arm`]); the audio thread takes
//!   the next learnable CC as the one ([`MidiLearnMap::incoming_cc`]), changing nothing with
//!   it; the editor commits it at its next frame ([`MidiLearnMap::poll_learned`]). Nothing of
//!   learning (the arming) is saved; the bindings are, with the host project
//!   ([`PersistedMidiMap`]).
//! - **Playing**: a learned CC sets its parameter through the host with
//!   `ProcessContext::set_parameter_normalized(ptr, normalized, timing)` (plugin-kit's nih-plug
//!   patch: realtime-safe, sets the value immediately and tells the host). [`apply_learned`]
//!   wraps that. Knobs jump to value/127 of their travel, detents to the step whose equal share
//!   of 0–127 the value falls in, switches off at 0–63 and on at 64–127.
//!
//! The audio thread only ever loads and compare-and-swaps atomics here: no locks, no
//! allocation. Every change of the table is made off it, under a mutex it never takes.

use crate::params::Ms20Params;
use nih_plug::params::internals::ParamPtr;
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// How a learned CC value maps onto a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// A knob: value / 127 of its travel.
    Continuous,
    /// A detent / integer selector with plain range `min..=max`: each position an equal share
    /// of 0–127.
    Stepped(i32, i32),
    /// A switch: off at 0–63, on at 64–127.
    Switch,
}

/// A parameter MIDI Learn may bind a controller to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearnableParam {
    /// The parameter's `#[id = "..."]` in [`Ms20Params`] (also the saved name).
    pub id: &'static str,
    /// Display name for the editor.
    pub label: &'static str,
    pub kind: ParamKind,
}

const fn knob(id: &'static str, label: &'static str) -> LearnableParam {
    LearnableParam {
        id,
        label,
        kind: ParamKind::Continuous,
    }
}

const fn stepped(id: &'static str, label: &'static str, min: i32, max: i32) -> LearnableParam {
    LearnableParam {
        id,
        label,
        kind: ParamKind::Stepped(min, max),
    }
}

const fn switch(id: &'static str, label: &'static str) -> LearnableParam {
    LearnableParam {
        id,
        label,
        kind: ParamKind::Switch,
    }
}

/// Number of learnable parameters.
pub const LEARNABLE_COUNT: usize = 53;

/// Every learnable parameter, in editor order. Indices into this table are the `param_idx`
/// used throughout this module.
pub const LEARNABLE: &[LearnableParam] = &LEARNABLE_TABLE;

const LEARNABLE_TABLE: [LearnableParam; LEARNABLE_COUNT] = [
    // VCO 1 & 2 (knobs)
    knob("pw", "VCO1 PW"),
    knob("porta", "Portamento"),
    knob("pitch", "VCO2 Pitch"),
    knob("tune", "Master Tune"),
    // Mixer & Freq Mod
    knob("lvl1", "VCO1 Level"),
    knob("lvl2", "VCO2 Level"),
    knob("fm_mg", "Freq Mod MG"),
    knob("fm_eg1", "Freq Mod EG1"),
    // HPF
    knob("hp_cut", "HPF Cutoff"),
    knob("hp_peak", "HPF Peak"),
    knob("hp_mg", "HPF MG Mod"),
    knob("hp_eg2", "HPF EG2 Mod"),
    // LPF
    knob("lp_cut", "LPF Cutoff"),
    knob("lp_peak", "LPF Peak"),
    knob("lp_mg", "LPF MG Mod"),
    knob("lp_eg2", "LPF EG2 Mod"),
    // MG
    knob("mg_wave", "MG Waveform"),
    knob("mg_freq", "MG Frequency"),
    // EG 1
    knob("eg1_delay", "EG1 Delay"),
    knob("eg1_attack", "EG1 Attack"),
    knob("eg1_release", "EG1 Release"),
    // EG 2
    knob("eg2_hold", "EG2 Hold"),
    knob("eg2_attack", "EG2 Attack"),
    knob("eg2_decay", "EG2 Decay"),
    knob("eg2_sustain", "EG2 Sustain"),
    knob("eg2_release", "EG2 Release"),
    // Master
    knob("volume", "Volume"),
    // ESP
    knob("esp_level", "ESP Signal Level"),
    knob("esp_low", "ESP Low Cut"),
    knob("esp_high", "ESP High Cut"),
    knob("esp_cv", "ESP CV Adjust"),
    knob("esp_thr", "ESP Threshold"),
    // Detents
    stepped("wave1", "VCO1 Waveform", 0, 3),
    stepped("scale1", "VCO1 Scale", 0, 3),
    stepped("wave2", "VCO2 Waveform", 0, 3),
    stepped("scale2", "VCO2 Scale", 0, 3),
    // Slide switches
    switch("sync", "VCO Sync"),
    switch("fm", "VCO FM"),
    switch("ftype", "Filter Type"),
    // Output / Voices / Stereo
    switch("poly", "Poly"),
    switch("unison", "Unison"),
    stepped("voices", "Voices", 2, 10),
    knob("entropy", "Entropy"),
    stepped("note_priority", "Priority", 0, 2),
    switch("retrigger", "Retrigger"),
    switch("doubled", "Stereo Mode"),
    stepped("placement", "Placement", 0, 1),
    knob("spread", "Spread"),
    knob("inner", "Inner"),
    knob("double", "Double"),
    knob("drive", "Drive"),
    switch("auto_gain", "Auto Gain"),
    knob("level", "Level"),
];

/// The index of learnable `id`, if it is one.
pub fn learnable_index(id: &str) -> Option<usize> {
    LEARNABLE.iter().position(|p| p.id == id)
}

/// Whether `cc` is never learned (and never looked up as a binding).
#[inline]
pub const fn is_reserved_cc(cc: u8) -> bool {
    matches!(cc, 0 | 1 | 6 | 32 | 38 | 64 | 96..=101 | 120..=127) || cc > 127
}

/// Short text for the editor explaining what cannot be learned.
pub const RESERVED_TEXT: &str = "NOT LEARNED: CC 0/32 (BANK), 1 (MOD WHEEL), 6/38 (DATA ENTRY), \
     64 (SUSTAIN), 96-101 (RPN/NRPN), 120-127 (CHANNEL MODE)";

/// Maps a CC value (`0..=1`, i.e. value/127 as nih-plug delivers it) to the parameter's
/// normalized value for `kind`.
#[inline]
pub fn map_cc_value(kind: ParamKind, value_0_1: f32) -> f32 {
    let v = if value_0_1.is_finite() {
        value_0_1.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match kind {
        ParamKind::Continuous => v,
        ParamKind::Switch => {
            if v >= 0.5 {
                1.0
            } else {
                0.0
            }
        }
        ParamKind::Stepped(min, max) => {
            let span = (max - min).max(0) as u32;
            if span == 0 {
                return 0.0;
            }
            let positions = span + 1;
            let value7 = (v * 127.0).round() as u32; // 0..=127
            let pos = (value7 * positions / 128).min(span);
            pos as f32 / span as f32
        }
    }
}

const CHANNELS: usize = 16;
const CCS: usize = 128;

#[inline]
fn key(channel: u8, cc: u8) -> usize {
    usize::from(channel & 0x0F) * CCS + usize::from(cc & 0x7F)
}

#[inline]
fn unkey(k: usize) -> (u8, u8) {
    ((k / CCS) as u8, (k % CCS) as u8)
}

/// Captured-learn word: bit 63 valid, bits 16..32 param index, bits 8..16 channel, 0..8 cc.
const CAPTURED_VALID: u64 = 1 << 63;

#[inline]
fn pack_captured(param: usize, channel: u8, cc: u8) -> u64 {
    CAPTURED_VALID | ((param as u64 & 0xFFFF) << 16) | (u64::from(channel) << 8) | u64::from(cc)
}

#[inline]
fn unpack_captured(w: u64) -> Option<(usize, u8, u8)> {
    if w & CAPTURED_VALID == 0 {
        return None;
    }
    Some((
        ((w >> 16) & 0xFFFF) as usize,
        ((w >> 8) & 0xFF) as u8,
        (w & 0xFF) as u8,
    ))
}

/// The lock-free (for the audio thread) controller table.
pub struct MidiLearnMap {
    /// `(channel, cc)` -> `param_idx + 1`, `0` unbound.
    table: [AtomicU16; CHANNELS * CCS],
    /// `param_idx` -> `key(channel, cc) + 1`, `0` unbound.
    bindings: [AtomicU16; LEARNABLE_COUNT],
    /// `param_idx + 1` while learning, `0` otherwise.
    armed: AtomicU32,
    /// What the audio thread caught while armed, for [`MidiLearnMap::poll_learned`].
    captured: AtomicU64,
    /// Bumped on every change of the bindings.
    version: AtomicU32,
    /// Serializes table edits (never taken by the audio thread).
    edit: Mutex<()>,
}

impl Default for MidiLearnMap {
    fn default() -> Self {
        Self {
            table: std::array::from_fn(|_| AtomicU16::new(0)),
            bindings: std::array::from_fn(|_| AtomicU16::new(0)),
            armed: AtomicU32::new(0),
            captured: AtomicU64::new(0),
            version: AtomicU32::new(0),
            edit: Mutex::new(()),
        }
    }
}

impl std::fmt::Debug for MidiLearnMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiLearnMap")
            .field("armed", &self.armed_param())
            .field("bindings", &self.saved().bindings)
            .finish()
    }
}

impl MidiLearnMap {
    pub fn new() -> Self {
        Self::default()
    }

    // ----- Learning (editor) -----

    /// Arms `param_idx` for learning (moves an earlier arming there). Out-of-range is ignored.
    pub fn arm(&self, param_idx: usize) {
        if param_idx >= LEARNABLE_COUNT {
            return;
        }
        self.captured.store(0, Ordering::Release);
        self.armed.store(param_idx as u32 + 1, Ordering::Release);
    }

    /// Arms the learnable with `id`. Returns whether it is one.
    pub fn arm_by_id(&self, id: &str) -> bool {
        match learnable_index(id) {
            Some(i) => {
                self.arm(i);
                true
            }
            None => false,
        }
    }

    /// Disarms learning and drops anything caught but not yet committed.
    pub fn cancel_arm(&self) {
        self.armed.store(0, Ordering::Release);
        self.captured.store(0, Ordering::Release);
    }

    /// The parameter armed for learning.
    pub fn armed_param(&self) -> Option<usize> {
        match self.armed.load(Ordering::Acquire) {
            0 => None,
            n => Some(n as usize - 1),
        }
    }

    // ----- Audio thread -----

    /// Audio thread: a CC arrived (`value_0_1` as nih-plug's `NoteEvent::MidiCC::value`).
    ///
    /// While armed, a learnable CC is captured for [`MidiLearnMap::poll_learned`] and `None`
    /// is returned (no jump while learning). Otherwise returns the bound parameter and its new
    /// normalized value. Atomics only: no locks, no allocation.
    #[inline]
    pub fn incoming_cc(&self, channel: u8, cc: u8, value_0_1: f32) -> Option<(usize, f32)> {
        if is_reserved_cc(cc) {
            return None;
        }
        let channel = channel & 0x0F;
        let armed = self.armed.load(Ordering::Acquire);
        if armed != 0
            && self
                .armed
                .compare_exchange(armed, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            self.captured.store(
                pack_captured(armed as usize - 1, channel, cc),
                Ordering::Release,
            );
            return None;
        }
        let p = self.table[key(channel, cc)].load(Ordering::Acquire);
        if p == 0 {
            return None;
        }
        let idx = usize::from(p) - 1;
        let kind = LEARNABLE.get(idx)?.kind;
        Some((idx, map_cc_value(kind, value_0_1)))
    }

    // ----- Editor / non-RT -----

    /// Editor, each frame: commits a CC captured while armed (1-to-1) and returns
    /// `(param_idx, channel, cc)`.
    pub fn poll_learned(&self) -> Option<(usize, u8, u8)> {
        let w = self.captured.swap(0, Ordering::AcqRel);
        let (p, ch, cc) = unpack_captured(w)?;
        if p >= LEARNABLE_COUNT {
            return None;
        }
        self.assign(p, ch, cc);
        Some((p, ch, cc))
    }

    /// Binds `(channel, cc)` to `param_idx`, replacing the parameter's earlier controller.
    /// Returns the other parameter that had this controller (now unbound), if any. Reserved
    /// CCs and out-of-range parameters are refused (nothing changes, `None`).
    pub fn assign(&self, param_idx: usize, channel: u8, cc: u8) -> Option<usize> {
        if param_idx >= LEARNABLE_COUNT || is_reserved_cc(cc) || channel > 15 {
            return None;
        }
        let _g = self.edit.lock().unwrap_or_else(PoisonError::into_inner);
        let k = key(channel, cc);
        // Free this parameter's earlier controller.
        let old = self.bindings[param_idx].load(Ordering::Acquire);
        if old != 0 && usize::from(old) - 1 != k {
            self.table[usize::from(old) - 1].store(0, Ordering::Release);
        }
        // Take the controller from whoever had it.
        let prev = self.table[k].load(Ordering::Acquire);
        let displaced = if prev != 0 && usize::from(prev) - 1 != param_idx {
            let other = usize::from(prev) - 1;
            self.bindings[other].store(0, Ordering::Release);
            Some(other)
        } else {
            None
        };
        self.table[k].store(param_idx as u16 + 1, Ordering::Release);
        self.bindings[param_idx].store(k as u16 + 1, Ordering::Release);
        self.version.fetch_add(1, Ordering::AcqRel);
        displaced
    }

    /// Removes `param_idx`'s controller (the parameter keeps its value).
    pub fn clear_param(&self, param_idx: usize) {
        if param_idx >= LEARNABLE_COUNT {
            return;
        }
        let _g = self.edit.lock().unwrap_or_else(PoisonError::into_inner);
        let old = self.bindings[param_idx].swap(0, Ordering::AcqRel);
        if old != 0 {
            self.table[usize::from(old) - 1].store(0, Ordering::Release);
            self.version.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Removes every binding.
    pub fn clear_all(&self) {
        let _g = self.edit.lock().unwrap_or_else(PoisonError::into_inner);
        self.clear_all_locked();
        self.version.fetch_add(1, Ordering::AcqRel);
    }

    fn clear_all_locked(&self) {
        for b in &self.bindings {
            b.store(0, Ordering::Release);
        }
        for t in &self.table {
            t.store(0, Ordering::Release);
        }
    }

    /// `(channel, cc)` bound to `param_idx`.
    pub fn binding_for(&self, param_idx: usize) -> Option<(u8, u8)> {
        let b = self.bindings.get(param_idx)?.load(Ordering::Acquire);
        (b != 0).then(|| unkey(usize::from(b) - 1))
    }

    /// `(channel, cc)` bound to the learnable with `id`.
    pub fn binding_for_id(&self, id: &str) -> Option<(u8, u8)> {
        self.binding_for(learnable_index(id)?)
    }

    /// The parameter bound to `(channel, cc)`.
    pub fn param_for(&self, channel: u8, cc: u8) -> Option<usize> {
        if cc > 127 {
            return None;
        }
        match self.table[key(channel, cc)].load(Ordering::Acquire) {
            0 => None,
            p => Some(usize::from(p) - 1),
        }
    }

    /// Changes with every edit of the bindings (for editor refresh).
    pub fn version(&self) -> u32 {
        self.version.load(Ordering::Acquire)
    }

    /// The bindings as saved (in [`LEARNABLE`] order).
    pub fn saved(&self) -> SavedMidiMap {
        let bindings = (0..LEARNABLE_COUNT)
            .filter_map(|i| {
                self.binding_for(i).map(|(channel, cc)| SavedMidiBinding {
                    id: LEARNABLE[i].id.to_string(),
                    channel,
                    cc,
                })
            })
            .collect();
        SavedMidiMap { bindings }
    }

    /// Replaces every binding with `saved`'s. Unknown ids, reserved CCs and out-of-range
    /// channels are skipped; a later entry wins a controller or parameter given twice.
    pub fn load(&self, saved: &SavedMidiMap) {
        {
            let _g = self.edit.lock().unwrap_or_else(PoisonError::into_inner);
            self.clear_all_locked();
        }
        for b in &saved.bindings {
            if let Some(i) = learnable_index(&b.id) {
                self.assign(i, b.channel, b.cc);
            }
        }
        self.version.fetch_add(1, Ordering::AcqRel);
    }
}

/// One saved binding (human-readable in the host's project state).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMidiBinding {
    /// The parameter's id (see [`LEARNABLE`]).
    pub id: String,
    /// MIDI channel 0–15.
    pub channel: u8,
    /// Controller number 0–127.
    pub cc: u8,
}

/// Every binding as saved with the host project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMidiMap {
    #[serde(default)]
    pub bindings: Vec<SavedMidiBinding>,
}

/// `#[persist = "midi_map"]` field for [`Ms20Params`] (like `PersistedLfoPatch`).
#[derive(Debug, Default)]
pub struct PersistedMidiMap {
    pub map: Arc<MidiLearnMap>,
}

impl<'a> PersistentField<'a, SavedMidiMap> for PersistedMidiMap {
    fn set(&self, new_value: SavedMidiMap) {
        self.map.load(&new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&SavedMidiMap) -> R,
    {
        let saved = self.map.saved();
        f(&saved)
    }
}

// ----- Applying learned values to host parameters -----

macro_rules! for_learnable_fields {
    ($params:expr, $id:expr, |$p:ident| $body:expr, $default:expr) => {{
        let ps = $params;
        match $id {
            "pw" => {
                let $p = &ps.pw;
                $body
            }
            "porta" => {
                let $p = &ps.porta;
                $body
            }
            "pitch" => {
                let $p = &ps.pitch;
                $body
            }
            "tune" => {
                let $p = &ps.tune;
                $body
            }
            "lvl1" => {
                let $p = &ps.lvl1;
                $body
            }
            "lvl2" => {
                let $p = &ps.lvl2;
                $body
            }
            "fm_mg" => {
                let $p = &ps.fm_mg;
                $body
            }
            "fm_eg1" => {
                let $p = &ps.fm_eg1;
                $body
            }
            "hp_cut" => {
                let $p = &ps.hp_cut;
                $body
            }
            "hp_peak" => {
                let $p = &ps.hp_peak;
                $body
            }
            "hp_mg" => {
                let $p = &ps.hp_mg;
                $body
            }
            "hp_eg2" => {
                let $p = &ps.hp_eg2;
                $body
            }
            "lp_cut" => {
                let $p = &ps.lp_cut;
                $body
            }
            "lp_peak" => {
                let $p = &ps.lp_peak;
                $body
            }
            "lp_mg" => {
                let $p = &ps.lp_mg;
                $body
            }
            "lp_eg2" => {
                let $p = &ps.lp_eg2;
                $body
            }
            "mg_wave" => {
                let $p = &ps.mg_wave;
                $body
            }
            "mg_freq" => {
                let $p = &ps.mg_freq;
                $body
            }
            "eg1_delay" => {
                let $p = &ps.eg1_delay;
                $body
            }
            "eg1_attack" => {
                let $p = &ps.eg1_attack;
                $body
            }
            "eg1_release" => {
                let $p = &ps.eg1_release;
                $body
            }
            "eg2_hold" => {
                let $p = &ps.eg2_hold;
                $body
            }
            "eg2_attack" => {
                let $p = &ps.eg2_attack;
                $body
            }
            "eg2_decay" => {
                let $p = &ps.eg2_decay;
                $body
            }
            "eg2_sustain" => {
                let $p = &ps.eg2_sustain;
                $body
            }
            "eg2_release" => {
                let $p = &ps.eg2_release;
                $body
            }
            "volume" => {
                let $p = &ps.volume;
                $body
            }
            "esp_level" => {
                let $p = &ps.esp_level;
                $body
            }
            "esp_low" => {
                let $p = &ps.esp_low;
                $body
            }
            "esp_high" => {
                let $p = &ps.esp_high;
                $body
            }
            "esp_cv" => {
                let $p = &ps.esp_cv;
                $body
            }
            "esp_thr" => {
                let $p = &ps.esp_thr;
                $body
            }
            "wave1" => {
                let $p = &ps.wave1;
                $body
            }
            "scale1" => {
                let $p = &ps.scale1;
                $body
            }
            "wave2" => {
                let $p = &ps.wave2;
                $body
            }
            "scale2" => {
                let $p = &ps.scale2;
                $body
            }
            "sync" => {
                let $p = &ps.sync;
                $body
            }
            "fm" => {
                let $p = &ps.fm;
                $body
            }
            "ftype" => {
                let $p = &ps.ftype;
                $body
            }
            "poly" => {
                let $p = &ps.poly;
                $body
            }
            "unison" => {
                let $p = &ps.unison;
                $body
            }
            "voices" => {
                let $p = &ps.voices;
                $body
            }
            "entropy" => {
                let $p = &ps.entropy;
                $body
            }
            "note_priority" => {
                let $p = &ps.note_priority;
                $body
            }
            "retrigger" => {
                let $p = &ps.retrigger;
                $body
            }
            "doubled" => {
                let $p = &ps.doubled;
                $body
            }
            "placement" => {
                let $p = &ps.placement;
                $body
            }
            "spread" => {
                let $p = &ps.spread;
                $body
            }
            "inner" => {
                let $p = &ps.inner;
                $body
            }
            "double" => {
                let $p = &ps.double;
                $body
            }
            "drive" => {
                let $p = &ps.drive;
                $body
            }
            "auto_gain" => {
                let $p = &ps.auto_gain;
                $body
            }
            "level" => {
                let $p = &ps.level;
                $body
            }
            _ => $default,
        }
    }};
}

/// The host pointer of the parameter with `id`, if it is learnable.
pub fn param_ptr_by_id(params: &Ms20Params, id: &str) -> Option<ParamPtr> {
    for_learnable_fields!(params, id, |p| Some(p.as_ptr()), None)
}

/// The host pointer of learnable `param_idx`.
pub fn param_ptr(params: &Ms20Params, param_idx: usize) -> Option<ParamPtr> {
    param_ptr_by_id(params, LEARNABLE.get(param_idx)?.id)
}

/// The unmodulated normalized value of learnable `param_idx`.
pub fn current_normalized(params: &Ms20Params, param_idx: usize) -> Option<f32> {
    let id = LEARNABLE.get(param_idx)?.id;
    for_learnable_fields!(params, id, |p| Some(p.unmodulated_normalized_value()), None)
}

/// Audio thread: sets learnable `param_idx` to `normalized` at sample `timing` of the current
/// block through the host (`ProcessContext::set_parameter_normalized`: realtime-safe, value
/// set at once, host told, no gesture). Skips (returns `false`) when the parameter is already
/// there, so a detent swept across one step does not flood the host. Returns whether a change
/// was sent.
pub fn apply_learned<P: Plugin>(
    params: &Ms20Params,
    context: &mut impl ProcessContext<P>,
    param_idx: usize,
    normalized: f32,
    timing: u32,
) -> bool {
    let Some(ptr) = param_ptr(params, param_idx) else {
        return false;
    };
    let n = normalized.clamp(0.0, 1.0);
    if let Some(cur) = current_normalized(params, param_idx) {
        if (cur - n).abs() < 1e-6 {
            return false;
        }
    }
    context.set_parameter_normalized(ptr, n, timing);
    true
}

// ----- Musical expression (audio thread) -----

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
    use std::collections::HashSet;

    #[test]
    fn learnable_ids_unique_and_count() {
        let mut seen = HashSet::new();
        for p in LEARNABLE {
            assert!(seen.insert(p.id), "duplicate id {}", p.id);
        }
        assert_eq!(LEARNABLE.len(), LEARNABLE_COUNT);
        // 27 panel knobs + 5 ESP knobs
        let knobs = LEARNABLE
            .iter()
            .take(32)
            .filter(|p| p.kind == ParamKind::Continuous)
            .count();
        assert_eq!(knobs, 32);
        assert!(LEARNABLE_COUNT < u16::MAX as usize);
    }

    #[test]
    fn every_learnable_resolves_to_a_real_param() {
        let params = Ms20Params::default();
        let map = params.param_map();
        let host_ids: HashSet<&str> = map.iter().map(|(id, _, _)| id.as_str()).collect();
        for (i, p) in LEARNABLE.iter().enumerate() {
            assert!(host_ids.contains(p.id), "{} is not a host param id", p.id);
            let ptr = param_ptr(&params, i).unwrap_or_else(|| panic!("no ptr for {}", p.id));
            let host_ptr = map.iter().find(|(id, _, _)| id == p.id).unwrap().1;
            assert!(ptr == host_ptr, "{} ptr mismatch", p.id);
            assert!(current_normalized(&params, i).is_some());
            // Kind agrees with the parameter's step count.
            // SAFETY: the pointer comes from `params`, alive for this test.
            let steps = unsafe { ptr.step_count() };
            match p.kind {
                ParamKind::Continuous => assert_eq!(steps, None, "{}", p.id),
                ParamKind::Switch => assert_eq!(steps, Some(1), "{}", p.id),
                ParamKind::Stepped(min, max) => {
                    assert_eq!(steps, Some((max - min) as usize), "{}", p.id)
                }
            }
        }
        assert!(param_ptr_by_id(&params, "nope").is_none());
    }

    #[test]
    fn reserved_ccs() {
        for cc in [
            0u8, 1, 6, 32, 38, 64, 96, 97, 98, 99, 100, 101, 120, 121, 123, 127, 128,
        ] {
            assert!(is_reserved_cc(cc), "cc {cc}");
        }
        for cc in [2u8, 7, 10, 11, 16, 31, 33, 63, 65, 74, 95, 102, 119] {
            assert!(!is_reserved_cc(cc), "cc {cc}");
        }
        let m = MidiLearnMap::new();
        assert_eq!(m.assign(0, 0, 1), None);
        assert_eq!(m.binding_for(0), None);
        m.arm(0);
        assert_eq!(m.incoming_cc(0, 64, 1.0), None);
        assert_eq!(
            m.armed_param(),
            Some(0),
            "reserved CC must not consume the arming"
        );
        assert_eq!(m.poll_learned(), None);
    }

    #[test]
    fn arm_capture_poll_flow() {
        let m = MidiLearnMap::new();
        let cut = learnable_index("lp_cut").unwrap();
        assert!(m.arm_by_id("lp_cut"));
        assert!(!m.arm_by_id("nope"));
        assert_eq!(m.armed_param(), Some(cut));
        // Learning: captured, no jump.
        assert_eq!(m.incoming_cc(3, 74, 0.7), None);
        assert_eq!(m.armed_param(), None);
        assert_eq!(m.binding_for(cut), None, "not committed until polled");
        assert_eq!(m.poll_learned(), Some((cut, 3, 74)));
        assert_eq!(m.poll_learned(), None);
        assert_eq!(m.binding_for(cut), Some((3, 74)));
        assert_eq!(m.binding_for_id("lp_cut"), Some((3, 74)));
        // Playing.
        let (i, v) = m.incoming_cc(3, 74, 0.25).unwrap();
        assert_eq!(i, cut);
        assert!((v - 0.25).abs() < 1e-6);
        // Other channel / cc unbound.
        assert_eq!(m.incoming_cc(4, 74, 0.25), None);
        assert_eq!(m.incoming_cc(3, 75, 0.25), None);
        // Cancel drops a capture.
        m.arm(0);
        let _ = m.incoming_cc(0, 20, 1.0);
        m.cancel_arm();
        assert_eq!(m.poll_learned(), None);
        assert_eq!(m.binding_for(0), None);
    }

    #[test]
    fn one_to_one_reassignment() {
        let m = MidiLearnMap::new();
        let a = learnable_index("hp_cut").unwrap();
        let b = learnable_index("lp_cut").unwrap();
        assert_eq!(m.assign(a, 0, 20), None);
        // Same controller to b: moves from a.
        assert_eq!(m.assign(b, 0, 20), Some(a));
        assert_eq!(m.binding_for(a), None);
        assert_eq!(m.binding_for(b), Some((0, 20)));
        // New controller for b: old one freed.
        assert_eq!(m.assign(b, 1, 21), None);
        assert_eq!(m.param_for(0, 20), None);
        assert_eq!(m.param_for(1, 21), Some(b));
        // Re-assigning the same pair is a no-op displacement.
        assert_eq!(m.assign(b, 1, 21), None);
        m.clear_param(b);
        assert_eq!(m.binding_for(b), None);
        assert_eq!(m.param_for(1, 21), None);
        m.assign(a, 0, 2);
        m.assign(b, 0, 3);
        m.clear_all();
        assert!(m.saved().bindings.is_empty());
    }

    #[test]
    fn quantization() {
        // Continuous
        assert_eq!(map_cc_value(ParamKind::Continuous, 0.0), 0.0);
        assert_eq!(map_cc_value(ParamKind::Continuous, 1.0), 1.0);
        assert_eq!(map_cc_value(ParamKind::Continuous, 2.0), 1.0);
        assert_eq!(map_cc_value(ParamKind::Continuous, f32::NAN), 0.0);
        // Switch: 0..=63 off, 64..=127 on
        assert_eq!(map_cc_value(ParamKind::Switch, 63.0 / 127.0), 0.0);
        assert_eq!(map_cc_value(ParamKind::Switch, 64.0 / 127.0), 1.0);
        // Stepped 0..=3: four equal shares of 0..=127
        let k = ParamKind::Stepped(0, 3);
        let at = |v: u32| map_cc_value(k, v as f32 / 127.0);
        assert_eq!(at(0), 0.0);
        assert_eq!(at(31), 0.0);
        assert!((at(32) - 1.0 / 3.0).abs() < 1e-6);
        assert!((at(63) - 1.0 / 3.0).abs() < 1e-6);
        assert!((at(64) - 2.0 / 3.0).abs() < 1e-6);
        assert!((at(95) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(at(96), 1.0);
        assert_eq!(at(127), 1.0);
        // Stepped 2..=10 (VOICES): 9 positions, every one reachable, monotonic
        let v = ParamKind::Stepped(2, 10);
        let mut seen = HashSet::new();
        let mut last = -1.0f32;
        for c in 0..=127u32 {
            let n = map_cc_value(v, c as f32 / 127.0);
            assert!(n >= last);
            last = n;
            seen.insert((n * 8.0).round() as i32);
        }
        assert_eq!(seen.len(), 9);
        // Maps onto the real IntParam's plain values.
        let params = Ms20Params::default();
        let plain = params.voices.preview_plain(map_cc_value(v, 1.0));
        assert_eq!(plain, 10);
        let plain = params.voices.preview_plain(map_cc_value(v, 0.0));
        assert_eq!(plain, 2);
        // Through the map.
        let m = MidiLearnMap::new();
        let w = learnable_index("wave1").unwrap();
        m.assign(w, 0, 30);
        assert_eq!(m.incoming_cc(0, 30, 100.0 / 127.0), Some((w, 1.0)));
        let s = learnable_index("sync").unwrap();
        m.assign(s, 0, 31);
        assert_eq!(m.incoming_cc(0, 31, 10.0 / 127.0), Some((s, 0.0)));
    }

    #[test]
    fn saved_map_json_round_trip() {
        let m = MidiLearnMap::new();
        m.assign(learnable_index("lp_cut").unwrap(), 0, 74);
        m.assign(learnable_index("lp_peak").unwrap(), 0, 71);
        m.assign(learnable_index("voices").unwrap(), 15, 20);
        let saved = m.saved();
        assert_eq!(saved.bindings.len(), 3);
        let json = serde_json::to_string(&saved).unwrap();
        assert!(json.contains("\"lp_cut\""), "human-readable ids: {json}");
        let back: SavedMidiMap = serde_json::from_str(&json).unwrap();
        assert_eq!(back, saved);

        let m2 = MidiLearnMap::new();
        m2.assign(0, 0, 2); // replaced by load
        m2.load(&back);
        assert_eq!(m2.saved(), saved);
        assert_eq!(m2.binding_for(0), None);

        // Garbage tolerated.
        let junk: SavedMidiMap = serde_json::from_str(
            r#"{"bindings":[{"id":"bogus","channel":0,"cc":5},{"id":"pw","channel":0,"cc":1},
                {"id":"pw","channel":0,"cc":9},{"id":"tune","channel":0,"cc":9}]}"#,
        )
        .unwrap();
        m2.load(&junk);
        assert_eq!(m2.binding_for_id("pw"), None, "cc 9 moved to tune");
        assert_eq!(m2.binding_for_id("tune"), Some((0, 9)));
        let empty: SavedMidiMap = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, SavedMidiMap::default());

        // PersistentField plumbing.
        let p = PersistedMidiMap::default();
        p.set(saved.clone());
        assert_eq!(p.map(|s| s.clone()), saved);
    }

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
