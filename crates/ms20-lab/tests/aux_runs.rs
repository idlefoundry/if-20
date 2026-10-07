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

#[test]
fn esp_log_accepts_only_ordered_gmin_failures_recovered_by_source_stepping() {
    let clean = "Note: Starting dynamic gmin stepping\nWarning: Dynamic gmin stepping failed\nNote: Starting true gmin stepping\nWarning: True gmin stepping failed\nNote: Starting source stepping\nNote: Source stepping completed\nngspice-47 done\n";
    assert!(aux::validate_esp_log(clean).is_ok());
    assert!(aux::validate_esp_log("ngspice-47 done\n").is_ok());
    for missing in [
        "Warning: Dynamic gmin stepping failed",
        "Warning: True gmin stepping failed",
        "Note: Starting source stepping",
        "Note: Source stepping completed",
        "ngspice-47 done",
    ] {
        assert!(aux::validate_esp_log(&clean.replace(missing, "wrong")).is_err());
    }
    for extra in [
        "Warning: other warning",
        "Error: failure",
        "timestep too small",
        "doAnalyses: failed",
        "Warning: Dynamic gmin stepping failed",
        "Warning: True gmin stepping failed",
        "Warning: singular matrix:  check node x_esp_ic2_a.s",
        "Warning: singular matrix:  check node x_esp_ic2_b.s",
        "Warning: singular matrix:  check node x_esp_ic2_c.s",
        "Warning: singular matrix:  check node x_esp_ic2_d.s",
        "Note: Source stepping failed",
        "NaN",
    ] {
        assert!(aux::validate_esp_log(&format!("{clean}{extra}\n")).is_err());
        let inserted = clean.replace(
            "Note: Source stepping completed",
            &format!("{extra}\nNote: Source stepping completed"),
        );
        assert!(aux::validate_esp_log(&inserted).is_err());
    }
    for (a, b) in [
        (
            "Warning: Dynamic gmin stepping failed",
            "Warning: True gmin stepping failed",
        ),
        (
            "Warning: True gmin stepping failed",
            "Note: Starting source stepping",
        ),
        (
            "Note: Starting source stepping",
            "Note: Source stepping completed",
        ),
    ] {
        let changed = clean
            .replace(a, "PLACEHOLDER")
            .replace(b, a)
            .replace("PLACEHOLDER", b);
        assert!(aux::validate_esp_log(&changed).is_err());
    }
    for method in ["dynamic gmin", "true gmin", "source"] {
        let sequence = format!(
            "Note: Starting {method} stepping\nNote: {method} stepping completed\nngspice-47 done\n"
        );
        assert!(aux::validate_esp_log(&sequence).is_ok());
        assert!(aux::validate_esp_log(&sequence.replace(" completed", " unfinished")).is_err());
        assert!(aux::validate_esp_log(&sequence.replace("Starting", "Finishing")).is_err());
    }
}
