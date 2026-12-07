//! IF-20 factory presets: 44 tagged Korg MS-20 patches (front-panel dial marks, switches,
//! patchbay cables, Output / Voices / Stereo stage), with optional preset-scoped CA-72-style LFO
//! slots and routes and an optional drawn `arp-contour` arpeggio, read from the TOML file built
//! into the plug-in ([`FACTORY_TOML`], `sounds/presets.toml`) in the user preset files' schema.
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
//!   records to their defaults, unless the preset switches it on (`[preset.arp.params] on`).

use crate::arp::{ArpParam, ArpParamsValues};
use crate::lfo::{LfoSettings, LFOS};
use crate::params::{Ms20Params, SavedCable};
use crate::user_presets::{apply_user_preset_with, parse_factory, UserPreset};
use arp_contour::Records;
use nih_plug::prelude::*;
use std::collections::BTreeMap;
use std::sync::LazyLock;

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

/// The factory presets' file, built into the plug-in (`sounds/presets.toml`, the user preset
/// files' schema: [`UserPreset`]).
pub const FACTORY_TOML: &str = include_str!("../sounds/presets.toml");

/// A factory or user preset: the one schema both are written in.
pub type Preset = UserPreset;

/// The factory presets, parsed from [`FACTORY_TOML`] the first time they are needed (on the
/// editor's or the loader's thread, never the audio thread). The file is part of the build and
/// `tests/factory_presets.rs` parses it, so it cannot fail at run time; if it ever did, the
/// browser would offer the Init preset alone rather than take the host down.
pub static FACTORY_PRESETS: LazyLock<Vec<Preset>> =
    LazyLock::new(|| match parse_factory(FACTORY_TOML) {
        Ok(list) if !list.is_empty() => list,
        Ok(_) => vec![init_preset()],
        Err(e) => {
            nih_log!("IF-20: {e}");
            vec![init_preset()]
        }
    });

/// The browser's categories, in the order its filter steps through them.
pub const CATEGORIES: [&str; 13] = [
    "Init", "Bass", "Acid", "Lead", "Brass", "Strings", "Pad", "Keys", "Pluck", "Drums", "Arp",
    "FX", "Modular",
];

/// Whether `preset` is in `category` (any when `None`) and matches every whitespace-separated
/// word of `search` in its name, category, tags or description (ignoring case).
pub fn preset_matches(preset: &Preset, category: Option<&str>, search: &str) -> bool {
    fields_match(
        &preset.name,
        &preset.category,
        &preset.tags,
        &preset.description,
        category,
        search,
    )
}

/// [`preset_matches`] for a user preset as the menu lists it.
pub fn summary_matches(
    summary: &crate::user_presets::UserPresetSummary,
    category: Option<&str>,
    search: &str,
) -> bool {
    fields_match(
        &summary.name,
        &summary.category,
        &summary.tags,
        &summary.description,
        category,
        search,
    )
}

fn fields_match(
    name: &str,
    preset_category: &str,
    tags: &[String],
    description: &str,
    category: Option<&str>,
    search: &str,
) -> bool {
    if category.is_some_and(|c| !preset_category.eq_ignore_ascii_case(c)) {
        return false;
    }
    search.split_whitespace().all(|word| {
        let word = word.to_lowercase();
        name.to_lowercase().contains(&word)
            || preset_category.to_lowercase().contains(&word)
            || tags.iter().any(|t| t.to_lowercase().contains(&word))
            || description.to_lowercase().contains(&word)
    })
}

/// The factory presets' indices the browser shows for `category` and `search`, in the file's
/// order.
pub fn filter_factory(category: Option<&str>, search: &str) -> Vec<usize> {
    FACTORY_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, p)| preset_matches(p, category, search))
        .map(|(i, _)| i)
        .collect()
}

