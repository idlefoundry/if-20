//! KLM-128 optical modulation VCA. T2's feedback and D18's permanent EG1 connection.
use crate::{
    Trims, devices as dv,
    part::{K, Kind, Part, Parts, Section, Taper},
};
pub fn parts(trims: &Trims) -> Vec<Part> {
    let mut p = Parts::new(Section::ModulationVca);
    p.block("two amplifiers and optical cell");
    p.r("R17", 100.0 * K, "@mvca_input", "first_sum");
    p.r("R15", 75.0 * K, "first_drive", "first_sum");
    p.r("R16", 47.0 * K, "first_plus", "0");
    p.oa(
        "IC3.a",
        dv::OA4558,
        "first_plus",
        "first_sum",
        "first_drive",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.oa(
        "IC3.b",
        dv::OA4558,
        "0",
        "second_sum",
        "drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R14", 2.2 * K, "second_sum", "feedback");
    p.note("R14 is in the feedback path; photocell lands directly on pin 6, T2.");
    p.r("R12", 10.0 * K, "drive", "feedback");
    p.add("VR2", Kind::Rheostat {r:22.0*K, taper:Taper::B, pos:trims.modulation_vca}, &["drive", "feedback"], "", "Printed 22KB, parallel with R12; no 22k semi-fixed part in the inventory. Reading remains open.");
    p.r("R23", 470.0, "drive", "@mvca_output");
    p.subcircuit(
        "PHOTO",
        dv::HTV_PHOTO.name,
        &["@vp", "led_cathode", "first_drive", "second_sum"],
        "LED anode,LED cathode,cell 1,cell 2",
    );
    p.note("No reference printed. Inventory HTV-P873-G35-201B. D15 encapsulates LED sense, light memory and conductance helpers; no measured historical optical curve.");
    p.block("LED driver and permanently connected control tip");
    p.r("R22", 10.0 * K, "@eg1_mvca", "base");
    p.note("J15 tip and FROM EG-1 are one wire; no normal contact, T7/D18. This shared node is the modulation control input.");
    p.r("R25", 100.0 * K, "base", "0");
    p.r("R26", K, "emitter", "0");
    p.r("R27", 33.0 * K, "emitter", "@vn");
    p.r("R24", K, "led_cathode", "collector");
    p.q("TR1", dv::Q2SC1685S, "collector", "base", "emitter");
    p.pins("2,3,1");
    p.d("D2", dv::D1S1555, "0", "base");
    p.finish()
}
