use ms20_circuit::{Panel, Trims, circuit, panel::WaveformOne, part::Section};
use ms20_lab::{
    patches::{self, Cable, JACKS, Jack},
    voice,
};

#[test]
fn jack_document_matches_inventory() {
    assert!(include_str!("../../../docs/circuit/panel.md").contains(&patches::jack_table()));
}

#[test]
fn all_35_jacks_and_exactly_nine_drawn_normals_match_typed_nets() {
    let panel = Panel::default();
    let parts = circuit::parts(&Section::ALL, &panel, &Trims::default()).expect("parts");
    let mut ids = std::collections::HashSet::new();
    assert_eq!(JACKS.iter().filter(|j| j.normal.is_some()).count(), 9);
    for jack in JACKS {
        assert!(ids.insert(jack.jack));
        let Some(section) = jack.section else {
            assert_eq!(jack.jack, Jack::J34);
            continue;
        };
        assert!(
            parts
                .iter()
                .any(|p| p.section == section && p.nodes.iter().any(|n| n == jack.net)),
            "{} {}",
            jack.name,
            jack.net
        );
        let contacts: Vec<_> = parts
            .iter()
            .filter(|p| p.section == section && p.refdes == format!("{:?}.normal", jack.jack))
            .collect();
        match jack.normal {
            Some(normal) => {
                assert_eq!(contacts.len(), 1);
                assert!(contacts[0].nodes.contains(&jack.net.to_owned()));
                assert!(contacts[0].nodes.contains(&normal.to_owned()));
            }
            None => assert!(contacts.is_empty()),
        }
    }
}

#[test]
fn inserting_either_cable_end_opens_exactly_its_drawn_normal() {
    let setup = voice::Setup::default();
    let plain = voice::deck(&setup).expect("plain");
    for info in JACKS.iter().filter(|j| j.normal.is_some()) {
        for ends in [[info.jack, Jack::J35], [Jack::J35, info.jack]] {
            let deck = voice::deck_with_cables(&setup, 0.025, &[Cable { ends }]).expect("patched");
            for other in JACKS.iter().filter(|j| j.normal.is_some()) {
                let marker = format!("$ {:?}.normal", other.jack);
                assert!(plain.contains(&marker));
                assert_eq!(
                    deck.contains(&marker),
                    other.jack != info.jack,
                    "{ends:?} {marker}"
                );
            }
            let nodes = ends.map(|j| j.info().net);
            assert!(deck.contains(&format!("{} {} 0.1 $ cable", nodes[0], nodes[1])));
        }
    }
}

#[test]
fn unswitched_jacks_keep_their_permanent_connections_and_no_normal_is_invented() {
    let setup = voice::Setup::default();
    for jack in [Jack::J9, Jack::J15, Jack::J22] {
        let deck = voice::deck_with_cables(&setup, 0.025, &[Cable::new(jack, Jack::J35)])
            .expect("patched");
        assert!(!deck.contains(&format!("{:?}.normal", jack)));
        for normal in JACKS.iter().filter(|j| j.normal.is_some()) {
            assert!(deck.contains(&format!("$ {:?}.normal", normal.jack)));
        }
        assert!(deck.contains("r_eg1_r20 eg1_negative eg1_mvca"));
    }
}

#[test]
fn cables_select_only_reachable_modules_and_noise_selector_is_a_signal_connection() {
    use Jack::*;
    let isolated = [Cable::new(J19, J2)];
    assert_eq!(
        voice::sections(&isolated).expect("sections"),
        voice::SECTIONS
    );
    let connected = [Cable::new(J19, J2), Cable::new(J7, J5), Cable::new(J8, J26)];
    let selected = voice::sections(&connected).expect("sections");
    assert_eq!(selected.len(), 15);
    assert!(selected.contains(&Section::Noise) && selected.contains(&Section::SampleHold));
    assert!(
        !selected.contains(&Section::Wheel)
            && !selected.contains(&Section::ExternalSignalProcessor)
    );
    let mut setup = voice::Setup::default();
    setup.panel.waveform_one = WaveformOne::Noise;
    let deck = voice::deck_with_cables(&setup, 0.025, &[]).expect("noise waveform");
    assert!(deck.contains("v_noise_series noise_junction 0 PWL("));
    assert!(deck.contains("r_noise_r31 "));
    assert!(!deck.contains("r_sh_r10 "));
    let isolated_deck =
        voice::deck_with_cables(&voice::Setup::default(), 0.025, &isolated).expect("disconnected");
    assert!(!isolated_deck.contains("r_patch_") && !isolated_deck.contains("v_noise_series"));
}

#[test]
fn cables_reject_two_plugs_in_a_jack_self_connections_and_excluded_phones() {
    use Jack::*;
    for cables in [
        vec![Cable::new(J3, J4), Cable::new(J3, J6)],
        vec![Cable::new(J4, J4)],
        vec![Cable::new(J34, J13)],
    ] {
        assert!(patches::validate_cables(&cables).is_err());
        assert!(voice::sections(&cables).is_err());
        assert!(voice::deck_with_cables(&voice::Setup::default(), 0.025, &cables).is_err());
    }
}
