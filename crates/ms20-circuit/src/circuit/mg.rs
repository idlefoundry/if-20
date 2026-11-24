//! KLM-127 OLD PRODUCTION, service PDF page 4 at 300 dpi.
//! Transcribed from the drawing and reviewed builder at 2c66ae6, on D15 models.
use crate::{
    Panel, devices as dv,
    part::{MeasuredLaw, Part, Parts, Section, Taper},
};

pub fn parts(panel: &Panel) -> Vec<Part> {
    parts_tapered(panel, super::Tapers::Drawing)
}
/// As `parts`, with MG FREQ's taper as `tapers` gives it.
pub fn parts_tapered(panel: &Panel, tapers: super::Tapers) -> Vec<Part> {
    let mut p = Parts::new(Section::ModulationGenerator);
    p.block("JFET integrator, Schmitt feedback and output branches");
    p.j("Q17", dv::J2SK30AO, "shape_top", "gate17", "rate_feed");
    p.pins("3,2,1");
    p.note(
        "N-channel JFET as drawn; 2SK30A O rank inferred from inventory, not printed at this part.",
    );
    p.j("Q18", dv::J2SK30AO, "rate_feed", "gate18", "shape_bottom");
    p.pins("3,2,1");
    p.note(
        "N-channel JFET as drawn; 2SK30A O rank inferred from inventory, not printed at this part.",
    );
    p.oa(
        "IC14",
        dv::OATL081,
        "0",
        "integration_sum",
        "triangle_drive",
        "@vp",
        "@vn",
        "3,2,6,7,4",
    );
    p.oa(
        "IC15.a",
        dv::OA4558,
        "schmitt_plus",
        "0",
        "square_drive",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.oa(
        "IC15.b",
        dv::OA4558,
        "0",
        "square_drive",
        "inverted_square",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.pot(
        "VR26",
        1000000.0,
        Taper::B,
        panel.mg_shape,
        "shape_top",
        "integration_sum",
        "shape_bottom",
    );
    p.c("C22", 1e-07, "integration_sum", "triangle_drive");
    p.r("R149", 20000.0, "triangle_drive", "schmitt_plus");
    p.r("R150", 100000.0, "square_drive", "schmitt_plus");
    p.r("R151", 10000000.0, "inverted_square", "gate17");
    p.r("R153", 10000000.0, "square_drive", "gate18");
    p.r("R147", 2200.0, "square_drive", "rate_high");
    p.pot(
        "VR25",
        10000.0,
        tapers.pick(Taper::B, MeasuredLaw::MgFrequency),
        panel.mg_rate,
        "rate_high",
        "rate_wiper",
        "rate_low",
    );
    p.r("R148", 48.0, "rate_low", "0");
    p.note("48 ohm is printed in both scans, review r2. Non-standard value retained, not changed to 47 ohm.");
    p.r("R154", 8200.0, "rate_wiper", "rate_feed");
    p.r("R144", 1000.0, "triangle_drive", "@mg_triangle");
    p.d("D14", dv::D1S1555, "square_drive", "pulse_diode");
    p.d("LED1", dv::DLED, "led_anode", "@vn");
    p.note("Printed GD4-203RD. Generic electrical LED law under D15; no optical claim.");
    p.r("R145", 4300.0, "pulse_diode", "@mg_pulse");
    p.r("R146", 2700.0, "@mg_pulse", "0");
    p.r("R152", 4700.0, "inverted_square", "led_anode");
    p.finish()
}
