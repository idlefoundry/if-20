//! IF-20's MIDI Learn targets, sustain reservation and v0.1.0 state migration.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;

use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::{FloatParam, Plugin, ProcessContext};
use plugin_kit_learn::{
    knob, stepped, switch, Cc, Dezip, Incoming, LearnTargets, Learnable, MidiMap, Persisted, Saved,
    Target, STATE_KEY,
};
use serde::Deserialize;
use serde_json::Value;

use crate::params::Ms20Params;

// Keep each parameter field and its published id, label and kind together.
macro_rules! learnables {
    ($($kind:ident $field:ident => $label:literal,)+) => {
        pub const LEARNABLE_COUNT: usize = [$(stringify!($field)),+].len();
        pub static LEARNABLE: [Learnable; LEARNABLE_COUNT] = [
            $($kind(stringify!($field), $label),)+
        ];

        impl LearnTargets for Ms20Params {
            fn target(&self, i: usize) -> Option<&dyn Target> {
                Some(match LEARNABLE.get(i)?.id {
                    $(stringify!($field) => &self.$field,)+
                    _ => return None,
                })
            }

            fn knob(&self, i: usize) -> Option<&FloatParam> {
                match LEARNABLE.get(i)?.id {
                    $(stringify!($field) => learnables!(@knob $kind self.$field),)+
                    _ => None,
                }
            }
        }
    };
    (@knob knob $field:expr) => { Some(&$field) };
    (@knob stepped $field:expr) => { None };
    (@knob switch $field:expr) => { None };
}

learnables! {
    // VCO 1 & 2 (knobs)
    knob pw => "VCO1 PW",
    knob porta => "Portamento",
    knob pitch => "VCO2 Pitch",
    knob tune => "Master Tune",
    // Mixer & Freq Mod
    knob lvl1 => "VCO1 Level",
    knob lvl2 => "VCO2 Level",
    knob fm_mg => "Freq Mod MG",
    knob fm_eg1 => "Freq Mod EG1",
    // HPF
    knob hp_cut => "HPF Cutoff",
    knob hp_peak => "HPF Peak",
    knob hp_mg => "HPF MG Mod",
    knob hp_eg2 => "HPF EG2 Mod",
    // LPF
    knob lp_cut => "LPF Cutoff",
    knob lp_peak => "LPF Peak",
    knob lp_mg => "LPF MG Mod",
    knob lp_eg2 => "LPF EG2 Mod",
    // MG
    knob mg_wave => "MG Waveform",
    knob mg_freq => "MG Frequency",
    // EG 1
    knob eg1_delay => "EG1 Delay",
    knob eg1_attack => "EG1 Attack",
    knob eg1_release => "EG1 Release",
    // EG 2
    knob eg2_hold => "EG2 Hold",
    knob eg2_attack => "EG2 Attack",
    knob eg2_decay => "EG2 Decay",
    knob eg2_sustain => "EG2 Sustain",
    knob eg2_release => "EG2 Release",
    // Master
    knob volume => "Volume",
    // ESP
    knob esp_level => "ESP Signal Level",
    knob esp_low => "ESP Low Cut",
    knob esp_high => "ESP High Cut",
    knob esp_cv => "ESP CV Adjust",
    knob esp_thr => "ESP Threshold",
    // Detents
    stepped wave1 => "VCO1 Waveform",
    stepped scale1 => "VCO1 Scale",
    stepped wave2 => "VCO2 Waveform",
    stepped scale2 => "VCO2 Scale",
    // Slide switches
    switch sync => "VCO Sync",
    switch fm => "VCO FM",
    switch ftype => "Filter Type",
    // Output / Voices / Stereo
    switch poly => "Poly",
    switch unison => "Unison",
    stepped voices => "Voices",
    knob entropy => "Entropy",
    stepped note_priority => "Priority",
    switch retrigger => "Retrigger",
    switch doubled => "Stereo Mode",
    stepped placement => "Placement",
    knob spread => "Spread",
    knob inner => "Inner",
    knob double => "Double",
    knob drive => "Drive",
    switch auto_gain => "Auto Gain",
    knob level => "Level",
    // MACROs (Wave 5: after every earlier learnable, so none moves)
    knob macro1 => "Macro 1",
    knob macro2 => "Macro 2",
    knob macro3 => "Macro 3",
    knob macro4 => "Macro 4",
    knob macro5 => "Macro 5",
    knob macro6 => "Macro 6",
}

