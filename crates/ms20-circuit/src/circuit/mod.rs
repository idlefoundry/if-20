//! Section gathering follows tr808-circuit. Unfilled sections fail explicitly.

pub mod eg1;
pub mod eg2;
pub mod esp;
pub mod hp;
pub mod keyboard;
mod korg35;
pub mod lp;
pub mod mg;
pub mod mixer;
pub mod modulation_vca;
pub mod noise;
pub mod power;
pub mod ring;
pub mod sample_hold;
pub mod total;
pub mod vca;
pub mod vco1;
pub mod vco2;
pub mod wheel;
use crate::{
    Panel, Trims,
    part::{Part, Section},
};
use serde::{Deserialize, Serialize};

/// The cutoff knob's summing resistor in each filter (R91 high-pass, R129 low-pass).
/// The drawing prints 470 kΩ; D86 fits 430 kΩ to the hardware reference's steeper dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CutoffSum {
    #[default]
    Drawing,
    Reference20261106,
}
impl CutoffSum {
    pub fn ohms(self) -> f64 {
        match self {
            Self::Drawing => 470000.0,
            Self::Reference20261106 => 430000.0,
        }
    }
}

/// Recorded departures from the drawing. `DRAWING` is the transcription (D79's benchmark) and the
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Build {
    pub cutoff_sum: CutoffSum,
}
impl Build {
    pub const DRAWING: Self = Self {
        cutoff_sum: CutoffSum::Drawing,
    };
    /// D86: the hardware reference of 2026-11-06; pair with `Trims::REFERENCE_2026_11_06`.
    pub const REFERENCE_2026_11_06: Self = Self {
        cutoff_sum: CutoffSum::Reference20261106,
    };
}

pub fn section(section: Section, panel: &Panel, trims: &Trims) -> Result<Vec<Part>, String> {
    section_with(section, panel, trims, Build::DRAWING)
}
pub fn section_with(
    section: Section,
    panel: &Panel,
    trims: &Trims,
    build: Build,
) -> Result<Vec<Part>, String> {
    match section {
        Section::Power => Ok(power::parts(power::C23::Drawing)),
        Section::Keyboard => Ok(keyboard::parts(panel, trims)),
        Section::Vco1 => Ok(vco1::parts(panel, trims)),
        Section::Vco2 => Ok(vco2::parts(panel, trims)),
        Section::Ring => Ok(ring::parts()),
        Section::Mixer => Ok(mixer::parts(panel)),
        Section::TotalModulation => Ok(total::parts(panel)),
        Section::HighPass => Ok(hp::parts(panel, trims, build.cutoff_sum)),
        Section::LowPass => Ok(lp::parts(panel, trims, build.cutoff_sum)),
        Section::VcaOutput => Ok(vca::parts(panel)),
        Section::Eg1 => Ok(eg1::parts(panel)),
        Section::Eg2 => Ok(eg2::parts(panel)),
        Section::ModulationGenerator => Ok(mg::parts(panel)),
        Section::Noise => Ok(noise::parts(trims)),
        Section::SampleHold => Ok(sample_hold::parts(trims)),
        Section::ModulationVca => Ok(modulation_vca::parts(trims)),
        Section::Wheel => Ok(wheel::parts(panel)),
        Section::ExternalSignalProcessor => Ok(esp::parts(panel, trims, esp::C5::Drawing)),
    }
}
pub fn parts(sections: &[Section], panel: &Panel, trims: &Trims) -> Result<Vec<Part>, String> {
    parts_with(sections, panel, trims, Build::DRAWING)
}
pub fn parts_with(
    sections: &[Section],
    panel: &Panel,
    trims: &Trims,
    build: Build,
) -> Result<Vec<Part>, String> {
    let mut result = Vec::new();
    for (i, &s) in sections.iter().enumerate() {
        if sections[..i].contains(&s) {
            return Err(format!("duplicate section {}", s.id()));
        }
        result.extend(section_with(s, panel, trims, build)?);
    }
    Ok(result)
}
/// Ideal rails for the voice only (D4 and D11). The supply bench never adds these.
pub const RAILS: [(&str, f64); 3] = [("vp", 15.0), ("vn", -15.0), ("raw", 18.0)];
