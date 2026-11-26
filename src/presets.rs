//! Classic Korg MS-20 starter presets (front-panel dial marks, switches, patchbay cables,
//! and Output / Voices / Stereo stage defaults).

use crate::params::{Ms20Params, SavedCable};
use nih_plug::prelude::*;

/// Output / Voices / Stereo stage configuration for a preset.
#[derive(Debug, Clone, Copy)]
pub struct OutputPreset {
    pub poly: bool,
    pub unison: bool,
    pub voices: i32,
    pub entropy: f32,       // 0..=1
    pub note_priority: i32, // 0=Low, 1=Last, 2=High
    pub retrigger: bool,
    pub doubled: bool,      // false=SCATTER, true=DOUBLE
    pub placement: i32,     // 0=EVEN, 1=CENTER
    pub spread: f32,        // 0..=1
    pub inner: f32,         // 0..=1
    pub double: f32,        // 0..=100 cents
    pub drive: f32,         // 0..=24 dB
    pub auto_gain: bool,
    pub level: f32,         // -30..=+12 dB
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
}

/// A complete MS-20 patch (knobs in panel units `0..=10` or detent `0..=3`, switches, cables, output stage).
#[derive(Debug, Clone)]
pub struct Preset {
    pub name: &'static str,
    pub category: &'static str,
    pub knobs: &'static [(&'static str, f32)],
    pub detents: &'static [(&'static str, i32)],
    pub switches: &'static [(&'static str, bool)],
    pub cables: &'static [(&'static str, &'static str, usize)],
    pub output: OutputPreset,
}

pub const FACTORY_PRESETS: &[Preset] = &[
    Preset {
        name: "Init Poly REV1",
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
        output: OutputPreset::POLY_DEFAULT,
    },
    Preset {
        name: "Korg35 Acid",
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
        output: OutputPreset {
            drive: 6.0,
            ..OutputPreset::MONO_PUNCH
        },
    },
    Preset {
        name: "REV2 OTA Lead",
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
        output: OutputPreset {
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
        },
    },
    Preset {
        name: "Hard Sync Rip",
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
    },
    Preset {
        name: "PWM Strings",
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
        output: OutputPreset {
            poly: true,
            unison: false,
            voices: 8,
            entropy: 0.14,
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
        },
    },
    Preset {
        name: "S&H Step Filt",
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
        output: OutputPreset {
            poly: true,
            unison: false,
            voices: 6,
            entropy: 0.10,
            note_priority: 1,
            retrigger: true,
            doubled: false,
            placement: 1,
            spread: 0.80,
            inner: 0.20,
            double: 15.0,
            drive: 2.0,
            auto_gain: true,
            level: 0.0,
        },
    },
    Preset {
        name: "Ring Mod FM",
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
            poly: true,
            unison: false,
            voices: 6,
            entropy: 0.08,
            note_priority: 1,
            retrigger: true,
            doubled: false,
            placement: 0,
            spread: 0.75,
            inner: 0.10,
            double: 15.0,
            drive: 2.0,
            auto_gain: true,
            level: 0.0,
        },
    },
    Preset {
        name: "Feedback Drone",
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
        output: OutputPreset {
            poly: false,
            unison: true,
            voices: 4,
            entropy: 0.10,
            note_priority: 0,
            retrigger: true,
            doubled: false,
            placement: 0,
            spread: 0.65,
            inner: 0.0,
            double: 15.0,
            drive: 6.0,
            auto_gain: true,
            level: 0.0,
        },
    },
];

fn set_id(params: &Ms20Params, setter: &ParamSetter<'_>, id: &str, norm: f32) {
    params.begin_gesture(setter, id);
    params.set_normalized(setter, id, norm.clamp(0.0, 1.0));
    params.end_gesture(setter, id);
}

/// Applies a [`Preset`] onto [`Ms20Params`] via a `ParamSetter` (UI / preset loader).
pub fn apply_preset(params: &Ms20Params, setter: &ParamSetter<'_>, preset: &Preset) {
    // Reset front-panel defaults so unspecified knobs never leak from the prior patch
    for id in [
        "pw", "porta", "pitch", "tune", "lvl1", "lvl2", "fm_mg", "fm_eg1", "hp_cut", "hp_peak",
        "hp_mg", "hp_eg2", "lp_cut", "lp_peak", "lp_mg", "lp_eg2", "mg_wave", "mg_freq",
        "eg1_delay", "eg1_attack", "eg1_release", "eg2_hold", "eg2_attack", "eg2_decay",
        "eg2_sustain", "eg2_release", "volume", "esp_level", "esp_low", "esp_high", "esp_cv",
        "esp_thr",
    ] {
        set_id(params, setter, id, params.default_normalized_by_id(id));
    }
    for (id, val) in preset.knobs {
        set_id(params, setter, id, val / 10.0);
    }
    for (id, det) in preset.detents {
        set_id(params, setter, id, *det as f32 / 3.0);
    }
    for (id, on) in preset.switches {
        set_id(params, setter, id, if *on { 1.0 } else { 0.0 });
    }
    // Output / Voices / Stereo stage
    let o = preset.output;
    set_id(params, setter, "poly", if o.poly { 1.0 } else { 0.0 });
    set_id(params, setter, "unison", if o.unison { 1.0 } else { 0.0 });
    set_id(params, setter, "voices", (o.voices - 2) as f32 / 8.0);
    set_id(params, setter, "entropy", o.entropy);
    set_id(params, setter, "note_priority", o.note_priority as f32 / 2.0);
    set_id(params, setter, "retrigger", if o.retrigger { 1.0 } else { 0.0 });
    set_id(params, setter, "doubled", if o.doubled { 1.0 } else { 0.0 });
    set_id(params, setter, "placement", o.placement as f32);
    set_id(params, setter, "spread", o.spread);
    set_id(params, setter, "inner", o.inner);
    set_id(params, setter, "double", o.double / 100.0);
    set_id(params, setter, "drive", o.drive / 24.0);
    set_id(params, setter, "auto_gain", if o.auto_gain { 1.0 } else { 0.0 });
    set_id(params, setter, "level", (o.level + 30.0) / 42.0);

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

    // LFO connections and LFO slot parameters belong to the preset (CA-72 workflow):
    // switching presets clears prior user LFO routings and resets LFO generators cleanly.
    let def_lfo = crate::lfo::LfoSettings::default();
    for k in 0..crate::lfo::LFOS {
        params.lfo_slot(k).apply_settings(setter, &def_lfo);
    }
    params.lfo_patch.patch.clear_all();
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
    fn all_factory_presets_render_finite_audio_with_zero_caps() {
        let cal = Calibration::REFERENCE_2026_11_23;
        for preset in FACTORY_PRESETS {
            let cables = PersistedCables::default();
            cables.set_cables(
                preset
                    .cables
                    .iter()
                    .map(|&(a, b, c)| SavedCable {
                        from: a.to_string(),
                        to: b.to_string(),
                        color_idx: c,
                    })
                    .collect(),
            );
            let mut patch = PatchMatrix::new();
            for sc in cables.snapshot() {
                patch.connect_ids(&sc.from, &sc.to);
            }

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
