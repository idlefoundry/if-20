use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Kind, Part, Section, Taper},
};
use ms20_lab::{aux, netlist};
use std::collections::{BTreeMap, BTreeSet};
fn all() -> Vec<Part> {
    circuit::parts(&aux::SECTIONS, &Panel::default(), &Trims::default()).expect("parts")
}
fn find<'a>(parts: &'a [Part], s: Section, id: &str) -> &'a Part {
    parts
        .iter()
        .find(|p| p.section == s && p.refdes == id)
        .expect("source part")
}
#[test]
fn aux_tables_match_code_and_netlist_part_for_part() {
    for (section, count, doc) in [
        (
            Section::Noise,
            23,
            include_str!("../../../docs/circuit/noise.md"),
        ),
        (
            Section::SampleHold,
            18,
            include_str!("../../../docs/circuit/sh.md"),
        ),
        (
            Section::ModulationVca,
            17,
            include_str!("../../../docs/circuit/mvca.md"),
        ),
        (
            Section::Wheel,
            3,
            include_str!("../../../docs/circuit/wheel.md"),
        ),
        (
            Section::ExternalSignalProcessor,
            111,
            include_str!("../../../docs/circuit/esp.md"),
        ),
    ] {
        let parts =
            circuit::section(section, &Panel::default(), &Trims::default()).expect("section");
        assert_eq!(parts.len(), count);
        let table = netlist::parts_table(&parts).expect("table");
        let start = format!("<!-- generated {} parts -->\n", section.id());
        let end = format!("<!-- end generated {} parts -->", section.id());
        assert_eq!(
            doc.split(&start)
                .nth(1)
                .expect("start")
                .split(&end)
                .next()
                .expect("end"),
            table
        );
        let net = netlist::elements(&parts).expect("netlist");
        let mut used = BTreeSet::new();
        for p in &parts {
            let emitted: Vec<_> = net
                .lines()
                .filter(|l| l.ends_with(&format!(" $ {}", p.refdes)))
                .collect();
            let single = netlist::elements(std::slice::from_ref(p)).expect("part");
            assert_eq!(emitted, single.lines().collect::<Vec<_>>());
            for line in emitted {
                assert!(used.insert(line));
            }
        }
        assert_eq!(used.len(), net.lines().count());
    }
}
// SI multiplication can differ from a literal by one rounding bit. This is
// bounded to four machine epsilons, independently of simulator tolerances.
fn capacitor_matches(kind: &Kind, target: f64, polar: bool) -> bool {
    match kind {
        Kind::Ce(v) if polar => v.is_finite() && (v / target - 1.0).abs() <= 4.0 * f64::EPSILON,
        Kind::C(v) if !polar => v.is_finite() && (v / target - 1.0).abs() <= 4.0 * f64::EPSILON,
        _ => false,
    }
}
#[test]
fn aux_inventory_classes_and_package_pins_match_sources() {
    use Section::*;
    let p = all();
    // Service PDF p. 11, 300 dpi, documented crops in the pages. Drawing counts exclude helpers.
    for (section, expected) in [
        (Noise, 9),
        (SampleHold, 11),
        (ModulationVca, 11),
        (ExternalSignalProcessor, 55),
    ] {
        assert_eq!(
            p.iter()
                .filter(|p| p.section == section
                    && p.refdes.starts_with('R')
                    && matches!(p.kind, Kind::R(_)))
                .count(),
            expected
        );
    }
    let esp_ids: BTreeSet<_> = p
        .iter()
        .filter(|p| p.section == ExternalSignalProcessor && p.refdes.starts_with('R'))
        .map(|p| p.refdes.as_str())
        .collect();
    let expected: BTreeSet<_> = (1..=56)
        .filter(|i| *i != 18)
        .map(|i| format!("R{i}"))
        .collect();
    assert_eq!(esp_ids, expected.iter().map(String::as_str).collect());
    for (s, id, value) in [
        (Noise, "C7", 47e-12),
        (ExternalSignalProcessor, "C3", 220e-12),
        (ExternalSignalProcessor, "C4", 220e-12),
        (ExternalSignalProcessor, "C2", 12e-9),
        (ExternalSignalProcessor, "C17", 100e-12),
    ] {
        assert!(capacitor_matches(&find(&p, s, id).kind, value, false));
    }
    let caps: Vec<_> = p
        .iter()
        .filter(|p| matches!(p.kind, Kind::C(_) | Kind::Ce(_)))
        .collect();
    assert_eq!(caps.iter().filter(|p| p.section == Noise).count(), 7);
    assert_eq!(
        caps.iter()
            .filter(|p| p.section == ExternalSignalProcessor)
            .count(),
        17
    );
    for (value, count, inventory) in [(100e-6, 4, 4), (10e-6, 2, 12), (1e-6, 4, 6)] {
        let n = p
            .iter()
            .filter(|p| capacitor_matches(&p.kind, value, true))
            .count();
        assert_eq!(n, count);
        assert!(n <= inventory);
    }
    for (model, count, inventory) in [
        ("Q2SC644R", 1, 1),
        ("Q2SC1685S", 4, 13),
        ("J2SK30AGR", 1, 4),
        ("D1S1555", 6, 33),
        ("DLED", 2, 4),
    ] {
        let n = p
            .iter()
            .filter(|p| matches!(p.kind,Kind::Q(m)|Kind::J(m)|Kind::D(m) if m==model))
            .count();
        assert_eq!(n, count);
        assert!(n <= inventory);
    }
    let packages: BTreeSet<_> = p
        .iter()
        .filter(|p| p.kind == Kind::OpAmp("OA4558"))
        .map(|p| (p.board, p.refdes.split('.').next().expect("package")))
        .collect();
    assert_eq!(packages.len(), 7);
    assert!(packages.len() <= 17);
    assert_eq!(
        p.iter()
            .filter(|p| p.kind == Kind::Comparator("UPC339"))
            .count(),
        4
    ); // One of one listed physical packages.
    assert_eq!(
        p.iter()
            .filter(|p| p.kind
                == Kind::Subcircuit {
                    model: "CD4069",
                    terminals: 4
                })
            .count(),
        6
    ); // One of two listed packages.
    assert_eq!(
        p.iter()
            .filter(|p| p.kind
                == Kind::Subcircuit {
                    model: "HTV_PHOTO",
                    terminals: 4
                })
            .count(),
        1
    );
    assert_eq!(
        p.iter()
            .filter(|p| matches!(
                p.kind,
                Kind::Subcircuit {
                    model: "CA3140_NULL" | "TL081_NULL",
                    terminals: 7
                }
            ))
            .count(),
        2
    ); // Five compatible single amplifiers listed.
    for part in &p {
        let expected = match part.kind {
            Kind::Q("Q2SC1685S") => "2,3,1",
            Kind::J(_) => "3,2,1",
            Kind::OpAmp(_) => {
                if part.refdes.ends_with(".a") {
                    "3,2,1,8,4"
                } else {
                    "5,6,7,8,4"
                }
            }
            Kind::Comparator(_) => match part.refdes.as_str() {
                "IC2.a" => "5,4,2,3,12",
                "IC2.b" => "7,6,1,3,12",
                "IC2.c" => "9,8,14,3,12",
                "IC2.d" => "11,10,13,3,12",
                _ => panic!("comparator"),
            },
            Kind::Subcircuit {
                model: "CA3140_NULL" | "TL081_NULL",
                ..
            } => "3,2,6,7,4,1,5",
            Kind::Subcircuit {
                model: "CD4069", ..
            } => match part.refdes.as_str() {
                "IC4.a" => "1,2,14,7",
                "IC4.b" => "3,4,14,7",
                "IC4.c" => "5,6,14,7",
                "IC4.d" => "9,8,14,7",
                "IC4.e" => "11,10,14,7",
                "IC4.f" => "13,12,14,7",
                _ => panic!("inverter"),
            },
            _ => continue,
        };
        assert_eq!(part.pins, expected, "{}", part.refdes);
    }
    for (s, id, r) in [
        (SampleHold, "VR1", 10000.0),
        (ExternalSignalProcessor, "VR1", 10000.0),
    ] {
        assert!(matches!(find(&p,s,id).kind,Kind::Trim{r:actual,..} if actual==r));
    }
    for (s, id, r) in [
        (Noise, "VR3", 100000.0),
        (ExternalSignalProcessor, "VR2", 100000.0),
        (ModulationVca, "VR2", 22000.0),
    ] {
        assert!(
            matches!(find(&p,s,id).kind,Kind::Rheostat{r:actual,taper:Taper::B,..} if actual==r)
        );
    }
    let gang: BTreeMap<_, _> = p
        .iter()
        .filter(|p| {
            p.section == ExternalSignalProcessor
                && (p.refdes.starts_with("VR5.") || p.refdes.starts_with("VR6."))
        })
        .map(|p| (p.refdes.as_str(), &p.kind))
        .collect();
    assert_eq!(gang.len(), 8);
    for k in gang.values() {
        assert!(matches!(
            k,
            Kind::Rheostat {
                r: 100000.0,
                taper: Taper::C,
                ..
            }
        ));
    }
    // Drawing has two physical four-gang pots; p.11 lists one. This discrepancy stays explicit.
    assert_eq!(gang.len() / 4 - 1, 1);
    assert!(matches!(
        find(&p, ExternalSignalProcessor, "VR7").kind,
        Kind::Pot {
            r: 1000000.0,
            taper: Taper::B,
            ..
        }
    ));
    assert!(matches!(
        find(&p, ExternalSignalProcessor, "VR4").kind,
        Kind::Pot {
            r: 10000.0,
            taper: Taper::A,
            ..
        }
    ));
    assert!(matches!(
        find(&p, ExternalSignalProcessor, "VR3").kind,
        Kind::Trim { r: 10000.0, .. }
    )); // No taper printed.
}
#[test]
fn wheel_track_and_button_states_preserve_the_drawn_total() {
    for wheel in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for pressed in [false, true] {
            let p = circuit::wheel::parts(&Panel {
                wheel,
                button_pressed: pressed,
                ..Default::default()
            });
            let fixed = p
                .iter()
                .find(|p| p.refdes.ends_with("_half"))
                .expect("fixed half");
            assert_eq!(fixed.kind, Kind::R(5000.0));
            let moving = p
                .iter()
                .find(|p| matches!(p.kind, Kind::Pot { .. }))
                .expect("wiper");
            let Kind::Pot { r, pos, taper } = moving.kind else {
                panic!("pot")
            };
            assert_eq!(r, 5000.0);
            assert_eq!(taper, Taper::B);
            let (up, lo) = netlist::pot_halves(r, pos).expect("halves");
            assert_eq!(up + lo, 5000.0);
            assert!(up >= 0.1 && lo >= 0.1);
            assert_eq!(moving.nodes[1], "wheel");
            let button = p
                .iter()
                .find(|p| p.nodes == ["button", "0"])
                .expect("button");
            assert_eq!(
                button.kind,
                if pressed {
                    Kind::Link(0.1)
                } else {
                    Kind::R(1e15)
                }
            );
        }
    }
}
#[test]
fn esp_dc_paths_and_comparator_pullups_match_the_drawing() {
    let p = all();
    use Section::ExternalSignalProcessor as S;
    for (id, r, a, b) in [
        ("R28", 10000.0, "vp", "esp_zero_out"),
        ("R31", 10000.0, "vp", "esp_inverted_out"),
        ("R23", 22000.0, "esp_fv_storage", "esp_fv_pulse"),
        ("R16", 220000.0, "vp", "esp_fv_storage"),
        ("R26", 15000.0, "vp", "esp_fv_reference"),
        ("R30", 1000.0, "esp_zero_plus", "0"),
        ("R33", 10000.0, "esp_lp_two", "esp_zero_minus"),
        ("R13", 12000.0, "esp_edge_one", "vn"),
        ("R15", 12000.0, "esp_edge_two", "vn"),
    ] {
        let part = find(&p, S, id);
        assert_eq!(part.kind, Kind::R(r));
        assert_eq!(part.nodes, [a, b]);
    }
    // DC reachability through resistors, track segments, junctions, powered outputs and null laws.
    // Current-source-only ports and capacitor-only edges do not establish a DC reference.
    let parts: Vec<_> = p.iter().filter(|p| p.section == S).collect();
    let mut edges = Vec::new();
    for p in &parts {
        match p.kind {
            Kind::R(_) | Kind::Rheostat { .. } | Kind::D(_) => {
                edges.push((p.nodes[0].as_str(), p.nodes[1].as_str()))
            }
            Kind::Trim { .. } | Kind::Pot { .. } | Kind::Q(_) => {
                edges.push((p.nodes[0].as_str(), p.nodes[1].as_str()));
                edges.push((p.nodes[1].as_str(), p.nodes[2].as_str()));
            }
            Kind::OpAmp(_) | Kind::Comparator(_) => edges.push((p.nodes[2].as_str(), "0")),
            Kind::Subcircuit {
                model: "TL081_NULL",
                ..
            } => {
                for i in [2, 5, 6] {
                    edges.push((p.nodes[i].as_str(), "0"));
                }
            }
            Kind::Subcircuit {
                model: "CD4069", ..
            } => {
                edges.push((p.nodes[0].as_str(), "0"));
                edges.push((p.nodes[1].as_str(), "0"));
            }
            _ => (),
        }
    }
    let mut reached = BTreeSet::from(["0", "vp", "vn", "esp_input"]);
    loop {
        let n = reached.len();
        for (a, b) in &edges {
            if reached.contains(a) {
                reached.insert(*b);
            }
            if reached.contains(b) {
                reached.insert(*a);
            }
        }
        if reached.len() == n {
            break;
        }
    }
    for p in parts {
        for n in &p.nodes {
            assert!(reached.contains(n.as_str()), "no DC reference for {n}");
        }
    }
    // No undrawn J9 or J15 normal was reintroduced.
    assert!(!p.iter().any(|p| p.refdes.contains("normal")));
}
