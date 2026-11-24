//! KLM-127 OLD high-pass filter, PDF page 4 at 300 dpi. Owns the one shared
//! R110/C25 negative rail and the drawn R108/R109 load into the low-pass.
use crate::{
    Panel, Trims, devices as dv,
    part::{Kind, MeasuredLaw, Part, Parts, Section, Taper},
};

pub fn rail_parts() -> Vec<Part> {
    let mut p = Parts::new(Section::HighPass);
    p.block("shared filtered negative rail");
    p.r("R110", 470.0, "@vn", "@filter_negative");
    p.note("Shared by IC9/IC10 pin 6 and R105/R115; instantiated once.");
    p.ce("C25", 220e-6, "0", "@filter_negative");
    p.note("220 uF / 16 V, positive to ground; shared with LowPass.");
    p.finish()
}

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
    let mut p = Parts::new(Section::HighPass);
    p.block("high-pass core and peak feedback");
    p.r("R105", 15000.0, "@filter_negative", "p2");
    p.r("R103", 220.0, "p2", "0");
    let pins = [
        "@hp_fc",
        "@hp_p2",
        "0",
        "@hp_p4",
        "@hp_p5",
        "@filter_negative",
        "@hp_buffer",
        "@vp",
    ];
    p.add("IC9", Kind::Boundary { description: "Korg35 package; its internal typed parts follow", terminals: 8 }, &pins, "1,2,3,4,5,6,7,8", "Mori's R1 to R6 and Q1 to Q5 retain the IC9 instance namespace. Pin 3 is a direct ground, T12.");
    p.r("R100", 20000.0, "@mixed", "atten");
    p.r("R104", 47.0, "atten", "0");
    p.c("C15", 1e-9, "atten", "p5");
    p.c("C26", 3.3e-9, "p4", "feedback");
    p.r("R107", 220.0, "feedback", "0");
    p.r("R106", 5600.0, "feedback", "peak_wiper");
    p.c("C27", 1e-9, "feedback", "peak_wiper");
    p.oa(
        "IC8.b",
        dv::OA4558,
        "buffer",
        "negative",
        "gain_output",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R99", 270000.0, "gain_output", "negative");
    p.d("D9", dv::D1S1555, "gain_output", "negative");
    p.d("D10", dv::D1S1555, "negative", "gain_output");
    p.ce("C16", 10e-6, "negative", "gain_ground");
    p.r("R101", 4700.0, "gain_ground", "0");
    p.ce("C14", 33e-6, "gain_output", "@hp_out");
    p.r("R92", 2200.0, "@hp_out", "peak_wiper");
    p.pot(
        "VR19",
        10000.0,
        tapers.pick(Taper::B, MeasuredLaw::HpPeak),
        panel.high_pass.peak,
        "@hp_out",
        "peak_wiper",
        "0",
    );
    p.block("noninverting cutoff control and J14 normal");
    p.r("R93", 100000.0, "fc", "control_minus");
    p.r("R96", 10000.0, "sum", "0");
    p.r("R98", 4700.0, "control_minus", "0");
    p.oa(
        "IC12.a",
        dv::OA4558,
        "sum",
        "control_minus",
        "fc",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.pot(
        "VR20",
        100000.0,
        tapers.pick(Taper::B, MeasuredLaw::HpCutoff),
        panel.high_pass.cutoff,
        "@vp",
        "cutoff_wiper",
        "@vn",
    );
    p.r("R91", cutoff_sum.ohms(), "cutoff_wiper", "sum");
    p.trim(
        "VR7",
        100000.0,
        trims.high_pass_cutoff,
        "@vp",
        "trim_wiper",
        "@vn",
    );
    p.r("R76", 1000000.0, "trim_wiper", "sum");
    p.pot(
        "VR17",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::HpEg2Depth),
        panel.high_pass.eg_depth,
        "@hp_eg",
        "eg_wiper",
        "0",
    );
    p.r("R78", 100000.0, "eg_wiper", "sum");
    p.pot(
        "VR18",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::HpMgDepth),
        panel.high_pass.modulation_depth,
        "@to_vcf",
        "mg_wiper",
        "0",
    );
    p.r("R79", 100000.0, "mg_wiper", "sum");
    p.link("J14.normal", "@eg2_vcf", "@hp_eg");
    p.note("Drawn EG2 TO VCF normal; 0.1 ohm contact under D16/T12.");
    p.block("high-pass output's drawn low-pass load");
    p.r("R108", 2200.0, "@hp_out", "@lp_input");
    p.r("R109", 47.0, "@lp_input", "0");
    let mut result = rail_parts();
    result.extend(p.finish());
    result.extend(super::korg35::parts(Section::HighPass, "ic9", pins));
    result
}
