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
fn scale_statistics_report_jitter_but_adjustments_reject_it_and_both_reject_bad_data() {
    let mut plot = signal();
    for t in &mut plot.real[0] {
        *t += 5e-6 * ((std::f64::consts::PI * 500.0 * *t).cos() - 1.0);
    }
    let finding = calibrate::frequency_statistics(&plot, 0.0, 0.06)
        .expect("a diagnostic mean and spread of a complete, finite note");
    assert!(finding.cycles >= 20 && finding.period_spread > 0.001);
    assert!(finding.hz.is_finite());
    assert!(calibrate::frequency(&plot, 0.0, 0.06).is_err());
    assert!(calibrate::frequency_statistics(&plot, 0.0, 0.03).is_err());
    assert!(calibrate::frequency_statistics(&plot, 0.0, 0.061).is_err());
    plot.real[1][5] = f64::NAN;
    assert!(calibrate::frequency_statistics(&plot, 0.0, 0.06).is_err());
    assert!(calibrate::frequency(&plot, 0.0, 0.06).is_err());
}

#[test]
fn calibration_output_period_rejects_secondary_lobe_crossings_without_relaxing_steadiness() {
    let mut plot = signal();
    plot.real[1] = plot.real[0]
        .iter()
        .map(|t| {
            let phase = 2.0 * std::f64::consts::PI * 500.0 * t;
            phase.sin() + 0.8 * (2.0 * phase).sin()
        })
        .collect();
    let f = calibrate::frequency(&plot, 0.0, 0.06).expect("one dominant lobe per period");
    assert!((f.hz - 500.0).abs() < 1e-8 && f.cycles >= 20);
    assert_eq!(f.crossing_method, "Schmitt 25/75 percent");
    for t in &mut plot.real[0] {
        *t += 5e-6 * ((std::f64::consts::PI * 500.0 * *t).cos() - 1.0);
    }
    assert!(calibrate::frequency(&plot, 0.0, 0.06).is_err());
}

#[test]
fn calibration_uses_the_validated_serialized_end_time_and_still_rejects_short_notes() {
    let mut plot = signal();
    for name in ms20_lab::voice::SAVED {
        if *name == "signal_output" {
            continue;
        }
        plot.names.push(format!("v({name})"));
        let voltage = match *name {
            "vp" => 15.0,
            "vn" => -15.0,
            "raw" => 18.0,
            _ => 0.0,
        };
        plot.real.push(vec![voltage; plot.real[0].len()]);
    }
    let f = calibrate::frequency_from_note(&plot, 0.0, 0.06 + 2.85e-14)
        .expect("rounding of serialized end time");
    assert!((f.hz - 500.0).abs() < 1e-8);
    assert!(calibrate::frequency_from_note(&plot, 0.0, 0.060002).is_err());
    plot.real[1][5] = f64::NAN;
    assert!(calibrate::frequency_from_note(&plot, 0.0, 0.06).is_err());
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
    let errors = |x: f64| [(x - 0.25) * 20.0 / 2.0, (x - 0.45) * 40.0 / 10.0];
    let s = calibrate::solve(
        |x| {
            let [pitch, scale] = errors(x);
            Ok(if pitch.abs() >= scale.abs() {
                pitch
            } else {
                scale
            })
        },
        0.5,
        1.0,
    )
    .expect("both original pitch tolerances have a feasible trim position");
    assert!(errors(s.fraction).iter().all(|error| error.abs() <= 1.0));
}

#[test]
fn joint_trim_solver_handles_coupled_constraints_and_complete_travel() {
    let position = [0.5, 0.5];
    let slopes = [[2.0, 1.0], [1.0, -2.0], [1.0, 1.0]];
    let errors = [-0.5, 0.0, -0.3];
    let (x, worst) = calibrate::joint_step(position, &errors, &slopes).expect("joint solve");
    assert!(worst < 0.02);
    for (e, s) in errors.iter().zip(slopes) {
        assert!((e + s[0] * (x[0] - 0.5) + s[1] * (x[1] - 0.5)).abs() <= worst + 1e-10);
    }
    let (x, worst) = calibrate::joint_step(position, &[3.0, 3.0], &[[1.0, 0.0], [0.0, 1.0]])
        .expect("bounded finding");
    assert_eq!(x, [0.0, 0.0]);
    assert_eq!(worst, 2.5);
    assert!(calibrate::joint_step(position, &[f64::NAN, 0.0], &[[1.0, 0.0], [0.0, 1.0]]).is_err());
}

#[test]
fn factory_targets_require_every_adjustment_and_reject_nonfinite_or_outside_readings() {
    let pitch = [-1.575, -0.400, 0.320, -1.005, 0.3, 0.6, 0.9, 0.0];
    let halves = [-0.000625, -0.000586, 0.000469];
    let filters = [500.035, 500.0];
    calibrate::validate_adjustment_targets(&pitch, &halves, &filters).expect("adjusted targets");
    for bad in [f64::NAN, f64::INFINITY, 2.01, -2.01] {
        let mut mutated = pitch;
        mutated[3] = bad;
        assert!(calibrate::validate_adjustment_targets(&mutated, &halves, &filters).is_err());
    }
    let mut mutated = halves;
    mutated[2] = 0.00101;
    assert!(calibrate::validate_adjustment_targets(&pitch, &mutated, &filters).is_err());
    for bad in [f64::NAN, 501.373] {
        assert!(calibrate::validate_adjustment_targets(&pitch, &halves, &[500.0, bad]).is_err());
    }
    assert!(calibrate::validate_adjustment_targets(&pitch[..7], &halves, &filters).is_err());
    assert!(calibrate::validate_adjustment_targets(&pitch, &halves[..2], &filters).is_err());
    assert!(calibrate::validate_adjustment_targets(&pitch, &halves, &filters[..1]).is_err());
}

