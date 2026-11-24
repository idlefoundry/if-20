//! The panel's controls, each named by the part it turns, and the conversion of a dial mark to that
//! pot's electrical fraction through the chosen build's taper (`part::Taper`; a measured law on a
//! calibrated build's `circuit::Tapers`). Moved here from `ms20-lab`'s `patches`, which re-exports
//! it, so the real-time crate converts marks through the same code without the lab's ngspice.
use crate::{
    Panel, Trims,
    circuit::{self, Build},
    part::{Kind, Section, Taper},
};
use serde::{Deserialize, Serialize};

/// The drawing gives a taper letter, not a curve. Proposed A28 uses this
/// explicitly generic two-decade curve only for manual mechanical positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioLaw {
    GenericTwoDecades,
}
impl AudioLaw {
    pub fn fraction(self, position: f64) -> Result<f64, String> {
        if !position.is_finite() || !(0.0..=10.0).contains(&position) {
            return Err("drawn position must be finite and in 0..=10".into());
        }
        Ok((10_f64.powf(2.0 * position / 10.0) - 1.0) / 99.0)
    }
    /// Assumed Japanese C convention: the complement of the reflected A curve.
    /// The two-decade shape is generic, not a measured Korg track (panel.md).
    pub fn reverse_fraction(self, position: f64) -> Result<f64, String> {
        Ok(1.0 - self.fraction(10.0 - position)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
    Portamento,
    MasterTune,
    Interval,
    PulseWidth,
    MixerOne,
    MixerTwo,
    PitchMg,
    PitchEg,
    HpCutoff,
    HpPeak,
    HpMg,
    HpEg,
    LpCutoff,
    LpPeak,
    LpMg,
    LpEg,
    Eg1Delay,
    Eg1Attack,
    Eg1Release,
    Eg2Hold,
    Eg2Attack,
    Eg2Decay,
    Eg2Sustain,
    Eg2Release,
    MgRate,
    MgShape,
    Volume,
    Wheel,
    EspGain,
    EspLowCut,
    EspHighCut,
    EspCvAdjust,
    EspThreshold,
}
impl Control {
    pub const ALL: [Self; 33] = [
        Self::Portamento,
        Self::MasterTune,
        Self::Interval,
        Self::PulseWidth,
        Self::MixerOne,
        Self::MixerTwo,
        Self::PitchMg,
        Self::PitchEg,
        Self::HpCutoff,
        Self::HpPeak,
        Self::HpMg,
        Self::HpEg,
        Self::LpCutoff,
        Self::LpPeak,
        Self::LpMg,
        Self::LpEg,
        Self::Eg1Delay,
        Self::Eg1Attack,
        Self::Eg1Release,
        Self::Eg2Hold,
        Self::Eg2Attack,
        Self::Eg2Decay,
        Self::Eg2Sustain,
        Self::Eg2Release,
        Self::MgRate,
        Self::MgShape,
        Self::Volume,
        Self::Wheel,
        Self::EspGain,
        Self::EspLowCut,
        Self::EspHighCut,
        Self::EspCvAdjust,
        Self::EspThreshold,
    ];
    /// Read the chosen build's printed taper; the control map names parts, never curves.
    pub fn taper(self, build: Build) -> Result<Taper, String> {
        use Section::*;
        let (section, id) = match self {
            Self::Portamento => (Keyboard, "VR10"),
            Self::MasterTune => (TotalModulation, "VR11"),
            Self::Interval => (Vco2, "VR2.PITCH"),
            Self::PulseWidth => (Vco1, "VR9"),
            Self::MixerOne => (Mixer, "VR13"),
            Self::MixerTwo => (Mixer, "VR14"),
            Self::PitchMg => (TotalModulation, "VR15"),
            Self::PitchEg => (TotalModulation, "VR16"),
            Self::HpCutoff => (HighPass, "VR20"),
            Self::HpPeak => (HighPass, "VR19"),
            Self::HpMg => (HighPass, "VR18"),
            Self::HpEg => (HighPass, "VR17"),
            Self::LpCutoff => (LowPass, "VR21"),
            Self::LpPeak => (LowPass, "VR22"),
            Self::LpMg => (LowPass, "VR23"),
            Self::LpEg => (LowPass, "VR24"),
            Self::Eg1Delay => (Eg1, "VR27"),
            Self::Eg1Attack => (Eg1, "VR28"),
            Self::Eg1Release => (Eg1, "VR29"),
            Self::Eg2Hold => (Eg2, "VR34"),
            Self::Eg2Attack => (Eg2, "VR33"),
            Self::Eg2Decay => (Eg2, "VR32"),
            Self::Eg2Sustain => (Eg2, "VR31.SUSTAIN"),
            Self::Eg2Release => (Eg2, "VR31.RELEASE"),
            Self::MgRate => (ModulationGenerator, "VR25"),
            Self::MgShape => (ModulationGenerator, "VR26"),
            Self::Volume => (VcaOutput, "VOLUME_UNNUMBERED"),
            Self::Wheel => (Wheel, "WHEEL.lower"),
            Self::EspGain => (ExternalSignalProcessor, "VR7"),
            Self::EspLowCut => (ExternalSignalProcessor, "VR6.hp_ground"),
            Self::EspHighCut => (ExternalSignalProcessor, "VR5.one_first"),
            Self::EspCvAdjust => (ExternalSignalProcessor, "VR4"),
            Self::EspThreshold => (ExternalSignalProcessor, "VR2"),
        };
        let parts = circuit::section_with(section, &Panel::default(), &Trims::default(), build)?;
        let part = parts
            .iter()
            .find(|p| p.refdes == id && p.instance.is_empty())
            .ok_or_else(|| format!("missing control {section:?} {id}"))?;
        match part.kind {
            Kind::Pot { taper, .. } | Kind::Rheostat { taper, .. } => Ok(taper),
            _ => Err(format!("{section:?} {id} is not a panel track")),
        }
    }
    pub fn is_audio(self) -> bool {
        self.taper(Build::DRAWING).expect("typed panel control") == Taper::A
    }
    pub fn electrical(self, position: f64, law: AudioLaw) -> Result<f64, String> {
        self.electrical_with(position, law, Build::DRAWING)
    }
    pub fn electrical_with(
        self,
        position: f64,
        law: AudioLaw,
        build: Build,
    ) -> Result<f64, String> {
        let bipolar = matches!(self, Self::MasterTune | Self::Interval);
        if !position.is_finite()
            || if bipolar {
                !(-5.0..=5.0).contains(&position)
            } else {
                !(0.0..=10.0).contains(&position)
            }
        {
            return Err(format!("invalid drawn position for {self:?}"));
        }
        let dial = if bipolar { position + 5.0 } else { position };
        match self.taper(build)? {
            Taper::A => law.fraction(dial),
            Taper::B => Ok(dial / 10.0),
            Taper::C => law.reverse_fraction(dial),
            // A measured law (a calibrated build's `circuit::Tapers`) replaces the generic curve.
            Taper::Measured(measured) => measured.fraction(dial),
        }
    }
    /// The control's field of `p`: its electrical fraction in a panel, or its mark in a panel of
    /// marks ([`electrical_panel`]).
    pub fn get(self, p: &Panel) -> f64 {
        match self {
            Self::Portamento => p.portamento,
            Self::MasterTune => p.master_tune,
            Self::Interval => p.interval,
            Self::PulseWidth => p.pulse_width,
            Self::MixerOne => p.mixer_one,
            Self::MixerTwo => p.mixer_two,
            Self::PitchMg => p.pitch_mg_depth,
            Self::PitchEg => p.pitch_eg_depth,
            Self::HpCutoff => p.high_pass.cutoff,
            Self::HpPeak => p.high_pass.peak,
            Self::HpMg => p.high_pass.modulation_depth,
            Self::HpEg => p.high_pass.eg_depth,
            Self::LpCutoff => p.low_pass.cutoff,
            Self::LpPeak => p.low_pass.peak,
            Self::LpMg => p.low_pass.modulation_depth,
            Self::LpEg => p.low_pass.eg_depth,
            Self::Eg1Delay => p.eg1.delay,
            Self::Eg1Attack => p.eg1.attack,
            Self::Eg1Release => p.eg1.release,
            Self::Eg2Hold => p.eg2.hold,
            Self::Eg2Attack => p.eg2.attack,
            Self::Eg2Decay => p.eg2.decay,
            Self::Eg2Sustain => p.eg2.sustain,
            Self::Eg2Release => p.eg2.release,
            Self::MgRate => p.mg_rate,
            Self::MgShape => p.mg_shape,
            Self::Volume => p.volume,
            Self::Wheel => p.wheel,
            Self::EspGain => p.esp_gain,
            Self::EspLowCut => p.esp_low_cut,
            Self::EspHighCut => p.esp_high_cut,
            Self::EspCvAdjust => p.esp_cv_adjust,
            Self::EspThreshold => p.esp_threshold,
        }
    }
    pub fn set_electrical(self, p: &mut Panel, fraction: f64) -> Result<(), String> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err("electrical fraction must be finite and in 0..=1".into());
        }
        match self {
            Self::Portamento => p.portamento = fraction,
            Self::MasterTune => p.master_tune = fraction,
            Self::Interval => p.interval = fraction,
            Self::PulseWidth => p.pulse_width = fraction,
            Self::MixerOne => p.mixer_one = fraction,
            Self::MixerTwo => p.mixer_two = fraction,
            Self::PitchMg => p.pitch_mg_depth = fraction,
            Self::PitchEg => p.pitch_eg_depth = fraction,
            Self::HpCutoff => p.high_pass.cutoff = fraction,
            Self::HpPeak => p.high_pass.peak = fraction,
            Self::HpMg => p.high_pass.modulation_depth = fraction,
            Self::HpEg => p.high_pass.eg_depth = fraction,
            Self::LpCutoff => p.low_pass.cutoff = fraction,
            Self::LpPeak => p.low_pass.peak = fraction,
            Self::LpMg => p.low_pass.modulation_depth = fraction,
            Self::LpEg => p.low_pass.eg_depth = fraction,
            Self::Eg1Delay => p.eg1.delay = fraction,
            Self::Eg1Attack => p.eg1.attack = fraction,
            Self::Eg1Release => p.eg1.release = fraction,
            Self::Eg2Hold => p.eg2.hold = fraction,
            Self::Eg2Attack => p.eg2.attack = fraction,
            Self::Eg2Decay => p.eg2.decay = fraction,
            Self::Eg2Sustain => p.eg2.sustain = fraction,
            Self::Eg2Release => p.eg2.release = fraction,
            Self::MgRate => p.mg_rate = fraction,
            Self::MgShape => p.mg_shape = fraction,
            Self::Volume => p.volume = fraction,
            Self::Wheel => p.wheel = fraction,
            Self::EspGain => p.esp_gain = fraction,
            Self::EspLowCut => p.esp_low_cut = fraction,
            Self::EspHighCut => p.esp_high_cut = fraction,
            Self::EspCvAdjust => p.esp_cv_adjust = fraction,
            Self::EspThreshold => p.esp_threshold = fraction,
        }
        Ok(())
    }
}

/// A panel of dial marks turned into the panel of electrical fractions the circuit takes, each pot
/// through `build`'s taper ([`Control::electrical_with`]): in `marks` every pot field holds its dial
/// mark, 0 to 10 (MASTER TUNE and VCO 2 PITCH, the bipolar ones, -5 to 5); the ranges, waveforms and
/// the button are copied. Builds each control's section to read its taper: not for the audio thread.
pub fn electrical_panel(marks: &Panel, law: AudioLaw, build: Build) -> Result<Panel, String> {
    let mut p = *marks;
    for c in Control::ALL {
        let fraction = c.electrical_with(c.get(marks), law, build)?;
        c.set_electrical(&mut p, fraction)?;
    }
    Ok(p)
}