pub fn learnable_index(id: &str) -> Option<usize> {
    plugin_kit_learn::index(&LEARNABLE, id)
}

// The generic map allows CC 64. IF-20 uses it for sustain and never learns it.
const SUSTAIN_CC: u8 = 64;

/// Consult MIDI Learn before the plug-in handles its own reserved MIDI messages.
pub fn control_change<P: Plugin>(
    params: &Ms20Params,
    context: &mut impl ProcessContext<P>,
    channel: u8,
    cc: u8,
    value: f32,
    timing: u32,
) -> Option<bool> {
    if cc == SUSTAIN_CC || plugin_kit_learn::reserved(cc).is_some() {
        params.midi_map.refuse(cc);
        return None;
    }
    let Incoming::Assigned(i) = params.midi_map.incoming(channel, cc) else {
        return Some(false);
    };
    // IF-20 reads its own parameter smoothers in the control snapshot. A zero-slot
    // Dezip keeps that path while using the kit's host parameter update.
    let mut dezip = Dezip::<0>::default();
    let value = if value.is_finite() { value } else { 0.0 };
    Some(plugin_kit_learn::learned(
        params, &mut dezip, i, value, timing, context,
    ))
}

/// Keeps the shared map and its persistence, with compatibility for direct state loads.
#[derive(Debug)]
pub struct PersistedMidiMap(Arc<MidiMap<LEARNABLE_COUNT>>);

impl Default for PersistedMidiMap {
    fn default() -> Self {
        Self(Arc::new(MidiMap::new(&LEARNABLE)))
    }
}

impl Deref for PersistedMidiMap {
    type Target = MidiMap<LEARNABLE_COUNT>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl PersistentField<'_, Persisted> for PersistedMidiMap {
    fn set(&self, persisted: Persisted) {
        let persisted = match persisted {
            Persisted::Read(json) => compatible_state(json),
            Persisted::Written(list, mut saved) => {
                saved.0.retain(|&(_, c)| c.cc != SUSTAIN_CC);
                Persisted::Written(list, saved)
            }
        };
        self.0.set(persisted);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Persisted) -> R,
    {
        self.0.map(f)
    }
}

#[derive(Deserialize)]
struct LegacyBinding {
    id: String,
    channel: u8,
    cc: u8,
}

fn compatible_state(mut json: Value) -> Persisted {
    if let (None, Some(entries)) = (json.get("version"), json.get("bindings")) {
        let bindings: Vec<LegacyBinding> = Vec::deserialize(entries).unwrap_or_default();
        let mut saved = Saved::default();
        for LegacyBinding { id, channel, cc } in bindings {
            let controller = Cc { channel, cc };
            let Some(param) = learnable_index(&id) else {
                continue;
            };
            if cc != SUSTAIN_CC && controller.learnable() {
                // A later valid entry replaces both its parameter's and its CC's old bindings.
                saved.0.retain(|&(p, c)| p != param && c != controller);
                saved.0.push((param, controller));
            }
        }
        saved.0.sort_unstable_by_key(|&(param, _)| param);
        return Persisted::Written(&LEARNABLE, saved);
    }

    if let Some(entries) = json.get_mut("assignments").and_then(Value::as_array_mut) {
        // Reserve sustain before the kit resolves duplicate params and controllers.
        entries
            .retain(|entry| entry.get("cc").and_then(Value::as_u64) != Some(u64::from(SUSTAIN_CC)));
    }
    Persisted::Read(json)
}

