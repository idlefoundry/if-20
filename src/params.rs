use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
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
#[derive(Debug)]
pub struct PersistedCables {
    cables: Mutex<Vec<SavedCable>>,
    gen: AtomicU64,
}

impl Default for PersistedCables {
    fn default() -> Self {
        Self {
            cables: Mutex::new(Vec::new()),
            gen: AtomicU64::new(1),
        }
    }
}

impl PersistedCables {
    pub fn generation(&self) -> u64 {
        self.gen.load(Ordering::Acquire)
    }

    pub fn set_cables(&self, next: Vec<SavedCable>) {
        if let Ok(mut g) = self.cables.lock() {
            if *g != next {
                *g = next;
                self.gen.fetch_add(1, Ordering::Release);
            }
        }
    }

    pub fn snapshot(&self) -> Vec<SavedCable> {
        self.cables
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Non-blocking snapshot for the audio thread (`try_lock` only on generation bump).
    pub fn try_snapshot(&self) -> Option<Vec<SavedCable>> {
        self.cables.try_lock().ok().map(|g| g.clone())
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

    // Slide switches
    #[id = "sync"]
    pub sync: BoolParam,
    #[id = "fm"]
    pub fm: BoolParam,
    #[id = "ftype"]
    pub ftype: BoolParam,

    // Persisted non-automatable UI & patchbay state (saved/restored with DAW project state)
    #[persist = "cables"]
    pub cables: PersistedCables,
    #[persist = "editor_width"]
    pub editor_width: Arc<AtomicU32>,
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

fn det4(name: &str, default: i32) -> IntParam {
    IntParam::new(name, default, IntRange::Linear { min: 0, max: 3 })
}

impl Default for Ms20Params {
    fn default() -> Self {
        Self {
            wave1: det4("VCO 1 Waveform", 1),
            pw: dial("VCO 1 Pulse Width", 5.0),
            scale1: det4("VCO 1 Scale", 2),
            porta: dial("Portamento Time", 0.0),
            wave2: det4("VCO 2 Waveform", 0),
            pitch: dial("VCO 2 Pitch", 5.0),
            scale2: det4("VCO 2 Scale", 1),
            tune: dial("Master Tune", 5.0),
            lvl1: dial("VCO 1 Level", 7.0),
            lvl2: dial("VCO 2 Level", 3.0),
            fm_mg: dial("Freq Mod MG/T.EXT", 0.0),
            fm_eg1: dial("Freq Mod EG1/EXT", 0.0),
            hp_cut: dial("HPF Cutoff Frequency", 0.0),
            hp_peak: dial("HPF Peak", 2.0),
            hp_mg: dial("HPF Mod MG/T.EXT", 0.0),
            hp_eg2: dial("HPF Mod EG2/EXT", 0.0),
            lp_cut: dial("LPF Cutoff Frequency", 6.8),
            lp_peak: dial("LPF Peak", 4.5),
            lp_mg: dial("LPF Mod MG/T.EXT", 0.0),
            lp_eg2: dial("LPF Mod EG2/EXT", 4.0),
            mg_wave: dial("MG Waveform", 5.0),
            mg_freq: dial("MG Frequency", 4.2),
            eg1_delay: dial("EG1 Delay Time", 0.0),
            eg1_attack: dial("EG1 Attack Time", 1.5),
            eg1_release: dial("EG1 Release Time", 2.5),
            eg2_hold: dial("EG2 Hold Time", 0.0),
            eg2_attack: dial("EG2 Attack Time", 0.5),
            eg2_decay: dial("EG2 Decay Time", 3.5),
            eg2_sustain: dial("EG2 Sustain Level", 7.5),
            eg2_release: dial("EG2 Release Time", 3.0),
            volume: dial("Volume", 7.0),
            esp_level: dial("ESP Signal Level", 0.0),
            esp_low: dial("ESP Low Cut Freq", 0.0),
            esp_high: dial("ESP High Cut Freq", 10.0),
            esp_cv: dial("ESP CV Adjust", 5.0),
            esp_thr: dial("ESP Threshold Level", 5.0),
            sync: BoolParam::new("Sync VCO 1 -> 2", false),
            fm: BoolParam::new("FM VCO 1 -> 2", false),
            ftype: BoolParam::new("Filter Type REV 2", false),
            cables: PersistedCables::default(),
            editor_width: Arc::new(AtomicU32::new(crate::editor::DEFAULT_LOGICAL_W)),
        }
    }
}

impl Ms20Params {
    pub fn normalized_by_id(&self, id: &str) -> f32 {
        match id {
            "wave1" => self.wave1.modulated_normalized_value(),
            "pw" => self.pw.modulated_normalized_value(),
            "scale1" => self.scale1.modulated_normalized_value(),
            "porta" => self.porta.modulated_normalized_value(),
            "wave2" => self.wave2.modulated_normalized_value(),
            "pitch" => self.pitch.modulated_normalized_value(),
            "scale2" => self.scale2.modulated_normalized_value(),
            "tune" => self.tune.modulated_normalized_value(),
            "lvl1" => self.lvl1.modulated_normalized_value(),
            "lvl2" => self.lvl2.modulated_normalized_value(),
            "fm_mg" => self.fm_mg.modulated_normalized_value(),
            "fm_eg1" => self.fm_eg1.modulated_normalized_value(),
            "hp_cut" => self.hp_cut.modulated_normalized_value(),
            "hp_peak" => self.hp_peak.modulated_normalized_value(),
            "hp_mg" => self.hp_mg.modulated_normalized_value(),
            "hp_eg2" => self.hp_eg2.modulated_normalized_value(),
            "lp_cut" => self.lp_cut.modulated_normalized_value(),
            "lp_peak" => self.lp_peak.modulated_normalized_value(),
            "lp_mg" => self.lp_mg.modulated_normalized_value(),
            "lp_eg2" => self.lp_eg2.modulated_normalized_value(),
            "mg_wave" => self.mg_wave.modulated_normalized_value(),
            "mg_freq" => self.mg_freq.modulated_normalized_value(),
            "eg1_delay" => self.eg1_delay.modulated_normalized_value(),
            "eg1_attack" => self.eg1_attack.modulated_normalized_value(),
            "eg1_release" => self.eg1_release.modulated_normalized_value(),
            "eg2_hold" => self.eg2_hold.modulated_normalized_value(),
            "eg2_attack" => self.eg2_attack.modulated_normalized_value(),
            "eg2_decay" => self.eg2_decay.modulated_normalized_value(),
            "eg2_sustain" => self.eg2_sustain.modulated_normalized_value(),
            "eg2_release" => self.eg2_release.modulated_normalized_value(),
            "volume" => self.volume.modulated_normalized_value(),
            "esp_level" => self.esp_level.modulated_normalized_value(),
            "esp_low" => self.esp_low.modulated_normalized_value(),
            "esp_high" => self.esp_high.modulated_normalized_value(),
            "esp_cv" => self.esp_cv.modulated_normalized_value(),
            "esp_thr" => self.esp_thr.modulated_normalized_value(),
            "sync" => self.sync.modulated_normalized_value(),
            "fm" => self.fm.modulated_normalized_value(),
            "ftype" => self.ftype.modulated_normalized_value(),
            _ => 0.0,
        }
    }

    pub fn default_normalized_by_id(&self, id: &str) -> f32 {
        match id {
            "wave1" => self.wave1.default_normalized_value(),
            "pw" => self.pw.default_normalized_value(),
            "scale1" => self.scale1.default_normalized_value(),
            "porta" => self.porta.default_normalized_value(),
            "wave2" => self.wave2.default_normalized_value(),
            "pitch" => self.pitch.default_normalized_value(),
            "scale2" => self.scale2.default_normalized_value(),
            "tune" => self.tune.default_normalized_value(),
            "lvl1" => self.lvl1.default_normalized_value(),
            "lvl2" => self.lvl2.default_normalized_value(),
            "fm_mg" => self.fm_mg.default_normalized_value(),
            "fm_eg1" => self.fm_eg1.default_normalized_value(),
            "hp_cut" => self.hp_cut.default_normalized_value(),
            "hp_peak" => self.hp_peak.default_normalized_value(),
            "hp_mg" => self.hp_mg.default_normalized_value(),
            "hp_eg2" => self.hp_eg2.default_normalized_value(),
            "lp_cut" => self.lp_cut.default_normalized_value(),
            "lp_peak" => self.lp_peak.default_normalized_value(),
            "lp_mg" => self.lp_mg.default_normalized_value(),
            "lp_eg2" => self.lp_eg2.default_normalized_value(),
            "mg_wave" => self.mg_wave.default_normalized_value(),
            "mg_freq" => self.mg_freq.default_normalized_value(),
            "eg1_delay" => self.eg1_delay.default_normalized_value(),
            "eg1_attack" => self.eg1_attack.default_normalized_value(),
            "eg1_release" => self.eg1_release.default_normalized_value(),
            "eg2_hold" => self.eg2_hold.default_normalized_value(),
            "eg2_attack" => self.eg2_attack.default_normalized_value(),
            "eg2_decay" => self.eg2_decay.default_normalized_value(),
            "eg2_sustain" => self.eg2_sustain.default_normalized_value(),
            "eg2_release" => self.eg2_release.default_normalized_value(),
            "volume" => self.volume.default_normalized_value(),
            "esp_level" => self.esp_level.default_normalized_value(),
            "esp_low" => self.esp_low.default_normalized_value(),
            "esp_high" => self.esp_high.default_normalized_value(),
            "esp_cv" => self.esp_cv.default_normalized_value(),
            "esp_thr" => self.esp_thr.default_normalized_value(),
            "sync" => self.sync.default_normalized_value(),
            "fm" => self.fm.default_normalized_value(),
            "ftype" => self.ftype.default_normalized_value(),
            _ => 0.0,
        }
    }

    pub fn begin_gesture(&self, setter: &ParamSetter<'_>, id: &str) {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.begin_set_parameter(&self.$f),)* _ => {} } } }
        go!(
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
            ftype
        );
    }

    pub fn set_normalized(&self, setter: &ParamSetter<'_>, id: &str, v: f32) {
        let v = v.clamp(0.0, 1.0);
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.set_parameter_normalized(&self.$f, v),)* _ => {} } } }
        go!(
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
            ftype
        );
    }

    pub fn end_gesture(&self, setter: &ParamSetter<'_>, id: &str) {
        macro_rules! go { ($($f:ident),* $(,)?) => { match id { $(stringify!($f) => setter.end_set_parameter(&self.$f),)* _ => {} } } }
        go!(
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
            ftype
        );
    }
}
