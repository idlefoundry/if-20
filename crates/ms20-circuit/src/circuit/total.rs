//! KLM-127 OLD PRODUCTION, service PDF page 4, read at 300 dpi.
//! Reviewed builders at 2c66ae6, corrected by transcription review T1/T8/T9/T12.
use crate::{
    Panel, devices as dv,
    part::{MeasuredLaw, Part, Parts, Section, Taper},
};
pub fn parts(panel: &Panel) -> Vec<Part> {
    parts_tapered(panel, super::Tapers::Drawing)
}
/// As `parts`, with FM MG's and FM EG1's taper as `tapers` gives it (one law for both pots).
pub fn parts_tapered(panel: &Panel, tapers: super::Tapers) -> Vec<Part> {
    let mut p = Parts::new(Section::TotalModulation);
    p.block("total modulation buffer and common pitch sum");
    p.r("R71", 10000.0, "@total_modulation", "mod_plus");
    p.r("R72", 100000.0, "@total_modulation", "0");
    p.oa(
        "IC6.b",
        dv::OA4558,
        "mod_plus",
        "@to_vcf",
        "@to_vcf",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.oa(
        "IC4.b",
        dv::OA4558,
        "exp_plus",
        "exp_sum",
        "exp_output",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.pot(
        "VR15",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::FmDepth),
        panel.pitch_mg_depth,
        "@to_vcf",
        "mg_wiper",
        "0",
    );
    p.r("R43", 100000.0, "mg_wiper", "exp_sum");
    p.pot(
        "VR16",
        100000.0,
        tapers.pick(Taper::A, MeasuredLaw::FmDepth),
        panel.pitch_eg_depth,
        "@external_pitch",
        "eg_wiper",
        "0",
    );
    p.r("R44", 100000.0, "eg_wiper", "exp_sum");
    p.pot(
        "VR11",
        100000.0,
        Taper::B,
        panel.master_tune,
        "@vp",
        "master_wiper",
        "@vn",
    );
    p.r("R36", 10000000.0, "master_wiper", "exp_sum");
    p.r("R37", 33000.0, "exp_plus", "0");
    p.r("R39", 110000.0, "exp_output", "exp_sum");
    p.r("R40", 5110.0, "exp_output", "@exp_control");
    p.note("Primary 511K glyph resolved to 5.11k by alternate scan and the single 5.11k metal-film inventory entry, review U2.");
    p.r("R38", 100.0, "@exp_control", "0");
    p.link("J4.normal", "@mg_triangle", "@total_modulation");
    p.note("Drawn MG triangle normal through its source's R144; 0.1 ohm under D16/T12.");
    p.link("J6.normal", "@eg1_vco", "@external_pitch");
    p.note("Printed FG-1 read as EG1 from block diagram; distribution is on KLM-128, review U3.");
    p.finish()
}
