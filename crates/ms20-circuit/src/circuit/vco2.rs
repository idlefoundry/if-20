//! KLM-127 OLD PRODUCTION, service PDF page 4, read at 300 dpi.
//! Reviewed builders at 2c66ae6, corrected by transcription review T1/T8/T9/T12.
use crate::{
    Panel, Trims, devices as dv,
    part::{MeasuredLaw, Part, Parts, Section, Taper},
};
pub fn parts(panel: &Panel, trims: &Trims) -> Vec<Part> {
    parts_with(panel, trims, super::Vco2Pulse::Drawing)
}
/// As `parts`, with R69 built to `pulse` (D89).
pub fn parts_with(panel: &Panel, trims: &Trims, pulse: super::Vco2Pulse) -> Vec<Part> {
    parts_built(panel, trims, pulse, super::Tapers::Drawing)
}
/// As `parts_with`, with PITCH's taper as `tapers` gives it.
pub fn parts_built(
    panel: &Panel,
    trims: &Trims,
    pulse: super::Vco2Pulse,
    tapers: super::Tapers,
) -> Vec<Part> {
    parts_pitched(panel, trims, pulse, tapers, super::PitchSum::Drawing)
}
/// As `parts_built`, with PITCH's sum resistor R55 as `pitch_sum` gives it.
pub fn parts_pitched(
    panel: &Panel,
    trims: &Trims,
    pulse: super::Vco2Pulse,
    tapers: super::Tapers,
    pitch_sum: super::PitchSum,
) -> Vec<Part> {
    let mut p = Parts::new(Section::Vco2);
    p.block("range ladder and current converter");
    p.r("R41", 100000.0, "@vco2_cv", "ladder1");
    p.r("R54", 100000.0, "ladder1", "ladder2");
    p.r("R52", 100000.0, "ladder2", "ladder3");
    p.r("R53", 100000.0, "ladder3", "ladder4");
    p.r("R48", 100000.0, "ladder4", "ladder5");
    p.r("R49", 100000.0, "ladder5", "ladder6");
    p.r("R50", 100000.0, "ladder6", "ladder7");
    p.r("R51", 100000.0, "ladder7", "sum");
    p.trim(
        "VR5",
        10000.0,
        trims.two_null,
        "null1",
        "null_wiper",
        "null5",
    );
    p.note("10KB between the drawn IC7 pins 1/5; provisional D15 null law.");
    p.r("R42", 2200.0, "null_wiper", "@vn");
    p.r("R205", 220000.0, "@vp", "small_reference");
    p.r("R204", 1000.0, "small_reference", "0");
    p.r("R206", 10000000.0, "small_reference", "sum");
    p.block("logarithmic converter and matched pair");
    p.subcircuit(
        "IC7",
        dv::TL081_NULL.name,
        &["0", "sum", "log_output", "@vp", "@vn", "null1", "null5"],
        "3,2,6,7,4,1,5",
    );
    p.q("Q7.a", dv::Q2SC1583, "sum", "@exp_control", "common");
    p.pins("4,5,3");
    p.note("2SC1583 G matched package half; identical D15 cards, common emitter pin 3.");
    p.q(
        "Q7.b",
        dv::Q2SC1583,
        "sink_source",
        "pitch_control",
        "common",
    );
    p.pins("2,1,3");
    p.note("2SC1583 G matched package half; identical D15 cards, common emitter pin 3.");
    p.d("D6", dv::D1S1555, "common", "0");
    p.r("R45", 10000.0, "log_output", "common");
    p.c("C8", 1e-10, "sum", "log_output");
    p.trim(
        "VR6",
        100000.0,
        trims.two_pitch,
        "@vp",
        "pitch_trim_wiper",
        "@vn",
    );
    p.note("100KB semi-fixed high-pitch adjustment; electrical fraction, uncalibrated by default.");
    p.r("R56", 470000.0, "pitch_trim_wiper", "pitch_control");
    p.r("R47", 100.0, "pitch_control", "0");
    p.pot(
        "VR2.PITCH",
        100000.0,
        tapers.pick(Taper::B, MeasuredLaw::Vco2Pitch),
        panel.interval,
        "@vp",
        "interval_wiper",
        "@vn",
    );
    p.note("Printed VR2 100KB twice; alias VR2.PITCH distinguishes VCO1 null VR2, replacing undocumented VR12 (T9).");
    p.r(
        "R55",
        pitch_sum.r55_ohms(),
        "interval_wiper",
        "pitch_control",
    );
    if pitch_sum != super::PitchSum::Drawing {
        p.note("36K (E24), not the drawing's 75K: PITCH spans the hardware reference's -26.3 to +27.7 semitones (owner, 2026-11-23).");
    }
    p.block("relaxation ramp and regenerative reset");
    p.j("Q8", dv::J2SK30AO, "sink_drain", "0", "sink_source");
    p.pins("3,2,1");
    p.note("2SK30A O; gate crosses pair collector without a dot and goes to ground, T1.");
    p.j("Q12", dv::J2SK30AGR, "@raw", "ramp", "buffer");
    p.pins("3,2,1");
    p.q(
        "Q11",
        dv::Q2SC1685S,
        "reset_drive",
        "reset_drive",
        "divider",
    );
    p.pins("2,3,1");
    p.q(
        "Q10",
        dv::Q2SC1685S,
        "reset_collector",
        "reset_drive",
        "ramp",
    );
    p.pins("2,3,1");
    p.q("Q9", dv::Q2SA564S, "pullup_base", "reset_collector", "@vp");
    p.pins("2,3,1");
    p.note("2SA564 S; collector is pullup_base (legacy node name), emitter on +15 V.");
    p.d("D7", dv::D1S1555, "pullup_base", "reset_drive");
    p.r("R59", 10000.0, "ramp", "sink_drain");
    p.r("R60", 10000.0, "buffer", "0");
    p.r("R57", 427.0, "@vp", "divider");
    p.r("R58", 427.0, "divider", "0");
    p.c("C11", 3e-09, "@vp", "timing_terminal");
    p.note("50 V polystyrene; drawing connects +15 V to ramp directly, separated here by the declared series loss.");
    p.r("TIMING_ESR_ASSUMED", 10.0, "timing_terminal", "ramp");
    p.note("10 ohm added series loss, absent from the drawing; retained assumption, never a printed resistor.");
    p.c("C10", 1e-07, "@vp", "0");
    p.ce("C9", 1e-05, "@vp", "0");
    p.note("10 uF, 16 V; positive terminal first, as drawn.");
    p.ce("C12", 1e-05, "buffer", "@vco2_saw");
    p.note("10 uF, 16 V; positive terminal first, as drawn.");
    p.r("R61", 10000.0, "@vco2_saw", "0");
    p.block("pulse comparator");
    p.r("R70", 100000.0, "@vp", "vco2_reference");
    p.r("R69", pulse.r69_ohms(), "vco2_reference", "0");
    match pulse {
        super::Vco2Pulse::Drawing => {}
        super::Vco2Pulse::Reference20261106 => {
            p.note("Not the drawing's 22K: D89 fits 20K to the hardware reference of 2026-11-06.")
        }
        super::Vco2Pulse::Reference20261123 => p.note(
            "Not the drawing's 22K: 19.8K (E192) fits the hardware reference's duty at five pitches (2026-11-23).",
        ),
    }
    p.oa(
        "IC6.a",
        dv::OA4558,
        "vco2_reference",
        "@vco2_saw",
        "@vco2_comparator",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R63", 100000.0, "@vco2_comparator", "vco2_pulse");
    p.r("R64", 6800.0, "vco2_pulse", "0");
    p.block("range switch contact");
    // The highest foot range has an open contact, not a sum-to-sum resistor (T12).
    let range = panel.range_two;
    assert!([1, 2, 4, 8].contains(&range));
    if range != 8 {
        p.link("SCALE2.contact", &format!("ladder{range}"), "sum");
        p.note("Selected range tap; 0.1 ohm under D16/T12. Highest range contact is open.");
    }
    p.block("VCO2 CV input normal");
    p.link("J24.normal", "@vco1_cv", "@vco2_cv");
    p.note("Drawn VCO2 CV switched normal, unpatched; 0.1 ohm under D16/T12.");
    p.finish()
}