/// The preset after (`step` 1) or before (`step` -1) `current` among `shown`, wrapping; the first
/// shown when `current` is not among them (or `None` when nothing is shown).
pub fn step_in(shown: &[usize], current: usize, step: isize) -> Option<usize> {
    if shown.is_empty() {
        return None;
    }
    let Some(at) = shown.iter().position(|&i| i == current) else {
        return Some(if step < 0 {
            shown[shown.len() - 1]
        } else {
            shown[0]
        });
    };
    let n = shown.len() as isize;
    Some(shown[(at as isize + step).rem_euclid(n) as usize])
}

/// The plain starting patch (every value at its default), as the browser's INIT offers it.
pub fn init_preset() -> Preset {
    Preset {
        name: "Init".to_string(),
        category: "Init".to_string(),
        ..Preset::default()
    }
}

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
/// Whether every value of `o` is within the range [`write_output`] holds it to: `Err` names the
/// first that is not (a pasted sound is refused for it rather than held within range).
pub(crate) fn output_in_range(o: &OutputPreset) -> Result<(), &'static str> {
    let within = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
    let checks: [(&'static str, bool); 9] = [
        ("voices", (2..=10).contains(&o.voices)),
        ("entropy", within(o.entropy, 0.0, 1.0)),
        ("note_priority", (0..=2).contains(&o.note_priority)),
        ("placement", (0..=1).contains(&o.placement)),
        ("spread", within(o.spread, 0.0, 1.0)),
        ("inner", within(o.inner, 0.0, 1.0)),
        ("double", within(o.double, 0.0, 100.0)),
        ("drive", within(o.drive, 0.0, 24.0)),
        ("level", within(o.level, -30.0, 12.0)),
    ];
    checks
        .into_iter()
        .find(|(_, ok)| !ok)
        .map_or(Ok(()), |(id, _)| Err(id))
}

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

/// Applies a preset (factory or user) through any [`PresetSink`] (see the module docs for the
/// hygiene rules).
pub fn apply_preset_with(params: &Ms20Params, sink: &mut dyn PresetSink, preset: &Preset) {
    apply_user_preset_with(preset, params, sink);
}

