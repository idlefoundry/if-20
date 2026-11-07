//! KLM-127 OLD Q19 VCA and volume wiper. KLM-128 R42/R47 are retained as
//! 4.7k loads into virtual ground under D17/T4; the phones amplifier is excluded.
use crate::{
    Panel, devices as dv,
    part::{Board, Part, Parts, Section, Taper},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    GreenBlue,
    OrangeYellow,
}

pub fn parts(panel: &Panel) -> Vec<Part> {
    parts_for_rank(panel, Rank::GreenBlue)
}

pub fn parts_for_rank(panel: &Panel, rank: Rank) -> Vec<Part> {
    let mut p = Parts::new(Section::VcaOutput);
    p.block("selected Q19 and IC11.b");
    p.r("R123", 6200.0, "@lp_out", "collector");
    p.r("R121", 220.0, "collector", "0");
    p.q("Q19", dv::Q2SC945, "collector", "base", "emitter");
    p.pins("2,3,1");
    p.note("2SC945 special selected; model is not a fit to the original colour rank. C2 B3 E1 from the reused NEC data sheet.");
    p.oa(
        "IC11.b",
        dv::OA4558,
        "0",
        "sum",
        "output_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.d("D22", dv::D1S1555, "@initial", "control");
    p.note("J22 tip has no normal contact on the drawing, D18/T7; sleeve is grounded.");
    match rank {
        Rank::GreenBlue => p.r("R124", 1000000.0, "control", "base"),
        Rank::OrangeYellow => p.r("R126", 680000.0, "control", "base"),
    }
    p.note("Only one resistor is fitted, as Q19's colour-rank table specifies.");
    p.r("R125", 100000.0, "@eg2_vca", "control");
    p.r("R122", 1000000.0, "control", "0");
    p.r("R120", 100000.0, "emitter", "0");
    p.ce("C35", 10e-6, "sum", "emitter");
    p.note("Positive at the IC11.b summing input, as drawn; the reviewed non-polar line used the reverse terminal order, T12.");
    p.r("R118", 180000.0, "output_drive", "sum");
    p.c("C34", 100e-12, "output_drive", "sum");
    p.ce("C33", 1e-6, "output_drive", "output_terminal");
    p.r("R119", 1000.0, "output_terminal", "volume_top");
    p.block("POWER/VOLUME and SIGNAL OUT / TO PHONES");
    p.pot(
        "VOLUME_UNNUMBERED",
        10000.0,
        Taper::A,
        panel.volume,
        "volume_top",
        "@signal_output",
        "0",
    );
    p.note("No designator, value or taper is printed here. 10kA is inferred from the single Printed 10KA inventory entry; fraction is electrical (A5).");
    let mut result = p.finish();
    result.extend(klm128_load());
    result
}

/// SIGNAL OUT's load on KLM-128, the same behind either VCA.
pub fn klm128_load() -> Vec<Part> {
    let mut load = Parts::new(Section::VcaOutput);
    load.block("KLM-128 headphone input load, D17/T4");
    for id in ["R42", "R47"] {
        load.r(id, 4700.0, "@signal_output", "0");
        load.note("KLM-128 IC5 input resistor, its summing terminal approximated by virtual ground under D17; amplifier outside the reference scope.");
    }
    load.finish()
        .into_iter()
        .map(|mut p| {
            p.board = Board::Klm128;
            p
        })
        .collect()
}
