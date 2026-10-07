use ms20_lab::calibrate;
use plugin_kit_spice::Plot;

fn signal() -> Plot {
    let time: Vec<_> = (0..=30_000).map(|i| f64::from(i) * 2e-6).collect();
    let y = time
        .iter()
        .map(|t| 0.2 + (2.0 * std::f64::consts::PI * 500.0 * t).sin())
        .collect();
    Plot {
        name: "calibration period".into(),
        names: vec!["time".into(), "v(signal_output)".into()],
        real: vec![time, y],
        complex: vec![],
    }
}

#[test]
fn calibration_period_requires_twenty_steady_output_cycles_and_valid_complete_data() {
    let clean = signal();
    let f = calibrate::frequency(&clean, 0.0, 0.06).expect("steady output");
    assert!((f.hz - 500.0).abs() < 1e-8 && f.cycles >= 20);
    assert!(calibrate::frequency(&clean, 0.0, 0.03).is_err());
    assert!(calibrate::frequency(&clean, 0.0, 0.061).is_err());
    assert!(calibrate::frequency(&clean, f64::NAN, 0.06).is_err());
    for mutation in 0..6 {
        let mut bad = clean.clone();
        match mutation {
            0 => bad.real[1][5] = f64::NAN,
            1 => {
                bad.real[1].pop();
            }
            2 => bad.names[1] = "missing".into(),
            3 => bad.real[0][5] = bad.real[0][4],
            4 => bad.real[1].fill(0.0),
            _ => {
                for t in &mut bad.real[0] {
                    *t += 5e-6 * ((std::f64::consts::PI * 500.0 * *t).cos() - 1.0);
                }
            }
        }
        assert!(
            calibrate::frequency(&bad, 0.0, 0.06).is_err(),
            "mutation {mutation}"
        );
    }
}

#[test]
fn electrical_trim_solver_fails_closed_and_finds_a_bracketed_target() {
    let s = calibrate::solve(|x| Ok(x * x - 0.09), 0.5, 1e-7).expect("secant");
    assert!((s.fraction - 0.3).abs() < 1e-6);
    let s = calibrate::solve(|x| Ok((2.0 * x).exp() - 1.9_f64.exp()), 0.0, 1e-5)
        .expect("escaped secant uses bisection");
    assert!((s.fraction - 0.95).abs() < 1e-6);
    assert!(
        calibrate::solve(|x| Ok(x + 1.0), 0.5, 0.001)
            .expect_err("unreachable")
            .contains("outside trim range")
    );
    assert!(calibrate::solve(|_| Ok(f64::NAN), 0.5, 1.0).is_err());
    assert!(calibrate::solve(|_| Err("missing measurement".into()), 0.5, 1.0).is_err());
    assert!(calibrate::cents(f64::NAN, 440.0).is_err());
}

#[test]
fn calibration_selects_the_existing_contact_without_changing_voice_parts_or_solver() {
    let p = calibrate::panel(calibrate::Procedure::One);
    let deck = calibrate::deck(&p, &ms20_circuit::Trims::default(), 36).expect("deck");
    assert!(deck.contains("key36 calibration_target") && deck.contains("key24 key_pressed"));
    assert!(deck.contains(ms20_lab::voice::OPTIONS));
    assert!(deck.contains("v_calibration_previous key_pressed 0 PWL(0 5 10u 5 20u 0"));
    assert!(!deck.contains("kick") && !deck.contains(".ic") && !deck.contains("uic"));
    assert!(calibrate::deck(&p, &ms20_circuit::Trims::default(), 37).is_err());
}

#[test]
fn calibration_requires_the_tool_even_with_a_populated_cache() {
    let root = tempfile::tempdir().expect("cache");
    std::fs::write(root.path().join("complete"), "cached").expect("marker");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(
        calibrate::run(
            &ng,
            &calibrate::panel(calibrate::Procedure::One),
            &ms20_circuit::Trims::default(),
            36,
            0.1,
            root.path()
        )
        .is_err()
    );
}

#[test]
#[ignore = "Slow: re-run service manual 7-2, 7-3 and 7-4 on the full voice, then compare the stored trims in cents, halving ratios and Hz."]
fn factory_adjustments_are_rederived_and_match_stored_trims() {
    let Some(ng) = plugin_kit_spice::for_test("MS-20 factory adjustment re-derivation") else {
        return;
    };
    let root = std::env::var_os("MS20_CALIBRATION_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/calibration-rederive")
        });
    let trims =
        calibrate::execute(&ng, &root, "all").expect("factory procedures meet their targets");
    calibrate::verify_stored(&ng, &root, &trims, &ms20_circuit::Trims::default())
        .expect("stored positions match within the procedure's tolerance");
    eprintln!(
        "Factory adjustment re-derivation passed on {}: {trims:?}",
        ms20_lab::power::machine()
    );
}
