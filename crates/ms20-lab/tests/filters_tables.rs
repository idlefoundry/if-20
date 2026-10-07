//! Generated-table checks and literal drawing / aggregate-inventory targets.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Board, Kind, Part, Section, Taper},
};
use ms20_lab::{filters, netlist};
use std::collections::BTreeSet;

fn all() -> Vec<Part> {
    circuit::parts(&filters::SECTIONS, &Panel::default(), &Trims::default()).expect("parts")
}
fn find<'a>(parts: &'a [Part], section: Section, id: &str) -> &'a Part {
    parts
        .iter()
        .find(|p| p.section == section && p.instance.is_empty() && p.refdes == id)
        .expect("drawn part")
}
#[test]
fn filter_side_tables_match_code_and_netlist_part_for_part() {
    for (section, count, document) in [
        (
            Section::HighPass,
            47,
            include_str!("../../../docs/circuit/hp.md"),
        ),
        (
            Section::LowPass,
            41,
            include_str!("../../../docs/circuit/lp.md"),
        ),
        (
            Section::VcaOutput,
            17,
            include_str!("../../../docs/circuit/vca.md"),
        ),
        (
            Section::Eg1,
            32,
            include_str!("../../../docs/circuit/eg1.md"),
        ),
        (
            Section::Eg2,
            56,
            include_str!("../../../docs/circuit/eg2.md"),
        ),
        (
            Section::ModulationGenerator,
            21,
            include_str!("../../../docs/circuit/mg.md"),
        ),
    ] {
        let parts =
            circuit::section(section, &Panel::default(), &Trims::default()).expect("section");
        assert_eq!(parts.len(), count, "{} count", section.id());
        let table = netlist::parts_table(&parts).expect("table");
        let start = format!("<!-- generated {} parts -->\n", section.id());
        let end = format!("<!-- end generated {} parts -->", section.id());
        let stored = document
            .split(&start)
            .nth(1)
            .expect("start")
            .split(&end)
            .next()
            .expect("end");
        assert_eq!(stored, table, "{} table", section.id());
        assert_eq!(table.lines().count(), parts.len() + 2);
        let net = netlist::elements(&parts).expect("netlist");
        let mut consumed = BTreeSet::new();
        for p in &parts {
            let expected = netlist::elements(std::slice::from_ref(p)).expect("part");
            for line in expected.lines() {
                assert_eq!(
                    net.lines().filter(|l| *l == line).count(),
                    1,
                    "{} missing or repeated",
                    p.refdes
                );
                assert!(consumed.insert(line.to_string()));
            }
        }
        assert_eq!(consumed.len(), net.lines().count());
        for p in parts.iter().filter(|p| !p.instance.is_empty()) {
            assert!(table.contains(&format!(
                "| {}.{} |",
                p.instance.to_ascii_uppercase(),
                p.refdes
            )));
        }
    }
}
#[test]
fn filter_inventory_classes_and_package_pins_match_sources() {
    use Section::*;
    let parts = all();
    assert!(
        parts
            .iter()
            .flat_map(|p| &p.nodes)
            .all(|n| *n == n.to_ascii_lowercase())
    );
    // Page 11 at 300 dpi: 750 x 800 +250 +440; 750 x 720 +250 +1900;
    // 750 x 650 +250 +2540; 1000 x 800 +990 +1230; 820 x 620 +990 +1900.
    // Inventory is aggregate, not a per-designator bill of materials (D12).
    for (value, ids, inventory) in [
        (
            10e-6,
            vec![
                (HighPass, "C16"),
                (LowPass, "C31"),
                (VcaOutput, "C35"),
                (Eg2, "C42"),
            ],
            12,
        ),
        (33e-6, vec![(HighPass, "C14"), (LowPass, "C32")], 2),
        (220e-6, vec![(HighPass, "C25")], 1),
        (1e-6, vec![(VcaOutput, "C33")], 6),
        (3.3e-6, vec![(Eg1, "C38")], 1),
        (6.8e-6, vec![(Eg1, "C39"), (Eg2, "C40")], 2),
    ] {
        for (section, id) in &ids {
            assert_eq!(find(&parts, *section, id).kind, Kind::Ce(value));
        }
        assert!(ids.len() <= inventory);
    }
    assert_eq!(
        find(&parts, HighPass, "C25").nodes,
        vec!["0", "filter_negative"]
    );
    assert_eq!(
        find(&parts, VcaOutput, "C35").nodes,
        vec!["vca_sum", "vca_emitter"]
    );
    // All three listed metal-film 1k and 2k resistors are visible here as ovals.
    for (r, ids, inventory) in [
        (1000.0, vec!["R1", "R19", "R159"], 3),
        (2000.0, vec!["R2", "R18", "R160"], 3),
        (10000.0, vec!["R20"], 1),
        (20000.0, vec!["R21"], 2),
    ] {
        for id in &ids {
            assert_eq!(find(&parts, Eg1, id).kind, Kind::R(r));
        }
        assert!(ids.len() <= inventory);
    }
    let dist: Vec<_> = parts
        .iter()
        .filter(|p| p.section == Eg1 && p.board == Board::Klm128)
        .collect();
    assert_eq!(dist.len(), 6);
    assert_eq!(find(&parts, Eg1, "R162").kind, Kind::R(15000.0));
    assert_eq!(find(&parts, Eg1, "R163").kind, Kind::R(20000.0));
    // Four of seven solid 10M parts: MG gates and envelope regeneration.
    for (s, id) in [
        (ModulationGenerator, "R151"),
        (ModulationGenerator, "R153"),
        (Eg1, "R166"),
        (Eg2, "R188"),
    ] {
        assert_eq!(find(&parts, s, id).kind, Kind::R(1e7));
    }
    let external: Vec<_> = parts.iter().filter(|p| p.board != Board::Korg35).collect();
    for (model, expected, inventory) in [
        ("Q2SC1685S", 3, 13),
        ("Q2SC945", 1, 1),
        ("J2SK30AO", 2, 4),
        ("D1S1555", 15, 33),
        ("DLED", 1, 4),
    ] {
        let count = external
            .iter()
            .filter(|p| match p.kind {
                Kind::Q(m) | Kind::J(m) | Kind::D(m) => m == model,
                _ => false,
            })
            .count();
        assert_eq!(count, expected, "{model}");
        assert!(count <= inventory);
    }
    for (model, packages, inventory) in [
        ("CD4007", BTreeSet::from(["IC19", "IC22"]), 2),
        ("CD4069", BTreeSet::from(["IC23"]), 2),
        ("OATL082", BTreeSet::from(["IC18"]), 1),
        ("OATL081", BTreeSet::from(["IC14", "IC21"]), 5),
        (
            "OA4558",
            BTreeSet::from(["IC8", "IC11", "IC12", "IC15", "IC20"]),
            17,
        ),
    ] {
        let actual: BTreeSet<_> = external
            .iter()
            .filter(|p| match p.kind {
                Kind::OpAmp(m) => m == model,
                Kind::Subcircuit { model: m, .. } => m == model,
                _ => false,
            })
            .map(|p| p.refdes.split('.').next().expect("package"))
            .collect();
        assert_eq!(actual, packages);
        assert!(actual.len() <= inventory);
    }
    for (section, instance, package) in [(HighPass, "ic9", "IC9"), (LowPass, "ic10", "IC10")] {
        let internal: Vec<_> = parts
            .iter()
            .filter(|p| p.section == section && p.instance == instance)
            .collect();
        assert_eq!(internal.len(), 11);
        assert!(internal.iter().all(|p| p.board == Board::Korg35));
        for (id, r) in [
            ("R1", 47000.0),
            ("R2", 680.0),
            ("R3", 470000.0),
            ("R4", 10000.0),
            ("R5", 820.0),
            ("R6", 10000.0),
        ] {
            assert_eq!(
                internal
                    .iter()
                    .find(|p| p.refdes == id)
                    .expect("Mori resistor")
                    .kind,
                Kind::R(r)
            );
        }
        for id in ["Q1", "Q2", "Q3"] {
            assert_eq!(
                internal
                    .iter()
                    .find(|p| p.refdes == id)
                    .expect("Mori NPN")
                    .kind,
                Kind::Q("Q2SC1623")
            );
        }
        assert_eq!(
            internal
                .iter()
                .find(|p| p.refdes == "Q4")
                .expect("Mori JFET")
                .kind,
            Kind::J("J2SK94")
        );
        assert_eq!(
            internal
                .iter()
                .find(|p| p.refdes == "Q5")
                .expect("Mori PNP")
                .kind,
            Kind::Q("Q2SA812")
        );
        assert!(matches!(
            find(&parts, section, package).kind,
            Kind::Boundary { terminals: 8, .. }
        ));
    }
    for p in &parts {
        let expected = match p.kind {
            Kind::Q("Q2SC1685S" | "Q2SC945") => "2,3,1", // E1 C2 B3 on cached NEC sheets.
            Kind::J("J2SK30AO") => "3,2,1",              // 2SK30A: S1 G2 D3.
            Kind::OpAmp("OATL081") => "3,2,6,7,4",
            Kind::OpAmp("OA4558" | "OATL082") => {
                if p.refdes.ends_with(".b") {
                    "5,6,7,8,4"
                } else {
                    "3,2,1,8,4"
                }
            }
            Kind::Boundary { terminals: 8, .. } => "1,2,3,4,5,6,7,8",
            Kind::Subcircuit {
                model: "CD4007", ..
            } => "1,2,3,4,5,6,7,8,9,10,11,12,13,14",
            Kind::Subcircuit {
                model: "CD4069", ..
            } => match p.refdes.as_str() {
                "IC23.a" => "1,2,14,7",
                "IC23.b" => "3,4,14,7",
                "IC23.c" => "5,6,14,7",
                "IC23.d" => "9,8,14,7",
                "IC23.e" => "11,10,14,7",
                "IC23.f" => "13,12,14,7",
                _ => panic!("extra inverter"),
            },
            _ => continue,
        };
        assert_eq!(p.pins, expected, "{} package pins", p.refdes);
    }
    // Page 11 pots: 1000 x 800 +1650 +440; semi-fixed 100KB x7.
    for (s, id, r, taper) in [
        (HighPass, "VR17", 1e5, Taper::A),
        (HighPass, "VR18", 1e5, Taper::A),
        (HighPass, "VR19", 1e4, Taper::B),
        (HighPass, "VR20", 1e5, Taper::B),
        (LowPass, "VR21", 1e5, Taper::B),
        (LowPass, "VR22", 1e4, Taper::B),
        (LowPass, "VR23", 1e5, Taper::A),
        (LowPass, "VR24", 1e5, Taper::A),
        (Eg2, "VR31.SUSTAIN", 1e4, Taper::B),
        (ModulationGenerator, "VR25", 1e4, Taper::B),
        (ModulationGenerator, "VR26", 1e6, Taper::B),
        (VcaOutput, "VOLUME_UNNUMBERED", 1e4, Taper::A),
    ] {
        assert!(
            matches!(find(&parts,s,id).kind,Kind::Pot{r:drawn,taper:letter,..} if drawn==r && letter==taper)
        );
    }
    for (s, id, r) in [
        (Eg1, "VR27", 2e6),
        (Eg1, "VR28", 2e6),
        (Eg1, "VR29", 2e6),
        (Eg2, "VR33", 2e6),
        (Eg2, "VR34", 2e6),
        (Eg2, "VR32", 1e6),
        (Eg2, "VR31.RELEASE", 1e6),
    ] {
        assert!(
            matches!(find(&parts,s,id).kind,Kind::Rheostat{r:drawn,taper:Taper::A,..} if drawn==r)
        );
    }
    for (s, id) in [(HighPass, "VR7"), (LowPass, "VR8")] {
        assert!(matches!(
            find(&parts, s, id).kind,
            Kind::Trim { r: 100000.0, .. }
        ));
    }
    assert_eq!(
        external
            .iter()
            .filter(|p| matches!(
                p.kind,
                Kind::Pot {
                    r: 10000.0,
                    taper: Taper::B,
                    ..
                }
            ))
            .count(),
        4
    );
    assert_eq!(
        external
            .iter()
            .filter(|p| matches!(
                p.kind,
                Kind::Rheostat {
                    r: 2000000.0,
                    taper: Taper::A,
                    ..
                }
            ))
            .count(),
        5
    ); // Sixth is keyboard VR10.
    assert_eq!(
        external
            .iter()
            .filter(|p| matches!(
                p.kind,
                Kind::Rheostat {
                    r: 1000000.0,
                    taper: Taper::A,
                    ..
                }
            ))
            .count(),
        2
    );
}
#[test]
fn review_fixes_rank_alternatives_and_open_readings_remain_explicit() {
    use Section::*;
    let parts = all();
    assert_eq!(find(&parts, Eg2, "C43").kind, Kind::C(22e-9));
    assert!(!parts.iter().any(|p| p.refdes == "C45"
        || p.refdes == "J22.normal"
        || p.refdes.contains("p3_")
        || p.refdes == "Ranchor"));
    assert_eq!(find(&parts, Eg2, "IC23.b").pins, "3,4,14,7");
    assert!(find(&parts, Eg2, "IC23.b").note.contains("T13"));
    for (id, s, a, b) in [
        ("D9", HighPass, "hp_gain_output", "hp_negative"),
        ("D10", HighPass, "hp_negative", "hp_gain_output"),
        ("D20", LowPass, "lp_negative", "lp_gain_output"),
        ("D21", LowPass, "lp_gain_output", "lp_negative"),
    ] {
        assert_eq!(find(&parts, s, id).nodes, vec![a, b]);
    }
    for id in ["R42", "R47"] {
        let p = find(&parts, VcaOutput, id);
        assert_eq!(p.board, Board::Klm128);
        assert_eq!(p.kind, Kind::R(4700.0));
        assert_eq!(p.nodes, vec!["signal_output", "0"]);
    }
    assert_eq!(
        find(&parts, HighPass, "R108").nodes,
        vec!["hp_out", "lp_input"]
    );
    assert_eq!(find(&parts, HighPass, "R109").nodes, vec!["lp_input", "0"]);
    assert_eq!(find(&parts, HighPass, "R108").kind, Kind::R(2200.0));
    assert_eq!(find(&parts, HighPass, "R109").kind, Kind::R(47.0));
    assert_eq!(find(&parts, LowPass, "R127").kind, Kind::R(2200.0));
    assert!(!find(&parts, LowPass, "R127").note.is_empty());
    assert_eq!(
        find(&parts, ModulationGenerator, "R148").kind,
        Kind::R(48.0)
    );
    assert_eq!(find(&parts, Eg2, "R169").kind, Kind::R(43000.0));
    let drawing = circuit::eg2::parts(&Panel::default());
    let alternative = circuit::eg2::parts_with_sustain_feed(
        &Panel::default(),
        circuit::eg2::SustainFeed::ArchiveHypothesis4k3,
    );
    assert_eq!(find(&alternative, Eg2, "R169").kind, Kind::R(4300.0));
    for (a, b) in drawing.iter().zip(&alternative) {
        if a.refdes != "R169" {
            assert_eq!(a, b);
        }
    }
    for (rank, resistor, r) in [
        (circuit::vca::Rank::GreenBlue, "R124", 1e6),
        (circuit::vca::Rank::OrangeYellow, "R126", 680000.0),
    ] {
        let parts = circuit::vca::parts_for_rank(&Panel::default(), rank);
        assert_eq!(find(&parts, VcaOutput, resistor).kind, Kind::R(r));
        assert_eq!(
            parts
                .iter()
                .filter(|p| ["R124", "R126"].contains(&p.refdes.as_str()))
                .count(),
            1
        );
    }
    let normals: Vec<_> = parts
        .iter()
        .filter(|p| matches!(p.kind, Kind::Link(_)))
        .map(|p| {
            (
                p.refdes.as_str(),
                p.nodes.iter().map(String::as_str).collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        normals,
        vec![
            ("J14.normal", vec!["eg2_vcf", "hp_eg"]),
            ("J21.normal", vec!["eg2_vcf", "lp_eg"]),
            ("J20.normal", vec!["eg2_trigger", "eg1_trigger"]),
            ("J27.normal", vec!["keyboard_normal_trigger", "eg2_trigger"])
        ]
    );
}
