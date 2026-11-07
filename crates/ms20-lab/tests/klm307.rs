//! The later production's KLM-307 filters (D93): the typed parts against Korg's drawing as read in
//! docs/circuit/klm307.md, and the build that selects them.
use ms20_circuit::{
    Panel, Trims,
    circuit::{self, Build},
    part::{Board, Kind, Section},
};
use ms20_lab::{filters, voice};

fn parts() -> Vec<ms20_circuit::part::Part> {
    circuit::parts_with(
        &[Section::HighPass, Section::LowPass],
        &Panel::default(),
        &Trims::FACTORY,
        Build::KLM307,
    )
    .expect("KLM-307 filters")
}

#[test]
fn the_board_parts_carry_the_drawings_values() {
    let parts = parts();
    let board: Vec<_> = parts.iter().filter(|p| p.board == Board::Klm307).collect();
    let value = |refdes: &str| {
        let found: Vec<_> = board.iter().filter(|p| p.refdes == refdes).collect();
        assert_eq!(found.len(), 1, "{refdes}");
        match found[0].kind {
            Kind::R(v) | Kind::C(v) | Kind::Ce(v) => v,
            Kind::Rheostat { r, .. } => r,
            ref k => panic!("{refdes}: {k:?}"),
        }
    };
    // Korg's printed values, filters only (R38 to R48 belong to the board's VCA, not built).
    let drawn = [
        ("R1", 220.0),
        ("R2", 220.0),
        ("R3", 10e3),
        ("R4", 4.7e3),
        ("R5", 10e3),
        ("R6", 220.0),
        ("R7", 220.0),
        ("R8", 10e3),
        ("R9", 47e3),
        ("R10", 8.2e3),
        ("R11", 10e3),
        ("R12", 2.2e3),
        ("R13", 2.2e3),
        ("R14", 4.7e3),
        ("R15", 2.2e3),
        ("R16", 470e3),
        ("R17", 8.2e3),
        ("R18", 10e6),
        ("R19", 10e3),
        ("R20", 220.0),
        ("R21", 220.0),
        ("R22", 10e3),
        ("R23", 10e3),
        ("R24", 10e3),
        ("R25", 220.0),
        ("R26", 220.0),
        ("R27", 10e3),
        ("R28", 10e3),
        ("R29", 8.2e3),
        ("R30", 10e3),
        ("R31", 2.2e3),
        ("R32", 2.2e3),
        ("R33", 4.7e3),
        ("R34", 2.2e3),
        ("R35", 470e3),
        ("R36", 3.2e3),
        ("R37", 10e6),
        ("C1", 2.2e-9),
        ("C2", 2.2e-9),
        ("C3", 1e-9),
        ("C4", 2.2e-9),
        ("C5", 2.2e-9),
        ("C6", 1e-9),
        ("C7", 33e-6),
        ("C11", 33e-6),
        ("VR1", 2.2e3),
        ("VR2", 2.2e3),
    ];
    for (refdes, v) in drawn {
        assert_eq!(value(refdes), v, "{refdes}");
    }
    for d in [
        "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10", "D11", "D12", "D13", "D14",
    ] {
        assert_eq!(board.iter().filter(|p| p.refdes == d).count(), 1, "{d}");
    }
    assert!(
        board
            .iter()
            .all(|p| !["R38", "R39", "R40", "Q3", "Q4", "C8"].contains(&p.refdes.as_str()))
    );
}

#[test]
fn four_lm13600_sections_and_no_korg35() {
    let parts = parts();
    for instance in ["ic1a", "ic1b", "ic3a", "ic3b"] {
        let inside: Vec<_> = parts.iter().filter(|p| p.instance == instance).collect();
        assert_eq!(inside.len(), 16, "{instance}");
        assert!(inside.iter().all(|p| p.board == Board::Lm13600));
    }
    assert!(parts.iter().all(|p| p.board != Board::Korg35));
    // Both sections of each package take their bias from one exponential converter.
    let deck = filters::deck_with(
        &[Section::HighPass, Section::LowPass],
        false,
        &Panel::default(),
        &Trims::FACTORY,
        Build::KLM307,
    )
    .expect("deck");
    assert_eq!(
        deck.lines()
            .filter(|l| l.starts_with("q_hp_ic1") && l.contains(" hp_abc "))
            .count(),
        4
    );
    assert_eq!(
        deck.lines()
            .filter(|l| l.starts_with("q_lp_ic3") && l.contains(" lp_abc "))
            .count(),
        4
    );
}

