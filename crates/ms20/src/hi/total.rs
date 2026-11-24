//! MASTER TUNE and the total pitch modulation onto the shared `exp_control` bus (IC4.b's sum,
//! R40 and R38): its open-circuit voltage at a panel, from a DC solve of the section with its
//! MG and EG1 inputs at 0 V, and its source resistance, R40 parallel R38 (IC4.b's output
//! impedance inside its feedback loop is milliohms). Both converters' first transistors draw
//! their base currents from it (`Bus::bases`).

use super::vco_prep::Net;
use crate::calibration::Calibration;
use ms20_circuit::{
    Panel, circuit, devices as md,
    part::{Kind, Section},
};

/// The `exp_control` bus at a panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bus {
    /// Open-circuit voltage, V, and source resistance, ohm.
    pub open: f64,
    pub r: f64,
    /// The converters' first transistors' forward beta (one card for both, 2SC1583 G).
    beta: f64,
}

impl Bus {
    pub fn new(panel: &Panel, cal: &Calibration) -> Result<Self, String> {
        let parts = circuit::section_with(Section::TotalModulation, panel, &cal.trims, cal.build)?;
        let mut net = Net::of_parts(Section::TotalModulation, &parts)?;
        for input in ["mg_triangle", "eg1_vco"] {
            if net.index(input).is_some() {
                net.fix(input, 0.0)?;
            }
        }
        let x = net.dc(&[])?;
        let open = net
            .index("exp_control")
            .map(|k| x[k])
            .ok_or("missing exp_control")?;
        let ohms = |name: &str| {
            parts
                .iter()
                .find_map(|p| match p.kind {
                    Kind::R(v) if p.refdes == name => Some(v),
                    _ => None,
                })
                .ok_or_else(|| format!("missing {name}"))
        };
        let (r40, r38) = (ohms("R40")?, ohms("R38")?);
        Ok(Self {
            open,
            r: r40 * r38 / (r40 + r38),
            beta: md::Q2SC1583.bf,
        })
    }

    /// The bus's voltage at the bases when the two converters' input currents are `i1`, `i2`, A.
    pub fn bases(&self, i1: f64, i2: f64) -> f64 {
        self.open - self.r * (i1 + i2) / self.beta
    }
}