#[test]
fn pitch_targets_require_all_cs_and_halves_without_filter_measurements() {
    let pitch = [0.0; 8];
    let halves = [0.0; 3];
    calibrate::validate_pitch_targets(&pitch, &halves).expect("pitch-only targets");
    for bad in [f64::NAN, f64::INFINITY, 2.01, -2.01] {
        let mut changed = pitch;
        changed[7] = bad;
        assert!(calibrate::validate_pitch_targets(&changed, &halves).is_err());
    }
    for bad in [f64::NAN, f64::INFINITY, 0.00101, -0.00101] {
        let mut changed = halves;
        changed[2] = bad;
        assert!(calibrate::validate_pitch_targets(&pitch, &changed).is_err());
    }
    assert!(calibrate::validate_pitch_targets(&pitch[..7], &halves).is_err());
    assert!(calibrate::validate_pitch_targets(&pitch, &halves[..2]).is_err());
}

#[test]
fn pitch_chain_requires_the_tool_and_records_failure_before_any_adjustment() {
    let root = tempfile::tempdir().expect("calibration output");
    let ng = plugin_kit_spice::Ngspice {
        path: root.path().join("missing"),
        version: plugin_kit_spice::REFERENCE.into(),
    };
    assert!(calibrate::execute(&ng, root.path(), "pitch-chain").is_err());
    let report: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.path().join("result.json")).expect("failure report"),
    )
    .expect("valid report");
    assert_eq!(report["status"], "failed");
    assert_eq!(
        report["adjustments"].as_array().expect("adjustments").len(),
        0
    );
    assert_eq!(report["candidate_trims"], report["initial_trims"]);
    assert_eq!(report["options"]["control_replay_hz"], 100_000.0);
    assert_eq!(report["options"]["oscillators"]["reltol"], 1e-4);
    assert!(
        report["filters"]
            .as_str()
            .expect("filter status")
            .contains("not run")
    );
}

#[test]
fn voice_uses_factory_trims_without_archive_overrides() {
    assert_eq!(
        ms20_lab::voice::Setup::default().trims,
        ms20_circuit::Trims::FACTORY
    );
    assert_eq!(ms20_circuit::Trims::default(), ms20_circuit::Trims::FACTORY);
}

#[test]
fn calibration_selects_the_existing_contact_without_changing_voice_parts_or_solver() {
    let p = calibrate::panel(calibrate::Procedure::One);
    let deck = calibrate::deck(&p, &ms20_circuit::Trims::default(), 36).expect("deck");
    assert!(deck.contains("key36 note_target") && deck.contains("key24 key_pressed"));
    assert!(deck.contains(ms20_lab::voice::OPTIONS));
    assert!(deck.contains("v_note_previous key_pressed 0 PWL(0 5 20m 5 20.01m 0"));
    assert!(!deck.contains("kick") && !deck.contains(".ic") && !deck.contains("uic"));
    assert!(calibrate::deck(&p, &ms20_circuit::Trims::default(), 37).is_err());
    let slow = ms20_circuit::Panel { range_one: 8, ..p };
    let deck = calibrate::deck(&slow, &ms20_circuit::Trims::MIDPOINT, 0).expect("32' deck");
    let press = deck
        .lines()
        .find(|line| line.starts_with("v_note_key "))
        .expect("key source");
    let fields: Vec<_> = press.split_whitespace().collect();
    let before = fields[5].parse::<f64>().expect("32' lead-in");
    assert!(
        (before - ms20_lab::voice::PREVIOUS_NOTE_RELEASED) * calibrate::LOW_C_HZ > 10.0,
        "the slow previous note needs ten complete cycles before the new press"
    );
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

// Runs ngspice through the Unix child CPU-limit wrapper.
#[cfg(unix)]
#[test]
#[ignore = "Slow: re-run service manual 7-2 and 7-3 on the proved control and oscillator groups, then check derived and stored pitch targets; report the scale findings. 7-4 awaits the filter group."]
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
    let trims = calibrate::execute(&ng, &root, "pitch-chain")
        .expect("factory pitch procedures meet their targets");
    let report: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("result.json")).expect("re-derivation report"),
    )
    .expect("valid report");
    assert!(
        report["passes"].as_u64().expect("ordered passes") >= 2,
        "a confirming pass must leave every adjusted position unchanged"
    );
    calibrate::verify_pitch_stored(&ng, &root, &trims, &ms20_circuit::Trims::default())
        .expect("stored positions match within the procedure's tolerance");
    eprintln!(
        "Factory adjustment re-derivation passed on {}: {trims:?}",
        ms20_lab::power::machine()
    );
}
