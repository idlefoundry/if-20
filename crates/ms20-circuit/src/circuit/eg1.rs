//! KLM-127 OLD PRODUCTION, service PDF page 4 at 300 dpi.
//! Transcribed from the drawing and reviewed builder at 2c66ae6, on D15 models.
use crate::{
    Panel, devices as dv,
    part::{Kind, MeasuredLaw, Part, Parts, Section, Taper},
};

pub fn parts(panel: &Panel) -> Vec<Part> {
    parts_tapered(panel, super::Tapers::Drawing)
}
/// As `parts`, with the time pots' tapers as `tapers` gives them.
pub fn parts_tapered(panel: &Panel, tapers: super::Tapers) -> Vec<Part> {
    parts_timed(panel, tapers, super::EgTracks::Drawing)
}
/// As `parts_tapered`, with the time rheostats' tracks as `tracks` gives them.
pub fn parts_timed(panel: &Panel, tapers: super::Tapers, tracks: super::EgTracks) -> Vec<Part> {
    use super::EgTrack;
    let mut p = Parts::new(Section::Eg1);
    p.block("S-trigger, delay, MOS timing and separate outputs");
    p.r("R158", 220000.0, "@vp", "trigger_pullup");
    p.d("D24", dv::D1S1555, "trigger_pullup", "@eg1_trigger");
    p.d("D23", dv::D1S1555, "trigger_pullup", "trigger_diode");
    p.q(
        "Q20",
        dv::Q2SC1685S,
        "trigger_collector",
        "trigger_base",
        "0",
    );
    p.pins("2,3,1");
    p.r("R157", 100000.0, "trigger_diode", "trigger_base");
    p.r("R156", 33000.0, "trigger_base", "0");
    p.r("R155", 2200.0, "@vp", "trigger_collector");
    p.add(
        "VR27",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg1Delay),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg1.delay,
        },
        &["trigger_collector", "delay_cap_terminal"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg1Delay) {
        p.note(note);
    }
    p.d(
        "D25",
        dv::D1S1555,
        "delay_cap_terminal",
        "trigger_collector",
    );
    p.r("R194", 3300.0, "delay_cap_terminal", "delay_cap");
    p.ce("C39", 6.8e-06, "delay_cap", "0");
    p.r("R167", 1000000.0, "delay_cap_terminal", "delay_gate");
    p.r("R166", 10000000.0, "delay_gate", "control");
    p.subcircuit(
        "IC19",
        dv::CD4007,
        &[
            "control",
            "@vp",
            "first",
            "0",
            "control",
            "delay_gate",
            "0",
            "first",
            "attack_terminal",
            "control",
            "release_terminal",
            "env",
            "first",
            "@vp",
        ],
        "1,2,3,4,5,6,7,8,9,10,11,12,13,14",
    );
    p.r("R159", 1000.0, "@vp", "release_reference");
    p.r("R160", 2000.0, "release_reference", "0");
    p.add(
        "VR29",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg1Release),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg1.release,
        },
        &["release_reference", "release_terminal"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg1Release) {
        p.note(note);
    }
    p.add(
        "VR28",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg1Attack),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg1.attack,
        },
        &["attack_terminal", "0"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg1Attack) {
        p.note(note);
    }
    p.ce("C38", 3.3e-06, "env", "0");
    p.note("3.3 uF / 16 V tantalum, parts list x1; reviewer calls it a generic C in the count table but confirms the tantalum inventory.");
    p.oa(
        "IC18.a",
        dv::OATL082,
        "env",
        "buffer",
        "buffer",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.oa(
        "IC18.b",
        dv::OATL082,
        "0",
        "negative_sum",
        "@eg1_negative",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R163", 20000.0, "buffer", "negative_sum");
    p.r("R162", 15000.0, "@eg1_negative", "negative_sum");
    p.r("R164", 2700.0, "buffer", "@eg1_reverse");
    p.r("R165", 2700.0, "@eg1_reverse", "0");
    p.link("J20.normal", "@eg2_trigger", "@eg1_trigger");
    p.note(
        "J20 normal is the J27 tip line, not an independent keyboard connection; D16/T12 contact.",
    );
    let mut result = p.finish();
    let mut distribution = Parts::new(Section::Eg1);
    distribution.block("KLM-128 three separate EG1 distribution branches");
    distribution.r("R1", 1000.0, "@eg1_negative", "@eg1_vco");
    distribution.r("R2", 2000.0, "@eg1_vco", "0");
    distribution.r("R19", 1000.0, "@eg1_negative", "@eg1_j12");
    distribution.r("R18", 2000.0, "@vp", "@eg1_j12");
    distribution.r("R20", 10000.0, "@eg1_negative", "@eg1_mvca");
    distribution.r("R21", 20000.0, "@vp", "@eg1_mvca");
    result.extend(distribution.finish().into_iter().map(|mut p| {
        p.board = crate::part::Board::Klm128;
        p
    }));
    result
}
