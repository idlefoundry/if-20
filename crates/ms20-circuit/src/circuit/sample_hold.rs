//! KLM-128 sample-and-hold, corrected under T3 and T13.
use crate::{
    Trims, devices as dv,
    part::{K, N, Part, Parts, Section},
};
pub fn parts(trims: &Trims) -> Vec<Part> {
    let mut p = Parts::new(Section::SampleHold);
    p.block("sample buffer, switch and storage");
    p.r("R10", 100.0 * K, "@sh_input", "0");
    p.r("R5", 10.0 * K, "@sh_input", "buffer_input");
    p.oa(
        "IC2.a",
        dv::OA4558,
        "buffer_input",
        "buffer",
        "buffer",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R4", 470.0, "buffer", "source");
    p.note("Printed 470 ohm in both scans; archive 4.7k corrected under T3.");
    p.r("R3", 1e6, "source", "gate");
    p.j("F1", dv::J2SK30AGR, "source", "gate", "storage");
    p.pins("3,2,1");
    p.d("D1", dv::D1S1555, "gate", "clock_drive");
    p.subcircuit(
        "IC1",
        dv::CA3140_NULL.name,
        &[
            "storage", "buffered", "buffered", "@vp", "@vn", "null1", "null5",
        ],
        "3,2,6,7,4,1,5",
    );
    p.note("Printed output pin 1 corrected to pin 6 by the CA3140 sheet, T13. Null-port law is generic under D15.");
    p.c("C1", 100.0 * N, "storage", "0");
    p.trim(
        "VR1",
        10.0 * K,
        trims.sample_hold_null,
        "null1",
        "null_wiper",
        "null5",
    );
    p.r("R11", K, "null_wiper", "@vn");
    p.r("R7", K, "buffered", "@sh_output");
    p.block("clock comparator");
    p.r("R38", 220.0 * K, "@vp", "@sh_clock");
    p.r("R13", 100.0 * K, "@sh_clock", "0");
    p.r("R8", 10.0 * K, "@sh_clock", "comparator_plus");
    p.r("R6", 10.0 * K, "@vp", "clock_reference");
    p.r("R9", K, "clock_reference", "0");
    p.oa(
        "IC2.b",
        dv::OA4558,
        "comparator_plus",
        "clock_reference",
        "clock_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.finish()
}
