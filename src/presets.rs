//! Classic Korg MS-20 mono starter presets (front-panel dial marks, switches, and patchbay cables).

use crate::params::{Ms20Params, SavedCable};
use nih_plug::prelude::*;

/// A complete MS-20 mono patch (knobs in panel units `0..=10` or detent `0..=3`, switches, cables).
#[derive(Debug, Clone)]
pub struct Preset {
    pub name: &'static str,
    pub category: &'static str,
    pub knobs: &'static [(&'static str, f32)],
    pub detents: &'static [(&'static str, i32)],
    pub switches: &'static [(&'static str, bool)],
    pub cables: &'static [(&'static str, &'static str, usize)],
}

pub const FACTORY_PRESETS: &[Preset] = &[
    Preset {
        name: "Init Saw (REV 1)",
        category: "Init",
        knobs: &[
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
        ],
        detents: &[("wave1", 1), ("scale1", 2), ("wave2", 0), ("scale2", 1)],
        switches: &[("sync", false), ("fm", false), ("ftype", false)],
        cables: &[],
    },
    Preset {
        name: "Korg35 Acid Bass",
        category: "Bass",
        knobs: &[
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
        ],
        detents: &[("wave1", 1), ("scale1", 0), ("wave2", 1), ("scale2", 0)],
        switches: &[("sync", false), ("fm", false), ("ftype", false)],
        cables: &[],
    },
    Preset {
        name: "REV 2 OTA Screamer Lead",
        category: "Lead",
        knobs: &[
            ("pw", 4.0),
            ("porta", 2.4),
            ("pitch", 5.08),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 7.5),
            ("fm_mg", 0.8),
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
        switches: &[("sync", false), ("fm", false), ("ftype", true)],
        cables: &[],
    },
    Preset {
        name: "Hard Sync Ripper",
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
    },
    Preset {
        name: "PWM Strings (MG -> PWM IN)",
        category: "Synth",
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
        switches: &[("sync", false), ("fm", false), ("ftype", true)],
        cables: &[("mg_tri", "pwm_in", 0)],
    },
    Preset {
        name: "S&H Random Step Filter",
        category: "FX",
        knobs: &[
            ("pw", 5.0),
            ("porta", 0.0),
            ("pitch", 5.0),
            ("tune", 5.0),
            ("lvl1", 8.0),
            ("lvl2", 5.0),
            ("hp_cut", 0.8),
            ("hp_peak", 3.0),
            ("lp_cut", 4.2),
            ("lp_peak", 8.0),
            ("lp_mg", 0.0),
            ("lp_eg2", 7.5),
            ("mg_wave", 5.0),
            ("mg_freq", 6.6),
            ("eg2_attack", 0.1),
            ("eg2_decay", 3.0),
            ("eg2_sustain", 8.5),
            ("eg2_release", 2.5),
            ("volume", 7.2),
        ],
        detents: &[("wave1", 1), ("scale1", 1), ("wave2", 1), ("scale2", 1)],
        switches: &[("sync", false), ("fm", false), ("ftype", false)],
        cables: &[
            ("pink", "sh_in", 1),
            ("mg_sq", "sh_clock", 2),
            ("sh_out", "lp_cv", 3),
        ],
    },
    Preset {
        name: "Ring Mod Sci-Fi FM",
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
    },
    Preset {
        name: "Feedback Overdrive Drone",
        category: "Bass",
        knobs: &[
            ("pw", 5.0),
            ("porta", 1.0),
            ("pitch", 5.04),
            ("tune", 5.0),
            ("lvl1", 7.5),
            ("lvl2", 6.5),
            ("hp_cut", 2.0),
            ("hp_peak", 6.5),
            ("lp_cut", 5.0),
            ("lp_peak", 6.8),
            ("lp_eg2", 4.5),
            ("eg2_attack", 0.1),
            ("eg2_decay", 4.0),
            ("eg2_sustain", 7.5),
            ("eg2_release", 2.8),
            ("volume", 7.5),
        ],
        detents: &[("wave1", 1), ("scale1", 0), ("wave2", 0), ("scale2", 0)],
        switches: &[("sync", false), ("fm", false), ("ftype", false)],
        cables: &[("sig_out", "ext_in", 4)],
    },
];

