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

pub fn section(section: Section, panel: &Panel, trims: &Trims) -> Result<Vec<Part>, String> {
    match section {
        Section::Power => Ok(power::parts(power::C23::Drawing)),
        Section::Keyboard => Ok(keyboard::parts(panel, trims)),
        Section::Vco1 => Ok(vco1::parts(panel, trims)),
        Section::Vco2 => Ok(vco2::parts(panel, trims)),
        Section::Ring => Ok(ring::parts()),
        Section::Mixer => Ok(mixer::parts(panel)),
        Section::TotalModulation => Ok(total::parts(panel)),
        Section::HighPass => Ok(hp::parts(panel, trims)),
        Section::LowPass => Ok(lp::parts(panel, trims)),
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
    let mut result = Vec::new();
    for (i, &s) in sections.iter().enumerate() {
        if sections[..i].contains(&s) {
            return Err(format!("duplicate section {}", s.id()));
        }
        result.extend(section(s, panel, trims)?);
    }
    Ok(result)
}
/// Ideal rails for the voice only (D4 and D11). The supply bench never adds these.
pub const RAILS: [(&str, f64); 3] = [("vp", 15.0), ("vn", -15.0), ("raw", 18.0)];
