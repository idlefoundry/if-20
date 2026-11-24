//! KLM-127 OLD PRODUCTION, service PDF page 4 at 300 dpi.
//! Transcribed from the drawing and reviewed builder at 2c66ae6, on D15 models.
use crate::{
    Panel, devices as dv,
    part::{Kind, MeasuredLaw, Part, Parts, Section, Taper},
};

/// R169's value: 4.3k by the owner's erratum (D35, the default), or 43K as printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SustainFeed {
    Printed43k,
    Erratum4k3,
    /// 4.12 kΩ (E96): the hardware reference of 2026-11-23's 5.05 V sustain top.
    Reference20261123,
}

pub fn parts(panel: &Panel) -> Vec<Part> {
    parts_with_sustain_feed(panel, SustainFeed::Erratum4k3)
}

pub fn parts_with_sustain_feed(panel: &Panel, feed: SustainFeed) -> Vec<Part> {
    parts_tapered(panel, feed, super::Tapers::Drawing)
}
/// As `parts_with_sustain_feed`, with the time pots' tapers as `tapers` gives them.
pub fn parts_tapered(panel: &Panel, feed: SustainFeed, tapers: super::Tapers) -> Vec<Part> {
    parts_built(panel, feed, tapers, super::Eg2Threshold::Drawing)
}
/// As `parts_tapered`, with the attack threshold's R181 built to `threshold` (D91 option (b)).
pub fn parts_built(
    panel: &Panel,
    feed: SustainFeed,
    tapers: super::Tapers,
    threshold: super::Eg2Threshold,
) -> Vec<Part> {
    parts_timed(panel, feed, tapers, threshold, super::EgTracks::Drawing)
}
/// As `parts_built`, with the time rheostats' tracks as `tracks` gives them.
pub fn parts_timed(
    panel: &Panel,
    feed: SustainFeed,
    tapers: super::Tapers,
    threshold: super::Eg2Threshold,
    tracks: super::EgTracks,
) -> Vec<Part> {
    use super::EgTrack;
    let mut p = Parts::new(Section::Eg2);
    p.block("S-trigger, hold, MOS timing and sustain-cancelled outputs");
    p.r("R193", 220000.0, "@vp", "trigger_pullup");
    p.r("R187", 100000.0, "trigger_diode", "trigger_base");
    p.r("R186", 33000.0, "trigger_base", "0");
    p.r("R185", 10000.0, "@vp", "trigger_collector");
    p.d("D31", dv::D1S1555, "trigger_pullup", "@eg2_trigger");
    p.d("D27", dv::D1S1555, "trigger_pullup", "trigger_diode");
    p.q(
        "Q22",
        dv::Q2SC1685S,
        "trigger_collector",
        "trigger_base",
        "0",
    );
    p.pins("2,3,1");
    p.subcircuit(
        "IC23.a",
        dv::CD4069,
        &["trigger_collector", "hold_charge", "@vp", "0"],
        "1,2,14,7",
    );
    p.subcircuit(
        "IC23.b",
        dv::CD4069,
        &["hold_first_gate", "hold_first_drive", "@vp", "0"],
        "3,4,14,7",
    );
    p.note("Hold inverter input printed 9, actual package pin 3 (output 4), T13; later inverter retains 9 -> 8.");
    p.subcircuit(
        "IC23.c",
        dv::CD4069,
        &["hold_second_gate", "hold_logic", "@vp", "0"],
        "5,6,14,7",
    );
    p.subcircuit(
        "IC23.d",
        dv::CD4069,
        &["hold_logic", "decay_gate", "@vp", "0"],
        "9,8,14,7",
    );
    p.subcircuit(
        "IC23.e",
        dv::CD4069,
        &["attack_gate_input", "attack_gate", "@vp", "0"],
        "11,10,14,7",
    );
    p.subcircuit(
        "IC23.f",
        dv::CD4069,
        &["trigger_pulse", "trigger_pulse_inverted", "@vp", "0"],
        "13,12,14,7",
    );
    p.add(
        "VR34",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg2Hold),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg2.hold,
        },
        &["hold_charge", "hold_cap"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg2Hold) {
        p.note(note);
    }
    p.ce("C42", 1e-05, "hold_cap", "0");
    p.d("D30", dv::D1S1555, "hold_cap", "hold_charge");
    p.d("D28", dv::D1S1555, "trigger_ac", "trigger_pulse");
    p.d(
        "D29",
        dv::D1S1555,
        "hold_second_gate",
        "trigger_pulse_inverted",
    );
    p.r("R190", 1000000.0, "hold_cap", "hold_first_gate");
    p.r("R188", 10000000.0, "hold_first_gate", "hold_logic");
    p.r("R189", 100000.0, "hold_first_drive", "hold_second_gate");
    p.c("C43", 2.2e-08, "trigger_collector", "trigger_ac");
    p.note("Printed C43 .022; reviewed C45 designator corrected under T10.");
    p.r("R191", 1000000.0, "trigger_ac", "0");
    p.r("R192", 1000000.0, "trigger_pulse", "0");
    p.r("R180", 470.0, "@vp", "attack_reference");
    p.r("R179", 680.0, "attack_reference", "0");
    p.add(
        "VR33",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg2Attack),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg2.attack,
        },
        &["attack_reference", "attack_terminal"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg2Attack) {
        p.note(note);
    }
    p.r(
        "R169",
        match feed {
            SustainFeed::Printed43k => 43000.0,
            SustainFeed::Erratum4k3 => 4300.0,
            SustainFeed::Reference20261123 => 4120.0,
        },
        "@vp",
        "sustain_top",
    );
    p.note("Printed 43K in both early scans; 4.3k by erratum (owner, D35): the manual's 0 to 5 V sustain needs it (43K reaches about 0.7 V). 43K kept as SustainFeed::Printed43k.");
    if feed == SustainFeed::Reference20261123 {
        p.note("4.12k (E96), not D35's 4.3k: SUSTAIN 10 holds the hardware reference's metered 5.05 V unloaded (5.07 V; 2026-11-23).");
    }
    p.r("R168", 2700.0, "sustain_top", "0");
    p.pot(
        "VR31.SUSTAIN",
        10000.0,
        Taper::B,
        panel.eg2.sustain,
        "sustain_top",
        "sustain_wiper",
        "0",
    );
    p.note("Printed VR31 10KB duplicates the release track number; SUSTAIN is a stated alias, not a renumbering.");
    p.r("R178", 1000.0, "decay_source", "decay_top");
    p.add(
        "VR32",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg2Decay),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg2.decay,
        },
        &["decay_top", "sustain_wiper"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg2Decay) {
        p.note(note);
    }
    p.add(
        "VR31.RELEASE",
        Kind::Rheostat {
            r: tracks.ohms(EgTrack::Eg2Release),
            taper: tapers.pick(Taper::A, MeasuredLaw::EgTime),
            pos: panel.eg2.release,
        },
        &["env", "release_sink"],
        "",
        "Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical.",
    );
    if let Some(note) = tracks.note(EgTrack::Eg2Release) {
        p.note(note);
    }
    p.note("Printed VR31 1MA duplicates the sustain pot number; RELEASE is a stated alias, not a renumbering.");
    p.ce("C40", 6.8e-06, "env", "0");
    p.note("6.8 uF / 16 V tantalum, the corrected annotation on the OLD drawing, not its crossed-out value.");
    p.subcircuit(
        "IC22",
        dv::CD4007,
        &[
            "@vp",
            "@vp",
            "decay_gate",
            "decay_source",
            "shared",
            "hold_logic",
            "0",
            "release_sink",
            "shared",
            "attack_gate",
            "attack_terminal",
            "env",
            "@vp",
            "@vp",
        ],
        "1,2,3,4,5,6,7,8,9,10,11,12,13,14",
    );
    p.oa(
        "IC21",
        dv::OATL081,
        "env",
        "@eg2_vca",
        "@eg2_vca",
        "@vp",
        "@vn",
        "3,2,6,7,4",
    );
    p.q(
        "Q21",
        dv::Q2SC1685S,
        "comparator_collector",
        "comparator_base",
        "0",
    );
    p.pins("2,3,1");
    p.r("R181", threshold.r181_ohms(), "@eg2_vca", "comparator_base");
    if threshold != super::Eg2Threshold::Drawing {
        p.note("Not the drawing's 43K: 39K (E24) ends the attack at the hardware reference's 4.80 to 4.84 V (2026-11-23, D91 option b).");
    }
    p.r("R176", 150000.0, "comparator_base", "@vn");
    p.r("R182", 100000.0, "comparator_base", "attack_gate");
    p.r("R184", 100000.0, "@vp", "comparator_collector");
    p.r("R200", 47000.0, "comparator_collector", "c41_top");
    p.r("R183", 100000.0, "c41_top", "attack_gate_input");
    p.c("C41", 3.3e-09, "c41_top", "decay_gate");
    p.d("D26", dv::D1S1555, "c41_top", "decay_gate");
    p.oa(
        "IC20.a",
        dv::OA4558,
        "positive",
        "sum",
        "reverse_drive",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.oa(
        "IC20.b",
        dv::OA4558,
        "0",
        "vcf_sum",
        "vcf_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.r("R171", 100000.0, "sustain_wiper", "positive");
    p.r("R172", 100000.0, "positive", "0");
    p.r("R177", 100000.0, "@eg2_vca", "sum");
    p.r("R173", 100000.0, "reverse_drive", "sum");
    p.r("R174", 10000.0, "reverse_drive", "vcf_sum");
    p.r("R175", 10000.0, "vcf_drive", "vcf_sum");
    p.r("R161", 1000.0, "vcf_drive", "@eg2_vcf");
    p.r("R170", 1000.0, "reverse_drive", "@eg2_reverse");
    p.link("J27.normal", "@keyboard_normal_trigger", "@eg2_trigger");
    p.finish()
}