/// Applies a [`Preset`] onto [`Ms20Params`] via a `ParamSetter` (UI / preset loader).
pub fn apply_preset(params: &Ms20Params, setter: &ParamSetter<'_>, preset: &Preset) {
    for (id, val) in preset.knobs {
        let norm = (val / 10.0).clamp(0.0, 1.0);
        params.begin_gesture(setter, id);
        params.set_normalized(setter, id, norm);
        params.end_gesture(setter, id);
    }
    for (id, det) in preset.detents {
        let norm = (*det as f32 / 3.0).clamp(0.0, 1.0);
        params.begin_gesture(setter, id);
        params.set_normalized(setter, id, norm);
        params.end_gesture(setter, id);
    }
    for (id, on) in preset.switches {
        params.begin_gesture(setter, id);
        params.set_normalized(setter, id, if *on { 1.0 } else { 0.0 });
        params.end_gesture(setter, id);
    }
    let saved: Vec<SavedCable> = preset
        .cables
        .iter()
        .map(|&(a, b, c)| SavedCable {
            from: a.to_string(),
            to: b.to_string(),
            color_idx: c,
        })
        .collect();
    params.cables.set_cables(saved);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PersistedCables;
    use ms20::calibration::Calibration;
    use ms20::hi::patchbay::PatchMatrix;
    use ms20::hi::voice::Voice;
    use ms20_circuit::panel::{Filter, Panel, WaveformOne, WaveformTwo};

    #[test]
    fn persisted_cables_serde_round_trip() {
        let store = PersistedCables::default();
        assert_eq!(store.generation(), 1);
        let cables = vec![
            SavedCable {
                from: "mg_tri".into(),
                to: "pwm_in".into(),
                color_idx: 1,
            },
            SavedCable {
                from: "sig_out".into(),
                to: "ext_in".into(),
                color_idx: 4,
            },
        ];
        store.set_cables(cables.clone());
        assert_eq!(store.generation(), 2);
        use nih_plug::params::persist::PersistentField;
        let json = <PersistedCables as PersistentField<'_, Vec<SavedCable>>>::map(&store, |v| {
            serde_json::to_string(v).expect("serialize cables")
        });
        let restored: Vec<SavedCable> =
            serde_json::from_str(&json).expect("deserialize cables");
        assert_eq!(restored, cables);
        // PersistentField::set bumps generation so the audio thread re-syncs on DAW reload.
        let target = PersistedCables::default();
        <PersistedCables as PersistentField<'_, Vec<SavedCable>>>::set(&target, restored);
        assert_eq!(target.generation(), 2);
        assert_eq!(target.snapshot(), cables);
    }

    #[test]
    fn all_factory_presets_valid_and_render_cleanly() {
        let _ = ms20::hi::precomputed::install(include_bytes!("../assets/ref_2026_11_23.bin"));
        let params = Ms20Params::default();
        let cal = Calibration::REFERENCE_2026_11_23;

        for preset in FACTORY_PRESETS {
            // Every knob/detent/switch ID must exist on Ms20Params.
            for &(id, val) in preset.knobs {
                assert!(
                    (0.0..=10.0).contains(&val),
                    "preset {:?} knob {id} out of range: {val}",
                    preset.name
                );
                let _ = params.normalized_by_id(id);
            }
            for &(id, det) in preset.detents {
                assert!(
                    (0..=3).contains(&det),
                    "preset {:?} detent {id} out of range: {det}",
                    preset.name
                );
                let _ = params.normalized_by_id(id);
            }
            for &(id, _) in preset.switches {
                let _ = params.normalized_by_id(id);
            }

            // Every cable must reference valid output -> input jack IDs.
            let mut patch = PatchMatrix::new();
            for &(a, b, _) in preset.cables {
                assert!(
                    patch.connect_ids(a, b),
                    "preset {:?} invalid cable {a} -> {b}",
                    preset.name
                );
            }

            // Build Panel directly from preset values and verify finite audio with 0 solver caps.
            let mut panel = Panel::default();
            let knob = |name: &str, def: f64| -> f64 {
                preset
                    .knobs
                    .iter()
                    .find(|&&(k, _)| k == name)
                    .map(|&(_, v)| (f64::from(v) / 10.0).clamp(0.0, 1.0))
                    .unwrap_or(def)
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
            panel.pulse_width = knob("pw", 0.5);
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
            panel.interval = knob("pitch", 0.5);
            panel.range_two = match det("scale2", 1) {
                0 => 8,
                1 => 4,
                2 => 2,
                _ => 1,
            };
            panel.master_tune = knob("tune", 0.5);
            panel.portamento = knob("porta", 0.0);
            panel.mixer_one = knob("lvl1", 0.7);
            panel.mixer_two = knob("lvl2", 0.3);
            panel.high_pass = Filter {
                cutoff: knob("hp_cut", 0.0),
                peak: knob("hp_peak", 0.2),
                modulation_depth: knob("hp_mg", 0.0),
                eg_depth: knob("hp_eg2", 0.0),
            };
            panel.low_pass = Filter {
                cutoff: knob("lp_cut", 0.68),
                peak: knob("lp_peak", 0.45),
                modulation_depth: knob("lp_mg", 0.0),
                eg_depth: knob("lp_eg2", 0.4),
            };
            panel.pitch_mg_depth = knob("fm_mg", 0.0);
            panel.pitch_eg_depth = knob("fm_eg1", 0.0);
            panel.mg_shape = knob("mg_wave", 0.5);
            panel.mg_rate = knob("mg_freq", 0.45);
            panel.eg1.delay = knob("eg1_delay", 0.0);
            panel.eg1.attack = knob("eg1_attack", 0.15);
            panel.eg1.release = knob("eg1_release", 0.25);
            panel.eg2.hold = knob("eg2_hold", 0.0);
            panel.eg2.attack = knob("eg2_attack", 0.05);
            panel.eg2.decay = knob("eg2_decay", 0.35);
            panel.eg2.sustain = knob("eg2_sustain", 0.75);
            panel.eg2.release = knob("eg2_release", 0.3);
            panel.volume = knob("volume", 0.7);

            let mut v = Voice::new(&panel, &cal, 48_000.0).expect("voice");
            if sw("ftype") {
                v.enable_rev2().expect("enable rev2");
            }
            v.set_switches(sw("sync"), sw("fm"), sw("ftype"));
            v.set_patch(patch);
            v.note_on(60);
            let mut peak = 0.0f64;
            for _ in 0..24000 {
                let y = v.step().expect("step");
                assert!(y.is_finite(), "preset {:?} non-finite sample", preset.name);
                peak = peak.max(y.abs());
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
