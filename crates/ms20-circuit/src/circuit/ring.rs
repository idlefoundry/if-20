//! KLM-127 OLD PRODUCTION, PDF page 4, 850 x 400 +2880 +1740 at 300 dpi.
use crate::{
    devices as dv,
    part::{Part, Parts, Section},
};
pub fn parts() -> Vec<Part> {
    let mut p = Parts::new(Section::Ring);
    p.block("diode inputs and four NAND gates");
    p.d("D1", dv::D1S1555, "@pulse_drive", "ring_b");
    p.d("D8", dv::D1S1555, "@vco2_comparator", "ring_a");
    p.r("R3", 100000.0, "ring_b", "0");
    p.r("R68", 100000.0, "ring_a", "0");
    for (refdes, a, b, out, pins) in [
        ("IC1.a", "ring_a", "ring_b", "ring_first", "9,8,10,14,7"),
        (
            "IC1.b",
            "ring_first",
            "ring_a",
            "ring_upper",
            "12,13,11,14,7",
        ),
        ("IC1.c", "ring_b", "ring_first", "ring_lower", "1,2,3,14,7"),
        (
            "IC1.d",
            "ring_lower",
            "ring_upper",
            "ring_logic",
            "5,6,4,14,7",
        ),
    ] {
        p.subcircuit(refdes, dv::CD4011, &[a, b, out, "@vp", "0"], pins);
        p.note("4011 gate; undrawn supply pins 14/7 inferred as +15 V/ground; finite D15 buffered CMOS proxy.");
    }
    p.block("centred ring output");
    p.r("R65", 47000.0, "ring_logic", "@ring_wave");
    p.r("R66", 100000.0, "@ring_wave", "@vn");
    p.r("R67", 4700.0, "@ring_wave", "0");
    p.finish()
}
