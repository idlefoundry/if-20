//! Literal drawing and aggregate inventory checks, separate from the reviewed fixture.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Kind, Part, Section, Taper},
};
use ms20_lab::{netlist, pitch};
use std::collections::BTreeSet;

fn all() -> Vec<Part> {
    circuit::parts(&pitch::SECTIONS, &Panel::default(), &Trims::default()).expect("pitch parts")
}
fn find<'a>(parts: &'a [Part], section: Section, id: &str) -> &'a Part {
    parts
        .iter()
        .find(|p| p.section == section && p.refdes == id)
        .expect("drawn part")
}
#[test]
fn pitch_tables_match_code_and_netlist_part_for_part() {
    for (section, expected, document) in [
        (
            Section::Keyboard,
            112,
            include_str!("../../../docs/circuit/keyboard.md"),
        ),
        (
            Section::Vco1,
            55,
            include_str!("../../../docs/circuit/vco1.md"),
        ),
        (
            Section::Vco2,
            47,
            include_str!("../../../docs/circuit/vco2.md"),
        ),
        (
            Section::Ring,
            11,
            include_str!("../../../docs/circuit/ring.md"),
        ),
        (
            Section::Mixer,
            11,
            include_str!("../../../docs/circuit/mixer.md"),
        ),
        (
            Section::TotalModulation,
            16,
            include_str!("../../../docs/circuit/total.md"),
        ),
    ] {
        let parts =
            circuit::section(section, &Panel::default(), &Trims::default()).expect("section");
        assert_eq!(parts.len(), expected, "{} count", section.id());
        let table = netlist::parts_table(&parts).expect("table");
        let start = format!("<!-- generated {} parts -->\n", section.id());
        let end = format!("<!-- end generated {} parts -->", section.id());
        let stored = document
            .split(&start)
            .nth(1)
            .expect("start marker")
            .split(&end)
            .next()
            .expect("end marker");
        assert_eq!(stored, table, "{} table", section.id());
        assert_eq!(table.lines().count(), parts.len() + 2);
        let net = netlist::elements(&parts).expect("netlist");
        let mut consumed = BTreeSet::new();
        for p in &parts {
            let expected = netlist::elements(std::slice::from_ref(p)).expect("part");
            let emitted: Vec<_> = net
                .lines()
                .filter(|l| l.ends_with(&format!(" $ {}", p.refdes)))
                .collect();
            assert_eq!(emitted, expected.lines().collect::<Vec<_>>());
            for line in emitted {
                assert!(consumed.insert(line));
            }
        }
        assert_eq!(consumed.len(), net.lines().count());
    }
}
#[test]
fn pitch_inventory_classes_and_package_pins_match_sources() {
    use Section::*;
    let parts = all();
    // Service PDF p. 11 at 300 dpi, 750 x 800 +250 +640 and +990 +440.
    // Selected metal-film readings: one 2.94k, one 4.27k, one 110k, one 5.11k.
    for (s, id, ohms) in [
        (Keyboard, "R34", 2940.),
        (Keyboard, "R35", 4270.),
        (TotalModulation, "R39", 110000.),
        (TotalModulation, "R40", 5110.),
        (TotalModulation, "R38", 100.),
        (Vco2, "R47", 100.),
    ] {
        assert_eq!(find(&parts, s, id).kind, Kind::R(ohms));
    }
    assert_eq!(find(&parts, Vco1, "R18").kind, Kind::R(100.));
    // R18's bare zigzag is not an additional certified metal-film 100 ohm part.
    assert_eq!(find(&parts, Keyboard, "C6").kind, Kind::C(0.22e-6));
    for (s, id, c) in [(Vco1, "C2", 6200e-12), (Vco2, "C11", 3000e-12)] {
        assert_eq!(find(&parts, s, id).kind, Kind::C(c));
    }
    for (s, id) in [(Vco1, "C1"), (Vco1, "C4"), (Vco2, "C9"), (Vco2, "C12")] {
        assert_eq!(find(&parts, s, id).kind, Kind::Ce(10e-6));
    }
    assert_eq!(find(&parts, Keyboard, "C18").kind, Kind::Ce(1e-6));
    // Literal aggregate numbers: 403 x18 MF, 427 x22 MF, 61.9k x17 MF.
    let kb: Vec<_> = parts.iter().filter(|p| p.section == Keyboard).collect();
    assert_eq!(
        kb.iter()
            .filter(|p| p.refdes.starts_with("KEY_SERIES") && p.kind == Kind::R(403.))
            .count(),
        18
    );
    assert_eq!(
        kb.iter()
            .filter(|p| p.refdes.starts_with("KEY_SERIES") && p.kind == Kind::R(427.))
            .count(),
        18
    );
    assert_eq!(find(&parts, Keyboard, "KEY_TERMINAL").kind, Kind::R(403.));
    for (s, id) in [(Vco1, "R16"), (Vco1, "R17"), (Vco2, "R57"), (Vco2, "R58")] {
        assert_eq!(find(&parts, s, id).kind, Kind::R(427.));
    }
    let shunts = kb
        .iter()
        .filter(|p| p.refdes.starts_with("KEY_SHUNT") && p.kind == Kind::R(61900.))
        .count();
    assert_eq!(shunts, 18);
    assert_eq!(
        shunts - 17,
        1,
        "D14's disclosed one-shunt excess must remain visible"
    );
    // Physical semiconductor packages, not amplified counts of pair or IC halves.
    for (model, instances, inventory) in [
        ("Q2SC1583", 4, 2),
        ("Q2SC1685S", 6, 13),
        ("Q2SA564S", 4, 4),
        ("J2SK30AO", 2, 4),
        ("J2SK30AGR", 3, 4),
        ("D1S1555", 12, 33),
    ] {
        let count = parts
            .iter()
            .filter(|p| match p.kind {
                Kind::Q(m) | Kind::J(m) | Kind::D(m) => m == model,
                _ => false,
            })
            .count();
        assert_eq!(count, instances);
        let physical = if model == "Q2SC1583" {
            count / 2
        } else {
            count
        };
        assert!(physical <= inventory);
    }
    let amps: BTreeSet<_> = parts
        .iter()
        .filter(|p| matches!(p.kind, Kind::OpAmp("OA4558")))
        .map(|p| p.refdes.split('.').next().expect("package"))
        .collect();
    assert_eq!(amps, BTreeSet::from(["IC2", "IC4", "IC6", "IC8", "IC13"]));
    assert!(amps.len() <= 17); // p. 11: uPC4558 C x17.
    assert_eq!(
        parts
            .iter()
            .filter(|p| matches!(
                p.kind,
                Kind::Subcircuit {
                    model: "CD4011",
                    ..
                }
            ))
            .count(),
        4
    ); // one physical package, four gates.
    for p in &parts {
        let expected = match p.kind {
            Kind::Q("Q2SC1583") => {
                if p.refdes.ends_with(".a") {
                    "4,5,3"
                } else {
                    "2,1,3"
                }
            }
            Kind::Q("Q2SC1685S" | "Q2SA564S") => "2,3,1", // E1 C2 B3 on both sheets.
            Kind::J(_) => "3,2,1",                        // 2SK30A sheet p. 1: S1 G2 D3.
            Kind::OpAmp(_) => {
                if p.refdes.ends_with(".a") {
                    "3,2,1,8,4"
                } else {
                    "5,6,7,8,4"
                }
            }
            Kind::Subcircuit {
                model: "TL081_NULL" | "CA3140_NULL",
                ..
            } => "3,2,6,7,4,1,5",
            Kind::Subcircuit {
                model: "CD4011", ..
            } => match p.refdes.as_str() {
                "IC1.a" => "9,8,10,14,7",
                "IC1.b" => "12,13,11,14,7",
                "IC1.c" => "1,2,3,14,7",
                "IC1.d" => "5,6,4,14,7",
                _ => panic!("extra gate"),
            },
            _ => continue,
        };
        assert_eq!(p.pins, expected, "{} package pins", p.refdes);
    }
    // p. 11 rotary/semi-fixed classes, with the drawing's taper letters.
    assert!(matches!(
        find(&parts, Keyboard, "VR4").kind,
        Kind::Rheostat {
            r: 100000.0,
            taper: Taper::B,
            ..
        }
    ));
    assert!(matches!(
        find(&parts, Keyboard, "VR10").kind,
        Kind::Rheostat {
            r: 2000000.0,
            taper: Taper::A,
            ..
        }
    ));
    for (s, id, r) in [
        (Keyboard, "VR3", 10000.),
        (Vco1, "VR2", 10000.),
        (Vco2, "VR5", 10000.),
        (Vco1, "VR1", 100000.),
        (Vco2, "VR6", 100000.),
    ] {
        assert!(matches!(find(&parts,s,id).kind,Kind::Trim{r:actual,..} if actual==r));
    }
    for (s, id, r, taper) in [
        (Vco1, "VR9", 1000000., Taper::B),
        (Vco2, "VR2.PITCH", 100000., Taper::B),
        (Mixer, "VR13", 100000., Taper::A),
        (Mixer, "VR14", 100000., Taper::B),
        (TotalModulation, "VR11", 100000., Taper::B),
        (TotalModulation, "VR15", 100000., Taper::A),
        (TotalModulation, "VR16", 100000., Taper::A),
    ] {
        assert!(
            matches!(find(&parts,s,id).kind,Kind::Pot{r:actual,taper:letter,..} if actual==r && letter==taper)
        );
    }
}
#[test]
fn range_and_waveform_contacts_follow_the_drawing() {
    use ms20_circuit::panel::{WaveformOne, WaveformTwo};
    for range in [1, 2, 4, 8] {
        let panel = Panel {
            range_one: range,
            range_two: range,
            ..Default::default()
        };
        for (section, refdes) in [
            (Section::Vco1, "SW-2.contact"),
            (Section::Vco2, "SCALE2.contact"),
        ] {
            let parts = circuit::section(section, &panel, &Trims::default()).expect("oscillator");
            let contact = parts.iter().find(|p| p.refdes == refdes);
            if range == 8 {
                assert!(contact.is_none());
            } else {
                let p = contact.expect("range contact");
                assert_eq!(p.kind, Kind::Link(0.1));
                assert_eq!(
                    p.nodes,
                    vec![
                        format!("{}_ladder{range}", section.id()),
                        format!("{}_sum", section.id())
                    ]
                );
            }
            assert!(
                !parts
                    .iter()
                    .any(|p| matches!(p.kind, Kind::Link(_)) && p.nodes[0] == p.nodes[1])
            );
        }
    }
    for (wave, source) in [
        (WaveformOne::Noise, "white"),
        (WaveformOne::Pulse, "vco1_pulse"),
        (WaveformOne::Saw, "vco1_saw_wave"),
        (WaveformOne::Triangle, "vco1_triangle"),
    ] {
        let panel = Panel {
            waveform_one: wave,
            ..Default::default()
        };
        let parts = circuit::mixer::parts(&panel);
        assert_eq!(
            find(&parts, Section::Mixer, "SW-1.signal").nodes,
            vec![source, "wave1"]
        );
    }
    for (wave, source, grounded) in [
        (WaveformTwo::Ring, "ring_wave", true),
        (WaveformTwo::Pulse, "vco2_vco2_pulse", false),
        (WaveformTwo::Square, "vco2_vco2_pulse", true),
        (WaveformTwo::Saw, "vco2_saw", false),
    ] {
        let panel = Panel {
            waveform_two: wave,
            ..Default::default()
        };
        let parts = circuit::mixer::parts(&panel);
        assert_eq!(
            find(&parts, Section::Mixer, "SW-4.signal").nodes,
            vec![source, "wave2"]
        );
        let reference = parts.iter().find(|p| p.refdes == "SW-4.reference");
        assert_eq!(reference.is_some(), grounded);
        if let Some(p) = reference {
            assert_eq!(p.nodes, vec!["vco2_vco2_reference", "0"]);
        }
    }
}
#[test]
fn keyboard_seventeen_shunt_candidates_remove_only_the_named_interior_shunt() {
    use circuit::keyboard::{self, Ladder};
    let base = keyboard::parts(&Panel::default(), &Trims::default());
    for odd_node in (3..=33).step_by(2) {
        let candidate = keyboard::parts_for_keys(
            &Panel::default(),
            &Trims::default(),
            Ladder::Inventory17Missing { odd_node },
            &[24],
        );
        let wanted: Vec<_> = base
            .iter()
            .filter(|p| p.refdes != format!("KEY_SHUNT{odd_node:02}"))
            .cloned()
            .collect();
        assert_eq!(candidate, wanted);
    }
}
