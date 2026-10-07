use ms20_lab::aux;
use std::path::PathBuf;
fn cache() -> PathBuf {
    std::env::var_os("MS20_AUX_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/aux-runs"))
}
#[test]
fn each_auxiliary_section_converges_for_five_ms() {
    let Some(ng) = plugin_kit_spice::for_test("typed auxiliary convergence") else {
        return;
    };
    for section in aux::SECTIONS {
        eprintln!("5 ms {} on {}", section.id(), ms20_lab::power::machine());
        let p =
            aux::run(&ng, section, &cache()).unwrap_or_else(|e| panic!("{}: {e}", section.id()));
        eprintln!("{}: {} accepted points", section.id(), p.real[0].len());
    }
}
#[test]
fn auxiliary_runner_fails_on_missing_tool_and_invalid_inputs() {
    let root = tempfile::tempdir().expect("test directory");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(aux::run(&ng, ms20_circuit::part::Section::Wheel, root.path()).is_err());
    for d in [f64::NAN, 0.0, -1.0, 121.0] {
        assert!(aux::noise_voltage(d).is_err());
    }
    assert!(
        aux::deck(
            ms20_circuit::part::Section::Power,
            &Default::default(),
            &Default::default()
        )
        .is_err()
    );
}
#[test]
fn seeded_noise_is_inline_repeatable_and_in_series_with_breakdown() {
    let s = aux::noise_voltage(0.005).expect("noise");
    assert_eq!(s, aux::noise_voltage(0.005).expect("repeat"));
    assert!(!s.contains("filesource"));
    assert!(s.starts_with("v_noise_series noise_junction 0 PWL("));
    assert!(s.lines().count() >= 963);
    let deck = aux::deck(
        ms20_circuit::part::Section::Noise,
        &Default::default(),
        &Default::default(),
    )
    .expect("deck");
    assert!(deck.contains("d_noise_helper_avalanche noise_junction noise_emitter DAVALANCHE"));
    assert!(!deck.contains(".ic "));
}