/// Migrate v0.1.0's zero-based channels and let the kit validate the resulting state.
pub fn filter_state(fields: &mut BTreeMap<String, String>) {
    if let Some(text) = fields.get_mut(STATE_KEY) {
        if let Ok(json) = serde_json::from_str(text) {
            *text = serde_json::to_string(&compatible_state(json)).unwrap_or_default();
        }
    }
    plugin_kit_learn::filter_state(fields, &LEARNABLE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nih_plug::prelude::{Param, Params};
    use plugin_kit_learn::Kind;
    use serde_json::json;

    #[test]
    fn every_learnable_resolves_to_a_real_param() {
        let params = Ms20Params::default();
        let host = params.param_map();
        assert_eq!(LEARNABLE.len(), 53 + crate::macros::MACROS);
        assert!(LEARNABLE[..32].iter().all(|p| p.kind == Kind::Continuous));
        for (i, learnable) in LEARNABLE.iter().enumerate() {
            let (_, host_ptr, _) = host.iter().find(|(id, _, _)| id == learnable.id).unwrap();
            let target = params.target(i).unwrap();
            assert_eq!(target.ptr(), *host_ptr, "{}", learnable.id);
            match learnable.id {
                "wave1" | "scale1" | "wave2" | "scale2" => assert_eq!(target.positions(), Some(4)),
                "voices" => assert_eq!(target.positions(), Some(9)),
                "note_priority" => assert_eq!(target.positions(), Some(3)),
                _ => {}
            }
        }
        assert!(params.target(LEARNABLE.len()).is_none());
        assert!(learnable_index("nope").is_none());

        // IF-20 lists Placement as a two-position selector. The kit's checker calls
        // every two-position target a switch. Both use the same CC threshold.
        let mut checked = LEARNABLE;
        let placement = learnable_index("placement").unwrap();
        assert_eq!(checked[placement].kind, Kind::Stepped);
        assert_eq!(params.target(placement).unwrap().positions(), Some(2));
        checked[placement].kind = Kind::Switch;
        plugin_kit_learn::check(&checked, &params).unwrap();
    }

    #[test]
    fn quantization() {
        let params = Ms20Params::default();
        let normalized = |id, cc| {
            params
                .target(learnable_index(id).unwrap())
                .unwrap()
                .normalized_for(cc)
        };
        assert_eq!(normalized("pw", 0), 0.0);
        assert_eq!(normalized("pw", 64), 64.0 / 127.0);
        assert_eq!(normalized("pw", 127), 1.0);
        for id in ["sync", "placement"] {
            assert_eq!(normalized(id, 63), 0.0);
            assert_eq!(normalized(id, 64), 1.0);
        }
        for (value, expected) in [
            (0, 0),
            (31, 0),
            (32, 1),
            (63, 1),
            (64, 2),
            (95, 2),
            (96, 3),
            (127, 3),
        ] {
            assert_eq!(
                params.wave1.preview_plain(normalized("wave1", value)),
                expected
            );
        }
        let voices: Vec<_> = (0..=127)
            .map(|cc| params.voices.preview_plain(normalized("voices", cc)))
            .collect();
        assert!(voices.windows(2).all(|v| v[0] <= v[1]));
        for count in 2..=10 {
            assert!(voices.contains(&count));
        }
    }

    const LEGACY: &str = r#"{"bindings":[
        {"id":"pw","channel":0,"cc":20},
        {"id":"porta","channel":0,"cc":21},
        {"id":"tune","channel":0,"cc":21},
        {"id":"tune","channel":15,"cc":21},
        {"id":"pw","channel":16,"cc":26},
        {"id":"pw","channel":1,"cc":64},
        {"id":"tune","channel":0,"cc":1},
        {"id":"unknown","channel":0,"cc":20},
        {"id":"volume","channel":0,"cc":128}
    ]}"#;

    fn fields_with(text: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(STATE_KEY.to_owned(), text.to_owned())])
    }

    #[test]
    fn legacy_state_preserves_bindings_and_last_valid_assignment() {
        let mut fields = fields_with(LEGACY);
        filter_state(&mut fields);
        let expected = json!({
            "version": 1,
            "assignments": [
                {"param": "pw", "channel": 1, "cc": 20},
                {"param": "tune", "channel": 16, "cc": 21}
            ]
        });
        assert_eq!(
            serde_json::from_str::<Value>(&fields[STATE_KEY]).unwrap(),
            expected
        );

        let params = Ms20Params::default();
        let old = learnable_index("volume").unwrap();
        params
            .midi_map
            .assign(old, Cc { channel: 0, cc: 9 })
            .unwrap();
        params.deserialize_fields(&fields_with(LEGACY));
        assert_eq!(params.serialize_fields()[STATE_KEY], fields[STATE_KEY]);
        assert_eq!(params.midi_map.assignment(old), None);
        let pw = learnable_index("pw").unwrap();
        let tune = learnable_index("tune").unwrap();
        assert_eq!(
            params.midi_map.assignment(pw),
            Some(Cc { channel: 0, cc: 20 })
        );
        assert_eq!(
            params.midi_map.assignment(tune),
            Some(Cc {
                channel: 15,
                cc: 21
            })
        );
    }

    #[test]
    fn saved_map_json_round_trip() {
        let params = Ms20Params::default();
        for (id, channel, cc) in [("lp_cut", 0, 74), ("lp_peak", 0, 71), ("voices", 15, 20)] {
            params
                .midi_map
                .assign(learnable_index(id).unwrap(), Cc { channel, cc })
                .unwrap();
        }
        let source = params.serialize_fields();
        let mut fields = fields_with(&source[STATE_KEY]);
        filter_state(&mut fields);
        assert_eq!(fields[STATE_KEY], source[STATE_KEY]);

        let restored = Ms20Params::default();
        restored.deserialize_fields(&fields);
        assert_eq!(
            restored.midi_map.assignments(),
            params.midi_map.assignments()
        );
        assert_eq!(restored.serialize_fields()[STATE_KEY], source[STATE_KEY]);
    }

    #[test]
    fn sustain_is_reserved_in_kit_format_too() {
        let mut fields = fields_with(
            r#"{"version":1,"assignments":[
            {"param":"pw","channel":1,"cc":64},
            {"param":"pw","channel":1,"cc":20}
        ]}"#,
        );
        let params = Ms20Params::default();
        params.deserialize_fields(&fields);
        filter_state(&mut fields);
        assert_eq!(params.serialize_fields()[STATE_KEY], fields[STATE_KEY]);
        assert_eq!(
            params.midi_map.assignment(learnable_index("pw").unwrap()),
            Some(Cc { channel: 0, cc: 20 })
        );
    }

    fn assert_clears_bindings(mut fields: BTreeMap<String, String>) {
        filter_state(&mut fields);
        let params = Ms20Params::default();
        params
            .midi_map
            .assign(0, Cc { channel: 0, cc: 20 })
            .unwrap();
        params.deserialize_fields(&fields);
        assert!(params.midi_map.saved().0.is_empty());
        assert_eq!(fields[STATE_KEY], r#"{"version":1,"assignments":[]}"#);
    }

    #[test]
    fn garbage_state_clears_bindings() {
        for text in [
            "!not json",
            "null",
            "{}",
            r#"{"bindings":[null]}"#,
            r#"{"version":9}"#,
        ] {
            assert_clears_bindings(fields_with(text));
        }
    }

    #[test]
    fn missing_state_clears_bindings() {
        assert_clears_bindings(BTreeMap::new());
    }
}
