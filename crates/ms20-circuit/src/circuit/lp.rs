//! KLM-127 OLD low-pass filter, PDF page 4 at 300 dpi. Its input is the drawn
//! R108/R109 junction; its negative supply is the high-pass section's shared rail.
use crate::{
    Panel, Trims, devices as dv,
    part::{Kind, MeasuredLaw, Part, Parts, Section, Taper},
};

pub fn parts(panel: &Panel, trims: &Trims, cutoff_sum: super::CutoffSum) -> Vec<Part> {
    parts_tapered(panel, trims, cutoff_sum, super::Tapers::Drawing)
}
/// As `parts`, with CUTOFF's, PEAK's and both depth pots' tapers as `tapers` gives them.
pub fn parts_tapered(
    panel: &Panel,
    trims: &Trims,
    cutoff_sum: super::CutoffSum,
    tapers: super::Tapers,
) -> Vec<Part> {
    let mut p = Parts::new(Section::LowPass);
    p.block("low-pass core and peak feedback");
    p.r("R115", 15000.0, "@filter_negative", "p2");
    p.r("R112", 220.0, "p2", "0");
    let pins = [
        "@lp_fc",
        "@lp_p2",
        "@lp_input",
        "@lp_p4",
        "@lp_p5",
        "@filter_negative",
        "@lp_buffer",
        "@vp",
    ];
    p.add("IC10", Kind::Boundary { description: "Korg35 package; its internal typed parts follow", terminals: 8 }, &pins, "1,2,3,4,5,6,7,8", "Mori's R1 to R6 and Q1 to Q5 retain the IC10 instance namespace. Pin 3 is wired directly to the input, T12.");
    p.c("C28", 1e-9, "p5", "0");
    p.c("C29", 3.3e-9, "p4", "feedback");
    p.r("R111", 220.0, "feedback", "0");
    p.r("R113", 5600.0, "feedback", "peak_wiper");
    p.c("C30", 1e-9, "feedback", "peak_wiper");
    p.oa(
        "IC11.a",
        dv::OA4558,
        "buffer",
        "negative",
        "gain_output",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R117", 270000.0, "gain_output", "negative");
    p.d("D21", dv::D1S1555, "gain_output", "negative");
    p.d("D20", dv::D1S1555, "negative", "gain_output");
    p.ce("C31", 10e-6, "negative", "gain_ground");
    p.r("R116", 4700.0, "gain_ground", "0");
    p.ce("C32", 33e-6, "gain_output", "@lp_out");
    p.r("R127", 2200.0, "@lp_out", "peak_wiper");
    p.note("Most likely 2.2K, with K obscured by C32; unresolved reading in review r2, not a parts-list proof.");
    p.pot(
        "VR22",
        10000.0,
        tapers.pick(Taper::B, MeasuredLaw::LpPeak),
        panel.low_pass.peak,
        "@lp_out",
        "peak_wiper",
        "0",
    );
    p.block("noninverting cutoff control and J21 normal");
    p.r("R94", 100000.0, "fc", "control_minus");
    p.r("R95", 10000.0, "sum", "0");
    p.r("R97", 4700.0, "control_minus", "0");
    p.oa(
        "IC12.b",
        dv::OA4558,
        "sum",
        "control_minus",
        "fc",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.pot(
        "VR21",
        100000.0,
        tapers.pick(Taper::B, MeasuredLaw::LpCutoff),
        panel.low_pass.cutoff,
        "@vp",
        "cutoff_wiper",
        "@vn",
    );
    p.r("R129", cutoff_sum.ohms(), "cutoff_wiper", "sum");
    p.trim(
        "VR8",
        100000.0,
        trims.low_pass_cutoff,
        "@vp",
        "trim_wiper",
        "@vn",
    );
    p.r("R128", 1000000.0, "trim_wiper", "sum");
    p.pot(
        "VR24",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::LpEg2Depth),
        panel.low_pass.eg_depth,
        "@lp_eg",
        "eg_wiper",
        "0",
    );
    p.r("R130", 100000.0, "eg_wiper", "sum");
    p.pot(
        "VR23",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::LpMgDepth),
        panel.low_pass.modulation_depth,
        "@to_vcf",
        "mg_wiper",
        "0",
    );
    p.r("R131", 100000.0, "mg_wiper", "sum");
    p.link("J21.normal", "@eg2_vcf", "@lp_eg");
    p.note("Drawn EG2 TO VCF normal; 0.1 ohm contact under D16/T12.");
    let mut result = p.finish();
    result.extend(super::korg35::parts(Section::LowPass, "ic10", pins));
    result
}
