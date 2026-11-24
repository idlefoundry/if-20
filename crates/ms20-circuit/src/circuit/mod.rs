//! Section gathering follows tr808-circuit. Unfilled sections fail explicitly.

pub mod eg1;
pub mod eg2;
pub mod esp;
pub mod hp;
pub mod keyboard;
pub mod klm307;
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
    part::{MeasuredLaw, Part, Section, Taper},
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

/// VCO 2's pulse threshold, IC6's divider R70 over R69. The drawing prints R69 22 kΩ, which leaves the
/// threshold 54 mV under the saw's peak, so the drawn pulse never forms; D89 fits 20 kΩ to the hardware
/// reference's pulse (about 5 % wide). The reference of 2026-11-23 refits it at five pitches, read as
/// its analysis reads the duty (the harmonics through the measured open path): 19.8 kΩ (E192). The
/// measured duty's rise with pitch is that reading's, not the comparator's, so no slew is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Vco2Pulse {
    #[default]
    Drawing,
    Reference20261106,
    Reference20261123,
}
impl Vco2Pulse {
    pub fn r69_ohms(self) -> f64 {
        match self {
            Self::Drawing => 22000.0,
            Self::Reference20261106 => 20000.0,
            Self::Reference20261123 => 19800.0,
        }
    }
}

/// VCO 2's saw on its way to SW-4. The drawing connects it directly; the hardware reference's saw is as
/// loud as VCO 1's, which reaches its level pot through R4 (100 kΩ), so D90 adds the same 100 kΩ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Vco2Saw {
    #[default]
    Drawing,
    Reference20261106,
}
impl Vco2Saw {
    pub fn series_ohms(self) -> Option<f64> {
        match self {
            Self::Drawing => None,
            Self::Reference20261106 => Some(100000.0),
        }
    }
}

/// Which production's filters: the early Korg35 pair (the transcription, D3) or the later KLM-307's
/// LM13600 pair (FILTER TYPE REV 2 on the hardware reference, D93).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Filters {
    #[default]
    Korg35,
    Klm307,
}

/// The KLM-307's cutoff sum resistor (the later KLM-127's 270K into node 5 and node 9). The hardware
/// reference's REV 2 dial is steeper, as its REV 1 dial is (D86); D97 fits 220K (high-pass) and 240K
/// (low-pass), both E24.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Klm307CutoffSum {
    #[default]
    Drawing,
    Reference20261106,
}
impl Klm307CutoffSum {
    pub fn ohms(self, high_pass: bool) -> f64 {
        match (self, high_pass) {
            (Self::Drawing, _) => 270000.0,
            (Self::Reference20261106, true) => 220000.0,
            (Self::Reference20261106, false) => 240000.0,
        }
    }
}

/// Which production's VCA: the early Q19 stage (the transcription) or the KLM-307's 2SC945 pair (D97,
/// a switch beside FILTER TYPE: whether the hardware reference's FILTER TYPE also moves it is unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Vca {
    #[default]
    Early,
    Klm307,
}

/// PINK's single pole, C2 across R28 (220 kΩ) at IC4.a (`docs/circuit/noise.md`). The drawing prints
/// 22 nF, a pole at 32.9 Hz; the hardware reference of 2026-11-23 measures 38.6 Hz, which 18.7 nF (E48)
/// gives in ngspice (38.68 Hz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PinkPole {
    #[default]
    Drawing,
    Reference20261123,
}
impl PinkPole {
    pub fn c2_farads(self) -> f64 {
        match self {
            // As the drawing's transcription wrote it (22.0 * N), so its netlist is unchanged.
            Self::Drawing => 22.0 * crate::part::N,
            Self::Reference20261123 => 18.7e-9,
        }
    }
}

/// EG2's attack threshold (D91 option (b)): Q21's base sums EG2's buffer through R181, -15 V through
/// R176 (150 kΩ) and the attack gate through R182 (100 kΩ). The drawing prints R181 43 kΩ, which ends
/// a slow attack at 5.25 V in ngspice; the hardware reference of 2026-11-23 ends it at 4.80 to 4.84 V
/// unloaded, which R181 at 39 kΩ (E24) gives (4.81 to 4.84 V). D35's R169 (4.3 kΩ) is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Eg2Threshold {
    #[default]
    Drawing,
    Reference20261123,
}
impl Eg2Threshold {
    pub fn r181_ohms(self) -> f64 {
        match self {
            Self::Drawing => 43000.0,
            Self::Reference20261123 => 39000.0,
        }
    }
}

/// The panel pots' tapers: the drawing's printed letters, or the knob laws measured on the hardware
/// reference of 2026-11-23 (`part::MeasuredLaw`). A taper is metadata for converting a dial mark to
/// the pot's electrical fraction; it never changes a netlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tapers {
    #[default]
    Drawing,
    Reference20261123,
}
impl Tapers {
    /// The taper of a pot printed `drawn` whose measured law is `law`.
    pub fn pick(self, drawn: Taper, law: MeasuredLaw) -> Taper {
        match self {
            Self::Drawing => drawn,
            Self::Reference20261123 => Taper::Measured(law),
        }
    }
}

