//! KLM-127 OLD PRODUCTION, service PDF page 4, read at 300 dpi.
//! Reviewed builders at 2c66ae6, corrected by transcription review T1/T8/T9/T12.
use crate::{
    Panel, Trims, devices as dv,
    part::{MeasuredLaw, Part, Parts, Section, Taper},
};
pub fn parts(panel: &Panel, trims: &Trims) -> Vec<Part> {
    parts_tapered(panel, trims, super::Tapers::Drawing)
}
/// As `parts`, with PW's taper as `tapers` gives it.
pub fn parts_tapered(panel: &Panel, trims: &Trims, tapers: super::Tapers) -> Vec<Part> {
    parts_built(panel, trims, tapers, super::PwmIn::Drawing)
}
/// As `parts_tapered`, with VCO 1's PWM IN jack as `pwm_in` gives it (none on the drawing).
pub fn parts_built(
    panel: &Panel,
    trims: &Trims,
    tapers: super::Tapers,
    pwm_in: super::PwmIn,
) -> Vec<Part> {
    let mut p = Parts::new(Section::Vco1);
    p.block("range ladder and current converter");
    p.r("R25", 100000.0, "@vco1_cv", "ladder1");
    p.r("R27", 100000.0, "ladder1", "ladder2");
    p.r("R26", 100000.0, "ladder2", "ladder3");
    p.r("R24", 100000.0, "ladder3", "ladder4");
    p.r("R23", 100000.0, "ladder4", "ladder5");
    p.r("R22", 100000.0, "ladder5", "ladder6");
    p.r("R21", 100000.0, "ladder6", "ladder7");
    p.r("R20", 100000.0, "ladder7", "sum");
    p.trim(
        "VR2",
        10000.0,
        trims.one_null,
        "null1",
        "null_wiper",
        "null5",
    );
    p.note("10KB; null pins 1/5 combined from both scans for VCO1, review U1; provisional D15 null law.");
    p.r("R29", 2200.0, "null_wiper", "@vn");
    p.r("R203", 220000.0, "@vp", "small_reference");
    p.r("R201", 1000.0, "small_reference", "0");
    p.r("R202", 10000000.0, "small_reference", "sum");
    p.block("logarithmic converter and matched pair");
    p.subcircuit(
        "IC3",
        dv::TL081_NULL.name,
        &["0", "sum", "log_output", "@vp", "@vn", "null1", "null5"],
        "3,2,6,7,4,1,5",
    );
    p.q("Q6.a", dv::Q2SC1583, "sum", "@exp_control", "common");
    p.pins("4,5,3");
    p.note("2SC1583 G matched package half; identical D15 cards, common emitter pin 3.");
    p.q(
        "Q6.b",
        dv::Q2SC1583,
        "sink_source",
        "pitch_control",
        "common",
    );
    p.pins("2,1,3");
    p.note("2SC1583 G matched package half; identical D15 cards, common emitter pin 3.");
    p.d("D5", dv::D1S1555, "common", "0");
    p.r("R28", 10000.0, "log_output", "common");
    p.c("C5", 1e-10, "sum", "log_output");
    p.trim(
        "VR1",
        100000.0,
        trims.one_pitch,
        "@vp",
        "pitch_trim_wiper",
        "@vn",
    );
    p.note("100KB semi-fixed high-pitch adjustment; electrical fraction, uncalibrated by default.");
    p.r("R19", 470000.0, "pitch_trim_wiper", "pitch_control");
    p.r("R18", 100.0, "pitch_control", "0");
    p.block("relaxation ramp and regenerative reset");
    p.j("Q5", dv::J2SK30AO, "sink_drain", "0", "sink_source");
    p.pins("3,2,1");
    p.note("2SK30A O; gate crosses pair collector without a dot and goes to ground, T1.");
    p.j("Q1", dv::J2SK30AGR, "@raw", "ramp", "buffer");
    p.pins("3,2,1");
    p.q("Q2", dv::Q2SC1685S, "reset_drive", "reset_drive", "divider");
    p.pins("2,3,1");
    p.q(
        "Q3",
        dv::Q2SC1685S,
        "reset_collector",
        "reset_drive",
        "ramp",
    );
    p.pins("2,3,1");
    p.q("Q4", dv::Q2SA564S, "pullup_base", "reset_collector", "@vp");
    p.pins("2,3,1");
    p.note("2SA564 S; collector is pullup_base (legacy node name), emitter on +15 V.");
    p.d("D4", dv::D1S1555, "pullup_base", "reset_drive");
    p.r("R15", 10000.0, "ramp", "sink_drain");
    p.r("R14", 10000.0, "buffer", "0");
    p.r("R17", 427.0, "@vp", "divider");
    p.r("R16", 427.0, "divider", "0");
    p.c("C2", 6.2e-09, "@vp", "timing_terminal");
    p.note("50 V polystyrene; drawing connects +15 V to ramp directly, separated here by the declared series loss.");
    p.r("TIMING_ESR_ASSUMED", 10.0, "timing_terminal", "ramp");
    p.note("10 ohm added series loss, absent from the drawing; retained assumption, never a printed resistor.");
    p.c("C3", 1e-07, "@vp", "0");
    p.ce("C4", 1e-05, "@vp", "0");
    p.note("10 uF, 16 V; positive terminal first, as drawn.");
    p.ce("C1", 1e-05, "buffer", "saw");
    p.note("10 uF, 16 V; positive terminal first, as drawn.");
    p.r("R13", 10000.0, "saw", "0");
    p.block("pulse comparator and diode triangle shaper");
    if pwm_in.jack() {
        // Not on the drawing: the K-2 MK II's PWM IN, a switched jack at VR9's top. Unpatched, its
        // normal joins the divider to VR9; a cable opens it and drives VR9's top instead.
        p.r("R10", pwm_in.r10_ohms(), "@vp", "pw_normal");
        p.note("Not the drawing's 300 kohm: E96, so the PWM IN normal sits near 2.75 V with VR9's load (hardware reference 2026-11-23).");
        p.r("R11", 100000.0, "pw_normal", "0");
        p.link("PwmIn.normal", "pw_normal", "pw_reference");
        p.note("Not on the drawing: the K-2 MK II's PWM IN switched normal at VR9's top; 0.1 ohm contact under D16/T12.");
    } else {
        p.r("R10", 300000.0, "@vp", "pw_reference");
        p.r("R11", 100000.0, "pw_reference", "0");
    }
    p.pot(
        "VR9",
        1000000.0,
        tapers.pick(Taper::B, MeasuredLaw::PulseWidth),
        panel.pulse_width,
        "pw_reference",
        "pw_wiper",
        "pw_low",
    );
    p.r("R12", 1000.0, "pw_low", "0");
    p.oa(
        "IC2.a",
        dv::OA4558,
        "pw_wiper",
        "saw",
        "@pulse_drive",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R2", 100000.0, "@pulse_drive", "pulse");
    p.r("R1", 6800.0, "pulse", "0");
    p.r("R4", 100000.0, "saw", "saw_wave");
    p.d("D2", dv::D1S1555, "saw", "positive_rectifier");
    p.d("D3", dv::D1S1555, "negative_rectifier", "saw");
    p.oa(
        "IC2.b",
        dv::OA4558,
        "negative_rectifier",
        "triangle_sum",
        "triangle_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R8", 100000.0, "positive_rectifier", "triangle_sum");
    p.r("R9", 100000.0, "triangle_drive", "triangle_sum");
    p.r("R5", 100000.0, "negative_rectifier", "0");
    p.r("R6", 10000.0, "triangle_drive", "triangle");
    p.r("R7", 100000.0, "triangle", "@vp");
    p.block("range switch contact");
    // The highest foot range has an open contact, not a sum-to-sum resistor (T12).
    let range = panel.range_one;
    assert!([1, 2, 4, 8].contains(&range));
    if range != 8 {
        p.link("SW-2.contact", &format!("ladder{range}"), "sum");
        p.note("Selected range tap; 0.1 ohm under D16/T12. Highest range contact is open.");
    }
    p.finish()
}
