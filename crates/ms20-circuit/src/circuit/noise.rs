//! KLM-128, service PDF page 6. Noise statistics are assumptions, not a device fit.
use crate::{
    Trims, devices as dv,
    part::{K, Kind, P, Part, Parts, Section, Taper, U},
};

pub fn parts(trims: &Trims) -> Vec<Part> {
    parts_with(trims, super::PinkPole::Drawing)
}
/// As `parts`, with PINK's capacitor C2 built to `pink` (the reference of 2026-11-23's decision 5).
pub fn parts_with(trims: &Trims, pink: super::PinkPole) -> Vec<Part> {
    let mut p = Parts::new(Section::Noise);
    p.block("avalanche junction and transistor amplifier");
    p.r("R31", 100.0 * K, "@vp", "supply");
    p.ce("C5", 10.0 * U, "supply", "0");
    p.r("R32", 1e6, "supply", "emitter");
    p.q("TR3", dv::Q2SC644R, "unused_collector", "0", "emitter");
    p.note("Emitter is the thickened upper arrow lead; moderate confidence, review r3. Collector is unused.");
    p.r("HELPER.collector_anchor", 1e15, "unused_collector", "0");
    p.note("Numerical DC anchor for the unused collector; not a drawn resistor, T12.");
    p.d("HELPER.avalanche", dv::DAVALANCHE, "junction", "emitter");
    p.note("Generic reverse emitter-base breakdown absent from the BJT card, D15. The lab inserts seeded noise voltage between ground and junction.");
    p.ce("C6", U, "emitter", "base");
    p.q("TR2", dv::Q2SC1685S, "collector", "base", "0");
    p.pins("2,3,1");
    p.r("R34", 4.7 * K, "@vp", "collector");
    p.r("R33", 2.2e6, "collector", "base");
    p.c("C7", 47.0 * P, "collector", "base");
    p.ce("C8", 10.0 * U, "collector", "ac");
    p.block("white and pink output amplifiers");
    p.r("R36", 10.0 * K, "ac", "white_sum");
    p.add(
        "VR3",
        Kind::Rheostat {
            r: 100.0 * K,
            taper: Taper::B,
            pos: trims.noise,
        },
        &["white_drive", "white_sum"],
        "",
        "Printed 100KB semi-fixed two-terminal track; electrical fraction only.",
    );
    p.oa(
        "IC4.b",
        dv::OA4558,
        "0",
        "white_sum",
        "white_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.note("White amplifier uses the second half, T11.");
    p.r("R37", K, "white_drive", "@white");
    p.r("R35", 6.8 * K, "white_drive", "pink_sum");
    p.oa(
        "IC4.a",
        dv::OA4558,
        "0",
        "pink_sum",
        "pink_drive",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R28", 220.0 * K, "pink_drive", "pink_sum");
    p.c("C2", pink.c2_farads(), "pink_drive", "pink_sum");
    if pink != super::PinkPole::Drawing {
        p.note("Not the drawing's 22 nF: 18.7 nF (E48) puts PINK's pole at the hardware reference's 38.6 Hz (2026-11-23).");
    }
    p.r("R30", K, "pink_drive", "@pink");
    p.block("shared KLM-128 decoupling, retained once");
    p.ce("C3", 100.0 * U, "@vp", "0");
    p.ce("C4", 100.0 * U, "0", "@vn");
    p.finish()
}
