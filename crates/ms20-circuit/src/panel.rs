//! Controls and uncalibrated trims for the typed transcription. Pot settings are
//! electrical fractions; no mechanical taper curve or factory calibration is inferred.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveformOne {
    Noise,
    Pulse,
    Saw,
    Triangle,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveformTwo {
    Ring,
    Pulse,
    Square,
    Saw,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub cutoff: f64,
    pub peak: f64,
    pub eg_depth: f64,
    pub modulation_depth: f64,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            cutoff: 0.5,
            peak: 0.0,
            eg_depth: 0.0,
            modulation_depth: 0.0,
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Eg1 {
    pub delay: f64,
    pub attack: f64,
    pub release: f64,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Eg2 {
    pub hold: f64,
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub portamento: f64,
    pub master_tune: f64,
    pub interval: f64,
    /// Number of 100k ladder sections: 1/2/4/8 gives VCO1 4'/8'/16'/32'
    /// and VCO2 2'/4'/8'/16'. Highest range has an open contact.
    pub range_one: usize,
    pub range_two: usize,
    pub waveform_one: WaveformOne,
    pub waveform_two: WaveformTwo,
    pub pulse_width: f64,
    pub mixer_one: f64,
    pub mixer_two: f64,
    pub pitch_mg_depth: f64,
    pub pitch_eg_depth: f64,
    pub high_pass: Filter,
    pub low_pass: Filter,
    pub eg1: Eg1,
    pub eg2: Eg2,
    pub mg_rate: f64,
    pub mg_shape: f64,
    pub volume: f64,
    pub wheel: f64,
    pub button_pressed: bool,
    pub esp_gain: f64,
    pub esp_low_cut: f64,
    pub esp_high_cut: f64,
    pub esp_cv_adjust: f64,
    pub esp_threshold: f64,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            portamento: 0.0,
            master_tune: 0.5,
            interval: 0.5,
            range_one: 2,
            range_two: 4,
            waveform_one: WaveformOne::Saw,
            waveform_two: WaveformTwo::Saw,
            pulse_width: 0.0,
            mixer_one: 1.0,
            mixer_two: 1.0,
            pitch_mg_depth: 0.0,
            pitch_eg_depth: 0.0,
            high_pass: Filter::default(),
            low_pass: Filter::default(),
            eg1: Eg1::default(),
            eg2: Eg2::default(),
            mg_rate: 0.5,
            mg_shape: 0.5,
            volume: 0.5,
            wheel: 0.5,
            button_pressed: false,
            esp_gain: 0.5,
            esp_low_cut: 0.5,
            esp_high_cut: 0.5,
            esp_cv_adjust: 0.5,
            esp_threshold: 0.5,
        }
    }
}

/// Electrical trimmer fractions; defaults are the section 7 factory adjustments.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Trims {
    pub keyboard_ratio: f64,
    pub keyboard_null: f64,
    pub one_pitch: f64,
    pub one_null: f64,
    pub two_pitch: f64,
    pub two_null: f64,
    pub high_pass_cutoff: f64,
    pub low_pass_cutoff: f64,
    pub eg1_null: f64,
    pub sample_hold_null: f64,
    pub modulation_vca: f64,
    pub noise: f64,
    pub esp_null: f64,
    pub esp_frequency: f64,
    /// The KLM-307's PEAK gain semi-fixed resistors VR1 (high-pass) and VR2 (low-pass), as fractions of
    /// their 2.2K tracks (D93); absent from older saved trims, which read the middle.
    #[serde(default = "middle")]
    pub klm307_hp_peak: f64,
    #[serde(default = "middle")]
    pub klm307_lp_peak: f64,
    /// The KLM-307 build's FCA ADJ trims (the later KLM-127's VR7 and VR8), kept apart from the early
    /// filters' so one set of trims serves both FILTER TYPEs (D97); absent from older saved trims.
    #[serde(default = "middle")]
    pub klm307_hp_cutoff: f64,
    #[serde(default = "middle")]
    pub klm307_lp_cutoff: f64,
}
fn middle() -> f64 {
    0.5
}
impl Default for Trims {
    fn default() -> Self {
        Self::FACTORY
    }
}
impl Trims {
    /// D55's control/oscillator pitch solution; D37's filter positions await 7-4.
    /// Sections outside these procedures retain their midpoint positions.
    pub const FACTORY: Self = Self {
        keyboard_null: 0.482733340726496,
        one_pitch: 0.16177672336273563,
        one_null: 0.03423242149996813,
        two_pitch: 0.045931389071339764,
        two_null: 0.0853540621061285,
        high_pass_cutoff: 0.37928061707257466,
        low_pass_cutoff: 0.38037253712937785,
        ..Self::MIDPOINT
    };

    /// D86: the cutoff trims fitted to the hardware reference of 2026-11-06 (REV 1 filters'
    /// PEAK 7 resonances at marks 5 to 8), with R91 and R129 at 430 kΩ
    /// (`circuit::Build::REFERENCE_2026_11_06`); D97: the KLM-307's FCA ADJ trims with its 220K and
    /// 240K cutoff sums, and its PEAK trims (provisional). Other trims as `FACTORY`.
    pub const REFERENCE_2026_11_06: Self = Self {
        high_pass_cutoff: 0.4115,
        low_pass_cutoff: 0.4491,
        klm307_hp_cutoff: 0.360,
        klm307_lp_cutoff: 0.484,
        // Provisional (D97): fitted to PEAK 7 at marks 6 and 8 only, at the drawn drive; the next
        // session's PEAK takes refit them.
        klm307_hp_peak: 0.3,
        klm307_lp_peak: 0.4,
        ..Self::FACTORY
    };

    /// The hardware reference of 2026-11-23: D87's cutoff trims and D97's KLM-307 trims kept
    /// (the owner's decision 2: the CUTOFF pots take a measured taper instead).
    pub const REFERENCE_2026_11_23: Self = Self::REFERENCE_2026_11_06;

    /// The unadjusted instrument, and the starting point for re-derivation.
    pub const MIDPOINT: Self = Self {
        keyboard_ratio: 0.5,
        keyboard_null: 0.5,
        one_pitch: 0.5,
        one_null: 0.5,
        two_pitch: 0.5,
        two_null: 0.5,
        high_pass_cutoff: 0.5,
        low_pass_cutoff: 0.5,
        eg1_null: 0.5,
        sample_hold_null: 0.5,
        modulation_vca: 0.5,
        noise: 0.5,
        esp_null: 0.5,
        esp_frequency: 0.5,
        klm307_hp_peak: 0.5,
        klm307_lp_peak: 0.5,
        klm307_hp_cutoff: 0.5,
        klm307_lp_cutoff: 0.5,
    };
}
