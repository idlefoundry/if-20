//! KLM-129 whole external signal processor, service PDF page 6.
//! Archive esp.rs, with review T5/T6/T7/T11/T13 and D15 device cards.
use crate::{
    Panel, Trims, devices as dv,
    part::{K, Kind, N, P, Part, Parts, Section, Taper, U},
};

/// C5 is printed 0.15 in both scans. The equal-capacitor reading remains explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C5 {
    Drawing,
    EqualCapacitorAlternative,
}

pub fn parts(panel: &Panel, trims: &Trims, c5: C5) -> Vec<Part> {
    let mut p = Parts::new(Section::ExternalSignalProcessor);
    audio(&mut p, panel, c5);
    envelope(&mut p, panel);
    frequency_voltage(&mut p, panel, trims);
    p.block("board decoupling");
    p.ce("C13", 100.0 * U, "@vp", "0");
    p.ce("C14", 100.0 * U, "0", "@vn");
    p.finish()
}
fn track(p: &mut Parts, id: &str, r: f64, taper: Taper, fraction: f64, a: &str, b: &str) {
    p.add(
        id,
        Kind::Rheostat {
            r,
            taper,
            pos: fraction,
        },
        &[a, b],
        "",
        "Electrical resistance fraction; taper letter is metadata only.",
    );
}
fn oa(p: &mut Parts, id: &str, plus: &str, minus: &str, out: &str, pins: &'static str) {
    p.oa(id, dv::OA4558, plus, minus, out, "@vp", "@vn", pins);
}
fn audio(p: &mut Parts, panel: &Panel, c5: C5) {
    p.block("signal level and amplifier output");
    p.r("R51", 2.2 * K, "@esp_input", "preamp_feed");
    p.pot(
        "VR7",
        1e6,
        Taper::B,
        1.0 - panel.esp_gain,
        "coupling_mid",
        "first_sum",
        "preamp_feed",
    );
    p.note("Upper end at C15/C16 midpoint, T5. No coupling anchor remains.");
    p.r("R53", 1e6, "first", "first_sum");
    p.c("C17", 100.0 * P, "first", "first_sum");
    oa(p, "IC7.a", "0", "first_sum", "first", "3,2,1,8,4");
    oa(p, "IC7.b", "0", "second_sum", "amplifier", "5,6,7,8,4");
    p.ce("C16", U, "coupling_mid", "first");
    p.note("Positive at midpoint; output-side capacitor is C16, T11.");
    p.ce("C15", U, "coupling_mid", "second_feed");
    p.r("R50", 10.0 * K, "second_feed", "second_sum");
    p.r("R49", 220.0 * K, "amplifier", "second_sum");
    p.r("R47", 22.0 * K, "amplifier", "@esp_amplifier_out");
    p.r("R46", 2.7 * K, "@esp_amplifier_out", "0");
    p.note("J9 has no normal contact, T7/D18.");
    p.block("low cut, two gangs of VR6");
    p.r("R55", 680.0, "amplifier", "hp_feed");
    p.r("R56", K, "hp_feed", "0");
    p.c("C12", 33.0 * N, "hp_feed", "hp_mid");
    p.c("C10", 33.0 * N, "hp_mid", "hp_plus");
    p.r("R52", 2.0 * K, "hp_mid", "hp_feedback_r");
    track(
        p,
        "VR6.hp_feedback",
        100.0 * K,
        Taper::C,
        1.0 - panel.esp_low_cut,
        "hp_feedback_r",
        "hp_out",
    );
    p.r("R45", 2.0 * K, "hp_plus", "hp_ground_r");
    track(
        p,
        "VR6.hp_ground",
        100.0 * K,
        Taper::C,
        1.0 - panel.esp_low_cut,
        "hp_ground_r",
        "0",
    );
    oa(p, "IC6.a", "hp_plus", "hp_out", "hp_out", "3,2,1,8,4");
    p.block("high cut, four gangs of VR5");
    for (name, input, out, ra, rb, cf, cg, amp, pins) in [
        (
            "one",
            "hp_out",
            "lp_one",
            "R44",
            "R42",
            "C8",
            "C9",
            "IC6.b",
            "5,6,7,8,4",
        ),
        (
            "two",
            "lp_one",
            "lp_two",
            "R43",
            "R41",
            "C5",
            "C7",
            "IC5.a",
            "3,2,1,8,4",
        ),
    ] {
        let before = format!("lp_{name}_before");
        let mid = format!("lp_{name}_mid");
        let after = format!("lp_{name}_after");
        let plus = format!("lp_{name}_plus");
        p.r(ra, 2.0 * K, input, &before);
        track(
            p,
            &format!("VR5.{name}_first"),
            100.0 * K,
            Taper::C,
            1.0 - panel.esp_high_cut,
            &before,
            &mid,
        );
        track(
            p,
            &format!("VR5.{name}_second"),
            100.0 * K,
            Taper::C,
            1.0 - panel.esp_high_cut,
            &mid,
            &after,
        );
        p.r(rb, 2.0 * K, &after, &plus);
        let value = if cf == "C5" && c5 == C5::Drawing {
            150.0 * N
        } else {
            15.0 * N
        };
        p.c(cf, value, &mid, out);
        if cf == "C5" {
            p.note("Printed 0.15 uF retained, T6. Named 0.015 uF alternative is not silently substituted.");
        }
        p.c(cg, 15.0 * N, &plus, "0");
        oa(p, amp, &plus, out, out, pins);
    }
    p.r("R39", 10.0 * K, "lp_two", "@esp_filter_out");
    p.r("R40", 2.7 * K, "@esp_filter_out", "0");
}
fn envelope(p: &mut Parts, panel: &Panel) {
    p.block("peak follower, threshold, trigger and indicators");
    p.d("D4", dv::D1S1555, "amplifier", "rectifier");
    oa(
        p,
        "IC1.a",
        "peak",
        "envelope_sum",
        "envelope_raw",
        "3,2,1,8,4",
    );
    oa(
        p,
        "IC1.b",
        "threshold",
        "envelope_raw",
        "trigger_drive",
        "5,6,7,8,4",
    );
    p.d("D1", dv::D1S1555, "trigger_drive", "trigger_diode");
    p.d("LED.trigger", dv::DLED, "@vp", "trigger_led_cathode");
    p.note("Unnumbered GD4-203RD indicator; named by its drawn function.");
    p.d("LED.peak", dv::DLED, "@vp", "peak_led_cathode");
    p.note("Unnumbered GD4-203RD peak indicator.");
    p.q("TR5", dv::Q2SC1685S, "peak_collector", "peak_base", "0");
    p.pins("2,3,1");
    p.r("R48", K, "rectifier", "peak");
    p.ce("C1", U, "peak", "0");
    for (id, a, b, r) in [
        ("R3", "peak", "0", 22.0 * K),
        ("R4", "envelope_raw", "envelope_sum", 100.0 * K),
        ("R2", "envelope_sum", "0", 100.0 * K),
        ("R11", "envelope_raw", "@esp_envelope_out", 2.7 * K),
        ("R35", "@esp_envelope_out", "0", 2.7 * K),
        ("R20", "@vp", "threshold_top", 680.0),
        ("R1", "threshold_bottom", "0", 820.0),
        ("R21", "threshold_wiper", "threshold", 3.3 * K),
        ("R19", "trigger_drive", "threshold", 100.0 * K),
        ("R9", "trigger_diode", "@esp_trigger_out", 4.3 * K),
        ("R34", "@esp_trigger_out", "0", 2.7 * K),
        ("R8", "trigger_drive", "trigger_led_cathode", 4.7 * K),
        ("R7", "peak_led_cathode", "peak_collector", 2.7 * K),
        ("R5", "envelope_raw", "peak_base", 100.0 * K),
        ("R6", "peak_base", "@vn", 150.0 * K),
    ] {
        p.r(id, r, a, b);
    }
    // The drawing gives no taper letter for VR3. Trim represents electrical position only.
    p.trim(
        "VR3",
        10.0 * K,
        panel.esp_threshold,
        "threshold_top",
        "threshold_wiper",
        "threshold_bottom",
    );
    p.note("Panel 10K with no taper printed; Kind::Trim supplies electrical fraction without assigning a taper.");
}
fn frequency_voltage(p: &mut Parts, panel: &Panel, trims: &Trims) {
    p.block("zero crossing and frequency-to-voltage timing");
    for (id, a, b, r) in [
        ("R33", "lp_two", "zero_minus", 10.0 * K),
        ("R30", "zero_plus", "0", K),
        ("R29", "zero_out", "zero_plus", 220.0 * K),
        ("R28", "@vp", "zero_out", 10.0 * K),
        ("R31", "@vp", "inverted_out", 10.0 * K),
        ("R13", "edge_one", "@vn", 12.0 * K),
        ("R15", "edge_two", "@vn", 12.0 * K),
        ("R12", "edge_one_diode", "fv_base", 47.0 * K),
        ("R14", "edge_two_diode", "fv_base", 47.0 * K),
        ("R10", "fv_base", "@vn", 10.0 * K),
        ("R16", "@vp", "fv_storage", 220.0 * K),
        ("R23", "fv_storage", "fv_pulse", 22.0 * K),
        ("R17", "@vp", "fv_threshold", 2.2e6),
        ("R24", "fv_pulse", "fv_threshold", 100.0 * K),
        ("R25", "fv_trim_mid", "fv_reference", 100.0 * K),
        ("R26", "@vp", "fv_reference", 15.0 * K),
        ("R27", "fv_pulse", "logic_input", 10.0 * K),
        ("R32", "logic_input", "@vp", 4.7 * K),
    ] {
        p.r(id, r, a, b);
    }
    for (id, plus, minus, out, pins) in [
        ("IC2.a", "zero_plus", "zero_minus", "zero_out", "5,4,2,3,12"),
        ("IC2.b", "0", "zero_out", "inverted_out", "7,6,1,3,12"),
        (
            "IC2.c",
            "fv_threshold",
            "fv_storage",
            "fv_pulse",
            "9,8,14,3,12",
        ),
        ("IC2.d", "@vn", "@vp", "fv_reference", "11,10,13,3,12"),
    ] {
        p.cmp(id, dv::UPC339, plus, minus, out, "@vp", "@vn", pins);
        p.note("Package +15/-15 V supplies inferred; not printed. Last output printed 3 corrected to 13 by the sheet, T13.");
    }
    p.c("C3", 220.0 * P, "zero_out", "edge_one");
    p.c("C4", 220.0 * P, "inverted_out", "edge_two");
    p.d("D2", dv::D1S1555, "edge_one", "edge_one_diode");
    p.d("D3", dv::D1S1555, "edge_two", "edge_two_diode");
    p.q("TR2", dv::Q2SC1685S, "fv_storage", "fv_base", "@vn");
    p.pins("2,3,1");
    p.c("C2", 12.0 * N, "fv_storage", "@vn");
    track(
        p,
        "VR2",
        100.0 * K,
        Taper::B,
        trims.esp_frequency,
        "fv_threshold",
        "fv_trim_mid",
    );
    p.note("Uncalibrated mid-track frequency trimmer, 100KB. Calibration remains later work.");
    p.block("CMOS chain and CV smoothing");
    for (id, a, b, pins) in [
        ("IC4.a", "logic_input", "logic_2", "1,2,14,7"),
        ("IC4.b", "logic_2", "logic_4", "3,4,14,7"),
        ("IC4.c", "logic_4", "logic_6", "5,6,14,7"),
        ("IC4.d", "logic_6", "logic_8", "9,8,14,7"),
        ("IC4.e", "logic_8", "logic_10", "11,10,14,7"),
        ("IC4.f", "logic_10", "logic_12", "13,12,14,7"),
    ] {
        p.subcircuit(id, dv::CD4069, &[a, b, "@vp", "0"], pins);
        p.note("+15/ground package supply inferred; drawing omits supplies. Third output printed 3 corrected to 6, T13.");
    }
    p.r("R37", 10.0 * K, "logic_12", "cv_before");
    track(
        p,
        "VR6.cv_first",
        100.0 * K,
        Taper::C,
        1.0 - panel.esp_low_cut,
        "cv_before",
        "cv_mid",
    );
    track(
        p,
        "VR6.cv_second",
        100.0 * K,
        Taper::C,
        1.0 - panel.esp_low_cut,
        "cv_mid",
        "cv_after",
    );
    p.r("R54", 10.0 * K, "cv_after", "cv_plus");
    p.c("C11", 56.0 * N, "cv_mid", "cv_drive");
    p.c("C6", 56.0 * N, "cv_plus", "0");
    p.subcircuit(
        "IC3",
        dv::TL081_NULL.name,
        &[
            "cv_plus", "cv_drive", "cv_drive", "@vp", "@vn", "cv_null1", "cv_null5",
        ],
        "3,2,6,7,4,1,5",
    );
    p.trim(
        "VR1",
        10.0 * K,
        trims.esp_null,
        "cv_null1",
        "cv_null_wiper",
        "cv_null5",
    );
    p.r("R22", 4.7 * K, "cv_null_wiper", "@vn");
    p.r("R36", 470.0, "cv_drive", "cv_top");
    p.r("R38", K, "cv_bottom", "0");
    p.pot(
        "VR4",
        10.0 * K,
        Taper::A,
        panel.esp_cv_adjust,
        "cv_top",
        "@esp_cv_out",
        "cv_bottom",
    );
}