/// Applies a preset onto [`Ms20Params`] via a `ParamSetter` (UI / preset loader).
pub fn apply_preset(params: &Ms20Params, setter: &ParamSetter<'_>, preset: &Preset) {
    apply_preset_with(params, &mut SetterSink::new(setter), preset);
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
    use crate::arp::default_arp_records;
    use crate::lfo::{fade_to_travel, LfoModTarget, MAX_ASSIGNS_PER_LFO, RATE_HZ};
    use crate::params::PersistedCables;
    use ms20::calibration::Calibration;
    use ms20::hi::patchbay::{InJack, OutJack, PatchMatrix};
    use ms20::hi::voice::Voice;
    use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};
    use std::collections::HashSet;

    const PLUG_COLORS: usize = 6;

    #[test]
    fn forty_four_unique_tagged_presets_in_their_categories() {
        assert_eq!(FACTORY_PRESETS.len(), 44);
        let mut names = HashSet::new();
        for p in FACTORY_PRESETS.iter() {
            assert!(
                names.insert(p.name.to_ascii_lowercase()),
                "duplicate preset name {:?}",
                p.name
            );
            assert!(!p.name.is_empty() && p.name.len() <= 24, "{:?}", p.name);
            assert!(
                CATEGORIES.contains(&p.category.as_str()),
                "{}: {}",
                p.name,
                p.category
            );
            assert!(p.tags.len() >= 3, "{}: tags", p.name);
            for t in &p.tags {
                assert!(
                    !t.is_empty()
                        && t.chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                    "{}: tag {t:?}",
                    p.name
                );
            }
            assert!(!p.description.is_empty(), "{}: description", p.name);
        }
        for c in CATEGORIES {
            let n = FACTORY_PRESETS.iter().filter(|p| p.category == c).count();
            assert!(n >= 2, "category {c} has {n}");
        }
        // 0.1.0's 24 keep their indices (a saved session names its preset by index).
        for (i, name) in [
            "Init Poly REV1",
            "Init Poly REV2",
            "Korg35 Acid",
            "REV2 Sub Reese",
            "Funky MS Pluck",
            "Drive Saw Bass",
            "Hard Sync Lead",
            "Cross-Mod Screamer",
            "Mono Glide Lead",
            "FM Bell Lead",
            "Lush REV2 Strings",
            "Wide Double Pad",
            "Tape Drift Choir",
            "HPF Shimmer Wash",
            "Poly Brass REV1",
            "Clavinet Bite",
            "Vintage Combo Organ",
            "Glass Poly Pluck",
            "Rising Acid Arp",
            "Contour Wave Arp",
            "Poly Bounce Arp",
            "Ring Mod Sci-Fi",
            "S&H Computer",
            "Self-Osc Siren",
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(FACTORY_PRESETS[i].name, *name, "index {i}");
        }
        assert_eq!(find_factory_preset("init poly rev2"), Some(1));
        // Arp presets are exactly the Arp category.
        for p in FACTORY_PRESETS.iter() {
            assert_eq!(p.arp.params.on, p.category == "Arp", "{}", p.name);
        }
        // At least six presets use the patchbay, both filters are represented.
        assert!(
            FACTORY_PRESETS
                .iter()
                .filter(|p| !p.cables.is_empty())
                .count()
                >= 6
        );
        assert!(
            FACTORY_PRESETS
                .iter()
                .filter(|p| p.switches.get("ftype") == Some(&true))
                .count()
                >= 10
        );
        assert!(
            FACTORY_PRESETS
                .iter()
                .filter(|p| p.switches.get("ftype") == Some(&false))
                .count()
                >= 10
        );
    }

    #[test]
    fn every_id_and_value_is_valid() {
        for p in FACTORY_PRESETS.iter() {
            let n = &p.name;
            for (id, &v) in &p.knobs {
                assert!(DIAL_IDS.contains(&id.as_str()), "{n}: unknown knob {id}");
                assert!((0.0..=10.0).contains(&v), "{n}: {id}={v}");
            }
            for (id, &v) in &p.detents {
                assert!(
                    DETENT_IDS.contains(&id.as_str()),
                    "{n}: unknown detent {id}"
                );
                assert!((0..=3).contains(&v), "{n}: {id}={v}");
            }
            assert_eq!(p.detents.len(), 4, "{n}: names every detent");
            for id in p.switches.keys() {
                assert!(
                    SWITCH_IDS.contains(&id.as_str()),
                    "{n}: unknown switch {id}"
                );
            }
            assert_eq!(p.switches.len(), 3, "{n}: names every switch");

            let mut ins = HashSet::new();
            let mut outs = HashSet::new();
            for c in &p.cables {
                assert!(
                    OutJack::from_id(&c.from).is_some(),
                    "{n}: {} is not an output jack",
                    c.from
                );
                assert!(
                    InJack::from_id(&c.to).is_some(),
                    "{n}: {} is not an input jack",
                    c.to
                );
                assert!(ins.insert(&c.to), "{n}: two cables into {}", c.to);
                assert!(outs.insert(&c.from), "{n}: two cables out of {}", c.from);
                assert!(c.color_idx < PLUG_COLORS, "{n}: colour {}", c.color_idx);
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
            assert!(
                o.quality_hi.is_none(),
                "{n}: QUALITY is the computer's, not a preset's"
            );

            for slot in &p.lfo_slots {
                let s = slot.to_settings();
                assert_eq!(
                    *slot,
                    crate::user_presets::SavedLfoSlot::from(s),
                    "{n}: LFO slot in range"
                );
                assert!((RATE_HZ.0..=RATE_HZ.1).contains(&s.rate_hz), "{n}: rate");
                assert!(
                    (0.0..=1.0).contains(&fade_to_travel(s.fade_sec)),
                    "{n}: fade travel"
                );
            }
            assert!(p.lfo_patch.lfos.len() <= LFOS, "{n}: LFO lists");
            for (k, list) in p.lfo_patch.lfos.iter().enumerate() {
                assert!(
                    list.len() <= MAX_ASSIGNS_PER_LFO,
                    "{n}: LFO {k} has {} routes",
                    list.len()
                );
                let mut seen = HashSet::new();
                for r in list {
                    assert!(
                        LfoModTarget::from_id(&r.target).is_some(),
                        "{n}: LFO target {}",
                        r.target
                    );
                    assert!(
                        (-1.0..=1.0).contains(&r.depth) && r.depth != 0.0,
                        "{n}: depth {}",
                        r.depth
                    );
                    assert!(seen.insert(&r.target), "{n}: route {k}->{} twice", r.target);
                }
            }

            let a = &p.arp.params;
            if a.on {
                assert!(a.shape <= 7 && a.rate <= 8, "{n}: arp shape/rate");
                assert!((1..=32).contains(&a.steps), "{n}: arp steps");
                assert!((1..=4).contains(&a.octaves), "{n}: arp octaves");
                assert!((10.0..=150.0).contains(&a.gate), "{n}: arp gate %");
                assert!((0.0..=60.0).contains(&a.swing), "{n}: arp swing %");
                assert_eq!(
                    a.to_values(),
                    crate::user_presets::SavedArpParams::from(a.to_values()).to_values()
                );
                // The records survive arp-contour's bytes form.
                let r = p.arp_records();
                assert_eq!(Records::from_bytes(&r.to_bytes()).unwrap(), r, "{n}: bytes");
            } else {
                assert!(
                    p.arp.records.is_empty(),
                    "{n}: records without the arpeggiator"
                );
            }
        }
    }

    #[test]
    fn every_preset_writes_every_parameter_in_range() {
        let params = Ms20Params::default();
        for p in FACTORY_PRESETS.iter() {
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
            assert!(
                !rec.normalized.contains_key("quality_hi"),
                "{}: QUALITY set",
                p.name
            );
            for (id, v) in &rec.normalized {
                assert!((0.0..=1.0).contains(v), "{}: {id}={v}", p.name);
            }
            for (id, &v) in &p.knobs {
                let got = rec.normalized[id];
                assert!((got - v / 10.0).abs() < 1e-6, "{}: {id}", p.name);
            }
            for (id, &d) in &p.detents {
                let got = rec.normalized[id];
                assert!((got - d as f32 / 3.0).abs() < 1e-6, "{}: {id}", p.name);
            }
            assert!(
                rec.lfo_slots.iter().all(Option::is_some),
                "{}: LFOs",
                p.name
            );
            assert_eq!(rec.arp.len(), ArpParam::ALL.len(), "{}: arp params", p.name);
            assert_eq!(rec.arp["arp_on"], b(p.arp.params.on), "{}: arp on", p.name);
            assert_eq!(params.cables.snapshot(), p.cables, "{}: cables", p.name);
            let saved = params.lfo_patch.patch.saved();
            let n_routes: usize = saved.lfos.iter().map(Vec::len).sum();
            let want: usize = p.lfo_patch.lfos.iter().map(Vec::len).sum();
            assert_eq!(n_routes, want, "{}: LFO routes", p.name);
            for (k, list) in p.lfo_patch.lfos.iter().enumerate() {
                for r in list {
                    let t = LfoModTarget::from_id(&r.target).unwrap();
                    let got = params.lfo_patch.patch.depth(k, t).expect("route");
                    assert!(
                        (got - r.depth).abs() < 1e-3,
                        "{}: depth {got} vs {}",
                        p.name,
                        r.depth
                    );
                }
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

        // A patchbay preset's cables go, and the Init preset returns every value to its default.
        let sh = find_factory_preset("S&H Computer").unwrap();
        apply_preset_direct(&params, &FACTORY_PRESETS[sh]);
        assert_eq!(params.cables.snapshot().len(), 3);
        let rec = apply_preset_direct(&params, &init_preset());
        assert!(params.cables.snapshot().is_empty());
        for id in DIAL_IDS.iter().chain(&DETENT_IDS).chain(&SWITCH_IDS) {
            assert_eq!(
                rec.normalized[*id],
                params.default_normalized_by_id(id),
                "{id}"
            );
        }
    }

    #[test]
    fn the_browser_filters_by_category_and_searches_every_word() {
        let all = filter_factory(None, "");
        assert_eq!(all.len(), FACTORY_PRESETS.len());
        let bass = filter_factory(Some("Bass"), "");
        assert!(bass.len() >= 4);
        assert!(bass.iter().all(|&i| FACTORY_PRESETS[i].category == "Bass"));
        // Tags, name and description are searched; every word must match; case is ignored.
        let acid = filter_factory(None, "ACID");
        assert!(acid.contains(&find_factory_preset("Korg35 Acid").unwrap()));
        assert!(acid.contains(&find_factory_preset("Rising Acid Arp").unwrap()));
        let rev2_acid = filter_factory(None, "acid rev2");
        assert_eq!(
            rev2_acid,
            vec![find_factory_preset("REV2 Acid Rubber").unwrap()]
        );
        let patch = filter_factory(None, "patchbay");
        assert!(patch.len() >= 6, "{patch:?}");
        assert!(filter_factory(Some("Drums"), "kick").len() == 1);
        assert!(filter_factory(None, "no such sound").is_empty());
        assert!(filter_factory(Some("Init"), "acid").is_empty());

        // Stepping wraps within what is shown.
        assert_eq!(step_in(&[3, 5, 9], 5, 1), Some(9));
        assert_eq!(step_in(&[3, 5, 9], 9, 1), Some(3));
        assert_eq!(step_in(&[3, 5, 9], 3, -1), Some(9));
        assert_eq!(step_in(&[3, 5, 9], 4, 1), Some(3));
        assert_eq!(step_in(&[3, 5, 9], 4, -1), Some(9));
        assert_eq!(step_in(&[], 0, 1), None);
        for c in CATEGORIES {
            assert!(!filter_factory(Some(c), "").is_empty(), "{c}");
        }
    }

    #[test]
    fn the_factory_file_is_rejected_whole_when_malformed() {
        assert!(parse_factory("format = 2\n").is_err());
        assert!(parse_factory("format = 1\n[[preset]]\nname = 3\n").is_err());
        assert!(parse_factory("not toml").is_err());
        assert_eq!(parse_factory("format = 1\n").unwrap().len(), 0);
    }

    #[test]
    fn all_factory_presets_render_finite_audio_with_zero_caps() {
        let cal = Calibration::REFERENCE_2026_11_23;
        let defaults = Ms20Params::default();
        for preset in FACTORY_PRESETS.iter() {
            let cables = PersistedCables::default();
            cables.set_cables(preset.cables.clone());
            let mut patch = PatchMatrix::new();
            for sc in cables.snapshot() {
                assert!(patch.connect_ids(&sc.from, &sc.to), "{}", preset.name);
            }

            let mut panel = Panel::default();
            // Unnamed dials take the plug-in's defaults, as `apply_preset` sets them.
            let knob = |name: &str| -> f64 {
                preset
                    .knobs
                    .get(name)
                    .map(|&v| (f64::from(v) / 10.0).clamp(0.0, 1.0))
                    .unwrap_or_else(|| f64::from(defaults.default_normalized_by_id(name)))
            };
            let det =
                |name: &str, def: i32| -> i32 { preset.detents.get(name).copied().unwrap_or(def) };
            let sw = |name: &str| -> bool { preset.switches.get(name).copied().unwrap_or(false) };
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