#[test]
fn the_voice_builds_either_filter_and_old_trims_read_the_middle() {
    let drawn = voice::deck(&voice::Setup::default()).expect("drawing");
    let later = voice::deck(&voice::Setup {
        build: Build::KLM307,
        ..Default::default()
    })
    .expect("KLM-307");
    assert!(drawn.contains("$ IC9") && !later.contains("$ IC9"));
    // Only a deck that builds the KLM-307 carries its cards; every other deck keeps its bytes.
    assert!(later.contains(".model QLM13600N ") && !drawn.contains("QLM13600N"));
    assert!(later.contains("q_lp_ic3a_q5 ") && later.contains("x_lp_ic4_a "));
    // The voice's saved vectors are all still there, the early VCA reading lp_out.
    for node in ["hp_out", "lp_out", "filter_negative", "lp_input"] {
        assert!(later.contains(&format!(" {node} ")), "{node}");
    }
    let mut saved = serde_json::to_value(Trims::FACTORY).expect("json");
    let o = saved.as_object_mut().expect("object");
    o.remove("klm307_hp_peak");
    o.remove("klm307_lp_peak");
    let read: Trims = serde_json::from_value(saved).expect("old trims");
    assert_eq!((read.klm307_hp_peak, read.klm307_lp_peak), (0.5, 0.5));
    assert_eq!(read, Trims::FACTORY);
}

#[test]
fn the_reference_builds_rev2_and_the_vca_switch_is_its_own() {
    use ms20_circuit::circuit::Vca;
    let rev2 = circuit::parts_with(
        &[Section::HighPass, Section::LowPass, Section::VcaOutput],
        &Panel::default(),
        &Trims::REFERENCE_2026_11_06,
        Build::REFERENCE_2026_11_06_REV2,
    )
    .expect("REV 2 reference");
    let value = |section: Section, refdes: &str| {
        rev2.iter()
            .find(|p| p.section == section && p.refdes == refdes)
            .map(|p| match p.kind {
                Kind::R(v) => v,
                ref k => panic!("{refdes}: {k:?}"),
            })
            .expect(refdes)
    };
    // D97: the cutoff sums fitted to the REV 2 dial; the early VCA unless the VCA switch says otherwise.
    assert_eq!(value(Section::HighPass, "RCUT_SUM"), 220e3);
    assert_eq!(value(Section::LowPass, "RCUT_SUM"), 240e3);
    assert!(rev2.iter().any(|p| p.refdes == "Q19"));
    let later = circuit::parts_with(
        &[Section::VcaOutput],
        &Panel::default(),
        &Trims::FACTORY,
        Build {
            vca: Vca::Klm307,
            ..Build::DRAWING
        },
    )
    .expect("KLM-307 VCA");
    assert!(later.iter().all(|p| p.refdes != "Q19"));
    for refdes in [
        "Q3",
        "Q4",
        "R38",
        "R39",
        "R41",
        "R42.KLM307",
        "R44",
        "R47.KLM307",
        "D15",
        "R42",
        "R47",
    ] {
        assert_eq!(
            later.iter().filter(|p| p.refdes == refdes).count(),
            1,
            "{refdes}"
        );
    }
    // The KLM-128 loads are the same parts behind either VCA.
    let early = circuit::parts_with(
        &[Section::VcaOutput],
        &Panel::default(),
        &Trims::FACTORY,
        Build::DRAWING,
    )
    .expect("early VCA");
    let load = |parts: &[ms20_circuit::part::Part]| -> Vec<_> {
        parts
            .iter()
            .filter(|p| p.board == Board::Klm128)
            .cloned()
            .collect()
    };
    assert_eq!(load(&early), load(&later));
    assert_eq!(
        (
            Trims::REFERENCE_2026_11_06.klm307_hp_peak,
            Trims::REFERENCE_2026_11_06.klm307_lp_peak
        ),
        (0.3, 0.4)
    );
}
