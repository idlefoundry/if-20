//! Section gathering follows tr808-circuit. Unfilled sections fail explicitly.

pub mod power;
use crate::{
    Panel, Trims,
    part::{Part, Section},
};

pub fn section(section: Section, _panel: &Panel, _trims: &Trims) -> Result<Vec<Part>, String> {
    match section {
        Section::Power => Ok(power::parts(power::C23::Drawing)),
        _ => Err(format!(
            "{} has not been transcribed as typed parts",
            section.title()
        )),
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
