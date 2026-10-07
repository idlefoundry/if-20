use ms20_circuit::part::Section;
use ms20_lab::{isolate, voice};
use plugin_kit_spice::Plot;

fn synthetic() -> Plot {
    let time: Vec<_> = (0..=50).map(|i| f64::from(i) * 1e-6).collect();
    let voltage = time.iter().map(|t| t * 10.0).collect();
    Plot {
        name: "diagnostic".into(),
        names: vec!["time".into(), "v(test)".into()],
        real: vec![time, voltage],
        complex: vec![],
    }
}

#[test]
fn isolation_decks_preserve_models_options_contacts_and_selected_typed_parts() {
    let setup = voice::Setup::default();
    let whole = voice::deck_for_duration(&setup, isolate::DURATION).expect("whole voice");
    let saved = whole
        .lines()
        .find(|l| l.starts_with(".save "))
        .expect("save");
    assert_eq!(
        isolate::deck(&voice::SECTIONS[12..]).expect("whole diagnostic"),
        whole.replace(saved, ".save all") + "v_absent_white white 0 0\n"
    );
    let base = isolate::deck(&[]).expect("base");
    assert!(base.contains("v_absent_white white 0 0") && !base.contains("v_noise_series "));
    for (section, prefix) in [
        (Section::Wheel, "r_wheel_"),
        (Section::Noise, "r_noise_"),
        (Section::SampleHold, "r_sh_"),
        (Section::ModulationVca, "r_mvca_"),
    ] {
        let deck = isolate::deck(&[section]).expect("one section");
        assert!(deck.contains(prefix));
        assert!(deck.contains(voice::OPTIONS));
        assert!(deck.contains("v_note_key key_pressed 0 PWL(0 5 20m 5 20.01m 0"));
        assert!(!deck.contains(".ic ") && !deck.contains("reltol=") && !deck.contains("trtol="));
        assert_eq!(deck.contains("v_noise_series "), section == Section::Noise);
    }
    assert!(isolate::deck(&[Section::Power]).is_err());
    assert!(isolate::deck(&[Section::Wheel, Section::Wheel]).is_err());
}

#[test]
fn diagnostic_slopes_recover_known_signal_and_reject_nan_short_missing_or_bad_time() {
    let clean = synthetic();
    let measured = isolate::diagnostics(&clean, isolate::WINDOW).expect("known diagnostic");
    let slope = measured["fastest_voltage_nodes"][0]["maximum_abs_slope_volts_per_second"]
        .as_f64()
        .expect("slope");
    assert!((slope - 10.0).abs() < 1e-9);
    assert_eq!(measured["time_steps"]["saved_steps"], 50);
    for mutation in 0..7 {
        let mut bad = clean.clone();
        match mutation {
            0 => bad.real[1][1] = f64::NAN,
            1 => {
                bad.real[1].pop();
            }
            2 => bad.names[0] = "missing".into(),
            3 => bad.real[0][3] = bad.real[0][2],
            4 => {
                for v in &mut bad.real {
                    v.truncate(20);
                }
            }
            5 => {
                for v in &mut bad.real {
                    v.truncate(1);
                }
            }
            _ => bad.names[1] = "i(branch)".into(),
        }
        assert!(
            isolate::diagnostics(&bad, isolate::WINDOW).is_err(),
            "mutation {mutation}"
        );
    }
    for window in [
        [f64::NAN, 24e-6],
        [19e-6, f64::NAN],
        [24e-6, 19e-6],
        [21e-6, 21.5e-6],
    ] {
        assert!(isolate::diagnostics(&clean, window).is_err());
    }
}

#[test]
fn isolation_runner_rejects_missing_tool_before_using_retained_files() {
    let root = tempfile::tempdir().expect("directory");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing-ngspice"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(isolate::run(&ng, &[], root.path()).is_err());
}
