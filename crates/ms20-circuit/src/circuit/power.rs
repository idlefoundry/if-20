//! KLM-127 OLD PRODUCTION, PDF page 4, printed page 3. Private rendered crop
//! at 150 dpi: 800 x 350 +80 +200. Transformer and primary protection are
//! documented boundary parts, not invented secondary or magnetic parameters.

use crate::{
    devices as dv,
    part::{Kind, Part, Parts, Section, U},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum C23 {
    Drawing,
    PartsList,
}
impl C23 {
    pub fn farads(self) -> f64 {
        match self {
            Self::Drawing => 1000.0 * U,
            Self::PartsList => 10000.0 * U,
        }
    }
}

pub fn parts(c23: C23) -> Vec<Part> {
    let mut p = Parts::new(Section::Power);
    p.block("primary boundary, excluded electrically");
    p.add(
        "FUSE",
        Kind::Boundary {
            description: "0.5 A fuse",
            terminals: 2,
        },
        &["mains_line", "primary_fused"],
        "",
        "No designator printed. Primary protection is outside the ideal-secondary bench.",
    );
    p.add(
        "POWER SWITCH",
        Kind::Boundary {
            description: "Power switch",
            terminals: 2,
        },
        &["primary_fused", "primary_feed"],
        "",
        "No designator or resistance printed. Primary switching is outside this bench.",
    );
    p.add("TRANSFORMER", Kind::Boundary { description: "Centre-tapped transformer", terminals: 5 },
        &["primary_feed", "mains_return", "ac_a", "0", "ac_b"], "", "No designator, turns ratio or secondary RMS voltage printed. Two opposed ideal sine sources drive its secondary boundary.");
    p.block("rectifier and reservoirs");
    for (id, an, cat) in [
        ("D16", "ac_a", "@raw"),
        ("D19", "ac_b", "@raw"),
        ("D15", "raw_negative", "ac_a"),
        ("D18", "raw_negative", "ac_b"),
    ] {
        p.d(id, dv::DRECTIFIER, an, cat);
        p.note("1S-1885 and 6 (SM-1-02) annotation is ambiguous; generic rectifier proxy.");
    }
    p.ce("C23", c23.farads(), "@raw", "0");
    p.note("25 V. Drawing: 1000 uF; aggregate parts list: 10000 uF. Alternative is named.");
    p.ce("C24", 470.0 * U, "0", "raw_negative");
    p.note("25 V. Parts list confirms one 470 uF electrolytic.");
    p.block("regulators and reverse-polarity clamps");
    p.add(
        "IC16",
        Kind::Regulator(dv::LM7815.name),
        &["@raw", "0", "@vp"],
        "1,2,3",
        "Drawing: 7815; list: uPC14315. LM340 / LM7815 sheet proxy.",
    );
    p.add(
        "IC17",
        Kind::Regulator(dv::LM7915.name),
        &["raw_negative", "0", "@vn"],
        "2,1,3",
        "Drawing: 7915; list: uA79M15. LM7915 sheet proxy.",
    );
    p.ce("C37", 10.0 * U, "@vp", "0");
    p.note("16 V, as drawn.");
    p.ce("C36", 10.0 * U, "0", "@vn");
    p.note("16 V, as drawn.");
    p.d("D40", dv::D1S1555, "0", "@vp");
    p.note("Default drawing diode type 1S-1555; reverse-polarity clamp.");
    p.d("D41", dv::D1S1555, "@vn", "0");
    p.note("Default drawing diode type 1S-1555; reverse-polarity clamp.");
    p.finish()
}