/// Recorded departures from the drawing. `DRAWING` is the transcription (D79's benchmark) and the
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Build {
    pub cutoff_sum: CutoffSum,
    #[serde(default)]
    pub vco2_pulse: Vco2Pulse,
    #[serde(default)]
    pub vco2_saw: Vco2Saw,
    #[serde(default)]
    pub filters: Filters,
    #[serde(default)]
    pub klm307_cutoff_sum: Klm307CutoffSum,
    #[serde(default)]
    pub vca: Vca,
    #[serde(default)]
    pub tapers: Tapers,
    #[serde(default)]
    pub pink: PinkPole,
    #[serde(default)]
    pub eg2_threshold: Eg2Threshold,
}
impl Build {
    pub const DRAWING: Self = Self {
        cutoff_sum: CutoffSum::Drawing,
        vco2_pulse: Vco2Pulse::Drawing,
        vco2_saw: Vco2Saw::Drawing,
        filters: Filters::Korg35,
        klm307_cutoff_sum: Klm307CutoffSum::Drawing,
        vca: Vca::Early,
        tapers: Tapers::Drawing,
        pink: PinkPole::Drawing,
        eg2_threshold: Eg2Threshold::Drawing,
    };
    /// The hardware reference of 2026-11-06: the filters' cutoff sum (D86, D87; pair with
    /// `Trims::REFERENCE_2026_11_06`) and VCO 2's pulse threshold and saw level (D89, D90, D94).
    pub const REFERENCE_2026_11_06: Self = Self {
        cutoff_sum: CutoffSum::Reference20261106,
        vco2_pulse: Vco2Pulse::Reference20261106,
        vco2_saw: Vco2Saw::Reference20261106,
        filters: Filters::Korg35,
        klm307_cutoff_sum: Klm307CutoffSum::Reference20261106,
        vca: Vca::Early,
        tapers: Tapers::Drawing,
        pink: PinkPole::Drawing,
        eg2_threshold: Eg2Threshold::Drawing,
    };
    /// `REFERENCE_2026_11_06` with the KLM-307 filters (FILTER TYPE REV 2, D97).
    pub const REFERENCE_2026_11_06_REV2: Self = Self {
        filters: Filters::Klm307,
        ..Self::REFERENCE_2026_11_06
    };
    /// The hardware reference of 2026-11-23 (the owner's six decisions; the build report,
    /// `docs/work/reference-2026-11-23-build-report.md`): the measured knob laws as typed tapers,
    /// with D87's and D97's cutoff sums and VCO 2's options kept. Pair with
    /// `Trims::REFERENCE_2026_11_23`.
    pub const REFERENCE_2026_11_23: Self = Self {
        tapers: Tapers::Reference20261123,
        pink: PinkPole::Reference20261123,
        eg2_threshold: Eg2Threshold::Reference20261123,
        vco2_pulse: Vco2Pulse::Reference20261123,
        ..Self::REFERENCE_2026_11_06
    };
    /// `REFERENCE_2026_11_23` with the KLM-307 filters (FILTER TYPE REV 2).
    pub const REFERENCE_2026_11_23_REV2: Self = Self {
        filters: Filters::Klm307,
        ..Self::REFERENCE_2026_11_23
    };
    /// The later production's KLM-307 filters as drawn, everything else as `DRAWING` (D93).
    pub const KLM307: Self = Self {
        filters: Filters::Klm307,
        ..Self::DRAWING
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
        Section::Keyboard => Ok(keyboard::parts_for_keys_tapered(
            panel,
            trims,
            keyboard::Ladder::DrawingRegular18,
            &[24],
            build.tapers,
        )),
        Section::Vco1 => Ok(vco1::parts_tapered(panel, trims, build.tapers)),
        Section::Vco2 => Ok(vco2::parts_built(
            panel,
            trims,
            build.vco2_pulse,
            build.tapers,
        )),
        Section::Ring => Ok(ring::parts()),
        Section::Mixer => Ok(mixer::parts_tapered(panel, build.vco2_saw, build.tapers)),
        Section::TotalModulation => Ok(total::parts_tapered(panel, build.tapers)),
        Section::HighPass => Ok(match build.filters {
            Filters::Korg35 => hp::parts_tapered(panel, trims, build.cutoff_sum, build.tapers),
            Filters::Klm307 => {
                klm307::hp_parts_tapered(panel, trims, build.klm307_cutoff_sum, build.tapers)
            }
        }),
        Section::LowPass => Ok(match build.filters {
            Filters::Korg35 => lp::parts_tapered(panel, trims, build.cutoff_sum, build.tapers),
            Filters::Klm307 => {
                klm307::lp_parts_tapered(panel, trims, build.klm307_cutoff_sum, build.tapers)
            }
        }),
        Section::VcaOutput => Ok(match build.vca {
            Vca::Early => vca::parts(panel),
            Vca::Klm307 => klm307::vca_parts(panel),
        }),
        Section::Eg1 => Ok(eg1::parts_tapered(panel, build.tapers)),
        Section::Eg2 => Ok(eg2::parts_built(
            panel,
            eg2::SustainFeed::Erratum4k3,
            build.tapers,
            build.eg2_threshold,
        )),
        Section::ModulationGenerator => Ok(mg::parts_tapered(panel, build.tapers)),
        Section::Noise => Ok(noise::parts_with(trims, build.pink)),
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
