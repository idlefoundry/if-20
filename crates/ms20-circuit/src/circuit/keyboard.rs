//! KLM-127 OLD PRODUCTION, service PDF page 4, read at 300 dpi.
//! Reviewed builders at 2c66ae6, corrected by transcription review T1/T8/T9/T12.
use crate::{
    Panel, Trims, devices as dv,
    part::{Kind, MeasuredLaw, Part, Parts, Section, Taper},
};
/// D14 retains a named sensitivity family; no omitted interior node is authenticated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ladder {
    DrawingRegular18,
    Inventory17Missing { odd_node: usize },
}

pub fn parts(panel: &Panel, trims: &Trims) -> Vec<Part> {
    parts_for_keys(panel, trims, Ladder::DrawingRegular18, &[24])
}
pub fn parts_for_keys(panel: &Panel, trims: &Trims, ladder: Ladder, keys: &[usize]) -> Vec<Part> {
    parts_for_keys_tapered(panel, trims, ladder, keys, super::Tapers::Drawing)
}
/// As `parts_for_keys`, with PORTAMENTO's taper as `tapers` gives it (metadata for dial conversion).
pub fn parts_for_keys_tapered(
    panel: &Panel,
    trims: &Trims,
    ladder: Ladder,
    keys: &[usize],
    tapers: super::Tapers,
) -> Vec<Part> {
    parts_for_keys_built(panel, trims, ladder, keys, tapers, super::HoldCap::Drawing)
}
/// As `parts_for_keys_tapered`, with the hold capacitor C6 as `hold_cap` gives it.
pub fn parts_for_keys_built(
    panel: &Panel,
    trims: &Trims,
    ladder: Ladder,
    keys: &[usize],
    tapers: super::Tapers,
    hold_cap: super::HoldCap,
) -> Vec<Part> {
    if let Ladder::Inventory17Missing { odd_node } = ladder {
        assert!((3..=33).contains(&odd_node) && odd_node % 2 == 1);
    }
    let mut p = Parts::new(Section::Keyboard);
    p.block("compressed keyboard divider; D14 hypothesis");
    p.r("KEY_LOW_SHUNT", 6800.0, "key0", "0");
    p.note("Unnumbered 6.8k at the first contact, as drawn.");
    for i in 0..36 {
        p.r(
            &format!("KEY_SERIES{i:02}"),
            if i % 2 == 0 { 403.0 } else { 427.0 },
            &format!("key{i}"),
            &format!("key{}", i + 1),
        );
        p.note("Unnumbered intertap; undrawn middle expanded under D14, not authenticated.");
    }
    for i in (1..36).step_by(2) {
        if matches!(ladder, Ladder::Inventory17Missing {odd_node} if odd_node == i) {
            continue;
        }
        p.r(
            &format!("KEY_SHUNT{i:02}"),
            61900.0,
            &format!("key{i}"),
            "0",
        );
        p.note("Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen.");
    }
    p.r("KEY_TERMINAL", 403.0, "key36", "keyboard_bus");
    p.note("Unnumbered terminal resistor; bare zigzag, unlike oval metal-film intertaps.");
    for (i, key) in keys.iter().enumerate() {
        assert!(*key <= 36 && !keys[..i].contains(key));
        p.add(
            &format!("KEY{key}"),
            Kind::KeyContact,
            &["@vp", &format!("key{key}"), "@key_pressed", "0"],
            "",
            "Unnumbered ideal contact, A3. Unselected contacts are open; 0.1 ohm under D16.",
        );
    }
    p.block("pitch follower, portamento and hold");
    p.r("R34", 2940.0, "keyboard_bus", "key_plus");
    p.r("R35", 4270.0, "key_plus", "0");
    p.add(
        "VR4",
        Kind::Rheostat {
            r: 100000.0,
            taper: Taper::B,
            pos: trims.keyboard_ratio,
        },
        &["keyboard_bus", "key_ratio_low"],
        "",
        "100KB ratio trim; only the two used track terminals are drawn.",
    );
    p.r("R33", 68000.0, "key_ratio_low", "0");
    p.oa(
        "IC4.a",
        dv::OA4558,
        "key_plus",
        "key_buffer",
        "key_buffer",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R30", 680.0, "key_buffer", "portamento_feed");
    p.add(
        "VR10",
        Kind::Rheostat {
            r: 2000000.0,
            taper: tapers.pick(Taper::A, MeasuredLaw::Portamento),
            pos: panel.portamento,
        },
        &["portamento_feed", "key_channel"],
        "",
        "2MA portamento, electrical resistance fraction; no taper law inferred.",
    );
    p.r("R31", 10000000.0, "portamento_feed", "key_hold_gate");
    p.c("C7", 1e-10, "key_hold_gate", "0");
    p.j(
        "J23",
        dv::J2SK30AGR,
        "key_channel",
        "key_hold_gate",
        "key_storage",
    );
    p.pins("3,2,1");
    p.note("2SK30A GR; unlettered channel ends assigned D=key_channel, S=key_storage (review U7).");
    p.subcircuit(
        "IC5",
        dv::CA3140_NULL.name,
        &[
            "key_storage",
            "key_buffered",
            "key_buffered",
            "@vp",
            "@vn",
            "key_null1",
            "key_null5",
        ],
        "3,2,6,7,4,1,5",
    );
    p.c("C6", hold_cap.c6_farads(), "key_storage", "0");
    if hold_cap != super::HoldCap::Drawing {
        p.note("270n (E12), not the drawing's 220n: PORTAMENTO reaches the hardware reference's marks 9 and 10 (owner, 2026-11-23); the hold after release checked in ngspice.");
    }
    p.trim(
        "VR3",
        10000.0,
        trims.keyboard_null,
        "key_null1",
        "key_null_wiper",
        "key_null5",
    );
    p.r("R32", 1000.0, "key_null_wiper", "@vn");
    p.r("R46", 100.0, "key_buffered", "@keyboard_cv");
    p.block("trigger detector and LED load");
    p.r("R141", 100000.0, "keyboard_bus", "key_detect_minus");
    p.r("R88", 33000.0, "@vp", "key_detect_plus");
    p.r("R87", 1000.0, "key_detect_plus", "0");
    p.oa(
        "IC13.a",
        dv::OA4558,
        "key_detect_plus",
        "key_detect_minus",
        "key_detect",
        "@vp",
        "@vn",
        "3,2,1,8,4",
    );
    p.r("R85", 1000000.0, "key_detect", "key_trigger_delay");
    p.c("C17", 1e-08, "key_trigger_delay", "0");
    p.r("R84", 1000000.0, "key_trigger_delay", "key_trigger_plus");
    p.r("R83", 10000000.0, "key_trigger_drive", "key_trigger_plus");
    p.oa(
        "IC13.b",
        dv::OA4558,
        "key_trigger_plus",
        "0",
        "key_trigger_drive",
        "@vp",
        "@vn",
        "5,6,7,8,4",
    );
    p.d("D11", dv::D1S1555, "key_trigger_drive", "key_trigger_diode");
    p.r("R82", 4300.0, "key_trigger_diode", "@keyboard_trigger");
    p.r("R81", 2700.0, "@keyboard_trigger", "0");
    p.r(
        "R80",
        100000.0,
        "key_trigger_drive",
        "@keyboard_normal_trigger",
    );
    p.d("LED2", dv::DLED, "@vp", "key_led_cathode");
    p.r("R89", 4700.0, "key_led_cathode", "key_trigger_drive");
    p.block("edge detector and hold gate");
    p.c("C21", 1e-09, "keyboard_bus", "key_edge_feed");
    p.r("R142", 68000.0, "key_edge_feed", "key_edge_base");
    p.q(
        "Q16",
        dv::Q2SC1685S,
        "key_edge_collector",
        "key_edge_base",
        "0",
    );
    p.pins("2,3,1");
    p.r("R140", 6800.0, "@vp", "key_edge_collector");
    p.r("R143", 3300000.0, "key_edge_collector", "key_edge_base");
    p.c("C20", 2.2e-11, "key_edge_collector", "key_edge_base");
    p.c("C19", 2.2e-08, "key_edge_collector", "key_p15_base");
    p.r("R139", 100000.0, "key_p15_base", "0");
    p.r("R137", 100000.0, "@vp", "key_p15_emitter");
    p.r("R135", 100000.0, "@vp", "key_p14_emitter");
    p.ce("C18", 1e-06, "key_p15_emitter", "key_p14_emitter");
    p.note("1 uF, 50 V; plus on Q15 emitter, as drawn.");
    p.q(
        "Q15",
        dv::Q2SA564S,
        "key_p15_collector",
        "key_p15_base",
        "key_p15_emitter",
    );
    p.pins("2,3,1");
    p.note("Drawing A564A S; inventory 2SA564 S. A suffix remains unresolved; D15 family proxy.");
    p.q(
        "Q14",
        dv::Q2SA564S,
        "key_p14_collector",
        "0",
        "key_p14_emitter",
    );
    p.pins("2,3,1");
    p.note("Drawing A564A S; inventory 2SA564 S. A suffix remains unresolved; D15 family proxy.");
    p.r("R138", 47000.0, "key_p15_collector", "@vn");
    p.r("R136", 47000.0, "key_p14_collector", "@vn");
    p.d("D13", dv::D1S1555, "key_p15_collector", "key_hold_base");
    p.d("D12", dv::D1S1555, "key_p14_collector", "key_hold_base");
    p.d(
        "D_HOLD_UNNUMBERED",
        dv::D1S1555,
        "key_detect_diode",
        "key_hold_base",
    );
    p.note("Unnumbered diode above R134, default 1S-1555, identified by its terminals.");
    p.q(
        "Q13",
        dv::Q2SC1685S,
        "key_hold_gate",
        "key_hold_base",
        "key_hold_emitter",
    );
    p.pins("2,3,1");
    p.r("R86", 47000.0, "key_detect", "key_detect_diode");
    p.r("R133", 100000.0, "key_hold_emitter", "key_hold_base");
    p.r("R134", 4700.0, "key_hold_emitter", "0");
    p.r("R132", 6800.0, "key_hold_emitter", "@vn");
    p.block("keyboard CV normal and pull-up");
    p.link("J26.normal", "@keyboard_cv", "@vco1_cv");
    p.note("Drawn switched normal, unpatched; 0.1 ohm under D16/T12.");
    p.r("R207", 22000000.0, "@vp", "@vco1_cv");
    p.finish()
}
