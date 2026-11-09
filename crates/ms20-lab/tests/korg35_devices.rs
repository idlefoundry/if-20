//! D48 changes only three model definitions, used solely inside IC9 and IC10.
use ms20_circuit::{
    Panel, Trims, circuit,
    part::{Board, Kind, Section},
};
use ms20_lab::{models, netlist};
use sha2::{Digest, Sha256};

fn hash(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The factory trims when the baseline was captured (D37), before D55's calibration moved
/// the pitch trims. This test isolates D49's card change, so it holds the trims fixed.
const D37_TRIMS: Trims = Trims {
    keyboard_null: 0.432755978340706,
    one_pitch: 0.1693754983766945,
    one_null: 0.19142939756643734,
    two_pitch: 0.06254595363555897,
    two_null: 0.2221656354273393,
    high_pass_cutoff: 0.37928061707257466,
    low_pass_cutoff: 0.38037253712937785,
    ..Trims::MIDPOINT
};

#[test]
fn all_sections_outside_korg35_chips_keep_byte_identical_netlists() {
    // Captured by a temporary example compiled before any model edit, at w/block-chain
    // 48ac382. Every element and every other model line is included in these hashes.
    let before: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/work/korg35-devices-evidence/netlists-before.json"
    ))
    .expect("baseline snapshots");
    let changed = ["Q2SC1623", "Q2SA812", "J2SK94"];
    let mut affected = 0;
    for section in Section::ALL {
        let parts = circuit::section(section, &Panel::default(), &D37_TRIMS).expect("parts");
        assert_eq!(
            hash(&netlist::elements(&parts).expect("elements")),
            before["sections"][section.id()]
                .as_str()
                .expect("section baseline"),
            "{} elements changed",
            section.id()
        );
        for p in parts {
            if let Kind::Q(name) | Kind::J(name) = p.kind
                && changed.contains(&name)
            {
                assert_eq!(p.board, Board::Korg35);
                assert!(matches!(
                    (section, p.instance.as_str()),
                    (Section::HighPass, "ic9") | (Section::LowPass, "ic10")
                ));
                affected += 1;
            }
        }
    }
    assert_eq!(affected, 10, "five transistors in each of two chips");
    // The writer includes unused global models in every deck. Exclude only the three
    // permitted definitions and D99's CD4007 channel-pad junctions (a model of their own,
    // assumed under A30, not derived from the MC14007UB input capacitance); every other byte, including inherited cards, stays fixed.
    let library: String = models::library()
        .lines()
        .filter(|line| {
            !changed
                .iter()
                .any(|name| line.starts_with(&format!(".model {name} ")))
        })
        .filter(|line| !line.starts_with(".model CD4007_JUNCTION "))
        .map(|line| line.replace(" CD4007_JUNCTION", " CD4007_PROTECT"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(
        hash(&library),
        before["other_model_library_sha256"]
            .as_str()
            .expect("model baseline")
    );
}
