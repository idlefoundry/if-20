//! Mori's Korg35 drawing, KORG35.pdf page 3. Internal references are local to
//! the IC9 or IC10 instance. No resistor is added to Q1's open emitter (T12).
use crate::{
    devices as dv,
    part::{Part, Parts, Section},
};

pub(super) fn parts(section: Section, instance: &str, pins: [&str; 8]) -> Vec<Part> {
    let [p1, p2, p3, p4, p5, p6, p7, p8] = pins;
    let mut p = Parts::in_chip(section, instance);
    p.block("Korg35 internals, Mori's references within the package");
    p.r("R1", 47000.0, p1, "b1");
    p.r("R2", 680.0, "b1", p2);
    p.r("R3", 470000.0, p8, "bias");
    p.q("Q1", dv::Q2SC1623, "b1", "bias", "unused_emitter");
    p.note("Mori leaves the emitter open. No numerical anchor; generic device under D15. Internal package pins are not given.");
    p.q("Q2", dv::Q2SC1623, p3, "bias", p4);
    p.q("Q3", dv::Q2SC1623, p4, "bias", p5);
    p.r("R4", 10000.0, p8, "drain");
    p.j("Q4", dv::J2SK94, "drain", p5, "source");
    p.note("Printed Q4 is an N-channel 2SK94; drain, gate, source. Device model is data-sheet derived under D15.");
    p.q("Q5", dv::Q2SA812, p7, "drain", p8);
    p.note("PNP emitter at pin 8, collector at pin 7; generic device under D15. Internal package pins are not given.");
    p.r("R5", 820.0, "source", p7);
    p.r("R6", 10000.0, "source", p6);
    p.finish()
}
