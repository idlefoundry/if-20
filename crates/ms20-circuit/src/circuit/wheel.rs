//! The printed unnumbered centre-tapped 10KB wheel and MS-102 button.
use crate::{
    Panel,
    part::{Part, Parts, Section, Taper},
};
pub fn parts(panel: &Panel) -> Vec<Part> {
    let mut p = Parts::new(Section::Wheel);
    p.block("grounded fixed midpoint and moving wiper");
    if panel.wheel <= 0.5 {
        p.r("WHEEL.upper_half", 5000.0, "@vp", "0");
        p.pot(
            "WHEEL.lower",
            5000.0,
            Taper::B,
            panel.wheel * 2.0,
            "0",
            "@wheel",
            "@vn",
        );
    } else {
        p.r("WHEEL.lower_half", 5000.0, "0", "@vn");
        p.pot(
            "WHEEL.upper",
            5000.0,
            Taper::B,
            (panel.wheel - 0.5) * 2.0,
            "@vp",
            "@wheel",
            "0",
        );
    }
    p.note("Unnumbered 10KB track split into equal 5k halves, inferred; fixed midpoint is grounded. Printed +/-5 V specification disagrees with rail ends.");
    p.block("momentary switch");
    if panel.button_pressed {
        p.link("MS-102.contact", "@button", "0");
        p.note("Unnumbered normally open contact, closed at 0.1 ohm under D16/T12.");
    } else {
        p.r("HELPER.button_anchor", 1e15, "@button", "0");
        p.note("Numerical reference for the open output; not a physical load, T12.");
    }
    p.finish()
}
